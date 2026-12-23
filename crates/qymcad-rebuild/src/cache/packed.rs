//! The long lists of numbers of a body - the points and triangles of its mesh, the triangles of its faces, the points
//! of its edges as drawn - as the cache holds them: the little-endian bytes of each number, one list after another
//! behind the text of the cache, each list named in the text by its place ([`Span`]). Written number by number with the
//! names of their fields, the 1 008 024 points of the case's cache made 28.8 MB of text and its read 1.2 s of the 1.7 s
//! an opening took; as digits in the text the lists of an engine of 1295 bodies made 1.14 GB, a third of its save spent
//! on putting them between quotes. The bytes are the numbers' own, so a cache read back gives exactly the numbers
//! written.

use qymcad_math::{PackedDirection, Point3};
use qymcad_mesh::{Mesh, Triangle, TriangleIndex, VertexIndex};
use serde::{Deserialize, Serialize};

/// The bytes of one coordinate, an `f64`.
const NUMBER_BYTES: usize = 8;

/// The bytes of one `u32`.
const COUNT_BYTES: usize = 4;

/// Where a list stands among the bytes of the lists.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct Span {
    /// Its first byte.
    at: usize,
    /// How many bytes it has.
    len: usize,
}

/// The lists of a cache being written, one after another.
#[derive(Default)]
pub(super) struct ListsOut {
    bytes: Vec<u8>,
}

impl ListsOut {
    /// The bytes of the lists.
    pub(super) fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// One list put after the others.
    fn put(&mut self, list: impl Iterator<Item = u8>) -> Span {
        let at = self.bytes.len();
        self.bytes.extend(list);
        Span { at, len: self.bytes.len() - at }
    }

    /// Points.
    pub(super) fn points(&mut self, points: &[Point3]) -> Span {
        self.put(points.iter().flat_map(|p| [p.x, p.y, p.z]).flat_map(f64::to_le_bytes))
    }

    /// Whole numbers.
    fn counts(&mut self, counts: impl Iterator<Item = u32>) -> Span {
        self.put(counts.flat_map(u32::to_le_bytes))
    }

    /// The triangles of a face.
    pub(super) fn triangles(&mut self, triangles: &[TriangleIndex]) -> Span {
        self.counts(triangles.iter().map(|t| t.get()))
    }
}

/// The lists of a cache read back.
#[derive(Clone, Copy)]
pub(super) struct ListsIn<'b> {
    /// Every byte behind the text.
    pub(super) bytes: &'b [u8],
}

impl ListsIn<'_> {
    /// The bytes of one list; `None` for a place the cache does not reach.
    fn list(&self, span: Span) -> Option<&[u8]> {
        self.bytes.get(span.at..span.at.checked_add(span.len)?)
    }

    /// The points at `span`.
    pub(super) fn points(&self, span: Span) -> Option<Vec<Point3>> {
        let (numbers, rest) = self.list(span)?.as_chunks::<NUMBER_BYTES>();
        if !rest.is_empty() {
            return None;
        }
        let (points, rest) = numbers.as_chunks::<3>();
        if !rest.is_empty() {
            return None;
        }
        let point = |[x, y, z]: &[[u8; NUMBER_BYTES]; 3]| Point3 {
            x: f64::from_le_bytes(*x),
            y: f64::from_le_bytes(*y),
            z: f64::from_le_bytes(*z),
        };
        Some(points.iter().map(point).collect())
    }

    /// The whole numbers at `span`.
    fn counts(&self, span: Span) -> Option<Vec<u32>> {
        let (counts, rest) = self.list(span)?.as_chunks::<COUNT_BYTES>();
        if !rest.is_empty() {
            return None;
        }
        Some(counts.iter().map(|c| u32::from_le_bytes(*c)).collect())
    }

    /// The triangles of a face at `span`.
    pub(super) fn triangles(&self, span: Span) -> Option<Vec<TriangleIndex>> {
        Some(self.counts(span)?.into_iter().map(TriangleIndex::new).collect())
    }
}

/// A mesh as the cache holds it.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct CachedMesh {
    /// The points.
    verts: Span,
    /// The three corners of every triangle in turn.
    tris: Span,
    /// The packed normal of every point, or nothing.
    normals: Span,
}

impl CachedMesh {
    pub(super) fn of(mesh: &Mesh, lists: &mut ListsOut) -> CachedMesh {
        CachedMesh {
            verts: lists.points(mesh.vertices()),
            tris: lists.counts(mesh.triangles().iter().flat_map(|t| t.corners.map(VertexIndex::get))),
            normals: lists.counts(mesh.normals().iter().map(|n| n.bits)),
        }
    }

    /// The mesh, checked as every mesh is made; `None` for lists that do not read or a mesh that does not hold.
    pub(super) fn read(&self, lists: ListsIn<'_>) -> Option<Mesh> {
        let verts = lists.points(self.verts)?;
        let corners = lists.counts(self.tris)?;
        let (triples, rest) = corners.as_chunks::<3>();
        if !rest.is_empty() {
            return None;
        }
        let tris = triples.iter().map(|c| Triangle { corners: c.map(VertexIndex::new) }).collect();
        let normals = lists.counts(self.normals)?.into_iter().map(|bits| PackedDirection { bits }).collect();
        Mesh::new(verts, tris).ok()?.with_normals(normals).ok()
    }
}
