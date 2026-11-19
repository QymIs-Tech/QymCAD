//! THE MESH FILES ARE READ AS THE RELEASED PROGRAM READ THEM: the probes of the released readers, held through this
//! crate's door. A file is read by [`qymcad_io::read_mesh`] and handed over as [`MeshTree::pieces_in_groups`] - the
//! pieces the released readers gave, each with the groups it stands in - and a refusal is said in the released words
//! ([`qymcad_io::FileRefusal::released_read_words`]): the key and the line, the triangle, the byte and the word.
//! The drawing files are read as an import reads them, by [`qymcad_io::read_drawing`]: the curves, what did not come
//! in by its kind and why, and the released words of a refusal.

mod amf;
mod drawing;
mod drawing_not_finite;
mod dxf;
mod dxf_spline;
mod gltf;
mod iges;
mod nesting;
mod not_finite;
mod obj;
mod ply;
mod stl;
mod svg_depth;
mod svg_reading;
mod threemf;
mod xml;

use std::path::PathBuf;

use qymcad_io::{
    FileUnit, FileUnitSeen, FolderSide, FormatId, GroupedPiece, MeshNode, MeshPiece, MeshTree, NoSideFiles,
    NodeContent, ReadLimits, SideFiles,
};
use qymcad_math::{Affine3, Point3};
use qymcad_mesh::{Mesh, Triangle, VertexIndex};
use qymcad_phrase::{Arg, Key, Phrase};

/// The pieces of the file of `format` holding `bytes`, or the released words of its refusal; it names no file beside
/// itself.
pub(crate) fn read(format: FormatId, bytes: &[u8]) -> Result<Vec<GroupedPiece>, Phrase> {
    read_with(format, bytes, &NoSideFiles)
}

/// The pieces of the file of `format` holding `bytes` whose side files lie in `folder`.
pub(crate) fn read_beside(format: FormatId, bytes: &[u8], folder: PathBuf) -> Result<Vec<GroupedPiece>, Phrase> {
    read_with(format, bytes, &FolderSide::new(folder))
}

fn read_with(format: FormatId, bytes: &[u8], beside: &dyn SideFiles) -> Result<Vec<GroupedPiece>, Phrase> {
    qymcad_io::read_mesh(bytes, format, &ReadLimits::STANDARD, beside)
        .map(|tree: MeshTree| tree.pieces_in_groups())
        .map_err(|refusal| refusal.released_read_words(format))
}

/// A folder for side files, under `target`: nothing goes to `/tmp`, which lives in memory.
pub(crate) fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/released-reading")).join(name);
    std::fs::create_dir_all(&dir).expect("a folder for the check");
    dir
}

/// The released words of `key` with `values` as its `$v`, `$w`, `$x`, `$y`, in order.
pub(crate) fn said(key: Key, values: &[&str]) -> Phrase {
    const NAMES: [&str; 4] = ["v", "w", "x", "y"];
    let mut phrase = Phrase::new(key);
    for (k, value) in values.iter().enumerate() {
        phrase = phrase.with(NAMES[k], Arg::Text((*value).to_owned()));
    }
    phrase
}

/// The name of a piece as the released readers gave it: empty where the file gives none.
pub(crate) fn name(p: &GroupedPiece) -> &str {
    p.name.as_deref().unwrap_or("")
}

/// The colour of a piece as bytes.
pub(crate) fn colour(p: &GroupedPiece) -> Option<[u8; 3]> {
    p.piece.colour.map(|c| [c.r, c.g, c.b])
}

/// The colour of every triangle as the released readers gave them: none where the triangles are all in the piece's
/// colour, else one each, the piece's own standing for a triangle that names none.
pub(crate) fn triangle_colours(p: &GroupedPiece) -> Vec<[u8; 3]> {
    let own = p.piece.colour;
    p.piece.triangle_colours.iter().filter_map(|c| c.or(own)).map(|c| [c.r, c.g, c.b]).collect()
}

/// The twelve numbers of a place, row-major.
pub(crate) fn rows(place: qymcad_math::Placement) -> [f64; 12] {
    place.rows().values
}

/// The triangles of a mesh as corner numbers.
pub(crate) fn corners(m: &Mesh) -> Vec<[u32; 3]> {
    m.triangles().iter().map(|t| t.corners.map(VertexIndex::get)).collect()
}

/// The vertices of a piece where it stands: at its place, then at the places of the groups it stands in.
pub(crate) fn placed(p: &GroupedPiece) -> Vec<Point3> {
    let mut map = Affine3::from(p.place);
    for g in p.within.iter().rev() {
        map = map.then(Affine3::from(g.place));
    }
    p.piece.mesh.vertices().iter().map(|v| map.point(*v)).collect()
}

/// A mesh of these points and triangles.
pub(crate) fn mesh(points: &[[f64; 3]], triangles: &[[u32; 3]]) -> Mesh {
    let verts = points.iter().map(|&[x, y, z]| Point3 { x, y, z }).collect();
    let tris = triangles.iter().map(|t| Triangle { corners: t.map(VertexIndex::new) }).collect();
    Mesh::new(verts, tris).expect("a mesh")
}

/// A tetrahedron moved to `at`, with coordinates a short decimal form would bend.
pub(crate) fn tetra(at: Point3) -> Mesh {
    let p = |a: f64, b: f64, c: f64| [at.x + a, at.y + b, at.z + c];
    mesh(
        &[p(0.0, 0.0, 0.0), p(10.0, 0.0, 0.0), p(0.0, 10.0, 1.0 / 3.0), p(0.1, 0.2, 10.000_000_000_000_002)],
        &[[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]],
    )
}

/// `meshes` written in `format` at the top of a tree, under the names the released flat export gave them (`body_1`,
/// `body_2`, ...).
pub(crate) fn bodies(format: FormatId, meshes: &[Mesh]) -> Vec<u8> {
    let nodes = meshes
        .iter()
        .enumerate()
        .map(|(place, mesh)| MeshNode {
            name: Some(format!("body_{}", place + 1)),
            parent: None,
            place: qymcad_math::Placement::IDENTITY,
            content: NodeContent::Piece(MeshPiece { mesh: mesh.clone(), colour: None, triangle_colours: Vec::new() }),
        })
        .collect();
    let tree = MeshTree::new(nodes, FileUnitSeen::Stated(FileUnit::Millimetre)).expect("a tree");
    qymcad_io::write_mesh(&tree, format).expect("written")
}

/// A mesh written out and the mesh read back.
pub(crate) struct Sent<'m> {
    pub(crate) out: &'m Mesh,
    pub(crate) back: &'m Mesh,
}

/// The mesh read back the same as the one written out, every coordinate to the last bit, every triangle on its numbers.
pub(crate) fn same_to_the_bit(sent: &Sent<'_>) {
    assert_eq!(corners(sent.out), corners(sent.back), "the triangles came back renumbered");
    for (p, q) in sent.out.vertices().iter().zip(sent.back.vertices()) {
        assert!(p.x.same_as(q.x) && p.y.same_as(q.y) && p.z.same_as(q.z), "a vertex came back moved: {p:?} -> {q:?}");
    }
}

/// How a number of a file read back is judged against the one expected.
pub(crate) trait Number {
    /// The same to the bit.
    fn same_as(self, want: f64) -> bool;
    /// The same to a part in 10 000: glTF stores positions as 32-bit floats, so a millimetre model comes back to about
    /// 1e-7 of its size.
    fn near(self, want: f64) -> bool;
}

impl Number for f64 {
    fn same_as(self, want: f64) -> bool {
        self.to_bits() == want.to_bits()
    }

    fn near(self, want: f64) -> bool {
        (self - want).abs() <= 1e-4 * (1.0 + want.abs())
    }
}

/// The place of corner `k` in a list of vertices.
pub(crate) fn at(k: u32) -> usize {
    usize::try_from(k).expect("an index")
}

/// An entry of a package: its name and its text.
pub(crate) struct Entry<'t> {
    pub(crate) name: &'t str,
    pub(crate) text: &'t str,
}

/// A package of these entries, the way a slicer writes one.
pub(crate) fn package(entries: &[Entry<'_>]) -> Vec<u8> {
    use std::io::Write;
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for entry in entries {
        z.start_file(entry.name, zip::write::SimpleFileOptions::default()).expect("an entry");
        z.write_all(entry.text.as_bytes()).expect("written");
    }
    z.finish().expect("closed").into_inner()
}

/// Bytes as base64, for a data URI.
pub(crate) fn base64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in bytes.chunks(3) {
        let at = |k: usize| u32::from(c.get(k).copied().unwrap_or(0));
        let n = (at(0) << 16) | (at(1) << 8) | at(2);
        for k in 0..4 {
            let six = usize::try_from((n >> (18 - 6 * k)) & 63).expect("six bits");
            s.push(if k <= c.len() { char::from(A[six]) } else { '=' });
        }
    }
    s
}

/// Floats as their little-endian bytes.
pub(crate) fn floats(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|f| f.to_le_bytes()).collect()
}
