//! The exact shapes of bodies as the kernel saves them. The one job owned here: the shapes of the exact bodies asked,
//! saved by the kernel for those it holds - without waiting on it - and taken over from the bundle the document was
//! opened from for those not loaded since; a mesh, or a body with no shape, has none. The save of a file writes them
//! into its cache; an add-on keeps the copy of a body it works on (the part a machining works on).

use std::sync::Arc;

use qymcad_doc::BodyRef;
use qymcad_kernel_port::{BodyBlobs, BodyKey as KernelKey};
use qymcad_ops::BodyCopy;
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_rebuild::{BodyKey, Derived, KernelHost, SaveTry, ShapeHeld, Sheetness};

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

/// Why the copies of bodies were not taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyRefused {
    /// A body has no exact shape: it is not built, it is a mesh, or its shape was lost.
    NoShape {
        /// The body.
        body: BodyRef,
    },
    /// The kernel is busy with a job: the copy is taken again in a moment.
    Busy,
    /// The kernel did not save the shapes.
    KernelRefused,
}

impl Said for CopyRefused {
    fn phrase(&self) -> Phrase {
        match self {
            CopyRefused::NoShape { .. } => Phrase::new(key!("session-copy-no-shape")),
            CopyRefused::Busy => Phrase::new(key!("session-copy-busy")),
            CopyRefused::KernelRefused => Phrase::new(key!("session-copy-kernel-refused")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            CopyRefused::NoShape { .. } | CopyRefused::KernelRefused => Tone::Refusal,
            CopyRefused::Busy => Tone::Warning,
        }
    }
}

impl SessionView<'_> {
    /// THE COPIES OF `bodies` as the kernel saves them, in their order ([`exact_shapes`]), of the latest derived data
    /// installed: the bodies a person sees and picks.
    ///
    /// # Errors
    ///
    /// [`CopyRefused::Busy`] when the kernel is held; [`CopyRefused::KernelRefused`] when it did not save;
    /// [`CopyRefused::NoShape`] for the first body with no exact shape (not built, a mesh, its shape lost).
    pub fn copy_bodies(&self, bodies: &[BodyRef]) -> Result<Vec<BodyCopy>, CopyRefused> {
        let host = &self.session().host;
        let from = ShapesFrom { derived: self.derived(), kernel: &host.kernel, opened: &host.blobs };
        let shapes = exact_shapes(&from, bodies.iter().map(|body| BodyKey::from(*body)));
        match shapes.kernel {
            KernelSaved::Saved => {}
            KernelSaved::Busy => return Err(CopyRefused::Busy),
            KernelSaved::Refused => return Err(CopyRefused::KernelRefused),
        }
        bodies
            .iter()
            .map(|body| {
                let kernel = BodyKey::from(*body).kernel().ok();
                shapes
                    .blobs
                    .blobs
                    .iter()
                    .find(|blob| Some(blob.body) == kernel)
                    .map(|blob| BodyCopy { body: *body, bytes: Arc::from(blob.shape.bytes()) })
                    .ok_or(CopyRefused::NoShape { body: *body })
            })
            .collect()
    }
}
