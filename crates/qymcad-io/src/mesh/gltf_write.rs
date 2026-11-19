//! glTF 2.0 write: the tree as the scene of one `.glb` - a node per group and per piece under its name, each where
//! it stands in its parent, a piece carrying its mesh in its own coordinates, a primitive per colour. A repeat
//! carries the mesh of the piece it repeats, which the file holds once.

use qymcad_math::{Placement, Rgb, single};
use qymcad_mesh::{Mesh, Triangle};
use serde_json::{Value, json};

use crate::format::FormatId;
use crate::mesh::gltf::{CHUNK_BIN, CHUNK_JSON, MM_PER_M, place_to_gltf};
use crate::numbers::{index_u32, share_of_channel};
use crate::refusal::{CountWhat, FileRefusal, FileSpot};
use crate::tree::{MeshPiece, MeshTree, NodeContent, TreeIndex};

/// The target of a buffer view holding vertices.
const ARRAY_BUFFER: u32 = 34962;

/// The target of a buffer view holding indices.
const ELEMENT_ARRAY_BUFFER: u32 = 34963;

/// The component type of a float.
const FLOAT: u32 = 5126;

/// The component type of an unsigned 32-bit integer.
const UNSIGNED_INT: u32 = 5125;

/// The bytes of the header of a `.glb` and of the head of a chunk.
const GLB_HEADER: usize = 12;

/// The bytes of the head of a chunk.
const CHUNK_HEAD: usize = 8;

/// The `.glb` of the tree: a node of glTF for every node, an empty piece too.
pub(crate) fn write(tree: &MeshTree) -> Result<Vec<u8>, FileRefusal> {
    let mut out = Out::default();
    let nodes = tree.nodes();
    // the mesh each node carries, by its place: a repeat takes the one of the node it repeats
    let mut carried: Vec<Option<usize>> = vec![None; nodes.len()];
    let mut written = Vec::with_capacity(nodes.len());
    for (place, node) in nodes.iter().enumerate() {
        let mesh = match &node.content {
            NodeContent::Piece(piece) if !piece.mesh.is_empty() => Some(out.mesh(piece)?),
            NodeContent::Group | NodeContent::Piece(_) => None,
            NodeContent::Repeat { of } => carried.get(of.place).copied().flatten(),
        };
        if let Some(slot) = carried.get_mut(place) {
            *slot = mesh;
        }
        let mut entry = json!({});
        if let Some(name) = &node.name {
            entry["name"] = json!(name);
        }
        if node.place != Placement::IDENTITY {
            entry["matrix"] = json!(matrix_of(node.place));
        }
        if let Some(k) = mesh {
            entry["mesh"] = json!(k);
        }
        let children: Vec<usize> = tree.children(Some(TreeIndex { place })).map(|c| c.place).collect();
        if !children.is_empty() {
            entry["children"] = json!(children);
        }
        written.push(entry);
    }
    if out.meshes.is_empty() {
        return Err(FileRefusal::Empty { format: FormatId::Glb });
    }
    let roots: Vec<usize> = tree.children(None).map(|c| c.place).collect();
    out.finish(&written, &roots)
}

/// A placement as the column-major 4x4 of a glTF node, in metres with +Y up.
fn matrix_of(place: Placement) -> Vec<f64> {
    let qymcad_math::Affine3 { linear, shift } = place_to_gltf(place);
    let column = |v: qymcad_math::Vec3, last: f64| [v.x, v.y, v.z, last];
    [column(linear.x, 0.0), column(linear.y, 0.0), column(linear.z, 0.0), column(shift, 1.0)].concat()
}

/// The triangles of a mesh that share one colour: one primitive. `None` is no colour.
struct ColourGroup {
    colour: Option<Rgb>,
    tris: Vec<Triangle>,
}

/// A `.glb` being written: the binary buffer, and the lists of JSON that point into it.
#[derive(Default)]
struct Out {
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
    meshes: Vec<Value>,
    materials: Vec<Value>,
}

impl Out {
    /// A piece's mesh into the buffer, its points turned into glTF's frame and written once, its triangles in a
    /// primitive per colour, the piece's own colour first. Its number among the meshes.
    fn mesh(&mut self, piece: &MeshPiece) -> Result<usize, FileRefusal> {
        let m: &Mesh = &piece.mesh;
        let mut lo = [f32::MAX; 3];
        let mut hi = [f32::MIN; 3];
        let at = self.bin.len();
        for p in m.vertices() {
            // ours -> glTF: (x, y, z) -> (x, z, -y), each divided into metres, as the released program wrote them - the
            // turn as a product with the matrix of the reader's turn gave -0.0 + 0.0 = 0.0 where it wrote -0.0
            for (k, c) in [p.x / MM_PER_M, p.z / MM_PER_M, -p.y / MM_PER_M].into_iter().enumerate() {
                let narrow = single(c);
                if !narrow.is_finite() {
                    let read = narrow.to_string();
                    return Err(FileRefusal::NotFinite { format: FormatId::Glb, at: FileSpot::Whole, read });
                }
                if let (Some(l), Some(h)) = (lo.get_mut(k), hi.get_mut(k)) {
                    *l = l.min(narrow);
                    *h = h.max(narrow);
                }
                self.bin.extend_from_slice(&narrow.to_le_bytes());
            }
        }
        self.views
            .push(json!({"buffer": 0, "byteOffset": at, "byteLength": self.bin.len() - at, "target": ARRAY_BUFFER}));
        self.accessors.push(json!({
            "bufferView": self.views.len() - 1, "componentType": FLOAT, "count": m.vertices().len(),
            "type": "VEC3", "min": lo, "max": hi
        }));
        let position = self.accessors.len() - 1;
        let mut groups: Vec<ColourGroup> = vec![ColourGroup { colour: piece.colour, tris: Vec::new() }];
        let coloured = piece.triangle_colours.len() == m.triangles().len();
        for (k, t) in m.triangles().iter().enumerate() {
            let c =
                if coloured { piece.triangle_colours.get(k).copied().flatten().or(piece.colour) } else { piece.colour };
            match groups.iter_mut().find(|g| g.colour == c) {
                Some(g) => g.tris.push(*t),
                None => groups.push(ColourGroup { colour: c, tris: vec![*t] }),
            }
        }
        let mut primitives = Vec::new();
        for ColourGroup { colour, tris } in groups.into_iter().filter(|g| !g.tris.is_empty()) {
            let at = self.bin.len();
            for t in &tris {
                for c in t.corners {
                    self.bin.extend_from_slice(&c.get().to_le_bytes());
                }
            }
            self.views.push(
                json!({"buffer": 0, "byteOffset": at, "byteLength": self.bin.len() - at, "target": ELEMENT_ARRAY_BUFFER}),
            );
            self.accessors.push(json!({
                "bufferView": self.views.len() - 1, "componentType": UNSIGNED_INT, "count": tris.len() * 3,
                "type": "SCALAR"
            }));
            let mut primitive =
                json!({"attributes": {"POSITION": position}, "indices": self.accessors.len() - 1, "mode": 4});
            if let Some(c) = colour {
                primitive["material"] = json!(self.material(c));
            }
            primitives.push(primitive);
        }
        self.meshes.push(json!({"primitives": primitives}));
        Ok(self.meshes.len() - 1)
    }

    /// The material of a colour, one per colour: sRGB bytes as `baseColorFactor` in linear light, not metallic.
    fn material(&mut self, rgb: Rgb) -> usize {
        let linear = |b: u8| {
            let c = share_of_channel(b);
            if c <= 0.040_45 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        let m = json!({"pbrMetallicRoughness": {
            "baseColorFactor": [linear(rgb.r), linear(rgb.g), linear(rgb.b), 1.0], "metallicFactor": 0.0
        }});
        if let Some(k) = self.materials.iter().position(|x| *x == m) {
            return k;
        }
        self.materials.push(m);
        self.materials.len() - 1
    }

    /// The file: the scene over `roots`, the nodes, and the one buffer they all point into. Every length the file
    /// stores in 32 bits is checked: past 4 GiB the file cannot be written.
    fn finish(mut self, nodes: &[Value], roots: &[usize]) -> Result<Vec<u8>, FileRefusal> {
        let mut doc = json!({
            "asset": {"version": "2.0", "generator": "QymCAD"},
            "scene": 0,
            "scenes": [{"nodes": roots}],
            "nodes": nodes, "meshes": self.meshes, "accessors": self.accessors, "bufferViews": self.views,
            "buffers": [{"byteLength": self.bin.len()}],
        });
        if !self.materials.is_empty() {
            doc["materials"] = Value::Array(self.materials);
        }
        let mut text = serde_json::to_vec(&doc).map_err(|_| FileRefusal::Empty { format: FormatId::Glb })?;
        while !text.len().is_multiple_of(4) {
            text.push(b' ');
        }
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        let total = GLB_HEADER + CHUNK_HEAD + text.len() + CHUNK_HEAD + self.bin.len();
        let too_big = FileRefusal::TooMany { what: CountWhat::Bytes, limit: u64::from(u32::MAX) };
        let total32 = index_u32(total).ok_or(too_big.clone())?;
        let text32 = index_u32(text.len()).ok_or(too_big.clone())?;
        let bin32 = index_u32(self.bin.len()).ok_or(too_big)?;
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(b"glTF");
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&total32.to_le_bytes());
        out.extend_from_slice(&text32.to_le_bytes());
        out.extend_from_slice(&CHUNK_JSON.to_le_bytes());
        out.extend_from_slice(&text);
        out.extend_from_slice(&bin32.to_le_bytes());
        out.extend_from_slice(&CHUNK_BIN.to_le_bytes());
        out.extend_from_slice(&self.bin);
        Ok(out)
    }
}
