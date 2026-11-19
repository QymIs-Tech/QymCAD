//! The long lists of numbers of a body - the points and triangles of its mesh, the triangles of its faces, the points
//! of its edges as drawn - as the cache holds them: the little-endian bytes of each number written as one text of
//! hexadecimal digits. Written number by number with the names of their fields, the 1 008 024 points of the case's
//! cache made 28.8 MB of text and its read 1.2 s of the 1.7 s an opening took; as digits they read without parsing
//! a single number. The bytes are the numbers' own, so a cache read back gives exactly the numbers written.

use qymcad_math::{PackedDirection, Point3};
use qymcad_mesh::{Mesh, Triangle, TriangleIndex, VertexIndex};
use serde::{Deserialize, Serialize};

/// The bytes of one coordinate, an `f64`.
const NUMBER_BYTES: usize = 8;

/// The bytes of one `u32`.
const COUNT_BYTES: usize = 4;

/// The digits of the bytes, two a byte.
fn digits(bytes: impl Iterator<Item = u8>) -> String {
    const DIGIT: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::new();
    for byte in bytes {
        out.push(char::from(DIGIT[usize::from(byte >> 4)]));
        out.push(char::from(DIGIT[usize::from(byte & 0x0f)]));
    }
    out
}

/// The value of one digit.
fn digit(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        _ => None,
    }
}

/// The bytes the digits stand for; `None` for a text that is not digits in pairs.
fn bytes(text: &str) -> Option<Vec<u8>> {
    let (pairs, rest) = text.as_bytes().as_chunks::<2>();
    if !rest.is_empty() {
        return None;
    }
    pairs.iter().map(|[high, low]| Some((digit(*high)? << 4) | digit(*low)?)).collect()
}

/// Points as digits.
pub(super) fn points_text(points: &[Point3]) -> String {
    digits(points.iter().flat_map(|p| [p.x, p.y, p.z]).flat_map(f64::to_le_bytes))
}

/// The points the digits stand for.
pub(super) fn points_of(text: &str) -> Option<Vec<Point3>> {
    let raw = bytes(text)?;
    let (numbers, rest) = raw.as_chunks::<NUMBER_BYTES>();
    if !rest.is_empty() {
        return None;
    }
    let (points, rest) = numbers.as_chunks::<3>();
    if !rest.is_empty() {
        return None;
    }
    Some(
        points
            .iter()
            .map(|[x, y, z]| Point3 { x: f64::from_le_bytes(*x), y: f64::from_le_bytes(*y), z: f64::from_le_bytes(*z) })
            .collect(),
    )
}

/// Whole numbers as digits.
pub(super) fn counts_text(counts: impl Iterator<Item = u32>) -> String {
    digits(counts.flat_map(u32::to_le_bytes))
}

/// The whole numbers the digits stand for.
pub(super) fn counts_of(text: &str) -> Option<Vec<u32>> {
    let raw = bytes(text)?;
    let (counts, rest) = raw.as_chunks::<COUNT_BYTES>();
    if !rest.is_empty() {
        return None;
    }
    Some(counts.iter().map(|c| u32::from_le_bytes(*c)).collect())
}

/// A mesh as the cache holds it.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct CachedMesh {
    /// The points.
    verts: String,
    /// The three corners of every triangle in turn.
    tris: String,
    /// The packed normal of every point, or nothing.
    normals: String,
}

impl CachedMesh {
    pub(super) fn of(mesh: &Mesh) -> CachedMesh {
        CachedMesh {
            verts: points_text(mesh.vertices()),
            tris: counts_text(mesh.triangles().iter().flat_map(|t| t.corners.map(VertexIndex::get))),
            normals: counts_text(mesh.normals().iter().map(|n| n.bits)),
        }
    }

    /// The mesh, checked as every mesh is made; `None` for digits that do not read or a mesh that does not hold.
    pub(super) fn read(&self) -> Option<Mesh> {
        let verts = points_of(&self.verts)?;
        let corners = counts_of(&self.tris)?;
        let (triples, rest) = corners.as_chunks::<3>();
        if !rest.is_empty() {
            return None;
        }
        let tris = triples.iter().map(|c| Triangle { corners: c.map(VertexIndex::new) }).collect();
        let normals = counts_of(&self.normals)?.into_iter().map(|bits| PackedDirection { bits }).collect();
        Mesh::new(verts, tris).ok()?.with_normals(normals).ok()
    }
}

/// The triangles of a face as digits.
pub(super) fn triangles_text(triangles: &[TriangleIndex]) -> String {
    counts_text(triangles.iter().map(|t| t.get()))
}

/// The triangles of a face the digits stand for.
pub(super) fn triangles_of(text: &str) -> Option<Vec<TriangleIndex>> {
    Some(counts_of(text)?.into_iter().map(TriangleIndex::new).collect())
}
