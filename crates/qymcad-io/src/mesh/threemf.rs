//! 3MF read: a zip package holding an XML model - meshes, a unit, and a build of placed objects.
//!
//! The model part is found through the package's relationships, as the standard says, and falls back to its usual
//! name. Objects come from the model's `resources` and items from its `build` only. An item whose object is made of
//! parts someone named (in the model or in a slicer's `Metadata/model_settings.config`) comes in as those parts at the
//! top, each a group of its own named parts where it has them, to any depth; components nobody names are baked into
//! one piece of their item.

use std::collections::HashMap;
use std::io::{Cursor, Read};

use qymcad_math::{Affine3, Handedness, Matrix3, Placement, Point3, Rgb, Vec3};
use qymcad_mesh::Triangle;
use qymcad_value::Limits;

use crate::format::FormatId;
use crate::limits::Budget;
use crate::mesh::MeshBuild;
use crate::numbers::whole_index;
use crate::place::rigid_split;
use crate::refusal::{CountWhat, ElementKind, FileRefusal, FileSpot};
use crate::tree::{MeshNode, MeshPiece, MeshTree, NodeContent, TreeIndex, authored, several_colours};
use crate::unit::{FileUnit, FileUnitSeen};
use crate::xml::{XmlNode, XmlRefusal, parse};

/// The relationship type naming the model part.
pub(crate) const MODEL_REL: &str = "http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel";

/// Where the model part usually lies.
pub(crate) const MODEL_PART: &str = "3D/3dmodel.model";

/// The tree of a 3MF package.
pub(crate) fn read(bytes: &[u8], budget: &mut Budget) -> Result<MeshTree, FileRefusal> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| not_3mf())?;
    let most = budget.entry_bytes();
    let mut text_of =
        |name: &str| -> Result<Option<String>, FileRefusal> { entry_text(&mut zip, name, most, FormatId::ThreeMf) };
    // a relationships part that cannot be read is passed over, and the model is looked for where it usually lies
    let target = text_of("_rels/.rels")?
        .and_then(|rels| {
            let doc = parse(&rels).ok()?;
            doc.descendants()
                .into_iter()
                .find(|n| n.name == "Relationship" && n.attr("Type") == Some(MODEL_REL))
                .and_then(|n| n.attr("Target"))
                .map(str::to_owned)
        })
        .unwrap_or_else(|| MODEL_PART.to_owned());
    let missing = FileSpot::Named { kind: ElementKind::ModelPart, name: target.clone() };
    let xml = text_of(&target)?.ok_or(FileRefusal::IndexOutOfRange { format: FormatId::ThreeMf, at: missing })?;
    let names = text_of("Metadata/model_settings.config")?.map(|c| part_names(&c)).unwrap_or_default();
    let model = parse(&xml).map_err(|e| xml_refusal(e, &target))?;
    Model::read(&model, &names, budget)
}

/// The text of an entry of a package of `format` (a 3MF, a zipped AMF), unpacked to at most `most` bytes; `None` when
/// the package has no such entry. An entry that does not unpack is refused as a fault of the format being read.
pub(crate) fn entry_text<R: Read + std::io::Seek>(
    zip: &mut zip::ZipArchive<R>,
    name: &str,
    most: u64,
    format: FormatId,
) -> Result<Option<String>, FileRefusal> {
    let Ok(file) = zip.by_name(name.trim_start_matches('/')) else { return Ok(None) };
    let mut text = String::new();
    let read = file.take(most.saturating_add(1)).read_to_string(&mut text);
    if read.is_err() {
        return Err(FileRefusal::Broken { format, at: FileSpot::Entry { name: name.to_owned() } });
    }
    if u64::try_from(text.len()).unwrap_or(u64::MAX) > most {
        return Err(FileRefusal::TooMany { what: CountWhat::Bytes, limit: most });
    }
    Ok(Some(text))
}

fn not_3mf() -> FileRefusal {
    FileRefusal::NotThisFormat { format: FormatId::ThreeMf }
}

/// The refusal of the XML reader for a part of the package.
fn xml_refusal(refusal: XmlRefusal, entry: &str) -> FileRefusal {
    match refusal {
        XmlRefusal::TooDeep => FileRefusal::TooDeep { format: FormatId::ThreeMf, limit: Limits::MAX_DEPTH_XML },
        XmlRefusal::Malformed => {
            FileRefusal::Broken { format: FormatId::ThreeMf, at: FileSpot::Entry { name: entry.to_owned() } }
        }
    }
}

/// The names a slicer's project gives the parts of its objects, by the id of the object holding the mesh.
fn part_names(config: &str) -> HashMap<String, String> {
    let Ok(doc) = parse(config) else { return HashMap::new() };
    doc.descendants()
        .into_iter()
        .filter(|n| n.name == "part")
        .filter_map(|p| {
            let id = p.attr("id")?.to_owned();
            let name = p.all("metadata").find(|m| m.attr("key") == Some("name")).and_then(|m| m.attr("value"))?;
            Some(PartName { id, name: name.to_owned() })
        })
        .map(|n| (n.id, n.name))
        .collect()
}

/// A part's id and the name a slicer gives it.
struct PartName {
    id: String,
    name: String,
}

/// A 3MF transform: twelve numbers, a 3x3 then the shift, applied to a row vector, as the map of ours.
fn transform(n: &XmlNode) -> Result<Affine3, FileRefusal> {
    let Some(s) = n.attr("transform") else { return Ok(Affine3::from(Placement::IDENTITY)) };
    let broken = FileRefusal::Broken {
        format: FormatId::ThreeMf,
        at: FileSpot::ElementOnLine { kind: ElementKind::Transform, line: n.line },
    };
    // every number is read before any is judged, as the released reader did
    let mut v = Vec::with_capacity(12);
    for word in s.split_whitespace() {
        v.push(word.parse::<f64>().map_err(|_| broken.clone())?);
    }
    if let Some(k) = v.iter().position(|x| !x.is_finite()) {
        let read = s.split_whitespace().nth(k).unwrap_or_default().to_owned();
        return Err(FileRefusal::NotFinite { format: FormatId::ThreeMf, at: FileSpot::Line { line: n.line }, read });
    }
    let Ok(m) = <[f64; 12]>::try_from(v) else {
        return Err(broken);
    };
    // a row vector times the matrix: the image of axis r is row r
    let row = |r: usize| Vec3 { x: m[3 * r], y: m[3 * r + 1], z: m[3 * r + 2] };
    Ok(Affine3 { linear: Matrix3 { x: row(0), y: row(1), z: row(2) }, shift: row(3) })
}

/// A number of an attribute: finite, or the line of the element is named.
fn number(n: &XmlNode, attr: &str) -> Result<f64, FileRefusal> {
    let at = FileSpot::Line { line: n.line };
    let word = n.attr(attr).ok_or(FileRefusal::Broken { format: FormatId::ThreeMf, at: at.clone() })?;
    let v: f64 = word.parse().map_err(|_| FileRefusal::Broken { format: FormatId::ThreeMf, at: at.clone() })?;
    if !v.is_finite() {
        return Err(FileRefusal::NotFinite { format: FormatId::ThreeMf, at, read: word.to_owned() });
    }
    Ok(v)
}

/// A vertex index of an attribute: a number (else the model is broken, as the released reader said), finite, and
/// a whole one that is not negative (else it names no vertex).
fn index(n: &XmlNode, attr: &str) -> Result<u32, FileRefusal> {
    let v = number(n, attr)?;
    whole_index(v)
        .ok_or(FileRefusal::IndexOutOfRange { format: FormatId::ThreeMf, at: FileSpot::Line { line: n.line } })
}

/// `#RRGGBB` with an optional alpha, sRGB.
fn hex(s: &str) -> Option<Rgb> {
    let h = s.strip_prefix('#').filter(|h| h.len() == 6 || h.len() == 8)?;
    let byte = |k: usize| h.get(k..k + 2).and_then(|b| u8::from_str_radix(b, 16).ok());
    Some(Rgb { r: byte(0)?, g: byte(2)?, b: byte(4)? })
}

/// A model being read: its objects, its colours, the names a slicer gives.
struct Model<'a> {
    objects: HashMap<&'a str, &'a XmlNode>,
    colours: HashMap<&'a str, Vec<Option<Rgb>>>,
    names: &'a HashMap<String, String>,
}

/// An object placed: its id, the map from its coordinates to millimetres of the group it stands in, and how many
/// components deep it sits.
#[derive(Clone, Copy)]
struct Placed<'s> {
    id: &'s str,
    map: Affine3,
    depth: usize,
}

/// A mesh being baked from an object and its components, with the colour of every triangle.
#[derive(Default)]
struct Baked {
    mesh: MeshBuild,
    per: Vec<Option<Rgb>>,
}

/// Where a node stands: its group and its place in it.
#[derive(Clone, Copy)]
struct Stand {
    parent: Option<TreeIndex>,
    place: Placement,
}

/// The nodes made so far and the budget they spend.
struct Sink<'b> {
    nodes: Vec<MeshNode>,
    budget: &'b mut Budget,
}

impl<'a> Model<'a> {
    fn read(
        model: &'a XmlNode,
        names: &'a HashMap<String, String>,
        budget: &mut Budget,
    ) -> Result<MeshTree, FileRefusal> {
        let word = model.attr("unit").unwrap_or("millimeter");
        let unit = FileUnit::of_word(word)
            .ok_or_else(|| FileRefusal::UnknownUnit { format: FormatId::ThreeMf, word: word.to_owned() })?;
        let resources: Vec<&XmlNode> = model.all("resources").flat_map(|r| r.children.iter()).collect();
        let objects =
            resources.iter().filter(|n| n.name == "object").filter_map(|o| Some((o.attr("id")?, *o))).collect();
        let reading = Model { objects, colours: Self::colours_of(&resources), names };
        let to_mm = Affine3::scale(unit.length().mm);
        let mut sink = Sink { nodes: Vec::new(), budget };
        for item in model.all("build").flat_map(|b| b.all("item")) {
            reading.item(item, to_mm, &mut sink)?;
        }
        MeshTree::new(sink.nodes, FileUnitSeen::Stated(unit))
    }

    /// The colour lists of the resources, base materials and colour groups, by their id.
    fn colours_of(resources: &[&'a XmlNode]) -> HashMap<&'a str, Vec<Option<Rgb>>> {
        let mut colours = HashMap::new();
        for n in resources {
            let list = match n.name.as_str() {
                "basematerials" => n.all("base").map(|b| b.attr("displaycolor").and_then(hex)).collect(),
                "colorgroup" => n.all("color").map(|c| c.attr("color").and_then(hex)).collect(),
                _ => continue,
            };
            if let Some(id) = n.attr("id") {
                colours.insert(id, list);
            }
        }
        colours
    }

    /// One build item into `sink`: its named parts laid at the top, or one piece baked from its object.
    fn item(&self, item: &'a XmlNode, to_mm: Affine3, sink: &mut Sink<'_>) -> Result<(), FileRefusal> {
        sink.budget.piece()?;
        let id = object_of(item)?;
        let at = Placed { id, map: transform(item)?.then(to_mm), depth: 0 };
        // an item of named parts lays its parts at the top, each where its component and the item put it: the item's
        // own object is no group, as the released reader read it - the window lays several tops into one
        // subassembly under the file's name
        if self.of_parts(id) {
            for c in self.components(id) {
                let child = Placed { id: object_of(c)?, map: transform(c)?.then(at.map), depth: 1 };
                self.part(child, None, sink)?;
            }
            return Ok(());
        }
        let mut baked = Baked::default();
        self.bake(at, &mut baked, sink.budget)?;
        if !baked.mesh.tris.is_empty() {
            let node = self.piece_node(id, Stand { parent: None, place: Placement::IDENTITY }, baked)?;
            sink.nodes.push(node);
        }
        Ok(())
    }

    /// Whether object `id` is a part someone named.
    fn named(&self, id: &str) -> bool {
        self.names.contains_key(id)
            || self.objects.get(id).and_then(|o| o.attr("name")).is_some_and(|n| !n.trim().is_empty())
    }

    /// Whether object `id` is made of components at least one of which is a named part.
    fn of_parts(&self, id: &str) -> bool {
        self.components(id).iter().any(|c| c.attr("objectid").is_some_and(|p| self.named(p)))
    }

    fn components(&self, id: &str) -> Vec<&'a XmlNode> {
        self.objects
            .get(id)
            .and_then(|o| o.child("components"))
            .map(|cs| cs.all("component").collect())
            .unwrap_or_default()
    }

    fn name(&self, id: &str) -> Option<String> {
        self.names.get(id).cloned().or_else(|| self.objects.get(id).and_then(|o| o.attr("name")).and_then(authored))
    }

    /// The colour of object `id`: the one its `pid` and `pindex` name or, where it names none, its first
    /// triangle's.
    fn colour_of(&self, id: &str) -> Option<Rgb> {
        let object = self.objects.get(id)?;
        let (pid, k) = if let Some(pid) = object.attr("pid") {
            (pid, object.attr("pindex").and_then(|k| k.parse::<usize>().ok()).unwrap_or(0))
        } else {
            let first = object.child("mesh")?.child("triangles")?.all("triangle").next()?;
            (first.attr("pid")?, first.attr("p1").and_then(|k| k.parse::<usize>().ok()).unwrap_or(0))
        };
        self.colours.get(pid)?.get(k).copied().flatten()
    }

    /// The node of a piece baked from object `id`.
    fn piece_node(&self, id: &str, stand: Stand, baked: Baked) -> Result<MeshNode, FileRefusal> {
        let colour = self.colour_of(id);
        let triangle_colours = several_colours(&baked.per, colour);
        let piece = MeshPiece { mesh: baked.mesh.finish()?, colour, triangle_colours };
        Ok(MeshNode {
            name: self.name(id),
            parent: stand.parent,
            place: stand.place,
            content: NodeContent::Piece(piece),
        })
    }

    /// A part placed: a group of its own parts where its object is made of named parts, otherwise one piece with
    /// its components baked in. Its place holds the turn and shift of its map; what the map scales, shears or
    /// mirrors is baked into its mesh or handed down.
    fn part(&self, at: Placed<'_>, parent: Option<TreeIndex>, sink: &mut Sink<'_>) -> Result<(), FileRefusal> {
        if at.depth > Limits::MAX_DEPTH_3MF_COMPONENTS {
            return Err(FileRefusal::TooDeep { format: FormatId::ThreeMf, limit: Limits::MAX_DEPTH_3MF_COMPONENTS });
        }
        sink.budget.piece()?;
        let split = rigid_split(at.map);
        if self.of_parts(at.id) {
            sink.nodes.push(MeshNode {
                name: self.name(at.id),
                parent,
                place: split.place,
                content: NodeContent::Group,
            });
            let group = Some(TreeIndex { place: sink.nodes.len() - 1 });
            for c in self.components(at.id) {
                let child = Placed { id: object_of(c)?, map: transform(c)?.then(split.rest), depth: at.depth + 1 };
                self.part(child, group, sink)?;
            }
            return Ok(());
        }
        let mut baked = Baked::default();
        self.bake(Placed { map: split.rest, depth: at.depth + 1, ..at }, &mut baked, sink.budget)?;
        if !baked.mesh.tris.is_empty() {
            let node = self.piece_node(at.id, Stand { parent, place: split.place }, baked)?;
            sink.nodes.push(node);
        }
        Ok(())
    }

    /// An object placed, into `baked`: its own triangles, then its components, each under its transform.
    fn bake(&self, at: Placed<'_>, baked: &mut Baked, budget: &mut Budget) -> Result<(), FileRefusal> {
        let o = self.objects.get(at.id).ok_or_else(|| FileRefusal::IndexOutOfRange {
            format: FormatId::ThreeMf,
            at: FileSpot::Named { kind: ElementKind::Object, name: at.id.to_owned() },
        })?;
        if at.depth > Limits::MAX_DEPTH_3MF_COMPONENTS {
            return Err(FileRefusal::TooDeep { format: FormatId::ThreeMf, limit: Limits::MAX_DEPTH_3MF_COMPONENTS });
        }
        budget.piece()?;
        // the colour the object names for its triangles, where a triangle names none of its own
        let own_pid = o.attr("pid");
        let own = own_pid.and_then(|p| {
            let k = o.attr("pindex").and_then(|k| k.parse::<usize>().ok()).unwrap_or(0);
            self.colours.get(p)?.get(k).copied().flatten()
        });
        if let Some(m) = o.child("mesh") {
            let baking = Baking { mesh: m, paint: Painted { pid: own_pid, colour: own }, at: &at };
            self.bake_mesh(baking, baked, budget)?;
        }
        for c in self.components(at.id) {
            let child = Placed { id: object_of(c)?, map: transform(c)?.then(at.map), depth: at.depth + 1 };
            self.bake(child, baked, budget)?;
        }
        Ok(())
    }

    /// The vertices and triangles of the mesh of an object placed, into `baked`, each triangle with its own colour or
    /// the object's.
    fn bake_mesh(&self, baking: Baking<'_>, baked: &mut Baked, budget: &mut Budget) -> Result<(), FileRefusal> {
        let Baking { mesh: m, paint, at } = baking;
        // a mirror turns the triangles over: a transform with a negative determinant must not change the sign of
        // the volume (3MF Core, 3.3)
        let mirrored = at.map.handedness() == Handedness::Mirrored;
        let base = baked.mesh.base()?;
        let mut n = 0u32;
        for v in m.child("vertices").map(|v| v.all("vertex").collect::<Vec<_>>()).unwrap_or_default() {
            let p = Point3 { x: number(v, "x")?, y: number(v, "y")?, z: number(v, "z")? };
            baked.mesh.verts.push(at.map.point(p));
            n = n.saturating_add(1);
        }
        let triangles: Vec<&XmlNode> = m.child("triangles").map(|t| t.all("triangle").collect()).unwrap_or_default();
        budget.triangles(triangles.len())?;
        for tr in triangles {
            let corners = [index(tr, "v1")?, index(tr, "v2")?, index(tr, "v3")?];
            if corners.iter().any(|k| *k >= n) {
                let spot = FileSpot::Line { line: tr.line };
                return Err(FileRefusal::IndexOutOfRange { format: FormatId::ThreeMf, at: spot });
            }
            let t = Triangle::from(corners.map(|k| base + k));
            baked.mesh.tris.push(if mirrored { t.reversed() } else { t });
            let own_colour = tr
                .attr("p1")
                .and_then(|k| k.parse::<usize>().ok())
                .and_then(|k| self.colours.get(tr.attr("pid").or(paint.pid)?)?.get(k).copied().flatten());
            baked.per.push(own_colour.or(paint.colour));
        }
        Ok(())
    }
}

/// The mesh of an object, the colour it names for its triangles, and where it is placed.
#[derive(Clone, Copy)]
struct Baking<'a> {
    mesh: &'a XmlNode,
    paint: Painted<'a>,
    at: &'a Placed<'a>,
}

/// The colour an object names for its triangles: its group of colours and the colour itself.
#[derive(Clone, Copy)]
struct Painted<'a> {
    pid: Option<&'a str>,
    colour: Option<Rgb>,
}

/// The object an item or a component places.
fn object_of(n: &XmlNode) -> Result<&str, FileRefusal> {
    n.attr("objectid").ok_or(FileRefusal::Broken { format: FormatId::ThreeMf, at: FileSpot::Line { line: n.line } })
}
