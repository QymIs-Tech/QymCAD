//! OBJ: a mesh as text - vertices and polygons, an object per piece.
//!
//! Only the geometry and the colour of the first material an object uses are taken: texture coordinates, normals
//! and smoothing groups are passed over. OBJ carries no unit. The writer writes an object per piece of the tree, in
//! the world, under its name; colours stay behind (they would need a material library beside the file).

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;

use qymcad_math::{Point3, Rgb};
use qymcad_mesh::{Triangle, flatten, triangulate};

use crate::format::FormatId;
use crate::limits::Budget;
use crate::mesh::{MeshBuild, shortest};
use crate::numbers::{channel_of_share, index_u32, place_of};
use crate::refusal::{FileRefusal, FileSpot};
use crate::side::{RelativeName, SideFiles};
use crate::tree::{MeshPiece, MeshTree, authored, top_piece};
use crate::unit::FileUnitSeen;

/// An object of the file being read: its name, its polygons cut into triangles (by places in the whole file's
/// vertex list) and the first material it names.
struct Object {
    name: String,
    faces: Vec<FileTriangle>,
    material: Option<String>,
}

/// A number of the file: its word and its value.
struct ReadNumber<'t> {
    word: &'t str,
    value: f64,
}

/// A triangle by places in the file's vertex list.
#[derive(Clone, Copy)]
struct FileTriangle {
    corners: [usize; 3],
}

/// The tree of an OBJ file: a piece per object (`o`, not `g`, which also marks material groups inside one object).
pub(crate) fn read(bytes: &[u8], budget: &mut Budget, beside: &dyn SideFiles) -> Result<MeshTree, FileRefusal> {
    let text = String::from_utf8_lossy(bytes);
    // a trailing backslash continues the line
    let joined = text.replace("\\\r\n", " ").replace("\\\n", " ");
    let mut all: Vec<Point3> = Vec::new();
    let mut objects = vec![Object { name: String::new(), faces: Vec::new(), material: None }];
    let mut libraries: Vec<String> = Vec::new();
    for (no, raw) in joined.lines().enumerate() {
        let at = FileSpot::Line { line: no + 1 };
        let broken = || FileRefusal::Broken { format: FormatId::Obj, at: at.clone() };
        let line = raw.split('#').next().unwrap_or("").trim();
        let mut words = line.split_whitespace();
        match words.next() {
            Some("v") => {
                // the three numbers are read before any is judged, as the released reader did
                let mut read = Vec::with_capacity(3);
                for word in words.by_ref().take(3) {
                    let value: f64 = word.parse().map_err(|_| broken())?;
                    read.push(ReadNumber { word, value });
                }
                let [x, y, z] = read.as_slice() else { return Err(broken()) };
                // `NaN` and `inf` parse as f64
                if let Some(bad) = read.iter().find(|n| !n.value.is_finite()) {
                    return Err(FileRefusal::NotFinite { format: FormatId::Obj, at, read: bad.word.to_owned() });
                }
                all.push(Point3 { x: x.value, y: y.value, z: z.value });
            }
            Some("f") => {
                let mut corners = Vec::new();
                for word in words {
                    let index: i64 = word.split('/').next().unwrap_or("").parse().map_err(|_| broken())?;
                    corners.push(
                        vertex_place(index, all.len())
                            .ok_or_else(|| FileRefusal::IndexOutOfRange { format: FormatId::Obj, at: at.clone() })?,
                    );
                }
                if corners.len() < 3 {
                    return Err(broken());
                }
                budget.triangles(corners.len() - 2)?;
                let cut = cut_polygon(&corners, &all);
                if let Some(last) = objects.last_mut() {
                    last.faces.extend(cut);
                }
            }
            Some("o") => {
                let name = words.collect::<Vec<_>>().join(" ");
                match objects.last_mut() {
                    // nothing drawn yet under the one before
                    Some(last) if last.faces.is_empty() => last.name = name,
                    _ => objects.push(Object { name, faces: Vec::new(), material: None }),
                }
            }
            Some("usemtl") => {
                let material = words.collect::<Vec<_>>().join(" ");
                if let Some(last) = objects.last_mut().filter(|o| o.material.is_none()) {
                    last.material = Some(material);
                }
            }
            Some("mtllib") => libraries.push(words.collect::<Vec<_>>().join(" ")),
            _ => {}
        }
    }
    // The materials beside the file give the colours: `Kd` taken as sRGB. A library that is missing or whose name
    // leaves the folder gives no colour; the geometry still comes in.
    let mut diffuse_of: HashMap<String, Rgb> = HashMap::new();
    for library in &libraries {
        let Ok(name) = RelativeName::new(library) else { continue };
        let Ok(mtl) = beside.read(&name) else { continue };
        for material in diffuse(&String::from_utf8_lossy(&mtl)) {
            diffuse_of.insert(material.name, material.rgb);
        }
    }
    let mut nodes = Vec::new();
    for object in objects.into_iter().filter(|o| !o.faces.is_empty()) {
        // each object keeps only the vertices its faces use, in the file's order, numbered from zero, so a file
        // this program wrote reads back with the same numbers
        let used: BTreeSet<usize> = object.faces.iter().flat_map(|f| f.corners).collect();
        let mut renumber: HashMap<usize, u32> = HashMap::new();
        let mut mesh = MeshBuild::default();
        for place in &used {
            renumber.insert(*place, mesh.base()?);
            mesh.verts.extend(all.get(*place).copied());
        }
        for face in &object.faces {
            let [a, b, c] = face.corners.map(|k| renumber.get(&k).copied().unwrap_or(0));
            mesh.tris.push(Triangle::from([a, b, c]));
        }
        let colour = object.material.as_ref().and_then(|m| diffuse_of.get(m).copied());
        let piece = MeshPiece { mesh: mesh.finish()?, colour, triangle_colours: Vec::new() };
        nodes.push(top_piece(authored(&object.name), piece));
    }
    MeshTree::new(nodes, FileUnitSeen::NotStated)
}

/// The place in the vertex list an index of a face names: from 1, or counted back from the end when negative.
fn vertex_place(index: i64, count: usize) -> Option<usize> {
    let count = i64::try_from(count).ok()?;
    let at = if index > 0 { index - 1 } else { count + index };
    (index != 0 && at >= 0 && at < count).then(|| usize::try_from(at).ok()).flatten()
}

/// The diffuse colour of every material of an MTL library.
fn diffuse(mtl: &str) -> Vec<NamedColour> {
    let mut out = Vec::new();
    let mut name: Option<String> = None;
    for line in mtl.lines() {
        let mut words = line.split('#').next().unwrap_or("").split_whitespace();
        match words.next() {
            Some("newmtl") => name = Some(words.collect::<Vec<_>>().join(" ")),
            Some("Kd") => {
                let shares: Vec<f64> = words.take(3).filter_map(|v| v.parse().ok()).collect();
                if let (Some(n), [r, g, b]) = (&name, shares.as_slice()) {
                    let rgb = Rgb { r: channel_of_share(*r), g: channel_of_share(*g), b: channel_of_share(*b) };
                    out.push(NamedColour { name: n.clone(), rgb });
                }
            }
            _ => {}
        }
    }
    out
}

/// A material and its colour.
struct NamedColour {
    name: String,
    rgb: Rgb,
}

/// A polygon cut into triangles inside itself. A fan from the first corner is right only for a convex polygon: a
/// remesher's file of 3,672 quads had 1,077 concave or twisted ones, and the fan folded every one of them over its
/// neighbour. So a quad takes the diagonal whose two halves face most alike, and a larger polygon is laid on its
/// plane and cut by the one triangulation of the program; what cannot be cut (a polygon crossing itself) is fanned.
fn cut_polygon(c: &[usize], at: &[Point3]) -> Vec<FileTriangle> {
    let point = |k: usize| c.get(k).and_then(|i| at.get(*i)).copied().unwrap_or(Point3::ORIGIN);
    let fan = || (1..c.len() - 1).map(|k| tri(c, [0, k, k + 1])).collect::<Vec<_>>();
    match c.len() {
        3 => vec![tri(c, [0, 1, 2])],
        4 => {
            let quad = Quad { a: point(0), b: point(1), c: point(2), d: point(3) };
            let turned = Quad { a: point(1), b: point(2), c: point(3), d: point(0) };
            if quad.agreement() >= turned.agreement() {
                vec![tri(c, [0, 1, 2]), tri(c, [0, 2, 3])]
            } else {
                vec![tri(c, [1, 2, 3]), tri(c, [1, 3, 0])]
            }
        }
        _ => {
            let points: Vec<Point3> = (0..c.len()).map(point).collect();
            let cut = flatten(&points).and_then(|flat| triangulate(&flat, &[]).ok());
            match cut {
                Some(triangles) => {
                    triangles.iter().map(|t| tri(c, t.corners.map(|corner| corner.from.index))).collect()
                }
                None => fan(),
            }
        }
    }
}

/// The triangle of three corners of a polygon, by their places in it.
fn tri(c: &[usize], k: [usize; 3]) -> FileTriangle {
    FileTriangle { corners: k.map(|i| c.get(i).copied().unwrap_or(0)) }
}

/// A quad `a b c d`.
struct Quad {
    a: Point3,
    b: Point3,
    c: Point3,
    d: Point3,
}

impl Quad {
    /// How alike the two halves cut along `a-c` face: the cosine between their normals, and -2 when a half has no
    /// area.
    fn agreement(&self) -> f64 {
        let first = (self.b - self.a).cross(self.c - self.a);
        let second = (self.c - self.a).cross(self.d - self.a);
        match (first.unit(), second.unit()) {
            (Some(u), Some(w)) => u.get().dot(w.get()),
            (None, _) | (_, None) => -2.0,
        }
    }
}

/// The OBJ of the tree: an object per piece in the world, under its name (none where it has none), the numbers in
/// their shortest form that reads back to the same bits.
pub(crate) fn write(tree: &MeshTree) -> Result<Vec<u8>, FileRefusal> {
    let pieces = tree.flattened()?;
    let mut out = String::new();
    // OBJ counts vertices from one, across the whole file
    let mut base = 1usize;
    for piece in &pieces {
        let mesh = &piece.piece.mesh;
        let _ = writeln!(out, "o {}", piece.name.as_deref().unwrap_or("").replace(['\n', '\r'], " "));
        for p in mesh.vertices() {
            let _ = writeln!(out, "v {} {} {}", shortest(p.x), shortest(p.y), shortest(p.z));
        }
        for t in mesh.triangles() {
            let [a, b, c] = t.corners.map(|v| place_of(v.get()) + base);
            let _ = writeln!(out, "f {a} {b} {c}");
        }
        base += mesh.vertices().len();
        if index_u32(base).is_none() {
            return Err(FileRefusal::Mesh { refusal: qymcad_mesh::MeshRefusal::TooManyVertices { count: base } });
        }
    }
    Ok(out.into_bytes())
}
