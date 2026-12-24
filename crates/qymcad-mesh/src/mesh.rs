//! The triangle mesh and its one job: hold vertices and triangles whose every index is in range and every coordinate
//! finite and within [`tol::MAX_COORD`], so no later reading of a mesh can panic or meet NaN.
//!
//! Reported behaviour: an unchecked vertex index of a malformed mesh file brought the program down in the volume,
//! the section cap and the normals. Every index is checked once, in [`Mesh::new`], and deserialisation goes through
//! the same check.

use core::fmt;
use std::sync::Arc;

use qymcad_math::work::{WorkKind, did};
use qymcad_math::{AxisLine, AxisSpan, Box3, PackedDirection, Placement, Point3, Unit3, Vec3, tol};
use qymcad_phrase::{Arg, Key, Phrase, Said, Tone, key};
use serde::{Deserialize, Serialize};

/// The place of a vertex in [`Mesh::vertices`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct VertexIndex(u32);

/// The place of a triangle in [`Mesh::triangles`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TriangleIndex(u32);

impl VertexIndex {
    /// The vertex at place `index`.
    #[must_use]
    pub const fn new(index: u32) -> VertexIndex {
        VertexIndex(index)
    }

    /// The place as a number.
    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }

    /// The place as an index of a slice.
    pub(crate) fn slot(self) -> usize {
        usize::try_from(self.0).unwrap_or(usize::MAX)
    }

    /// The vertex at place `slot` of a list that came from a mesh, whose vertex count fits `u32` by
    /// [`Mesh::new`]; `None` past it.
    pub(crate) fn of_slot(slot: usize) -> Option<VertexIndex> {
        u32::try_from(slot).ok().map(VertexIndex)
    }
}

impl TriangleIndex {
    /// The triangle at place `index`.
    #[must_use]
    pub const fn new(index: u32) -> TriangleIndex {
        TriangleIndex(index)
    }

    /// The place as a number.
    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }

    /// The place as an index of a slice.
    pub(crate) fn slot(self) -> usize {
        usize::try_from(self.0).unwrap_or(usize::MAX)
    }
}

/// One triangle of a [`Mesh`]: its three corners, counter-clockwise seen from outside the body.
///
/// The three corners are an array, the one array of the crate's interface standing for a meaning: they are one
/// thing, every reading of a triangle walks them in turn, and their order is the winding.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Triangle {
    /// The corners, in winding order.
    pub corners: [VertexIndex; 3],
}

impl Triangle {
    /// The triangle with its winding turned over: the second and third corners swapped.
    #[must_use]
    pub fn reversed(self) -> Triangle {
        let [first, second, third] = self.corners;
        Triangle { corners: [first, third, second] }
    }
}

impl From<[u32; 3]> for Triangle {
    /// The triangle of the three vertex places, in winding order: the form mesh files and the kernel write.
    fn from(corners: [u32; 3]) -> Triangle {
        Triangle { corners: corners.map(VertexIndex) }
    }
}

/// A triangle placed in space: the positions of its corners, in winding order (see [`Triangle`] for the array).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Triangle3 {
    /// The corners, in winding order.
    pub corners: [Point3; 3],
}

/// How far past a side a line still meets a triangle, as a share of the triangle: the rounding of the two shares at a
/// side, 1e-15 of them, must not open a crack between two triangles that share it.
const ON_A_SIDE: f64 = 1e-12;

/// What one triangle is as a piece of surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Facet {
    /// The direction it faces by its winding; `None` for a triangle with no area (a sliver of a mesh file).
    pub normal: Option<Unit3>,
    /// Its area, mm^2.
    pub area: f64,
    /// The mean of its corners.
    pub centroid: Point3,
}

impl Triangle3 {
    /// The cross product of the two sides from the first corner: square to the triangle, along its normal, twice its
    /// area long. Sums of these weigh normals by area without a square root per triangle.
    #[must_use]
    pub fn area_vector(self) -> Vec3 {
        let [first, second, third] = self.corners;
        (second - first).cross(third - first)
    }

    /// The mean of the corners.
    #[must_use]
    pub fn centroid(self) -> Point3 {
        let [first, second, third] = self.corners;
        Point3::from_vec((first.to_vec() + second.to_vec() + third.to_vec()) * (1.0 / 3.0))
    }

    /// The area.
    #[must_use]
    pub fn area(self) -> f64 {
        self.area_vector().length() * 0.5
    }

    /// Whether `p` lies on the triangle: no farther than `within` from its plane, and inside its three sides once laid
    /// on that plane (on a side counts as inside). A triangle with no area holds nothing.
    #[must_use]
    pub fn holds(self, p: Point3, within: f64) -> bool {
        let [a, b, c] = self.corners;
        let Some(normal) = self.area_vector().unit() else { return false };
        if (p - a).dot(normal.get()).abs() > within {
            return false;
        }
        // the point is on the inner side of each side, looking along the normal: the sign of the triple product
        let inside =
            |from: Point3, to: Point3| (to - from).cross(p - from).dot(normal.get()) >= -within * (to - from).length();
        inside(a, b) && inside(b, c) && inside(c, a)
    }

    /// The triangle carried by `by`.
    #[must_use]
    pub fn moved(self, by: Placement) -> Triangle3 {
        Triangle3 { corners: self.corners.map(|corner| by.point(corner)) }
    }

    /// WHERE THE LINE through `origin` along `dir` meets the triangle, in lengths of `dir` from `origin`, behind it
    /// included; `None` when it misses or runs along it. A line through a side two triangles share meets one of them at
    /// least.
    ///
    /// The test of Moller and Trumbore: a triangle seen edge-on (the line in its plane, the determinant under
    /// [`tol::DIRECTION`] of the product of its sides and `dir`) is no surface to meet.
    #[must_use]
    pub fn meets(self, origin: Point3, dir: Vec3) -> Option<f64> {
        let [first, second, third] = self.corners;
        let side = second - first;
        let other = third - first;
        let across = dir.cross(other);
        let det = side.dot(across);
        if det.abs() <= tol::DIRECTION * side.length() * other.length() * dir.length() {
            return None;
        }
        let inv = 1.0 / det;
        let from_first = origin - first;
        let along_side = from_first.dot(across) * inv;
        if !(-ON_A_SIDE..=1.0 + ON_A_SIDE).contains(&along_side) {
            return None;
        }
        let turned = from_first.cross(side);
        let along_other = dir.dot(turned) * inv;
        if along_other < -ON_A_SIDE || along_side + along_other > 1.0 + ON_A_SIDE {
            return None;
        }
        Some(other.dot(turned) * inv)
    }

    /// The normal, area and centroid.
    #[must_use]
    pub fn facet(self) -> Facet {
        let doubled = self.area_vector();
        Facet { normal: doubled.unit(), area: doubled.length() * 0.5, centroid: self.centroid() }
    }
}

/// Why a mesh, a face of it or a move of it was not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshRefusal {
    /// More vertices than a `u32` index reaches.
    TooManyVertices {
        /// The number given.
        count: usize,
    },
    /// More triangles than a `u32` index reaches.
    TooManyTriangles {
        /// The number given.
        count: usize,
    },
    /// A vertex with a coordinate that is NaN or infinite.
    VertexNotFinite {
        /// The place of the vertex.
        vertex: usize,
    },
    /// A vertex farther from the origin than [`tol::MAX_COORD`] along an axis: a broken file, or a move past where
    /// any geometry of the program lies.
    VertexTooFar {
        /// The place of the vertex.
        vertex: usize,
    },
    /// A triangle corner naming a vertex the mesh does not have.
    CornerOutOfRange {
        /// The place of the triangle.
        triangle: usize,
        /// The vertex place the corner names.
        corner: u32,
        /// The number of vertices of the mesh.
        vertices: usize,
    },
    /// Normals given for another number of vertices than the mesh has.
    NormalsMismatched {
        /// The number of normals given.
        normals: usize,
        /// The number of vertices of the mesh.
        vertices: usize,
    },
    /// A face naming a triangle the mesh does not have.
    TriangleOutOfRange {
        /// The triangle place named.
        triangle: u32,
        /// The number of triangles of the mesh.
        triangles: usize,
    },
    /// A face of no triangles.
    EmptyFace,
    /// A map that flattens space (determinant zero) or holds a value that is not finite: the moved mesh would have no
    /// normals.
    MapSingular,
}

impl MeshRefusal {
    /// The catalogue key of the refusal.
    #[must_use]
    pub const fn key(&self) -> Key {
        match self {
            MeshRefusal::TooManyVertices { .. } => key!("mesh-too-many-vertices"),
            MeshRefusal::TooManyTriangles { .. } => key!("mesh-too-many-triangles"),
            MeshRefusal::VertexNotFinite { .. } => key!("mesh-vertex-not-finite"),
            MeshRefusal::VertexTooFar { .. } => key!("mesh-vertex-too-far"),
            MeshRefusal::CornerOutOfRange { .. } => key!("mesh-corner-out-of-range"),
            MeshRefusal::NormalsMismatched { .. } => key!("mesh-normals-mismatched"),
            MeshRefusal::TriangleOutOfRange { .. } => key!("mesh-triangle-out-of-range"),
            MeshRefusal::EmptyFace => key!("mesh-empty-face"),
            MeshRefusal::MapSingular => key!("mesh-map-singular"),
        }
    }
}

impl Said for MeshRefusal {
    fn phrase(&self) -> Phrase {
        let phrase = Phrase::new(self.key());
        match *self {
            MeshRefusal::TooManyVertices { count } | MeshRefusal::TooManyTriangles { count } => {
                phrase.with("count", Arg::count(count))
            }
            MeshRefusal::VertexNotFinite { vertex } | MeshRefusal::VertexTooFar { vertex } => {
                phrase.with("vertex", Arg::place(vertex))
            }
            MeshRefusal::CornerOutOfRange { triangle, corner, vertices } => phrase
                .with("triangle", Arg::place(triangle))
                .with("corner", Arg::place(corner))
                .with("vertices", Arg::count(vertices)),
            MeshRefusal::NormalsMismatched { normals, vertices } => {
                phrase.with("normals", Arg::count(normals)).with("vertices", Arg::count(vertices))
            }
            MeshRefusal::TriangleOutOfRange { triangle, triangles } => {
                phrase.with("triangle", Arg::place(triangle)).with("triangles", Arg::count(triangles))
            }
            MeshRefusal::EmptyFace | MeshRefusal::MapSingular => phrase,
        }
    }

    fn tone(&self) -> Tone {
        match self {
            MeshRefusal::TooManyVertices { .. }
            | MeshRefusal::TooManyTriangles { .. }
            | MeshRefusal::VertexNotFinite { .. }
            | MeshRefusal::VertexTooFar { .. }
            | MeshRefusal::CornerOutOfRange { .. }
            | MeshRefusal::NormalsMismatched { .. }
            | MeshRefusal::TriangleOutOfRange { .. }
            | MeshRefusal::EmptyFace
            | MeshRefusal::MapSingular => Tone::Error,
        }
    }
}

/// The developer form of the refusal, the variant with its numbers as the code holds them (places counted from 0):
/// what a deserialiser puts into its own message when a stored mesh is refused (serde asks for `Display`). It is never
/// the words for the person: those come from [`Said::phrase`], places counted from 1.
impl fmt::Display for MeshRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "stored mesh refused: {self:?}")
    }
}

/// A triangle mesh whose every index is in range and every coordinate finite (see the module).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "MeshParts", into = "MeshParts")]
pub struct Mesh {
    /// Shared, as every list of the mesh: a clone copies nothing, and one part standing a hundred times in an assembly
    /// keeps one list ([`crate::MeshShelf`]).
    verts: Arc<[Point3]>,
    tris: Arc<[Triangle]>,
    /// The surface's own normal at every vertex, from the kernel, facing out of the body; empty for a mesh with no
    /// surface behind it (a file of triangles). Packed, four bytes a vertex: a large assembly holds tens of millions
    /// of vertices.
    normals: Arc<[PackedDirection]>,
    /// The box of the vertices, taken once where the mesh is made: a frame asks it of every body it shows.
    bounds: Box3,
}

impl Default for Mesh {
    /// The mesh of no triangle.
    fn default() -> Mesh {
        Mesh { verts: Arc::default(), tris: Arc::default(), normals: Arc::default(), bounds: Box3::Empty }
    }
}

/// The stored form of a [`Mesh`], read back only through [`Mesh::new`].
#[derive(Serialize, Deserialize)]
struct MeshParts {
    verts: Vec<Point3>,
    tris: Vec<Triangle>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    normals: Vec<PackedDirection>,
}

impl TryFrom<MeshParts> for Mesh {
    type Error = MeshRefusal;

    fn try_from(parts: MeshParts) -> Result<Mesh, MeshRefusal> {
        Mesh::new(parts.verts, parts.tris)?.with_normals(parts.normals)
    }
}

impl From<Mesh> for MeshParts {
    fn from(mesh: Mesh) -> MeshParts {
        MeshParts { verts: mesh.verts.to_vec(), tris: mesh.tris.to_vec(), normals: mesh.normals.to_vec() }
    }
}

/// The lists a mesh holds, told by where they stand in memory ([`Mesh::identity`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MeshIdentity {
    verts: usize,
    tris: usize,
    normals: usize,
}

impl Mesh {
    /// The mesh of `verts` and `triangles`, without normals.
    ///
    /// A triangle whose corners repeat a vertex is taken: mesh files carry such slivers, and every reading of a mesh
    /// gives them no area and no normal.
    ///
    /// # Errors
    ///
    /// [`MeshRefusal::TooManyVertices`] or [`MeshRefusal::TooManyTriangles`] past `u32`;
    /// [`MeshRefusal::VertexNotFinite`] or [`MeshRefusal::VertexTooFar`] for the first bad vertex;
    /// [`MeshRefusal::CornerOutOfRange`] for the first corner naming a vertex the mesh does not have.
    pub fn new(verts: Vec<Point3>, triangles: Vec<Triangle>) -> Result<Mesh, MeshRefusal> {
        if u32::try_from(verts.len()).is_err() {
            return Err(MeshRefusal::TooManyVertices { count: verts.len() });
        }
        if u32::try_from(triangles.len()).is_err() {
            return Err(MeshRefusal::TooManyTriangles { count: triangles.len() });
        }
        check_points(&verts)?;
        for (triangle, t) in triangles.iter().enumerate() {
            if let Some(corner) = t.corners.iter().find(|c| c.slot() >= verts.len()) {
                return Err(MeshRefusal::CornerOutOfRange { triangle, corner: corner.get(), vertices: verts.len() });
            }
        }
        Ok(Mesh::assembled(verts, triangles, Vec::new()))
    }

    /// THE BOX `span` as a closed mesh: its eight corners and two triangles a side, each counter-clockwise seen from
    /// outside - a plate a view lays under what stands on it, with no kernel behind it.
    ///
    /// # Errors
    ///
    /// [`MeshRefusal::VertexNotFinite`] or [`MeshRefusal::VertexTooFar`] for a span no mesh holds.
    pub fn cuboid(span: qymcad_math::Span3) -> Result<Mesh, MeshRefusal> {
        // the corners as [`qymcad_math::Span3::corners`] gives them: bit 1 takes the far x, bit 2 the far y, bit 4 the
        // far z
        let sides: [[u32; 4]; 6] = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
        let mut triangles = Vec::with_capacity(12);
        for [a, b, c, d] in sides {
            let at = |i: u32| VertexIndex::new(i);
            triangles.push(Triangle { corners: [at(a), at(b), at(c)] });
            triangles.push(Triangle { corners: [at(a), at(c), at(d)] });
        }
        Mesh::new(span.corners().to_vec(), triangles)
    }

    /// ONE MESH OF `meshes`, their vertices one after another and each triangle naming its own: the pieces of one thing
    /// - the bar and the bolt of a clamp - drawn and picked as one. Normals are dropped unless every piece has them.
    ///
    /// # Errors
    ///
    /// [`MeshRefusal::TooManyVertices`] or [`MeshRefusal::TooManyTriangles`] past `u32`.
    pub fn joined(meshes: &[Mesh]) -> Result<Mesh, MeshRefusal> {
        let mut verts = Vec::new();
        let mut tris = Vec::new();
        let mut normals = Vec::new();
        let normed = meshes.iter().all(|mesh| !mesh.normals.is_empty());
        for mesh in meshes {
            let first = u32::try_from(verts.len()).map_err(|_| MeshRefusal::TooManyVertices { count: verts.len() })?;
            let moved = |corner: VertexIndex| VertexIndex(corner.0.saturating_add(first));
            tris.extend(mesh.tris.iter().map(|triangle| Triangle { corners: triangle.corners.map(moved) }));
            verts.extend_from_slice(&mesh.verts);
            if normed {
                normals.extend_from_slice(&mesh.normals);
            }
        }
        if u32::try_from(verts.len()).is_err() {
            return Err(MeshRefusal::TooManyVertices { count: verts.len() });
        }
        if u32::try_from(tris.len()).is_err() {
            return Err(MeshRefusal::TooManyTriangles { count: tris.len() });
        }
        Ok(Mesh::assembled(verts, tris, normals))
    }

    /// The mesh with the surface's own normal at every vertex (`pack_direction(None)` where the surface gave none);
    /// an empty list takes the normals away.
    ///
    /// # Errors
    ///
    /// [`MeshRefusal::NormalsMismatched`] when the list is neither empty nor one per vertex.
    pub fn with_normals(self, normals: Vec<PackedDirection>) -> Result<Mesh, MeshRefusal> {
        if !normals.is_empty() && normals.len() != self.verts.len() {
            return Err(MeshRefusal::NormalsMismatched { normals: normals.len(), vertices: self.verts.len() });
        }
        Ok(Mesh { normals: normals.into(), ..self })
    }

    /// The mesh of parts this crate made with every index in range and every point checked: a mesh moved, welded or
    /// simplified from a mesh that passed [`Mesh::new`].
    pub(crate) fn assembled(verts: Vec<Point3>, tris: Vec<Triangle>, normals: Vec<PackedDirection>) -> Mesh {
        did(WorkKind::VertexPlaced, verts.len());
        let bounds = Box3::of_points(verts.iter().copied());
        Mesh { verts: verts.into(), tris: tris.into(), normals: normals.into(), bounds }
    }

    /// The vertices.
    #[must_use]
    pub fn vertices(&self) -> &[Point3] {
        &self.verts
    }

    /// The triangles; every corner is a place of [`Mesh::vertices`].
    #[must_use]
    pub fn triangles(&self) -> &[Triangle] {
        &self.tris
    }

    /// The surface's own normals, one per vertex, or none (see [`Mesh::with_normals`]).
    #[must_use]
    pub fn normals(&self) -> &[PackedDirection] {
        &self.normals
    }

    /// Whether the two meshes hold the very same lists, told by their place in memory: what was made of one stands for
    /// the other. Two equal meshes made apart are not told alike here until a [`crate::MeshShelf`] shares them.
    #[must_use]
    pub fn shares(&self, other: &Mesh) -> bool {
        self.identity() == other.identity()
    }

    /// What tells the mesh among meshes standing at once: two with one identity hold the very same lists
    /// ([`Mesh::shares`]). It names the mesh as long as something holds it, so a table keyed by it holds the mesh beside.
    #[must_use]
    pub fn identity(&self) -> MeshIdentity {
        MeshIdentity {
            verts: Arc::as_ptr(&self.verts).cast::<u8>().addr(),
            tris: Arc::as_ptr(&self.tris).cast::<u8>().addr(),
            normals: Arc::as_ptr(&self.normals).cast::<u8>().addr(),
        }
    }

    /// True when the mesh has no triangle.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tris.is_empty()
    }

    /// The places of every triangle, in order.
    pub fn triangle_indices(&self) -> impl Iterator<Item = TriangleIndex> + '_ {
        // The count fits `u32` by `Mesh::new`.
        (0..qymcad_value::count32(self.tris.len())).map(TriangleIndex)
    }

    /// The triangle at `at` placed in space, or `None` when the mesh has no such triangle.
    #[must_use]
    pub fn placed(&self, at: TriangleIndex) -> Option<Triangle3> {
        self.tris.get(at.slot()).map(|t| self.place(*t))
    }

    /// Every triangle placed in space, in order.
    pub fn placed_triangles(&self) -> impl Iterator<Item = Triangle3> + '_ {
        self.tris.iter().map(|t| self.place(*t))
    }

    /// THE STRETCH OF `line` INSIDE THE MESH: from the first place it crosses a triangle to the last, along its
    /// direction; `None` where it meets the mesh at one place or none. Every triangle is met: a hole or a void the line
    /// passes on the way lies within the stretch.
    #[must_use]
    pub fn crossed(&self, line: AxisLine) -> Option<AxisSpan> {
        let along = line.direction.get();
        let met: Vec<f64> = self.placed_triangles().filter_map(|triangle| triangle.meets(line.origin, along)).collect();
        let first = met.iter().copied().fold(f64::INFINITY, f64::min);
        let last = met.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let at = |length: f64| line.origin + along * length;
        (last - first > tol::SAME_POINT.mm).then(|| AxisSpan { from: at(first), to: at(last) })
    }

    /// A triangle of this mesh placed in space. Its corners are in range by [`Mesh::new`].
    pub(crate) fn place(&self, t: Triangle) -> Triangle3 {
        Triangle3 { corners: t.corners.map(|c| self.verts[c.slot()]) }
    }

    /// The triangle at a place known to be in range (a place of [`Mesh::triangle_indices`] or of a checked face).
    pub(crate) fn triangle_at(&self, at: TriangleIndex) -> Triangle {
        self.tris[at.slot()]
    }

    /// The enclosed volume, mm^3: the sum of the signed volumes of the tetrahedra the triangles make with the origin.
    ///
    /// Positive for a closed mesh wound counter-clockwise seen from outside, negative for one turned inside out. A
    /// result can be checked without a live body: a thread that removed nothing is a failure, not a success. On an
    /// open mesh the value is meaningless.
    #[must_use]
    pub fn volume(&self) -> f64 {
        self.placed_triangles()
            .map(|t| {
                let [first, second, third] = t.corners;
                first.to_vec().dot(second.to_vec().cross(third.to_vec())) / 6.0
            })
            .sum()
    }

    /// The box of the vertices; [`Box3::Empty`] for a mesh with none.
    #[must_use]
    pub fn bounds(&self) -> Box3 {
        self.bounds
    }
}

/// Every point finite and within [`tol::MAX_COORD`] along every axis.
pub(crate) fn check_points(points: &[Point3]) -> Result<(), MeshRefusal> {
    if let Some(vertex) = points.iter().position(|p| !p.is_finite()) {
        return Err(MeshRefusal::VertexNotFinite { vertex });
    }
    let far =
        |p: &Point3| p.x.abs() > tol::MAX_COORD.mm || p.y.abs() > tol::MAX_COORD.mm || p.z.abs() > tol::MAX_COORD.mm;
    match points.iter().position(far) {
        Some(vertex) => Err(MeshRefusal::VertexTooFar { vertex }),
        None => Ok(()),
    }
}
