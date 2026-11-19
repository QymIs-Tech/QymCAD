//! AMF: the XML file for printing that came before 3MF - objects with vertices and volumes of triangles, a unit,
//! and constellations that place objects; plain, or zipped with the AMF inside.
//!
//! Every constellation placed is a group at its instance's place, every object a piece in its own frame. Instances
//! turn about X, then Y, then Z in degrees. The writer writes an object per piece of the tree, in the world, with its
//! name and colour.

use std::fmt::Write as _;
use std::io::Cursor;

use qymcad_math::{Angle, Placement, Point3, Rgb, Rotation3, Unit3, Vec3};
use qymcad_mesh::Triangle;
use qymcad_value::Limits;

use crate::format::FormatId;
use crate::limits::Budget;
use crate::mesh::{MeshBuild, shortest};
use crate::numbers::{channel_of_share, share_of_channel, whole_index};
use crate::refusal::{ElementKind, FileRefusal, FileSpot};
use crate::tree::{MeshNode, MeshPiece, MeshTree, NodeContent, TreeIndex, authored, top_piece};
use crate::unit::{FileUnit, FileUnitSeen};
use crate::xml::{XmlNode, XmlRefusal, escape, parse};

/// The tag of a zip.
const ZIP_MAGIC: &[u8] = b"PK";

/// The tree of an AMF file.
pub(crate) fn read(bytes: &[u8], budget: &mut Budget) -> Result<MeshTree, FileRefusal> {
    let not_amf = FileRefusal::NotThisFormat { format: FormatId::Amf };
    let xml = if bytes.starts_with(ZIP_MAGIC) {
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| not_amf.clone())?;
        // the AMF inside: the entry named `.amf`, else the first
        let name = zip.file_names().find(|n| n.to_ascii_lowercase().ends_with(".amf")).map(str::to_owned);
        let name = name.or_else(|| zip.file_names().next().map(str::to_owned)).ok_or(not_amf.clone())?;
        crate::mesh::threemf::entry_text(&mut zip, &name, budget.entry_bytes(), FormatId::Amf)?
            .ok_or(not_amf.clone())?
    } else {
        String::from_utf8(bytes.to_vec()).map_err(|_| not_amf.clone())?
    };
    let root = parse(&xml).map_err(|e| match e {
        XmlRefusal::TooDeep => FileRefusal::TooDeep { format: FormatId::Amf, limit: Limits::MAX_DEPTH_XML },
        XmlRefusal::Malformed => not_amf.clone(),
    })?;
    if root.name != "amf" {
        return Err(not_amf);
    }
    let word = root.attr("unit").unwrap_or("millimeter");
    let unit = FileUnit::of_word(word)
        .ok_or_else(|| FileRefusal::UnknownUnit { format: FormatId::Amf, word: word.to_owned() })?;
    let to_mm = unit.length().mm;
    let mut objects = Vec::new();
    for o in root.all("object") {
        objects.push(object(o, to_mm, budget)?);
    }
    let constellations: Vec<&XmlNode> = root.all("constellation").collect();
    // constellations nobody else places are the top; with none, every object stands at the top where it is
    let used: Vec<&str> =
        constellations.iter().flat_map(|c| c.all("instance").filter_map(|i| i.attr("objectid"))).collect();
    let tops: Vec<&&XmlNode> =
        constellations.iter().filter(|c| c.attr("id").is_none_or(|id| !used.contains(&id))).collect();
    let mut out: Vec<MeshNode> = Vec::new();
    if tops.is_empty() {
        for o in objects.iter().filter(|o| !o.piece.mesh.is_empty()) {
            out.push(top_piece(o.name.clone(), o.piece.clone()));
        }
    } else {
        let walk = Walk { constellations: &constellations, objects: &objects, to_mm };
        for c in tops {
            let at = Placed { id: c.attr("id").unwrap_or(""), place: Placement::IDENTITY, depth: 0 };
            walk.expand(at, None, &mut Sink { nodes: &mut out, budget })?;
        }
    }
    MeshTree::new(out, FileUnitSeen::Stated(unit))
}

/// An object of the file: its id, name and piece in its own frame, in millimetres.
struct Object {
    id: String,
    name: Option<String>,
    piece: MeshPiece,
}

/// A number written as the text of a child element: its word, its value and its line.
struct ChildNumber<'x> {
    word: &'x str,
    value: f64,
    line: usize,
}

impl ChildNumber<'_> {
    /// The value where it is finite, else the refusal naming its line and word.
    fn finite(&self) -> Result<f64, FileRefusal> {
        if self.value.is_finite() {
            return Ok(self.value);
        }
        Err(FileRefusal::NotFinite {
            format: FormatId::Amf,
            at: FileSpot::Line { line: self.line },
            read: self.word.to_owned(),
        })
    }
}

/// The number written as the text of the child `name` of `n`; `None` where there is no such child or its text is no
/// number.
fn child_value<'x>(n: &'x XmlNode, name: &str) -> Option<ChildNumber<'x>> {
    let c = n.child(name)?;
    let word = c.text.trim();
    Some(ChildNumber { word, value: word.parse().ok()?, line: c.line })
}

/// The finite number written as the text of the child `name` of `n`; `None` where there is no such child. Text that
/// is no number is a broken `kind` on the child's line.
fn child_number(n: &XmlNode, name: &str, kind: ElementKind) -> Result<Option<f64>, FileRefusal> {
    let Some(c) = n.child(name) else { return Ok(None) };
    let at = FileSpot::ElementOnLine { kind, line: c.line };
    let number = child_value(n, name).ok_or(FileRefusal::Broken { format: FormatId::Amf, at })?;
    Ok(Some(number.finite()?))
}

/// The index written as the text of the child `name` of a triangle `n`: a number (else the triangle is broken, as
/// the released reader said), finite, and a whole one that is not negative.
fn child_index(n: &XmlNode, name: &str) -> Result<u32, FileRefusal> {
    let broken = FileSpot::ElementOnLine { kind: ElementKind::Triangle, line: n.line };
    let number = child_value(n, name).ok_or(FileRefusal::Broken { format: FormatId::Amf, at: broken })?;
    let at = FileSpot::Line { line: number.line };
    whole_index(number.finite()?).ok_or(FileRefusal::IndexOutOfRange { format: FormatId::Amf, at })
}

/// The colour of a `color` element: `r`, `g`, `b` as shares of full, sRGB. A channel that is missing, no number or
/// not finite gives no colour, as the released reader gave none: the geometry still comes in.
fn colour(c: &XmlNode) -> Option<Rgb> {
    let share = |name: &str| child_value(c, name).map(|n| n.value).filter(|v| v.is_finite());
    Some(Rgb { r: channel_of_share(share("r")?), g: channel_of_share(share("g")?), b: channel_of_share(share("b")?) })
}

/// One object: its meshes together, in its own frame, scaled to millimetres.
fn object(element: &XmlNode, to_mm: f64, budget: &mut Budget) -> Result<Object, FileRefusal> {
    // the colour of the object: its own, or its first coloured volume's
    let colour_node = element
        .child("color")
        .or_else(|| element.all("mesh").find_map(|mesh| mesh.all("volume").find_map(|volume| volume.child("color"))));
    let colour = colour_node.and_then(colour);
    let name = element
        .all("metadata")
        .find(|meta| meta.attr("type") == Some("name"))
        .and_then(|meta| authored(meta.text.trim()));
    let mut mesh = MeshBuild::default();
    for given in element.all("mesh") {
        let base = mesh.base()?;
        let mut count = 0u32;
        for vertex in given.child("vertices").map(|vs| vs.all("vertex").collect::<Vec<_>>()).unwrap_or_default() {
            let at = FileSpot::Element { kind: ElementKind::Vertex, number: mesh.verts.len() + 1 };
            let broken = FileRefusal::Broken { format: FormatId::Amf, at };
            let place = vertex.child("coordinates").ok_or(broken.clone())?;
            // the three numbers are read before any is judged, as the released reader did
            let (Some(x), Some(y), Some(z)) =
                (child_value(place, "x"), child_value(place, "y"), child_value(place, "z"))
            else {
                return Err(broken);
            };
            let (x, y, z) = (x.finite()?, y.finite()?, z.finite()?);
            mesh.verts.push(Point3 { x: x * to_mm, y: y * to_mm, z: z * to_mm });
            count = count.saturating_add(1);
        }
        let n = count;
        for volume in given.all("volume") {
            let triangles: Vec<&XmlNode> = volume.all("triangle").collect();
            budget.triangles(triangles.len())?;
            for t in triangles {
                let corners = [child_index(t, "v1")?, child_index(t, "v2")?, child_index(t, "v3")?];
                if corners.iter().any(|k| *k >= n) {
                    let at = FileSpot::Line { line: t.line };
                    return Err(FileRefusal::IndexOutOfRange { format: FormatId::Amf, at });
                }
                mesh.tris.push(Triangle::from(corners.map(|k| base + k)));
            }
        }
    }
    let piece = MeshPiece { mesh: mesh.finish()?, colour, triangle_colours: Vec::new() };
    Ok(Object { id: element.attr("id").unwrap_or("").to_owned(), name, piece })
}

/// The constellations and objects on a walk through them.
struct Walk<'a> {
    constellations: &'a [&'a XmlNode],
    objects: &'a [Object],
    to_mm: f64,
}

/// A constellation or an object placed: its id, its place in its group, how deep it sits.
#[derive(Clone, Copy)]
struct Placed<'s> {
    id: &'s str,
    place: Placement,
    depth: usize,
}

/// The nodes made so far and the budget they spend.
struct Sink<'o, 'b> {
    nodes: &'o mut Vec<MeshNode>,
    budget: &'b mut Budget,
}

impl Walk<'_> {
    /// What `at` stands for into the sink: an object a piece at its place, a constellation a group at its place
    /// holding its instances, one group per placing.
    fn expand(&self, at: Placed<'_>, parent: Option<TreeIndex>, sink: &mut Sink<'_, '_>) -> Result<(), FileRefusal> {
        if at.depth > Limits::MAX_DEPTH_AMF_CONSTELLATIONS {
            return Err(FileRefusal::TooDeep { format: FormatId::Amf, limit: Limits::MAX_DEPTH_AMF_CONSTELLATIONS });
        }
        sink.budget.piece()?;
        if let Some(o) = self.objects.iter().find(|o| o.id == at.id) {
            sink.nodes.push(MeshNode {
                name: o.name.clone(),
                parent,
                place: at.place,
                content: NodeContent::Piece(o.piece.clone()),
            });
            return Ok(());
        }
        let c = self.constellations.iter().find(|c| c.attr("id") == Some(at.id)).ok_or_else(|| {
            FileRefusal::IndexOutOfRange {
                format: FormatId::Amf,
                at: FileSpot::Named { kind: ElementKind::Object, name: at.id.to_owned() },
            }
        })?;
        let name = c.all("metadata").find(|m| m.attr("type") == Some("name")).and_then(|m| authored(m.text.trim()));
        sink.nodes.push(MeshNode { name, parent, place: at.place, content: NodeContent::Group });
        let group = Some(TreeIndex { place: sink.nodes.len() - 1 });
        for i in c.all("instance") {
            let id = i.attr("objectid").ok_or(FileRefusal::Broken {
                format: FormatId::Amf,
                at: FileSpot::ElementOnLine { kind: ElementKind::Constellation, line: i.line },
            })?;
            let place = self.instance_place(i)?;
            self.expand(Placed { id, place, depth: at.depth + 1 }, group, sink)?;
        }
        Ok(())
    }

    /// The place of an instance: turned about X, then Y, then Z (degrees), then shifted (in millimetres).
    fn instance_place(&self, i: &XmlNode) -> Result<Placement, FileRefusal> {
        let num = |name: &str| -> Result<f64, FileRefusal> {
            Ok(child_number(i, name, ElementKind::Constellation)?.unwrap_or(0.0))
        };
        let turn = |axis: Unit3, degrees: f64| Rotation3::about(axis, Angle::degrees(degrees));
        let rotation = turn(Unit3::Z, num("rz")?).after(turn(Unit3::Y, num("ry")?).after(turn(Unit3::X, num("rx")?)));
        let shift = Vec3 { x: num("deltax")?, y: num("deltay")?, z: num("deltaz")? } * self.to_mm;
        Ok(Placement { rotation, shift })
    }
}

/// The plain AMF of the tree: an object per piece in the world, in millimetres, with its name and colour, the numbers
/// in their shortest form that reads back to the same bits.
pub(crate) fn write(tree: &MeshTree) -> Result<Vec<u8>, FileRefusal> {
    let pieces = tree.flattened()?;
    let mut x = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<amf unit=\"millimeter\" version=\"1.1\">\n");
    for (k, p) in pieces.iter().enumerate().filter(|(_, p)| !p.piece.mesh.is_empty()) {
        let _ = writeln!(x, " <object id=\"{}\">", k + 1);
        if let Some(name) = &p.name {
            let _ = writeln!(x, "  <metadata type=\"name\">{}</metadata>", escape(name));
        }
        if let Some(c) = p.piece.colour {
            let _ = writeln!(
                x,
                "  <color><r>{}</r><g>{}</g><b>{}</b></color>",
                shortest(share_of_channel(c.r)),
                shortest(share_of_channel(c.g)),
                shortest(share_of_channel(c.b))
            );
        }
        x.push_str("  <mesh>\n   <vertices>\n");
        for v in p.piece.mesh.vertices() {
            let _ = writeln!(
                x,
                "    <vertex><coordinates><x>{}</x><y>{}</y><z>{}</z></coordinates></vertex>",
                shortest(v.x),
                shortest(v.y),
                shortest(v.z)
            );
        }
        x.push_str("   </vertices>\n   <volume>\n");
        for t in p.piece.mesh.triangles() {
            let [a, b, c] = t.corners.map(qymcad_mesh::VertexIndex::get);
            let _ = writeln!(x, "    <triangle><v1>{a}</v1><v2>{b}</v2><v3>{c}</v3></triangle>");
        }
        x.push_str("   </volume>\n  </mesh>\n </object>\n");
    }
    x.push_str("</amf>\n");
    Ok(x.into_bytes())
}
