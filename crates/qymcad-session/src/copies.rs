//! The exact shapes of bodies, and of plates cut by sketches, as the kernel saves them. The one job owned here: the
//! shapes of the exact bodies asked, saved by the kernel for those it holds - without waiting on it - and taken over
//! from the bundle the document was opened from for those not loaded since; a body with no shape has none, and a bare
//! mesh is copied by its triangles ([`crate::mesh_copy`]).
//! The save of a file writes them into its cache; an add-on keeps the copy of a body it works on (the part a machining
//! works on), or of a plate built for it of a sketch.

use std::sync::Arc;

use qymcad_doc::{AnyId, BodyRef, Refusal, RefusalCode, RefusalPlace};
use qymcad_kernel_port::{BodyBlobs, BodyKey as KernelKey, KernelRefusal, NeverStop};
use qymcad_ops::{PlateAsk, ShapeCopy, ShapeOf};
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_rebuild::{BodyKey, Derived, KernelHost, SaveTry, ShapeHeld, Sheetness, plate_operation};

use crate::mesh_copy::mesh_bytes;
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
pub(crate) fn exact_shapes(from: &ShapesFrom<'_>, asked: impl IntoIterator<Item = BodyKey>) -> Shapes {
    let mut held: Vec<KernelKey> = Vec::new();
    let mut waiting: Vec<KernelKey> = Vec::new();
    for key in asked {
        let Some(body) = from.derived.body(key).filter(|body| body.sheet != Sheetness::Mesh) else { continue };
        let Ok(kernel) = key.kernel() else { continue };
        match body.shape {
            ShapeHeld::InKernel => held.push(kernel),
            ShapeHeld::BlobOnly => waiting.push(kernel),
            ShapeHeld::None => {}
        }
    }
    // nothing held by the kernel asks nothing of it: a busy kernel does not stop shapes the bundle has
    qymcad_math::work::did(qymcad_math::work::WorkKind::ShapeSaved, held.len());
    let saved =
        if held.is_empty() { SaveTry::Saved(Ok(BodyBlobs::default())) } else { from.kernel.save_bodies_if_free(&held) };
    let mut shapes = match saved {
        SaveTry::Saved(Ok(blobs)) => Shapes { blobs, kernel: KernelSaved::Saved },
        SaveTry::Saved(Err(_)) => Shapes { blobs: BodyBlobs::default(), kernel: KernelSaved::Refused },
        SaveTry::Busy => Shapes { blobs: BodyBlobs::default(), kernel: KernelSaved::Busy },
    };
    shapes.blobs.blobs.extend(from.opened.blobs.iter().filter(|blob| waiting.contains(&blob.body)).cloned());
    shapes
}

/// Why the copies of bodies and plates were not taken.
#[derive(Clone, Debug, PartialEq)]
pub enum CopyRefused {
    /// A body has no shape: it is not built, or its shape was lost.
    NoShape {
        /// The body.
        body: BodyRef,
    },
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
            CopyRefused::Busy => Phrase::new(key!("session-copy-busy")),
            CopyRefused::KernelRefused => Phrase::new(key!("session-copy-kernel-refused")),
            CopyRefused::NoPlate(refusal) => refusal.phrase(),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            CopyRefused::NoShape { .. } | CopyRefused::KernelRefused => Tone::Refusal,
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
    /// [`CopyRefused::Busy`] when the kernel is held; [`CopyRefused::KernelRefused`] when it did not save;
    /// [`CopyRefused::NoShape`] for the first body with no shape (not built, its shape lost);
    /// [`CopyRefused::NoPlate`] for a plate the sketch does not give.
    pub fn copy_shapes(&self, asked: &[ShapeOf]) -> Result<Vec<ShapeCopy>, CopyRefused> {
        let host = &self.session().host;
        let from = ShapesFrom { derived: self.derived(), kernel: &host.kernel, opened: &host.blobs };
        let bodies = asked.iter().filter_map(|of| match of {
            ShapeOf::Body(body) => Some(BodyKey::from(*body)),
            ShapeOf::Plate(_) => None,
        });
        let shapes = exact_shapes(&from, bodies);
        match shapes.kernel {
            KernelSaved::Saved => {}
            KernelSaved::Busy => return Err(CopyRefused::Busy),
            KernelSaved::Refused => return Err(CopyRefused::KernelRefused),
        }
        let mesh = |body: BodyRef| {
            let held = self.derived().body(BodyKey::from(body)).filter(|held| held.sheet == Sheetness::Mesh);
            held.map(|held| held.built.mesh())
        };
        let bytes = |of: &ShapeOf| match of {
            ShapeOf::Body(body) => {
                if let Some(mesh) = mesh(*body) {
                    return mesh_bytes(mesh).ok_or(CopyRefused::NoShape { body: *body });
                }
                let kernel = BodyKey::from(*body).kernel().ok();
                let blob = shapes.blobs.blobs.iter().find(|blob| Some(blob.body) == kernel);
                blob.map(|blob| Arc::from(blob.shape.bytes())).ok_or(CopyRefused::NoShape { body: *body })
            }
            ShapeOf::Plate(plate) => self.plate_bytes(*plate),
        };
        asked.iter().map(|of| Ok(ShapeCopy { of: *of, bytes: bytes(of)? })).collect()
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
