//! glTF 2.0 read: a scene of nodes with their places, each carrying meshes; a `.glb` or a `.gltf` with its buffers
//! beside it or inside it.
//!
//! Two conventions of glTF are not the program's, and both are turned at the border: the unit is the metre and up
//! is +Y. [`to_ours`] takes a point into millimetres with +Z up; every node's transform is seen through the same
//! turn. A node that holds others is a group; a transform that scales, shears or mirrors is split into the place a
//! node holds and a rest baked into the meshes under it, so the tree stays. Every node visited spends one piece of
//! the budget: a tree that shares a subtree twice per level 64 levels deep is refused, not walked 2^64 times.

use qymcad_math::{Affine3, Matrix3, Placement, Point3, Rgb, Vec3};
use qymcad_mesh::Triangle;
use qymcad_value::Limits;
use serde_json::Value;

use crate::format::FormatId;
use crate::limits::Budget;
use crate::mesh::{MeshBuild, le_u32};
use crate::numbers::{channel_of_share, index_u32, whole_index};
use crate::place::rigid_split;
use crate::refusal::{ElementKind, FileRefusal, FileSpot};
use crate::side::{RelativeName, SideFiles};
use crate::tree::{MeshNode, MeshPiece, MeshTree, NodeContent, TreeIndex, authored, several_colours};
use crate::unit::{FileUnit, FileUnitSeen};

/// Millimetres in a metre, the unit of glTF.
pub(crate) const MM_PER_M: f64 = 1000.0;

/// The tag of a `.glb` file.
const GLB_MAGIC: &[u8] = b"glTF";

/// The chunk of JSON of a `.glb`.
pub(crate) const CHUNK_JSON: u32 = 0x4E4F_534A;

/// The chunk of binary data of a `.glb`.
pub(crate) const CHUNK_BIN: u32 = 0x004E_4942;

/// The turn from glTF's axes to ours: (x, y, z) -> (x, -z, y).
pub(crate) fn axes_to_ours() -> Matrix3 {
    Matrix3 {
        x: Vec3 { x: 1.0, y: 0.0, z: 0.0 },
        y: Vec3 { x: 0.0, y: 0.0, z: 1.0 },
        z: Vec3 { x: 0.0, y: -1.0, z: 0.0 },
    }
}

/// A point of glTF (metres, +Y up) as ours (millimetres, +Z up).
fn to_ours(p: Vec3) -> Vec3 {
    axes_to_ours().apply(p) * MM_PER_M
}

/// A matrix turned over its diagonal: the inverse of a turn.
fn transposed(m: Matrix3) -> Matrix3 {
    Matrix3 {
        x: Vec3 { x: m.x.x, y: m.y.x, z: m.z.x },
        y: Vec3 { x: m.x.y, y: m.y.y, z: m.z.y },
        z: Vec3 { x: m.x.z, y: m.y.z, z: m.z.z },
    }
}

/// A node's transform of glTF seen in our axes and unit: the same motion of the same points.
fn transform_to_ours(m: Affine3) -> Affine3 {
    let turn = axes_to_ours();
    Affine3 { linear: turn.after(m.linear.after(transposed(turn))), shift: to_ours(m.shift) }
}

/// A placement of ours as the transform of a glTF node: the inverse of [`transform_to_ours`].
pub(crate) fn place_to_gltf(place: Placement) -> Affine3 {
    let ours = Affine3::from(place);
    let turn = axes_to_ours();
    let back = transposed(turn);
    Affine3 { linear: back.after(ours.linear.after(turn)), shift: back.apply(ours.shift) * (1.0 / MM_PER_M) }
}

/// The tree of a glTF file.
pub(crate) fn read(bytes: &[u8], budget: &mut Budget, beside: &dyn SideFiles) -> Result<MeshTree, FileRefusal> {
    let not_gltf = FileRefusal::NotThisFormat { format: FormatId::Glb };
    let Chunks { json, bin } =
        if bytes.starts_with(GLB_MAGIC) { split_glb(bytes)? } else { Chunks { json: bytes, bin: None } };
    let doc: Value = serde_json::from_slice(json).map_err(|_| not_gltf)?;
    let buffers = load_buffers(&doc, bin, beside)?;
    let nodes = doc["nodes"].as_array().map(Vec::as_slice).unwrap_or_default();
    let scene = doc["scene"].as_u64().and_then(|s| usize::try_from(s).ok()).unwrap_or(0);
    let roots: Vec<usize> = match doc["scenes"].get(scene).and_then(|s| s["nodes"].as_array()) {
        Some(r) => r.iter().filter_map(|v| v.as_u64().and_then(|n| usize::try_from(n).ok())).collect(),
        None => (0..nodes.len()).filter(|i| !nodes.iter().any(|n| child_list(n).contains(i))).collect(),
    };
    let reading = Reading { doc: &doc, buffers: &buffers };
    let mut out: Vec<MeshNode> = Vec::new();
    let mut stack: Vec<Visit> =
        roots.into_iter().rev().map(|at| Visit { at, parent: None, rest: identity(), depth: 0 }).collect();
    while let Some(visit) = stack.pop() {
        budget.piece()?;
        reading.node(&visit, &mut out, &mut stack, budget)?;
    }
    MeshTree::new(out, FileUnitSeen::Stated(FileUnit::Metre))
}

/// The map that moves nothing.
fn identity() -> Affine3 {
    Affine3::from(Placement::IDENTITY)
}

/// The children a node lists.
fn child_list(node: &Value) -> Vec<usize> {
    node["children"]
        .as_array()
        .map(|c| c.iter().filter_map(|v| v.as_u64().and_then(|n| usize::try_from(n).ok())).collect())
        .unwrap_or_default()
}

/// A node to visit: its place in the file, the group it stands in, what the nodes above leave beyond a turn.
struct Visit {
    at: usize,
    parent: Option<TreeIndex>,
    rest: Affine3,
    depth: usize,
}

/// The file being read: its document and buffers.
struct Reading<'a> {
    doc: &'a Value,
    buffers: &'a [Vec<u8>],
}

impl Reading<'_> {
    /// One node into `out`: a group when it holds others (its own mesh then a piece in it at the group's zero), a
    /// piece when it holds a mesh only. Its children go on the stack.
    fn node(
        &self,
        visit: &Visit,
        out: &mut Vec<MeshNode>,
        stack: &mut Vec<Visit>,
        budget: &mut Budget,
    ) -> Result<(), FileRefusal> {
        let doc = self.doc;
        let node = &doc["nodes"][visit.at];
        let at = FileSpot::Element { kind: ElementKind::Node, number: visit.at + 1 };
        if node.is_null() {
            return Err(FileRefusal::Broken { format: FormatId::Glb, at });
        }
        if visit.depth > Limits::MAX_DEPTH_GLTF_NODES {
            return Err(FileRefusal::TooDeep { format: FormatId::Glb, limit: Limits::MAX_DEPTH_GLTF_NODES });
        }
        let own = transform_to_ours(local(node, &at)?).then(visit.rest);
        let split = rigid_split(own);
        let mesh_index = node["mesh"].as_u64().and_then(|m| usize::try_from(m).ok());
        let mesh_name = mesh_index.and_then(|m| doc["meshes"][m]["name"].as_str());
        let name = authored(node["name"].as_str().or(mesh_name).unwrap_or(""));
        let children = child_list(node);
        let piece = match mesh_index {
            Some(m) => self.piece(m, split.rest, budget)?,
            None => None,
        };
        let (holder, piece_place) = if children.is_empty() {
            (visit.parent, split.place)
        } else {
            out.push(MeshNode {
                name: name.clone(),
                parent: visit.parent,
                place: split.place,
                content: NodeContent::Group,
            });
            (Some(TreeIndex { place: out.len() - 1 }), Placement::IDENTITY)
        };
        if let Some(piece) = piece {
            out.push(MeshNode { name, parent: holder, place: piece_place, content: NodeContent::Piece(piece) });
        }
        for child in children.into_iter().rev() {
            stack.push(Visit { at: child, parent: holder, rest: split.rest, depth: visit.depth + 1 });
        }
        Ok(())
    }

    /// The piece of mesh `m` under the rest `frame`; `None` when it has no triangle.
    fn piece(&self, m: usize, frame: Affine3, budget: &mut Budget) -> Result<Option<MeshPiece>, FileRefusal> {
        let mut mesh = MeshBuild::default();
        // the colour of every triangle, by its primitive's material
        let mut per: Vec<Option<Rgb>> = Vec::new();
        let primitives = self.doc["meshes"][m]["primitives"].as_array().map(Vec::as_slice).unwrap_or_default();
        for prim in primitives {
            let before = mesh.tris.len();
            self.primitive(prim, frame, &mut mesh, budget)?;
            let colour = prim["material"].as_u64().and_then(|k| usize::try_from(k).ok()).and_then(|k| self.colour(k));
            per.extend(std::iter::repeat_n(colour, mesh.tris.len() - before));
        }
        if mesh.tris.is_empty() {
            return Ok(None);
        }
        // the piece's colour is the material of its first primitive that names one, as the released reader took it
        // (that material's colour, or none where it gives none), not the colour most triangles have
        let first = primitives.iter().find_map(|p| p["material"].as_u64()).and_then(|k| usize::try_from(k).ok());
        let colour = first.and_then(|k| self.colour(k));
        let triangle_colours = several_colours(&per, colour);
        Ok(Some(MeshPiece { mesh: mesh.finish()?, colour, triangle_colours }))
    }

    /// The colour of a material as sRGB bytes: glTF writes `baseColorFactor` in linear light. A material with no
    /// factor gives none.
    fn colour(&self, k: usize) -> Option<Rgb> {
        let f = self.doc["materials"][k]["pbrMetallicRoughness"]["baseColorFactor"].as_array()?;
        let srgb = |i: usize| channel_of_share(srgb_of_linear(f.get(i).and_then(Value::as_f64).unwrap_or(1.0)));
        Some(Rgb { r: srgb(0), g: srgb(1), b: srgb(2) })
    }

    /// One primitive into `mesh`: triangles as they are, a strip or a fan unrolled; points and lines have no surface
    /// and are passed over.
    fn primitive(
        &self,
        prim: &Value,
        frame: Affine3,
        mesh: &mut MeshBuild,
        budget: &mut Budget,
    ) -> Result<(), FileRefusal> {
        let Some(topology) = Topology::of(prim["mode"].as_u64().unwrap_or(4)) else { return Ok(()) };
        let at = self.vertices(prim, frame, mesh)?;
        let indices = self.indices(prim, at.count)?;
        let first = mesh.tris.len();
        unroll(Unrolled { topology, indices: &indices, at }, &mut mesh.tris, budget)?;
        // A mirror turns the triangles over: glTF takes the winding as counter-clockwise where the determinant of a
        // node's global transform is positive. The places above are turns, so that sign is the sign of `frame`.
        if frame.handedness() == qymcad_math::Handedness::Mirrored {
            for t in mesh.tris.get_mut(first..).unwrap_or_default() {
                *t = t.reversed();
            }
        }
        Ok(())
    }

    /// The points of a primitive's POSITION accessor laid through `frame` into `mesh`: where they start, how many.
    fn vertices(&self, prim: &Value, frame: Affine3, mesh: &mut MeshBuild) -> Result<Vertices, FileRefusal> {
        let position = prim["attributes"]["POSITION"].as_u64().and_then(|a| usize::try_from(a).ok()).ok_or(
            FileRefusal::Broken {
                format: FormatId::Glb,
                at: FileSpot::Element { kind: ElementKind::Accessor, number: 0 },
            },
        )?;
        let pos = accessor(self.doc, self.buffers, position)?;
        let base = mesh.base()?;
        for [x, y, z] in pos.as_chunks::<3>().0 {
            let ours = to_ours(Vec3 { x: *x, y: *y, z: *z });
            mesh.verts.push(frame.point(Point3::from_vec(ours)));
        }
        Ok(Vertices { base, count: index_u32(pos.len() / 3).unwrap_or(u32::MAX) })
    }

    /// The indices of a primitive, each checked to name one of its `count` vertices; every vertex in order where it
    /// has none.
    fn indices(&self, prim: &Value, count: u32) -> Result<Vec<u32>, FileRefusal> {
        let Some(a) = prim["indices"].as_u64().and_then(|a| usize::try_from(a).ok()) else {
            return Ok((0..count).collect());
        };
        let at = FileSpot::Element { kind: ElementKind::Accessor, number: a + 1 };
        let mut out = Vec::new();
        for v in accessor(self.doc, self.buffers, a)? {
            let index = whole_index(v).filter(|i| *i < count);
            out.push(index.ok_or(FileRefusal::IndexOutOfRange { format: FormatId::Glb, at: at.clone() })?);
        }
        Ok(out)
    }
}

/// How the indices of a primitive make triangles: glTF modes 4, 5 and 6.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Topology {
    /// Every three, a triangle.
    Triangles,
    /// A strip: each index after the second closes a triangle with the two before it.
    Strip,
    /// A fan: each index after the second closes a triangle with the one before it and the first.
    Fan,
}

impl Topology {
    /// The topology of a mode; `None` for points and lines, which have no surface.
    fn of(mode: u64) -> Option<Topology> {
        match mode {
            4 => Some(Topology::Triangles),
            5 => Some(Topology::Strip),
            6 => Some(Topology::Fan),
            _ => None,
        }
    }
}

/// Where the vertices of a primitive start in the mesh, and how many it laid.
#[derive(Clone, Copy)]
struct Vertices {
    base: u32,
    count: u32,
}

/// The indices of a primitive, how they make triangles, and where its vertices stand.
#[derive(Clone, Copy)]
struct Unrolled<'i> {
    topology: Topology,
    indices: &'i [u32],
    at: Vertices,
}

/// The triangles of a primitive into `tris`, the budget counted first; a strip and a fan unrolled.
fn unroll(unrolled: Unrolled<'_>, tris: &mut Vec<Triangle>, budget: &mut Budget) -> Result<(), FileRefusal> {
    let Unrolled { topology, indices, at } = unrolled;
    let tri = |a: u32, b: u32, c: u32| Triangle::from([at.base + a, at.base + b, at.base + c]);
    let count = indices.len();
    if topology == Topology::Triangles {
        budget.triangles(count / 3)?;
        for [a, b, c] in indices.as_chunks::<3>().0 {
            tris.push(tri(*a, *b, *c));
        }
        return Ok(());
    }
    budget.triangles(count.saturating_sub(2))?;
    for k in 2..count {
        let (Some(&a), Some(&b), Some(&c), Some(&head)) =
            (indices.get(k - 2), indices.get(k - 1), indices.get(k), indices.first())
        else {
            continue;
        };
        tris.push(match (topology, k % 2) {
            (Topology::Strip, 0) => tri(a, b, c),
            (Topology::Strip, _) => tri(b, a, c),
            (Topology::Triangles | Topology::Fan, _) => tri(head, b, c),
        });
    }
    Ok(())
}

/// A node's own transform: its matrix (column-major 4x4), or translation * rotation * scale.
fn local(node: &Value, at: &FileSpot) -> Result<Affine3, FileRefusal> {
    let not_finite =
        |value: f64| FileRefusal::NotFinite { format: FormatId::Glb, at: at.clone(), read: value.to_string() };
    let broken = || FileRefusal::Broken { format: FormatId::Glb, at: at.clone() };
    if let Some(m) = node["matrix"].as_array() {
        let mut v: Vec<f64> = Vec::with_capacity(16);
        for e in m {
            // reported behaviour: an element that is not a number was taken as 0, and the node collapsed
            v.push(e.as_f64().ok_or_else(broken)?);
        }
        if v.len() != 16 {
            return Err(broken());
        }
        if let Some(bad) = v.iter().find(|x| !x.is_finite()) {
            return Err(not_finite(*bad));
        }
        let col = |c: usize| Vec3 { x: v[c * 4], y: v[c * 4 + 1], z: v[c * 4 + 2] };
        return Ok(Affine3 { linear: Matrix3 { x: col(0), y: col(1), z: col(2) }, shift: col(3) });
    }
    let field = |key: &str, k: usize, default: f64| node[key].get(k).and_then(Value::as_f64).unwrap_or(default);
    let three = |key: &str, default: f64| Vec3 {
        x: field(key, 0, default),
        y: field(key, 1, default),
        z: field(key, 2, default),
    };
    let shift = three("translation", 0.0);
    let q = three("rotation", 0.0);
    let w = field("rotation", 3, 1.0);
    let scale = three("scale", 1.0);
    let turn = Matrix3 {
        x: Vec3 {
            x: 1.0 - 2.0 * (q.y * q.y + q.z * q.z),
            y: 2.0 * (q.x * q.y + q.z * w),
            z: 2.0 * (q.x * q.z - q.y * w),
        },
        y: Vec3 {
            x: 2.0 * (q.x * q.y - q.z * w),
            y: 1.0 - 2.0 * (q.x * q.x + q.z * q.z),
            z: 2.0 * (q.y * q.z + q.x * w),
        },
        z: Vec3 {
            x: 2.0 * (q.x * q.z + q.y * w),
            y: 2.0 * (q.y * q.z - q.x * w),
            z: 1.0 - 2.0 * (q.x * q.x + q.y * q.y),
        },
    };
    let map = Affine3 { linear: Matrix3 { x: turn.x * scale.x, y: turn.y * scale.y, z: turn.z * scale.z }, shift };
    let numbers = [map.linear.x, map.linear.y, map.linear.z, map.shift].into_iter().flat_map(|v| [v.x, v.y, v.z]);
    if let Some(bad) = numbers.into_iter().find(|v| !v.is_finite()) {
        return Err(not_finite(bad));
    }
    Ok(map)
}

/// A colour channel in linear light as sRGB, as the format says.
pub(crate) fn srgb_of_linear(c: f64) -> f64 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 { 12.92 * c } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

/// The numbers of an accessor, whatever their component type, as `f64`.
///
/// Nothing is reserved before the data is known to be there. Reported behaviour: reserving the count first let a
/// 640-byte file with a count of 4,000,000,000 ask for 96,000,000,000 bytes, and the failed request aborted the
/// program. So the last item must end inside the buffer view and the buffer, computed without overflow, before a
/// single item is read.
fn accessor(doc: &Value, buffers: &[Vec<u8>], index: usize) -> Result<Vec<f64>, FileRefusal> {
    laid_out(doc, buffers, index)?.numbers(index)
}

/// The refusal of the accessor `index` (counted from 0) as broken.
fn broken(index: usize) -> FileRefusal {
    FileRefusal::Broken {
        format: FormatId::Glb,
        at: FileSpot::Element { kind: ElementKind::Accessor, number: index + 1 },
    }
}

/// A whole number of the accessor `index`, or `None` when the file leaves it out. A field written but holding no
/// whole number (negative, fractional, text) places nothing, and is refused rather than read as its default: a
/// `byteOffset` of -12 read as 0 would take another item's bytes for this one's.
fn whole(v: &Value, index: usize) -> Result<Option<usize>, FileRefusal> {
    if v.is_null() {
        return Ok(None);
    }
    v.as_u64().and_then(|n| usize::try_from(n).ok()).map(Some).ok_or_else(|| broken(index))
}

/// Where the items of an accessor lie: the buffer, how many, of how many components of which type, how far apart,
/// from which byte.
struct Laid<'a> {
    buf: &'a [u8],
    count: usize,
    width: usize,
    kind: Component,
    stride: usize,
    start: usize,
}

/// Where the accessor `index` lies, its last item checked to end inside its buffer view and its buffer.
fn laid_out<'a>(doc: &Value, buffers: &'a [Vec<u8>], index: usize) -> Result<Laid<'a>, FileRefusal> {
    let bad = || broken(index);
    let a = &doc["accessors"][index];
    let count = whole(&a["count"], index)?.ok_or_else(bad)?;
    let width = match a["type"].as_str().ok_or_else(bad)? {
        "SCALAR" => 1,
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" => 4,
        _ => return Err(bad()),
    };
    let kind = Component::of(a["componentType"].as_u64().ok_or_else(bad)?).ok_or_else(bad)?;
    let view = &doc["bufferViews"][whole(&a["bufferView"], index)?.ok_or_else(bad)?];
    let buf = buffers.get(whole(&view["buffer"], index)?.ok_or_else(bad)?).ok_or_else(bad)?;
    let element = kind.size() * width;
    // glTF 2.0 writes no stride, or one of 4 to 252; a stride of 0 is glTF 1.0's way of saying the items lie side by
    // side, and older writers still emit it. A stride narrower than one item would make the items overlap.
    let stride = match whole(&view["byteStride"], index)? {
        None | Some(0) => element,
        Some(s) if s >= element => s,
        Some(_) => return Err(bad()),
    };
    let view_start = whole(&view["byteOffset"], index)?.unwrap_or(0);
    let view_end = match whole(&view["byteLength"], index)? {
        Some(len) => view_start.checked_add(len).ok_or_else(bad)?,
        None => buf.len(),
    };
    let start = view_start.checked_add(whole(&a["byteOffset"], index)?.unwrap_or(0)).ok_or_else(bad)?;
    if count > 0 {
        let end = (count - 1)
            .checked_mul(stride)
            .and_then(|o| o.checked_add(start))
            .and_then(|o| o.checked_add(element))
            .ok_or_else(bad)?;
        if end > view_end || end > buf.len() {
            return Err(bad());
        }
    }
    Ok(Laid { buf, count, width, kind, stride, start })
}

impl Laid<'_> {
    /// The numbers of the items, each component as `f64`; a number that is not finite is refused at its byte.
    fn numbers(&self, index: usize) -> Result<Vec<f64>, FileRefusal> {
        let size = self.kind.size();
        let mut out = Vec::with_capacity(self.count * self.width);
        for i in 0..self.count {
            for k in 0..self.width {
                let byte = self.start + i * self.stride + k * size;
                let bytes = self.buf.get(byte..byte + size).ok_or_else(|| broken(index))?;
                let value = self.kind.read(bytes).ok_or_else(|| broken(index))?;
                if !value.is_finite() {
                    let at =
                        FileSpot::ItemAt { kind: ElementKind::Accessor, number: index + 1, item: i + 1, offset: byte };
                    return Err(FileRefusal::NotFinite { format: FormatId::Glb, at, read: value.to_string() });
                }
                out.push(value);
            }
        }
        Ok(out)
    }
}

/// A component type of an accessor.
#[derive(Clone, Copy)]
enum Component {
    I8,
    U8,
    I16,
    U16,
    U32,
    F32,
}

impl Component {
    fn of(code: u64) -> Option<Component> {
        Some(match code {
            5120 => Component::I8,
            5121 => Component::U8,
            5122 => Component::I16,
            5123 => Component::U16,
            5125 => Component::U32,
            5126 => Component::F32,
            _ => return None,
        })
    }

    fn size(self) -> usize {
        match self {
            Component::I8 | Component::U8 => 1,
            Component::I16 | Component::U16 => 2,
            Component::U32 | Component::F32 => 4,
        }
    }

    fn read(self, b: &[u8]) -> Option<f64> {
        let two = || -> Option<[u8; 2]> { b.try_into().ok() };
        let four = || -> Option<[u8; 4]> { b.try_into().ok() };
        Some(match self {
            Component::I8 => f64::from(i8::from_le_bytes([*b.first()?])),
            Component::U8 => f64::from(*b.first()?),
            Component::I16 => f64::from(i16::from_le_bytes(two()?)),
            Component::U16 => f64::from(u16::from_le_bytes(two()?)),
            Component::U32 => f64::from(u32::from_le_bytes(four()?)),
            Component::F32 => f64::from(f32::from_le_bytes(four()?)),
        })
    }
}

/// The two chunks of a `.glb`.
struct Chunks<'a> {
    /// The JSON.
    json: &'a [u8],
    /// The binary data, where the file has it.
    bin: Option<&'a [u8]>,
}

fn split_glb(b: &[u8]) -> Result<Chunks<'_>, FileRefusal> {
    let truncated = FileRefusal::Truncated { format: FormatId::Glb };
    let mut at = 12usize;
    let mut json = None;
    let mut bin = None;
    while at + 8 <= b.len() {
        let len = le_u32(b, at).and_then(|l| usize::try_from(l).ok()).ok_or(truncated.clone())?;
        let kind = le_u32(b, at + 4).ok_or(truncated.clone())?;
        let end = at.checked_add(8).and_then(|s| s.checked_add(len)).ok_or(truncated.clone())?;
        let body = b.get(at + 8..end).ok_or(truncated.clone())?;
        match kind {
            CHUNK_JSON => json = Some(body),
            CHUNK_BIN => bin = Some(body),
            _ => {}
        }
        at = end;
    }
    Ok(Chunks { json: json.ok_or(FileRefusal::NotThisFormat { format: FormatId::Glb })?, bin })
}

/// Every buffer of the file: the binary chunk, a `data:` URI, or a file beside it.
fn load_buffers(doc: &Value, bin: Option<&[u8]>, beside: &dyn SideFiles) -> Result<Vec<Vec<u8>>, FileRefusal> {
    let mut bin = bin;
    let mut out = Vec::new();
    let buffers = doc["buffers"].as_array().map(Vec::as_slice).unwrap_or_default();
    for (k, b) in buffers.iter().enumerate() {
        let at = FileSpot::Element { kind: ElementKind::Buffer, number: k + 1 };
        let data = match b["uri"].as_str() {
            // a buffer with no `uri` names the binary chunk of a `.glb`: a file without one refers to what it lacks
            None => bin.take().ok_or(FileRefusal::IndexOutOfRange { format: FormatId::Glb, at })?.to_vec(),
            Some(uri) if uri.starts_with("data:") => {
                let payload = uri.split_once(',').map_or("", |(_, d)| d);
                base64(payload).ok_or(FileRefusal::Broken { format: FormatId::Glb, at })?
            }
            Some(uri) => beside.read(&RelativeName::new(uri)?)?,
        };
        out.push(data);
    }
    Ok(out)
}

/// Base64 as a data URI carries it.
fn base64(s: &str) -> Option<Vec<u8>> {
    let val = |c: u8| -> Option<u32> {
        Some(u32::from(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        }))
    };
    let clean: Vec<u8> = s.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=').collect();
    let mut out = Vec::with_capacity(clean.len() / 4 * 3 + 3);
    for chunk in clean.chunks(4) {
        let mut acc = 0u32;
        for (k, c) in chunk.iter().enumerate() {
            acc |= val(*c)? << (18 - 6 * k);
        }
        let bytes = acc.to_be_bytes();
        out.extend_from_slice(bytes.get(1..chunk.len())?);
    }
    Some(out)
}
