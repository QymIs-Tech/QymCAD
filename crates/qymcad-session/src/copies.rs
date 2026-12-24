//! The exact shapes of bodies, and of plates cut by sketches, as the kernel saves them. The one job owned here: the
//! shapes of the exact bodies asked, saved by the kernel for those it holds - without waiting on it - and taken over
//! from the bundle the document was opened from for those not loaded since; a body with no shape has none, and a bare
//! mesh is copied by its triangles ([`crate::mesh_copy`]). Bodies of many faces are saved by a job, which waits for the
//! kernel where the window never does.
//! The save of a file writes them into its cache; an add-on keeps the copy of a body it works on (the part a machining
//! works on), or of a plate built for it of a sketch.

use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use qymcad_doc::{AnyId, BodyRef, Refusal, RefusalCode, RefusalPlace, SideFile};
use qymcad_kernel_port::{BodyBlobs, BodyKey as KernelKey, KernelRefusal, NeverStop, Stop};
use qymcad_math::Fnv128;
use qymcad_ops::{
    Derive, DeriveAsk, DerivedAnswer, DerivedFacts, Keeps, LastOf, PlateAsk, ShapeCopy, ShapeDrawn, ShapeOf,
};
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_rebuild::{BodyKey, Derived, KernelHost, SaveTry, ShapeHeld, Sheetness, plate_operation};

use crate::facts::Facts;
use crate::filejobs::CacheWork;
use crate::mesh_copy::{MeshCopied, forget_unwritten, mesh_file};
use crate::view::SessionView;

/// Where the exact shapes are read from: the derived data that says where each shape is, the document's kernel, and
/// the shapes the bundle the document was opened from saved.
pub(crate) struct ShapesFrom<'a> {
    /// The derived data.
    pub(crate) derived: &'a Derived,
    /// The kernel.
    pub(crate) kernel: &'a KernelHost,
    /// The shapes of the bundle opened.
    pub(crate) opened: &'a BodyBlobs,
}

/// How the kernel is asked to save while a job may hold it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KernelAsk {
    /// Without waiting: a frame of the window, and the save of a file, which a kernel step that does not hear its stop
    /// would hold back.
    IfFree,
    /// Once it is free: a job nobody but its asker waits for.
    OnceFree,
}

/// What the kernel did with the shapes it was asked to save.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KernelSaved {
    /// Saved.
    Saved,
    /// Held by a job: it saved nothing.
    Busy,
    /// It refused to save.
    Refused,
}

/// The shapes found, and what the kernel did.
pub(crate) struct Shapes {
    /// The shapes, of the bodies the kernel saved and of the ones taken over from the bundle.
    pub(crate) blobs: BodyBlobs,
    /// What the kernel did.
    pub(crate) kernel: KernelSaved,
}

/// THE EXACT SHAPES of the bodies `asked`: a mesh and a body with no shape left out.
pub(crate) fn exact_shapes(from: &ShapesFrom<'_>, asked: impl IntoIterator<Item = BodyKey>, ask: KernelAsk) -> Shapes {
    let mut held: Vec<KernelKey> = Vec::new();
    let mut waiting: BTreeSet<KernelKey> = BTreeSet::new();
    for key in asked {
        let Some(body) = from.derived.body(key).filter(|body| body.sheet != Sheetness::Mesh) else { continue };
        let Ok(kernel) = key.kernel() else { continue };
        match body.shape {
            ShapeHeld::InKernel => held.push(kernel),
            ShapeHeld::BlobOnly => {
                let _new = waiting.insert(kernel);
            }
            ShapeHeld::None => {}
        }
    }
    // nothing held by the kernel asks nothing of it: a busy kernel does not stop shapes the bundle has
    qymcad_math::work::did(qymcad_math::work::WorkKind::ShapeSaved, held.len());
    let saved = match ask {
        _ if held.is_empty() => SaveTry::Saved(Ok(BodyBlobs::default())),
        KernelAsk::IfFree => from.kernel.save_bodies_if_free(&held),
        KernelAsk::OnceFree => SaveTry::Saved(from.kernel.with(|session| session.save_bodies(&held))),
    };
    let mut shapes = match saved {
        SaveTry::Saved(Ok(blobs)) => Shapes { blobs, kernel: KernelSaved::Saved },
        SaveTry::Saved(Err(_)) => Shapes { blobs: BodyBlobs::default(), kernel: KernelSaved::Refused },
        SaveTry::Busy => Shapes { blobs: BodyBlobs::default(), kernel: KernelSaved::Busy },
    };
    shapes.blobs.blobs.extend(from.opened.blobs.iter().filter(|blob| waiting.contains(&blob.body)).cloned());
    shapes
}

/// Bodies of so many faces together are saved by a job: the kernel writes a shape face by face, and 248 bodies of
/// 39 159 faces written on the thread of the window held it.
const HEAVY_FACES: usize = 1_000;
/// What tells the exact copies of a run of bodies apart from another value derived under its digest.
const EXACT_TAG: &str = "exact-copies";

/// The files of the exact copies of the bodies asked, and what the kernel did.
#[derive(Clone)]
struct ExactFiles {
    files: BTreeMap<KernelKey, SideFile>,
    kernel: KernelSaved,
}

impl ExactFiles {
    /// The files of `bodies`, their digests taken: a body with no shape has none.
    fn of(from: &ShapesFrom<'_>, bodies: &[BodyKey], ask: KernelAsk) -> ExactFiles {
        let Shapes { blobs, kernel } = exact_shapes(from, bodies.iter().copied(), ask);
        let files =
            blobs.blobs.into_iter().map(|blob| (blob.body, SideFile::new(Arc::clone(blob.shape.shared())))).collect();
        ExactFiles { files, kernel }
    }

    /// The file of `body`.
    fn file(&self, body: BodyKey) -> Option<SideFile> {
        body.kernel().ok().and_then(|kernel| self.files.get(&kernel)).cloned()
    }
}

/// Bodies whose exact copies a job is to write.
struct ExactWrite {
    from: CacheWork,
    bodies: Vec<BodyKey>,
}

impl Derive for ExactWrite {
    fn derive(&self, _stop: &dyn Stop) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        let CacheWork { derived, kernel, blobs } = &self.from;
        let from = ShapesFrom { derived, kernel, opened: blobs };
        let files = ExactFiles::of(&from, &self.bodies, KernelAsk::OnceFree);
        // a refusal is no copy: told as one it is let go and asked of the kernel again, kept as one it stood for good
        match files.kernel {
            KernelSaved::Saved => Ok(Arc::new(files)),
            KernelSaved::Busy => Err(CopyRefused::Busy.phrase()),
            KernelSaved::Refused => Err(CopyRefused::KernelRefused.phrase()),
        }
    }
}

/// What the exact copies of a run of bodies are kept by.
struct ExactKept {
    /// The key they are written under: every body with its recipe, so a body built again is another copy and one that
    /// stands is the one written.
    key: u128,
    /// The bodies whatever their recipes: the copies of one run are kept until it is built anew, whatever other run is
    /// asked for. Kept as the last of all, two heavy parts asked for in turn let each other's copies go for ever.
    of: u128,
}

impl ExactKept {
    /// What the copies of `bodies` as `facts` hold them are kept by.
    fn of(bodies: &[BodyKey], facts: &Facts) -> ExactKept {
        let (mut key, mut of) = (Fnv128::new(), Fnv128::new());
        key.bytes(EXACT_TAG.as_bytes());
        for body in bodies {
            for hash in [&mut key, &mut of] {
                hash.bytes(&body.node.raw().to_le_bytes());
                hash.bytes(&body.slot.index.to_le_bytes());
            }
            let recipe = facts.body_recipe(BodyRef::from(*body)).map_or(0, qymcad_math::Bits128::get);
            key.bytes(&recipe.to_le_bytes());
        }
        ExactKept { key: key.value(), of: of.value() }
    }
}

/// Why the copies of bodies and plates were not taken.
#[derive(Clone, Debug, PartialEq)]
pub enum CopyRefused {
    /// A body has no shape: it is not built, or its shape was lost.
    NoShape {
        /// The body.
        body: BodyRef,
    },
    /// The job writing the copy of a mesh ended with nothing: asked again, another writes it.
    NotWritten {
        /// The body.
        body: BodyRef,
    },
    /// The copy of a heavy body is being written, or one is being drawn, by a job: asked again, it is given once ready.
    Waiting,
    /// The kernel is busy with a job: the copy is taken again in a moment.
    Busy,
    /// The kernel did not save the shapes.
    KernelRefused,
    /// The sketch gives no plate, with why.
    NoPlate(Box<Refusal>),
}

impl Said for CopyRefused {
    fn phrase(&self) -> Phrase {
        match self {
            CopyRefused::NoShape { .. } => Phrase::new(key!("session-copy-no-shape")),
            CopyRefused::NotWritten { .. } => Phrase::new(key!("session-copy-not-written")),
            CopyRefused::Waiting => Phrase::new(key!("session-copy-waiting")),
            CopyRefused::Busy => Phrase::new(key!("session-copy-busy")),
            CopyRefused::KernelRefused => Phrase::new(key!("session-copy-kernel-refused")),
            CopyRefused::NoPlate(refusal) => refusal.phrase(),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            CopyRefused::NoShape { .. } | CopyRefused::KernelRefused => Tone::Refusal,
            CopyRefused::NotWritten { .. } => Tone::Error,
            CopyRefused::Waiting => Tone::Info,
            CopyRefused::Busy => Tone::Warning,
            CopyRefused::NoPlate(refusal) => refusal.tone(),
        }
    }
}

impl SessionView<'_> {
    /// THE COPIES OF THE SHAPES `asked` as the kernel saves them, in their order, of the latest derived data installed,
    /// what a person sees and picks: a body as the kernel of the document holds it ([`exact_shapes`]), a bare mesh by
    /// its triangles, a plate built by a kernel session of its own, which holds no body and takes no lock of the
    /// document.
    ///
    /// # Errors
    ///
    /// [`CopyRefused::Waiting`] while a job writes a heavy mesh, or exact bodies of many faces;
    /// [`CopyRefused::NotWritten`] when its writing ended with nothing;
    /// [`CopyRefused::Busy`] when the kernel is held; [`CopyRefused::KernelRefused`] when it did not save;
    /// [`CopyRefused::NoShape`] for the first body with no shape (not built, its shape lost);
    /// [`CopyRefused::NoPlate`] for a plate the sketch does not give.
    pub fn copy_shapes(&self, asked: &[ShapeOf]) -> Result<Vec<ShapeCopy>, CopyRefused> {
        let meshes = self.mesh_files(asked)?;
        let bodies: Vec<BodyKey> = asked
            .iter()
            .filter_map(|of| match of {
                ShapeOf::Body(body) => Some(BodyKey::from(*body)),
                ShapeOf::Plate(_) => None,
            })
            .collect();
        let exact = self.exact_files(&bodies)?;
        match exact.kernel {
            KernelSaved::Saved => {}
            KernelSaved::Busy => return Err(CopyRefused::Busy),
            KernelSaved::Refused => return Err(CopyRefused::KernelRefused),
        }
        let file = |of: &ShapeOf| match of {
            ShapeOf::Body(body) => exact.file(BodyKey::from(*body)).ok_or(CopyRefused::NoShape { body: *body }),
            ShapeOf::Plate(plate) => self.plate_bytes(*plate).map(SideFile::new),
        };
        let copy = |of: &ShapeOf, mesh: Option<SideFile>| {
            let file = mesh.map_or_else(|| file(of), Ok)?;
            Ok(ShapeCopy { of: *of, file })
        };
        asked.iter().zip(meshes).map(|(of, mesh)| copy(of, mesh)).collect()
    }

    /// THE EXACT COPIES OF `bodies`: of few faces saved at once by a kernel that is free, of [`HEAVY_FACES`] or more by
    /// a job, one for all of them, kept until one of these is built anew ([`ExactKept`]).
    ///
    /// # Errors
    ///
    /// [`CopyRefused::Waiting`] while the job writes them; [`CopyRefused::KernelRefused`] where the kernel refused them
    /// or the job ended with nothing, forgotten as it is told: asked again, another job writes them.
    fn exact_files(self, bodies: &[BodyKey]) -> Result<ExactFiles, CopyRefused> {
        let host = &self.session().host;
        let exact = |body: &BodyKey| self.derived().body(*body).filter(|held| held.sheet != Sheetness::Mesh);
        let face_count: usize = bodies.iter().filter_map(exact).map(|held| held.built.faces().len()).sum();
        if face_count < HEAVY_FACES {
            let from = ShapesFrom { derived: self.derived(), kernel: &host.kernel, opened: &host.blobs };
            return Ok(ExactFiles::of(&from, bodies, KernelAsk::IfFree));
        }
        let facts = self.facts();
        let ExactKept { key, of } = ExactKept::of(bodies, &facts);
        let keeps = Keeps::LastOf(LastOf { name: EXACT_TAG, of });
        let make = || -> Arc<dyn Derive> { Arc::new(ExactWrite { from: host.cache_work(), bodies: bodies.to_vec() }) };
        match facts.derived(&DeriveAsk { key, make: &make, keeps }) {
            DerivedAnswer::Ready(value) => {
                value.downcast_ref::<ExactFiles>().cloned().ok_or(CopyRefused::KernelRefused)
            }
            DerivedAnswer::Waiting => Err(CopyRefused::Waiting),
            DerivedAnswer::Refused(_) | DerivedAnswer::Unfinished => {
                facts.forget_failed(key);
                Err(CopyRefused::KernelRefused)
            }
        }
    }

    /// The files of the bare meshes among `asked`, each in the place of its shape; `None` for any other.
    ///
    /// # Errors
    ///
    /// [`CopyRefused::Waiting`] while one is written; [`CopyRefused::NoShape`] for the first of no file;
    /// [`CopyRefused::NotWritten`] for the first whose writing ended with nothing, every such loss forgotten as it is
    /// told: asked again, other jobs write them.
    fn mesh_files(self, asked: &[ShapeOf]) -> Result<Vec<Option<SideFile>>, CopyRefused> {
        let facts = self.facts();
        let mesh = |of: &ShapeOf| {
            let ShapeOf::Body(body) = of else { return None };
            let held = self.derived().body(BodyKey::from(*body)).filter(|held| held.sheet == Sheetness::Mesh)?;
            Some(MeshCopied { body: *body, built: &held.built })
        };
        let meshes: Vec<Option<MeshCopied<'_>>> = asked.iter().map(mesh).collect();
        // every one asked before the answer, so the heavy ones are written side by side
        let files: Vec<Option<Result<SideFile, CopyRefused>>> =
            meshes.iter().map(|mesh| mesh.map(|mesh| mesh_file(mesh, &facts))).collect();
        if files.iter().flatten().any(|file| matches!(file, Err(CopyRefused::Waiting))) {
            return Err(CopyRefused::Waiting);
        }
        let files: Result<Vec<Option<SideFile>>, CopyRefused> = files.into_iter().map(Option::transpose).collect();
        if let Err(CopyRefused::NotWritten { .. }) = &files {
            for mesh in meshes.into_iter().flatten() {
                forget_unwritten(mesh, &facts);
            }
        }
        files
    }

    /// WHETHER THE COPIES OF `bodies` ARE DRAWN, each as [`DerivedFacts::body_drawn`] gives it: a step that carries
    /// what was picked onto a copy about to be reads it so. One that is not drawn at all waits for nothing; a drawing
    /// whose job ended with nothing is let go here, once none is waited for, so the next asking draws it anew.
    ///
    /// # Errors
    ///
    /// [`CopyRefused::Waiting`] while one is being written or drawn.
    pub fn copies_drawn(&self, bodies: &[BodyRef]) -> Result<(), CopyRefused> {
        let facts = self.facts();
        // every one asked before the answer, so they are drawn side by side
        let drawn: Vec<ShapeDrawn> = bodies.iter().map(|body| facts.body_drawn(*body)).collect();
        if drawn.contains(&ShapeDrawn::Waiting) {
            return Err(CopyRefused::Waiting);
        }
        for (body, _) in bodies.iter().zip(drawn).filter(|(_, drawn)| *drawn == ShapeDrawn::Unfinished) {
            facts.forget_undrawn(*body);
        }
        Ok(())
    }

    /// The bytes of the plate `asked` ([`plate_operation`]).
    fn plate_bytes(self, asked: PlateAsk) -> Result<Arc<[u8]>, CopyRefused> {
        let refused = |refusal: Refusal| CopyRefused::NoPlate(Box::new(refusal));
        let of_kernel = |refusal: KernelRefusal| {
            let at = RefusalPlace::Record(AnyId::Sketch(asked.sketch));
            refused(Refusal { cause: RefusalCode::Kernel(refusal), at })
        };
        let op = plate_operation(self.state(), self.derived(), asked).map_err(refused)?;
        let mut kernel = self.session().side_kernel().session();
        let _landed = kernel.apply(&op, &NeverStop).map_err(of_kernel)?;
        let saved = kernel.save_bodies(&[op.body]).map_err(of_kernel)?;
        saved.blobs.first().map(|blob| Arc::from(blob.shape.bytes())).ok_or(CopyRefused::KernelRefused)
    }
}
