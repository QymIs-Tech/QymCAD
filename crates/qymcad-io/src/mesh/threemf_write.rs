//! 3MF write: the tree with its groups, as 3MF holds them - an object per piece under its name and in its colour,
//! its mesh in its own coordinates; a group an object of components, each placing a piece or a group where it stands
//! (3MF Core, 4.1: a component may refer to an object of components). A repeat places the object of what it repeats,
//! which the file holds once, under whatever name the repeat bears, as the released program wrote it: 3MF names
//! objects, never the items and components placing them, so a repeat named apart comes back under the name of what it
//! repeats. Every object is written before the one that refers to it; a build item places each top node where it
//! stands.

use std::fmt::Write as _;
use std::io::{Cursor, Write};

use qymcad_math::{Affine3, Placement, Rgb};
use qymcad_mesh::Mesh;

use crate::format::FormatId;
use crate::mesh::shortest;
use crate::mesh::threemf::{MODEL_PART, MODEL_REL};
use crate::refusal::{FileRefusal, FileSpot};
use crate::tree::{MeshPiece, MeshTree, NodeContent, TreeIndex};
use crate::xml::escape;

/// The namespace of the core model.
const CORE_NS: &str = "http://schemas.microsoft.com/3dmanufacturing/core/2015/02";

/// The id of the one colour resource the writer makes.
const PALETTE_ID: usize = 1;

/// The 3MF package of the tree: objects numbered in the order they are written, after the one colour resource.
pub(crate) fn write(tree: &MeshTree) -> Result<Vec<u8>, FileRefusal> {
    // the palette as the released program made it: the colours of the pieces first, then those of the triangles as the
    // author listed them (the order of the bodies written), then any other of the triangles
    let pieces = || {
        tree.nodes().iter().filter_map(|node| match &node.content {
            NodeContent::Piece(piece) => Some(piece),
            NodeContent::Group | NodeContent::Repeat { .. } => None,
        })
    };
    let mut palette: Vec<Rgb> = Vec::new();
    let triangles = pieces().flat_map(|p| p.triangle_colours.iter().flatten().copied());
    for c in pieces().filter_map(|p| p.colour).chain(tree.listed_colours().iter().copied()).chain(triangles) {
        if !palette.contains(&c) {
            palette.push(c);
        }
    }
    let mut model = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<model unit=\"millimeter\" xml:lang=\"en-US\" \
         xmlns=\"{CORE_NS}\">\n <resources>\n"
    );
    if !palette.is_empty() {
        let _ = writeln!(model, "  <basematerials id=\"{PALETTE_ID}\">");
        for c in &palette {
            let hex = format!("#{:02X}{:02X}{:02X}", c.r, c.g, c.b);
            let _ = writeln!(model, "   <base name=\"{hex}\" displaycolor=\"{hex}\"/>");
        }
        model.push_str("  </basematerials>\n");
    }
    let mut writer = TreeWriter { tree, palette, model, next: PALETTE_ID + 1, object: vec![None; tree.nodes().len()] };
    let mut build = String::new();
    for root in tree.children(None) {
        if let Some(id) = writer.emit(root) {
            // an item at the identity carries no transform, the default of 3MF, as the released program wrote it
            match tree.nodes().get(root.place).map(|n| n.place).filter(|p| *p != Placement::IDENTITY) {
                Some(place) => {
                    let _ = writeln!(build, "  <item objectid=\"{id}\" transform=\"{}\"/>", row_form(place));
                }
                None => {
                    let _ = writeln!(build, "  <item objectid=\"{id}\"/>");
                }
            }
        }
    }
    if build.is_empty() {
        return Err(FileRefusal::Empty { format: FormatId::ThreeMf });
    }
    let mut model = writer.model;
    let _ = write!(model, " </resources>\n <build>\n{build} </build>\n</model>\n");
    package(&model)
}

/// The objects of a tree being written, each made once and remembered by its node.
struct TreeWriter<'a> {
    tree: &'a MeshTree,
    palette: Vec<Rgb>,
    model: String,
    next: usize,
    /// For each node, once made: what stands for it.
    object: Vec<Option<Made>>,
}

/// What stands for a node once it is made.
#[derive(Clone, Copy)]
enum Made {
    /// The object of this id.
    Object { id: usize },
    /// Nothing: nothing under it has a triangle.
    Nothing,
}

impl TreeWriter<'_> {
    /// The object of node `at`, written first if it is not yet. The tree holds every parent before its children, so
    /// the walk down a group ends; a repeat names a node before it.
    fn emit(&mut self, at: TreeIndex) -> Option<usize> {
        match self.object.get(at.place).copied().flatten() {
            Some(Made::Object { id }) => return Some(id),
            Some(Made::Nothing) => return None,
            None => {}
        }
        let tree = self.tree;
        let node = tree.nodes().get(at.place)?;
        let made = match &node.content {
            // a repeat is the object of what it repeats placed again, under whatever name, as the released program wrote
            // it: a clone named apart comes back under the name of its original (the reader's to mend)
            NodeContent::Repeat { of } if of.place < at.place => self.emit(*of),
            NodeContent::Repeat { .. } => None,
            NodeContent::Piece(piece) if piece.mesh.is_empty() => None,
            NodeContent::Piece(piece) => Some(self.mesh_object(node.name.as_deref(), piece)),
            NodeContent::Group => {
                let mut components = String::new();
                for child in tree.children(Some(at)) {
                    if let Some(id) = self.emit(child) {
                        let place = tree.nodes().get(child.place).map_or(Placement::IDENTITY, |n| n.place);
                        let _ = writeln!(
                            components,
                            "    <component objectid=\"{id}\" transform=\"{}\"/>",
                            row_form(place)
                        );
                    }
                }
                (!components.is_empty()).then(|| {
                    let id = self.take_id();
                    let _ = write!(
                        self.model,
                        "  <object id=\"{id}\"{} type=\"model\">\n   <components>\n{components}   </components>\n  \
                         </object>\n",
                        name_attr(node.name.as_deref())
                    );
                    id
                })
            }
        };
        if let Some(slot) = self.object.get_mut(at.place) {
            *slot = Some(made.map_or(Made::Nothing, |id| Made::Object { id }));
        }
        made
    }

    fn take_id(&mut self) -> usize {
        let id = self.next;
        self.next += 1;
        id
    }

    /// One object with a mesh, in its colour where it has one, a triangle of another colour naming it in `p1`.
    fn mesh_object(&mut self, name: Option<&str>, piece: &MeshPiece) -> usize {
        let id = self.take_id();
        let place_of = |c: Rgb| self.palette.iter().position(|p| *p == c);
        let own = piece.colour.and_then(place_of);
        let m: &Mesh = &piece.mesh;
        let p1: Vec<Option<usize>> = if piece.triangle_colours.len() == m.triangles().len() {
            piece.triangle_colours.iter().map(|c| c.and_then(place_of).filter(|k| Some(*k) != own)).collect()
        } else {
            Vec::new()
        };
        let paint = own.map_or(String::new(), |k| format!(" pid=\"{PALETTE_ID}\" pindex=\"{k}\""));
        let _ = write!(
            self.model,
            "  <object id=\"{id}\"{} type=\"model\"{paint}>\n   <mesh>\n    <vertices>\n",
            name_attr(name)
        );
        for p in m.vertices() {
            let _ = writeln!(
                self.model,
                "     <vertex x=\"{}\" y=\"{}\" z=\"{}\"/>",
                shortest(p.x),
                shortest(p.y),
                shortest(p.z)
            );
        }
        self.model.push_str("    </vertices>\n    <triangles>\n");
        for (k, t) in m.triangles().iter().enumerate() {
            let paint =
                p1.get(k).copied().flatten().map_or(String::new(), |q| format!(" pid=\"{PALETTE_ID}\" p1=\"{q}\""));
            let [a, b, c] = t.corners.map(qymcad_mesh::VertexIndex::get);
            let _ = writeln!(self.model, "     <triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"{paint}/>");
        }
        self.model.push_str("    </triangles>\n   </mesh>\n  </object>\n");
        id
    }
}

/// The `name` attribute of an object, where it has a name.
fn name_attr(name: Option<&str>) -> String {
    name.map_or(String::new(), |n| format!(" name=\"{}\"", escape(n)))
}

/// A placement as a 3MF transform (applied to a row vector), each number in its shortest exact form.
fn row_form(place: Placement) -> String {
    let Affine3 { linear, shift } = Affine3::from(place);
    [linear.x, linear.y, linear.z, shift]
        .iter()
        .flat_map(|v| [v.x, v.y, v.z])
        .map(shortest)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The package around a model: the content types, the relationship that points to the model, the model.
fn package(model: &str) -> Result<Vec<u8>, FileRefusal> {
    let types = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Types \
                 xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" \
                 ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default \
                 Extension=\"model\" ContentType=\"application/vnd.ms-package.3dmanufacturing-3dmodel+xml\"/></Types>\n";
    let rels = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Relationships \
         xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship \
         Target=\"/{MODEL_PART}\" Id=\"rel0\" Type=\"{MODEL_REL}\"/></Relationships>\n"
    );
    let failed =
        |name: &str| FileRefusal::Broken { format: FormatId::ThreeMf, at: FileSpot::Entry { name: name.to_owned() } };
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for entry in [
        Entry { name: "[Content_Types].xml", body: types },
        Entry { name: "_rels/.rels", body: &rels },
        Entry { name: MODEL_PART, body: model },
    ] {
        zip.start_file(entry.name, options).map_err(|_| failed(entry.name))?;
        zip.write_all(entry.body.as_bytes()).map_err(|_| failed(entry.name))?;
    }
    zip.finish().map(Cursor::into_inner).map_err(|_| failed(MODEL_PART))
}

/// An entry of the package.
struct Entry<'a> {
    name: &'a str,
    body: &'a str,
}
