//! The copy of a bare mesh an add-on keeps of a body it works on. The one job owned here: which bytes such a copy is -
//! a binary PLY, its corners as doubles that read back to the bit, told from an exact shape by the first bytes of the
//! file - and the drawing of it. A relief or a scan has no exact shape for the kernel to save, and a machining cuts it
//! by its triangles. A mesh of a part is drawn with the faces it was made of, found by the split of the recognition
//! ([`surfaces_of`]), so its holes and flat faces are picked as on a solid; the body in the CAD keeps the faces it has.

use std::any::Any;
use std::sync::Arc;

use qymcad_doc::{BodyRef, NameId, SideFile};
use qymcad_io::{
    FileUnit, FileUnitSeen, FormatId, MeshNode, MeshPiece, MeshTree, NoSideFiles, NodeContent, ReadLimits, read_mesh,
    write_mesh,
};
use qymcad_kernel_port::{Drawn, NodeKey, RefusalReason, Stop};
use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Fnv64, Fnv128, Placement};
use qymcad_mesh::{Built, Mesh};
use qymcad_meshfit::{MeshSurface, RecogniseRefusal, RecogniseSettings, surfaces_of};
use qymcad_ops::{Derive, DeriveAsk, DerivedAnswer, DerivedFacts, Keeps, LastOf};
use qymcad_phrase::Phrase;
use qymcad_rebuild::{GivenFace, drawn_faces};
use qymcad_threads::ThreadBudget;

use crate::copies::CopyRefused;
use crate::facts::Facts;

/// The first bytes of a PLY file; the kernel's shapes begin otherwise.
const MARK: &[u8] = b"ply\n";

/// THE KEY THE FACES `faces` OF A COPY ARE NAMED UNDER, over how its triangles join and which of them each face takes.
/// A face is named by its place among them, so the names of two copies are the same only where every face of one is
/// that of the other: a mesh moved in the CAD keeps its names and what was picked on it, and one with another hole
/// gives the third of its holes no name of the third of these - a pick is carried there by where it stood.
fn faces_key(mesh: &Mesh, faces: &[GivenFace]) -> NodeKey {
    let mut hash = Fnv64::new();
    hash.bytes(b"mesh-faces");
    for corner in mesh.triangles().iter().flat_map(|triangle| triangle.corners) {
        hash.bytes(&corner.get().to_le_bytes());
    }
    for face in faces {
        hash.bytes(&qymcad_value::count32(face.triangles.len()).to_le_bytes());
        for triangle in &face.triangles {
            hash.bytes(&triangle.get().to_le_bytes());
        }
    }
    NodeKey::from_bits(hash.value())
}

/// A mesh of so many triangles is written by a job: its file and the digest over it held the window as a part of a
/// million triangles was brought in.
const HEAVY_MESH: usize = 20_000;
/// What tells the file of a copy apart from another value derived under its digest.
const WRITTEN_TAG: &str = "mesh-copy";

/// A mesh body to be copied.
#[derive(Clone, Copy)]
pub(crate) struct MeshCopied<'a> {
    /// The body.
    pub(crate) body: BodyRef,
    /// Its mesh.
    pub(crate) built: &'a Arc<Built<NameId>>,
}

/// The file of the copy of a mesh, with the mesh it is of; no file for a mesh the format does not hold.
struct MeshWritten {
    built: Arc<Built<NameId>>,
    file: Option<SideFile>,
}

/// A mesh to be written.
struct MeshWrite {
    built: Arc<Built<NameId>>,
}

impl Derive for MeshWrite {
    fn derive(&self, _stop: &dyn Stop) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        let file = mesh_file_of(self.built.mesh());
        Ok(Arc::new(MeshWritten { built: Arc::clone(&self.built), file }))
    }
}

/// What is held of the copy of a bare mesh written by a job.
pub(crate) enum MeshKept {
    /// It is written.
    Written(SideFile),
    /// The format does not hold the mesh.
    NoFile,
    /// A job writes it.
    Waiting,
    /// Its job ended with nothing written.
    Lost,
}

/// THE COPY OF THE BARE MESH `of`: a light one written at once, a heavy one by a job ([`mesh_file_kept`]), the
/// thread of the window never. A job that ended with nothing is told until it is forgotten ([`forget_unwritten`]).
///
/// # Errors
///
/// [`CopyRefused::Waiting`] while it is written; [`CopyRefused::NoShape`] for a mesh the format does not hold;
/// [`CopyRefused::NotWritten`] where its job ended with nothing.
pub(crate) fn mesh_file(of: MeshCopied<'_>, facts: &dyn DerivedFacts) -> Result<SideFile, CopyRefused> {
    let none = CopyRefused::NoShape { body: of.body };
    if of.built.mesh().triangles().len() < HEAVY_MESH {
        return mesh_file_of(of.built.mesh()).ok_or(none);
    }
    match mesh_file_kept(of, facts) {
        MeshKept::Written(file) => Ok(file),
        MeshKept::NoFile => Err(none),
        MeshKept::Waiting => Err(CopyRefused::Waiting),
        MeshKept::Lost => Err(CopyRefused::NotWritten { body: of.body }),
    }
}

/// The writing of the copy of `of` let go where its job ended with nothing: asked again, another job writes it.
pub(crate) fn forget_unwritten(of: MeshCopied<'_>, facts: &Facts) {
    facts.forget_unfinished(written_key(of, facts));
}

/// The key the copy of the mesh `of` is written under: the address of the mesh, which names it as long as the value is
/// kept, for the value holds the mesh; and the recipe of its body - a job that ended with nothing holds no mesh, and
/// another may stand at its address.
fn written_key(of: MeshCopied<'_>, facts: &dyn DerivedFacts) -> u128 {
    let mut hash = Fnv128::new();
    hash.bytes(WRITTEN_TAG.as_bytes());
    hash.bytes(&Arc::as_ptr(of.built).addr().to_le_bytes());
    if let Some(recipe) = facts.body_recipe(of.body) {
        hash.bytes(&recipe.get().to_le_bytes());
    }
    hash.value()
}

/// THE COPY OF THE BARE MESH `of` WRITTEN BY A JOB, asked of `facts` until it lands and kept until the body has another
/// mesh: what a frame may ask at every turn, nothing being written on its thread.
pub(crate) fn mesh_file_kept(of: MeshCopied<'_>, facts: &dyn DerivedFacts) -> MeshKept {
    let MeshCopied { body, built } = of;
    let make = || -> Arc<dyn Derive> { Arc::new(MeshWrite { built: Arc::clone(built) }) };
    let subject = (u128::from(body.node.raw()) << 32) | u128::from(body.slot.index);
    let keeps = Keeps::LastOf(LastOf { name: WRITTEN_TAG, of: subject });
    match facts.derived(&DeriveAsk { key: written_key(of, facts), make: &make, keeps }) {
        DerivedAnswer::Ready(value) => {
            let written = value.downcast::<MeshWritten>().ok().filter(|held| Arc::ptr_eq(&held.built, built));
            written.and_then(|held| held.file.clone()).map_or(MeshKept::NoFile, MeshKept::Written)
        }
        DerivedAnswer::Waiting => MeshKept::Waiting,
        DerivedAnswer::Refused(_) | DerivedAnswer::Unfinished => MeshKept::Lost,
    }
}

/// The file of the copy of `mesh`; `None` for one of no triangle, or of more than the format counts.
fn mesh_file_of(mesh: &Mesh) -> Option<SideFile> {
    did(WorkKind::ShapeSaved, 1);
    let piece = MeshPiece { mesh: mesh.clone(), colour: None, triangle_colours: Vec::new() };
    let node = MeshNode { name: None, parent: None, place: Placement::IDENTITY, content: NodeContent::Piece(piece) };
    let tree = MeshTree::new(vec![node], FileUnitSeen::Stated(FileUnit::Millimetre)).ok()?;
    write_mesh(&tree, FormatId::Ply).ok().map(|bytes| SideFile::new(Arc::from(bytes)))
}

/// Whether `bytes` are a copy of a bare mesh, not of an exact shape.
pub(crate) fn of_mesh(bytes: &[u8]) -> bool {
    bytes.starts_with(MARK)
}

/// THE COPY `bytes` OF A BARE MESH, DRAWN with the surfaces it is made of for faces ([`drawn_faces`]), found on
/// `threads`; a free form - a relief, a scan - has none and is one face, its edges only where it ends: cut by angle, a
/// relief with grain falls into a face and three edges a triangle, and a click on it meets a corner.
///
/// # Errors
///
/// [`RefusalReason::ShapeBytesUnreadable`] for bytes that do not read, [`RefusalReason::Stopped`] when `stop` said so.
pub(crate) fn mesh_drawn(bytes: &[u8], threads: &ThreadBudget, stop: &dyn Stop) -> Result<Drawn, RefusalReason> {
    let mesh = mesh_read(bytes).ok_or(RefusalReason::ShapeBytesUnreadable)?;
    let faces = match surfaces_of(&mesh, &RecogniseSettings::default(), Some(threads), stop) {
        Ok(surfaces) => surfaces.into_iter().map(face_given).collect(),
        Err(RecogniseRefusal::Stopped) => return Err(RefusalReason::Stopped),
        Err(RecogniseRefusal::NothingLeft { .. } | RecogniseRefusal::FreeForm { .. }) => {
            vec![GivenFace { triangles: mesh.triangle_indices().collect(), kind: None, axis: None }]
        }
    };
    let names = faces_key(&mesh, &faces);
    drawn_faces(mesh, names, faces).map_err(|_| RefusalReason::ShapeBytesUnreadable)
}

/// The face the surface `surface` of a mesh is drawn as.
fn face_given(surface: MeshSurface) -> GivenFace {
    let MeshSurface { triangles, kind, axis } = surface;
    GivenFace { triangles, kind: kind.map(Into::into), axis }
}

/// The mesh of the copy `bytes`; `None` for bytes that do not read.
fn mesh_read(bytes: &[u8]) -> Option<Mesh> {
    let tree = read_mesh(bytes, FormatId::Ply, &ReadLimits::STANDARD, &NoSideFiles).ok()?;
    tree.into_nodes().into_iter().find_map(|node| match node.content {
        NodeContent::Piece(piece) => Some(piece.mesh),
        NodeContent::Group | NodeContent::Repeat { .. } => None,
    })
}
