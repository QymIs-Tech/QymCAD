//! THE STOP OF A CALL AS OCCT HEARS IT: the stop the door was given, held where it stands while the call runs, and the
//! function OCCT's progress asks it through from the threads of its pool. The one job owned here: a stop asked reaches
//! the steps OCCT takes inside a boolean.
#![expect(unsafe_code, reason = "the hook OCCT calls reads the stop through the pointer the context hands it")]

/// THE STOP OF A CALL AS OCCT HEARS IT: the stop the door was given, at a place that stands while the call runs, read
/// by [`stop_asked`] from the threads of OCCT's pool.
pub(crate) struct Hearing<'a> {
    /// The stop.
    pub(crate) stop: &'a dyn qymcad_kernel_port::Stop,
    /// The work of the call, counted by the C++ side.
    pub(crate) tally: crate::ffi::QymWorkTally,
}

impl Hearing<'_> {
    /// The work the call did, counted on this thread ([`qymcad_math::work`]): the bodies it copied whole.
    pub(crate) fn count_here(&self) {
        use core::sync::atomic::{AtomicU64, Ordering};
        use qymcad_math::work::{WorkKind, did};
        let counted = |count: &AtomicU64| usize::try_from(count.load(Ordering::Relaxed)).unwrap_or(usize::MAX);
        did(WorkKind::BodyCopied, counted(&self.tally.copies));
        did(WorkKind::BlendPairMet, counted(&self.tally.blend_pairs));
        did(WorkKind::BlendCurveWalked, counted(&self.tally.blend_curves));
        did(WorkKind::BlendFaceRead, counted(&self.tally.blend_faces));
        did(WorkKind::FaceMeshed, counted(&self.tally.faces_meshed));
        did(WorkKind::FaceIntegrated, counted(&self.tally.faces_integrated));
    }
}

/// Whether the stop `data` points at was asked: 1 asked, 0 not.
///
/// # Safety
///
/// `data` points at a [`Hearing`] that lives for the call, which is all OCCT calls this from.
pub(super) unsafe extern "C" fn stop_asked(data: *const core::ffi::c_void) -> u8 {
    // SAFETY: the hook is laid by `Context::hearing` with a `Hearing` the caller keeps alive for the call
    let hearing = unsafe { &*data.cast::<Hearing<'_>>() };
    u8::from(hearing.stop.asked())
}
