//! THE ONE DOOR TO C++: the only `extern "C"` block of the program and the typed records it speaks in. Every entry of
//! the C++ side (`cpp/*.cpp`, declared in `cpp/ffi.hpp`) is declared here, private to the crate, and is called only
//! by the one safe wrapper module of its family in `crate::bridge`; nothing else in the crate holds a raw pointer of
//! the bridge.
//!
//! The contract every entry keeps, on both sides (`docs/FFI.md` has the tables):
//!
//! - Every entry returns a [`QymStatus`]: [`QymReason::Ok`] and every output written, or the typed reason (one code
//!   per [`qymcad_kernel_port::RefusalReason`] variant), its facts and the kernel's own words, and no output written.
//!   An entry never returns `Ok` with a null shape or result object, and never lets an exception cross the ABI.
//! - Every pointer is checked before use: a null context, request or output is a `KernelFault`; a null shape in a
//!   request is `BodyNotHeld` naming the input; a list of one or more items with a null pointer is a `KernelFault`.
//! - A shape handed as `*const` is never changed; a shape handed as `*mut` belongs to the caller and is not landed.
//! - What an entry hands out (a [`QymShape`], [`QymRows`], `QymMesh`, `QymEdges`, `QymNamingFacts`, `QymImport`) is
//!   owned by the caller and freed by the free entry of its kind, exactly once.
//! - Text crosses only as length-prefixed UTF-8 ([`QymStr`], [`QymDetail`]); a choice only as a [`Code`] or a
//!   `#[repr(C, u32)]` request enum; a name of the document only as a [`QymName`].
//!
//! Every record carries compile-time checks of its size, alignment and field offsets (`layout!`), and
//! `cpp/ffi_records.hpp`, `cpp/ffi_asks.hpp`, `cpp/ffi_recognised.hpp` and `cpp/ffi_answers.hpp` carry the same numbers
//! as `static_assert`s, so a record changed on one side only does not build. The bridge builds for 64-bit targets only,
//! checked below.

#![expect(
    unsafe_code,
    reason = "the declarations of the C++ entries, and the reading of the slices and of the facts union the C++ side \
              writes, are the unsafe core every safe wrapper of `crate::bridge` stands on"
)]

/// The size, alignment and field offsets of a record, checked when the crate compiles: an array of the size a
/// record is meant to have is assigned an array of the size it has, so a record that drifted from its C++ twin is a
/// type error.
macro_rules! layout {
    ($record:ty, size $size:literal, align $align:literal $(, $field:ident @ $offset:literal)* $(,)?) => {
        const _: [(); $size] = [(); ::core::mem::size_of::<$record>()];
        const _: [(); $align] = [(); ::core::mem::align_of::<$record>()];
        $(const _: [(); $offset] = [(); ::core::mem::offset_of!($record, $field)];)*
    };
}

/// A code enum with its numbers and its [`CodeOf`] conversion, so the numbers are written once.
macro_rules! codes {
    ($(#[$doc:meta])* $name:ident { $($(#[$variant_doc:meta])* $variant:ident = $value:literal,)+ }) => {
        $(#[$doc])*
        #[repr(u32)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub(crate) enum $name {
            $($(#[$variant_doc])* $variant = $value,)+
        }

        impl $crate::ffi::CodeOf for $name {
            fn code(self) -> u32 {
                match self {
                    $($name::$variant => $value,)+
                }
            }

            fn from_code(raw: u32) -> Option<$name> {
                match raw {
                    $($value => Some($name::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

/// One union member of [`QymStatus::facts`] read as the record of its reason.
macro_rules! facts_of {
    ($($(#[$doc:meta])* $member:ident: $record:ty;)+) => {
        impl QymStatus {
            $(
                $(#[$doc])*
                pub(crate) fn $member(&self) -> $record {
                    // SAFETY: every member of `QymReasonFacts` is a record of `u32` codes, `u32` counts and `f64`
                    // values, valid for every bit pattern, and the C++ side value-initialises the whole status
                    // (every byte zero) before it assigns the fields of one member, so every byte read is
                    // initialised whichever member this is.
                    unsafe { self.facts.$member }
                }
            )+
        }
    };
}

mod answers;
mod asks;
mod base;
mod codes;
mod facts;
mod profile;
mod questions;
mod recognised;
mod wire;

pub(crate) use answers::{
    QymAbsorbedRow, QymEdgeFacesRow, QymEdgeMiddleRow, QymEdgeOnFaceRow, QymEdgeRow, QymEdges, QymEdgesView,
    QymEndFaceRow, QymExportNodeRow, QymFacePlaceRow, QymFaceSplitRow, QymHealOut, QymImport, QymImportNodeRow,
    QymImportView, QymMesh, QymMeshFace, QymMeshView, QymNamingFacts, QymNamingFactsView, QymPieceSideRow,
    QymPieceSidesAsk, QymReadAsk, QymReadFaceColourRow, QymRelabel, QymRelabelAsk, QymRelabelOut, QymRow,
    QymSameSurfaceRow, QymUnshareOut, QymWriteAsk, QymWriteFaceColourRow,
};
pub(crate) use asks::{
    QymAloneAsk, QymAloneTry, QymBlendLimit, QymBlendLimitAsk, QymBooleanAsk, QymBytesAsk, QymChamferAsk,
    QymChamferSize, QymDraftAsk, QymEdgeChamferRow, QymEdgeRadii, QymEdgeRadiusRow, QymFaceSetAsk, QymFilletAsk,
    QymFilletRadius, QymFromMeshAsk, QymHelicalAsk, QymHelixPitch, QymHelixRun, QymLegAndAngle, QymMirrorAsk,
    QymMoveAsk, QymOffsetAsk, QymPatchAsk, QymPatternAsk, QymPlaneAsk, QymPlateJoin, QymPushAsk, QymRadiusAlong,
    QymRadiusAt, QymReferenceFace, QymReleasedAsk, QymReleasedRow, QymReplaceAsk, QymScaleAsk, QymShellAsk,
    QymSliverAsk, QymStitchAsk, QymTakeSolidAsk, QymTessellateAsk, QymThickenAsk, QymTrimAsk, QymTwoLegs,
    QymVertexRadii,
};
pub(crate) use base::{
    QYM_DETAIL_TEXT, QymAxis, QymContext, QymDetail, QymFrame3, QymLabel, QymName, QymOptIndex, QymOptRgb, QymOptShape,
    QymOptStr, QymOptVec3, QymPlacement, QymPlane, QymPoint3, QymProcessInit, QymRgb, QymRows, QymRowsView, QymShape,
    QymSlice, QymStatus, QymStopHook, QymStr, QymTolerances, QymTriangle, QymVec3, QymVersionOut,
};
pub(crate) use codes::{
    QymBlendCame, QymBlendCorners, QymBodyKind, QymBoxMethod, QymBoxState, QymChainReach, QymClosure, QymContinuity,
    QymCrossing, QymCurveShape, QymEdgeFault, QymEdgeScope, QymElement, QymFilletSection, QymFormat, QymHand, QymHas,
    QymHelixKind, QymHelixStage, QymImageNames, QymInput, QymJoining, QymJunction, QymLabelKind, QymLabelSource,
    QymLengthUnit, QymLoftResult, QymLoftWalls, QymMark, QymMeasure, QymMirrorKeeps, QymNamed, QymOffsetCause,
    QymOnFace, QymOverflow, QymParallel, QymPartial, QymPathFault, QymPrecision, QymPushStage, QymRadiusTransition,
    QymReason, QymRecogniseStage, QymRoomTag, QymRoundness, QymRowKind, QymSharing, QymShellSide, QymShellStage,
    QymSide, QymSizeName, QymSurfaceKind, QymUpToWay, QymValidity, QymWay,
};
pub(crate) use facts::{
    QymAngleFacts, QymAngleOpenFacts, QymAngleSpreadFacts, QymBeyondFacts, QymBoundaryFacts, QymCeilingFacts,
    QymFaceFacts, QymFilletTooBigFacts, QymFreeFacts, QymHelixStageFacts, QymInputFacts, QymLegFacts, QymLostFacts,
    QymNamedFacts, QymOverRoundFacts, QymPathFaultFacts, QymPieceCountFacts, QymPushStageFacts, QymRadiusFacts,
    QymReasonFacts, QymRecessFacts, QymRecogniseStageFacts, QymScopeFacts, QymSectionFacts, QymSectionsFacts,
    QymShellStageFacts, QymShellsFacts, QymSizeAgainstFacts, QymSizeFacts, QymSolidMissingFacts, QymStartsFacts,
    QymVolumeFacts, QymWireVersionFacts,
};
pub(crate) use profile::{
    QymBlockSize, QymConeSize, QymCylinderSize, QymEdgeShape, QymEdgesPath, QymHoleAsk, QymHoleDepth, QymHoleTool,
    QymLoftAsk, QymPlacedWire, QymPrimitiveAsk, QymPrimitiveShape, QymPrismAsk, QymPrismReach, QymProfiles, QymRecess,
    QymRecessSize, QymRevolveAsk, QymSpanReach, QymSplineRecord, QymSweepAsk, QymSweepPath, QymThroughAllReach,
    QymToolEnds, QymTorusSize, QymUpToFaceReach, QymUpToPlaneReach, QymWire, QymWireEdge, QymWireLoop,
};
pub(crate) use questions::{
    QymBlendChainAsk, QymBlendKeptAsk, QymBlendRibbonAsk, QymBoundsAsk, QymBoundsOut, QymClashAsk, QymCurvatureRow,
    QymEdgeCurvatureAsk, QymFaceAsk, QymFaceAxisOut, QymFaceRow, QymFullRoundAsk, QymFullRoundOut, QymInterferenceOut,
    QymKindOut, QymLegRow, QymMarksOut, QymMinRoundOut, QymNamesAsk, QymNamesHeldOut, QymPairAsk, QymPlacedShape,
    QymRibbonRow, QymRoomOut, QymShareOut, QymSolidRow, QymToleranceOut, QymValidityOut, QymVolumeAsk, QymVolumeOut,
};
pub(crate) use recognised::{
    QymAngleSpan, QymCircle, QymCoilFace, QymCone, QymCylinder, QymEdgeUse, QymEllipse, QymFaceBuilt, QymFaceTriedRow,
    QymFacing, QymFreeFace, QymHelixFace, QymHold, QymLengthSpan, QymParamSpan, QymRecCurve, QymRecEdge, QymRecEnds,
    QymRecFace, QymRecLoop, QymRecMeshFace, QymRecSide, QymRecSurface, QymRecSurfaceFace, QymRecognisedAsk,
    QymRecognisedOut, QymRoundHelixFace, QymRunWay, QymScrew, QymSphere, QymSplineFace, QymSplineFrame, QymTorus,
    QymTriangle3,
};
pub(crate) use wire::{Code, CodeOf};

// The bridge is laid out for 64-bit targets only: every offset above counts 8-byte pointers and `usize`s.
const _: [(); 8] = [(); size_of::<usize>()];
layout!(Code<QymReason>, size 4, align 4);

impl<T> QymSlice<T> {
    /// A list borrowing `items` for the length of one call.
    pub(crate) fn of(items: &[T]) -> QymSlice<T> {
        QymSlice { ptr: items.as_ptr(), len: items.len() }
    }

    /// The items of a list the C++ side wrote into a view; `None` when it holds items behind a null pointer or a
    /// pointer not aligned for `T` (a fault of the C++ side).
    ///
    /// # Safety
    ///
    /// `self` was written by the C++ side into a view of a result object that stays alive and unchanged for `'a`,
    /// and holds `len` initialised records of `T` from `ptr`.
    pub(crate) unsafe fn read<'a>(self) -> Option<&'a [T]> {
        if self.len == 0 {
            return Some(&[]);
        }
        if self.ptr.is_null() || !self.ptr.is_aligned() {
            return None;
        }
        // SAFETY: not null and aligned (checked above); `len` initialised records alive for `'a` (the caller's
        // promise).
        Some(unsafe { core::slice::from_raw_parts(self.ptr, self.len) })
    }
}

impl QymStr {
    /// Text borrowed for the length of one call.
    pub(crate) fn of(text: &str) -> QymStr {
        QymStr { ptr: text.as_ptr(), len: text.len() }
    }

    /// The bytes of text the C++ side wrote into a view, to be checked as UTF-8 by the caller; `None` when it holds
    /// bytes behind a null pointer.
    ///
    /// # Safety
    ///
    /// `self` was written by the C++ side into a view of a result object that stays alive and unchanged for `'a`,
    /// and holds `len` initialised bytes from `ptr`.
    pub(crate) unsafe fn bytes<'a>(self) -> Option<&'a [u8]> {
        if self.len == 0 {
            return Some(&[]);
        }
        if self.ptr.is_null() {
            return None;
        }
        // SAFETY: not null (checked above); `len` initialised bytes alive for `'a` (the caller's promise).
        Some(unsafe { core::slice::from_raw_parts(self.ptr, self.len) })
    }
}

impl QymDetail {
    /// The bytes written, at most the whole buffer however long the C++ side said it was.
    pub(crate) fn bytes(&self) -> &[u8] {
        let len = usize::try_from(self.len).unwrap_or(QYM_DETAIL_TEXT);
        self.text.get(..len).unwrap_or(&self.text)
    }
}

facts_of! {
    /// The facts of `BodyNotHeld`.
    body_not_held: QymInputFacts;
    /// The facts of `NotAboveZero`.
    not_above_zero: QymSizeFacts;
    /// The facts of `NothingNamed`.
    nothing_named: QymNamedFacts;
    /// The facts of `EdgesNotFound`.
    edges_not_found: QymLostFacts;
    /// The facts of `FacesNotFound`.
    faces_not_found: QymLostFacts;
    /// The facts of `FilletRadiusTooBig`.
    fillet_radius_too_big: QymFilletTooBigFacts;
    /// The facts of `FilletEdgesOneByOne`.
    fillet_edges_one_by_one: QymRadiusFacts;
    /// The facts of `ChamferTooBig`.
    chamfer_too_big: QymLegFacts;
    /// The facts of `BlendNotBuilt`.
    blend_not_built: QymScopeFacts;
    /// The facts of `BlendPastBody`.
    blend_past_body: QymBeyondFacts;
    /// The facts of `ToleranceOverCeiling`.
    tolerance_over_ceiling: QymCeilingFacts;
    /// The facts of `ChamferReferenceApart`.
    chamfer_reference_apart: QymFaceFacts;
    /// The facts of `ChamferAngleOpen`.
    chamfer_angle_open: QymAngleOpenFacts;
    /// The facts of `BlendStopAngleVaries`.
    blend_stop_angle_varies: QymAngleSpreadFacts;
    /// The facts of `BlendVolumeWrong`.
    blend_volume_wrong: QymVolumeFacts;
    /// The facts of `ShellThicknessOverRound`.
    shell_thickness_over_round: QymOverRoundFacts;
    /// The facts of `ShellOfMultiShellBody`.
    shell_of_multi_shell_body: QymShellsFacts;
    /// The facts of `ShellNotBuilt`.
    shell_not_built: QymShellStageFacts;
    /// The facts of `DraftFailed`.
    draft_failed: QymAngleFacts;
    /// The facts of `DraftFaceCannotTilt`.
    draft_face_cannot_tilt: QymAngleFacts;
    /// The facts of `PushNotBuilt`.
    push_not_built: QymPushStageFacts;
    /// The facts of `SplitPieceCount`.
    split_piece_count: QymPieceCountFacts;
    /// The facts of `SolidMissing`.
    solid_missing: QymSolidMissingFacts;
    /// The facts of `OffsetPastRadius`.
    offset_past_radius: QymRadiusFacts;
    /// The facts of `SurfaceDoesNotClose`.
    surface_does_not_close: QymFreeFacts;
    /// The facts of `PatchBoundaryOpen`.
    patch_boundary_open: QymBoundaryFacts;
    /// The facts of `HelixNotBuilt`.
    helix_not_built: QymHelixStageFacts;
    /// The facts of `TooManyStarts`.
    too_many_starts: QymStartsFacts;
    /// The facts of `RecessNotWider`.
    recess_not_wider: QymRecessFacts;
    /// The facts of `WireVersion`.
    wire_version: QymWireVersionFacts;
    /// The facts of `LoftNeedsTwoSections`.
    loft_needs_two_sections: QymSectionsFacts;
    /// The facts of `SectionNotClosed`.
    section_not_closed: QymSectionFacts;
    /// The facts of `PathBroken`.
    path_broken: QymPathFaultFacts;
    /// The facts of `NothingRemoved`.
    nothing_removed: QymVolumeFacts;
    /// The facts of `NothingAdded`.
    nothing_added: QymVolumeFacts;
    /// The facts of `MeshNotRecognised`.
    mesh_not_recognised: QymRecogniseStageFacts;
    /// The facts of `HoleWiderThanFace`.
    hole_wider_than_face: QymSizeAgainstFacts;
    /// The facts of `AugerOuterNotAboveShaft`.
    auger_outer_not_above_shaft: QymSizeAgainstFacts;
    /// The facts of `ThreadNotOfFace`.
    thread_not_of_face: QymSizeAgainstFacts;
}

unsafe extern "C" {
    // --- signals.cpp: the process -----------------------------------------------------------------------------------

    /// Set the process up once: OCCT's signal handlers chained before the program's own for the faults OCCT turns
    /// into exceptions (`SIGSEGV`, `SIGBUS`, `SIGFPE`, `SIGILL`), never touching `SIGTERM` or `SIGINT`, and the pool
    /// of OCCT sized. A later call changes nothing and returns `Ok`.
    pub(crate) fn qym_process_init(init: *const QymProcessInit) -> QymStatus;

    /// The heaps of the C library bounded for the whole process; to be called before any thread of the program starts.
    pub(crate) fn qym_process_heaps() -> QymStatus;

    /// The version of OCCT the bridge was built against.
    pub(crate) fn qym_occt_version(out: *mut QymVersionOut) -> QymStatus;

    /// OCCT's pool sized to `threads` (all the cores but one for 0) when it stands at another size and no other thread
    /// computes on it; a pool in use keeps its size.
    pub(crate) fn qym_pool_fit(threads: u32) -> QymStatus;

    /// How many threads OCCT's pool stands at, the calling one counted.
    pub(crate) fn qym_pool_threads(out: *mut u32) -> QymStatus;

    // --- handles.cpp: shapes and rows -------------------------------------------------------------------------------

    /// Free a shape an entry handed out. Freeing a shape twice, or one another result owns (an import's solid), is
    /// undefined; the safe wrapper owns each pointer once.
    pub(crate) fn qym_shape_free(shape: *mut QymShape) -> QymStatus;

    /// A shape of its own: a copy with its surfaces and curves (`BRepBuilderAPI_Copy`) and every label carried, for
    /// work that may write into what it is given.
    pub(crate) fn qym_shape_copy(cx: *const QymContext, shape: *const QymShape, out: *mut *mut QymShape) -> QymStatus;

    /// What a row list holds.
    pub(crate) fn qym_rows_view(rows: *const QymRows, view: *mut QymRowsView) -> QymStatus;

    /// Free a row list.
    pub(crate) fn qym_rows_free(rows: *mut QymRows) -> QymStatus;

    // --- questions.cpp: questions on held shapes, always on copies where an algorithm may write -----------------

    /// Solid, sheet or empty, and the counts of solids, shells and faces.
    pub(crate) fn qym_ask_kind(cx: *const QymContext, shape: *const QymShape, out: *mut QymKindOut) -> QymStatus;

    /// The largest tolerance of the shape's vertices, edges and faces.
    pub(crate) fn qym_ask_tolerance(
        cx: *const QymContext,
        shape: *const QymShape,
        out: *mut QymToleranceOut,
    ) -> QymStatus;

    /// The volume, exact or rough, remembered on the shape once counted.
    pub(crate) fn qym_ask_volume(cx: *const QymContext, ask: *const QymVolumeAsk, out: *mut QymVolumeOut) -> QymStatus;

    /// Whether the shape is a sound solid, remembered on the shape once checked.
    pub(crate) fn qym_ask_validity(
        cx: *const QymContext,
        shape: *const QymShape,
        out: *mut QymValidityOut,
    ) -> QymStatus;

    /// What the shape holds of what was learnt of it.
    pub(crate) fn qym_ask_marks(cx: *const QymContext, shape: *const QymShape, out: *mut QymMarksOut) -> QymStatus;

    /// The box of the shape, by the method asked.
    pub(crate) fn qym_ask_bounds(cx: *const QymContext, ask: *const QymBoundsAsk, out: *mut QymBoundsOut) -> QymStatus;

    /// The exact box of the shape told, as an exact box asked of it before gave it.
    pub(crate) fn qym_keep_exact_box(
        cx: *const QymContext,
        shape: *const QymShape,
        bounds: *const QymBoundsOut,
    ) -> QymStatus;

    /// The solids: rows of [`QymSolidRow`] in the order of the shape.
    pub(crate) fn qym_ask_solids(cx: *const QymContext, shape: *const QymShape, rows: *mut *mut QymRows) -> QymStatus;

    /// The faces: rows of [`QymFaceRow`] in the order of the shape.
    pub(crate) fn qym_ask_faces(cx: *const QymContext, shape: *const QymShape, rows: *mut *mut QymRows) -> QymStatus;

    /// The axis of a round face.
    pub(crate) fn qym_ask_face_axis(
        cx: *const QymContext,
        ask: *const QymFaceAsk,
        out: *mut QymFaceAxisOut,
    ) -> QymStatus;

    /// The edges bounding a face: rows of [`QymLabel`], every one of them, however many.
    pub(crate) fn qym_ask_face_edges(
        cx: *const QymContext,
        ask: *const QymFaceAsk,
        rows: *mut *mut QymRows,
    ) -> QymStatus;

    /// The edges a blend of the edges asked takes, along their tangent chain or not: rows of [`QymLabel`], each once.
    pub(crate) fn qym_ask_blend_chain(
        cx: *const QymContext,
        ask: *const QymBlendChainAsk,
        rows: *mut *mut QymRows,
    ) -> QymStatus;

    /// The curvature of the two faces of an edge across it: rows of [`QymCurvatureRow`] at the stations asked, the ones
    /// where both faces have their curvature defined.
    pub(crate) fn qym_ask_edge_curvature(
        cx: *const QymContext,
        ask: *const QymEdgeCurvatureAsk,
        rows: *mut *mut QymRows,
    ) -> QymStatus;

    /// The full round of the face whose edges are asked: the radius inscribed in it and its two flat sides running the
    /// same way, and the two edges it shares with them.
    pub(crate) fn qym_ask_full_round(
        cx: *const QymContext,
        ask: *const QymFullRoundAsk,
        out: *mut QymFullRoundOut,
    ) -> QymStatus;

    /// The section of the ball of the radius asked rolling along an edge between its two faces: rows of
    /// [`QymRibbonRow`] at the stations asked; none for an edge with no two faces of its own.
    pub(crate) fn qym_ask_blend_ribbon(
        cx: *const QymContext,
        ask: *const QymBlendRibbonAsk,
        rows: *mut *mut QymRows,
    ) -> QymStatus;

    /// The face the first leg of each edge of an asymmetric chamfer lies on: rows of [`QymLegRow`], one an edge
    /// bevelled by two legs or a leg and an angle, read as the build of the chamfer reads it.
    pub(crate) fn qym_ask_chamfer_legs(
        cx: *const QymContext,
        ask: *const QymChamferAsk,
        rows: *mut *mut QymRows,
    ) -> QymStatus;

    /// The smallest radius of curvature toward the side a wall of `offset` goes (below nought inward) of any face of
    /// the shape - a convex rounding for a wall inward, a concave one outward - none when no face bends that way.
    pub(crate) fn qym_ask_min_round(
        cx: *const QymContext,
        shape: *const QymShape,
        offset: f64,
        out: *mut QymMinRoundOut,
    ) -> QymStatus;

    /// The volume two placed shapes share, on copies (never `SetNonDestructive`).
    pub(crate) fn qym_ask_interference(
        cx: *const QymContext,
        ask: *const QymClashAsk,
        out: *mut QymInterferenceOut,
    ) -> QymStatus;

    /// Which names the shape carries among its faces or edges: how many it holds under a name, and rows of the
    /// [`QymName`]s asked that it does not carry.
    pub(crate) fn qym_ask_names_held(
        cx: *const QymContext,
        ask: *const QymNamesAsk,
        out: *mut QymNamesHeldOut,
        missing: *mut *mut QymRows,
    ) -> QymStatus;

    /// Whether two shapes share a sub-shape, so the session keeps them on one thread.
    pub(crate) fn qym_ask_shares(cx: *const QymContext, ask: *const QymPairAsk, out: *mut QymShareOut) -> QymStatus;

    // --- build.cpp: tools from profiles and numbers --------------------------------------------------------------

    /// The tool of a prism.
    pub(crate) fn qym_build_prism(cx: *const QymContext, ask: *const QymPrismAsk, out: *mut *mut QymShape)
    -> QymStatus;

    /// The tool of a revolve.
    pub(crate) fn qym_build_revolve(
        cx: *const QymContext,
        ask: *const QymRevolveAsk,
        out: *mut *mut QymShape,
    ) -> QymStatus;

    /// The tool of a sweep.
    pub(crate) fn qym_build_sweep(cx: *const QymContext, ask: *const QymSweepAsk, out: *mut *mut QymShape)
    -> QymStatus;

    /// A loft: a solid tool or a sheet.
    pub(crate) fn qym_build_loft(cx: *const QymContext, ask: *const QymLoftAsk, out: *mut *mut QymShape) -> QymStatus;

    /// A primitive placed in the world.
    pub(crate) fn qym_build_primitive(
        cx: *const QymContext,
        ask: *const QymPrimitiveAsk,
        out: *mut *mut QymShape,
    ) -> QymStatus;

    /// The drill of every site of a hole fused into one tool.
    pub(crate) fn qym_build_hole_tool(
        cx: *const QymContext,
        ask: *const QymHoleAsk,
        out: *mut *mut QymShape,
    ) -> QymStatus;

    // --- boolean.cpp: whole shapes combined, copied, placed, split ------------------------------------------------

    /// A boolean of two shapes.
    pub(crate) fn qym_build_boolean(
        cx: *const QymContext,
        ask: *const QymBooleanAsk,
        out: *mut *mut QymShape,
    ) -> QymStatus;

    /// Copies placed and united by one fuse.
    pub(crate) fn qym_build_pattern(
        cx: *const QymContext,
        ask: *const QymPatternAsk,
        out: *mut *mut QymShape,
    ) -> QymStatus;

    /// A mirror about a plane.
    pub(crate) fn qym_build_mirror(
        cx: *const QymContext,
        ask: *const QymMirrorAsk,
        out: *mut *mut QymShape,
    ) -> QymStatus;

    /// A rigid move.
    pub(crate) fn qym_build_move(cx: *const QymContext, ask: *const QymMoveAsk, out: *mut *mut QymShape) -> QymStatus;

    /// A scale about the origin.
    pub(crate) fn qym_build_scale(cx: *const QymContext, ask: *const QymScaleAsk, out: *mut *mut QymShape)
    -> QymStatus;

    /// A shape split by a plane into one shape of several solids, ordered back to front along the plane's normal;
    /// the section faces labelled `CutSection` `index 0`.
    pub(crate) fn qym_build_split_body(
        cx: *const QymContext,
        ask: *const QymPlaneAsk,
        out: *mut *mut QymShape,
    ) -> QymStatus;

    /// One solid of several as a shape of its own, labels kept.
    pub(crate) fn qym_build_take_solid(
        cx: *const QymContext,
        ask: *const QymTakeSolidAsk,
        out: *mut *mut QymShape,
    ) -> QymStatus;

    // --- blend.cpp, blend_limit.cpp: fillets and chamfers ---------------------------------------------------------

    /// Edges rounded.
    pub(crate) fn qym_build_fillet(
        cx: *const QymContext,
        ask: *const QymFilletAsk,
        out: *mut *mut QymShape,
        faults: *mut Code<QymEdgeFault>,
    ) -> QymStatus;

    /// Edges bevelled.
    pub(crate) fn qym_build_chamfer(
        cx: *const QymContext,
        ask: *const QymChamferAsk,
        out: *mut *mut QymShape,
        faults: *mut Code<QymEdgeFault>,
    ) -> QymStatus;

    /// What the faces beside each edge asked hold of a rounding, one record an edge in the order of the ask.
    pub(crate) fn qym_blend_room(
        cx: *const QymContext,
        ask: *const QymBlendLimitAsk,
        rooms: *mut QymRoomOut,
    ) -> QymStatus;

    /// The exact construction of a blend refused at its size.
    pub(crate) fn qym_build_blend_limit(
        cx: *const QymContext,
        ask: *const QymBlendLimitAsk,
        out: *mut *mut QymShape,
    ) -> QymStatus;

    /// Edges rounded alone, whether each took; `took` holds one place a try.
    pub(crate) fn qym_fillet_alone(cx: *const QymContext, ask: *const QymAloneAsk, took: *mut u32) -> QymStatus;

    /// Whether the result `made` of a blend of `source` stands within it by `reach` and the size of the body.
    pub(crate) fn qym_blend_kept_in(cx: *const QymContext, ask: *const QymBlendKeptAsk) -> QymStatus;

    // --- shell.cpp: walls of a thickness --------------------------------------------------------------------------

    /// A shell.
    pub(crate) fn qym_build_shell(cx: *const QymContext, ask: *const QymShellAsk, out: *mut *mut QymShape)
    -> QymStatus;

    /// A face made a plate.
    pub(crate) fn qym_build_thicken(
        cx: *const QymContext,
        ask: *const QymThickenAsk,
        out: *mut *mut QymShape,
    ) -> QymStatus;

    // --- offset_faces.cpp: faces moved along their normals ----------------------------------------------------------

    /// Faces offset into a sheet; a round face moved to or past its axis refused with `OffsetPastRadius`.
    pub(crate) fn qym_build_offset_faces(
        cx: *const QymContext,
        ask: *const QymOffsetAsk,
        out: *mut *mut QymShape,
    ) -> QymStatus;

    // --- faces.cpp: the face layer ----------------------------------------------------------------------------------

    /// Faces tilted.
    pub(crate) fn qym_build_draft(cx: *const QymContext, ask: *const QymDraftAsk, out: *mut *mut QymShape)
    -> QymStatus;

    /// A face pushed along its normal.
    pub(crate) fn qym_build_push_face(
        cx: *const QymContext,
        ask: *const QymPushAsk,
        out: *mut *mut QymShape,
    ) -> QymStatus;

    /// Faces removed and the neighbours extended to close the body (`BRepAlgoAPI_Defeaturing`).
    pub(crate) fn qym_build_remove_faces(
        cx: *const QymContext,
        ask: *const QymFaceSetAsk,
        out: *mut *mut QymShape,
    ) -> QymStatus;

    /// The faces a plane crosses split, the body one; the pieces recorded for the naming.
    pub(crate) fn qym_build_split_faces(
        cx: *const QymContext,
        ask: *const QymPlaneAsk,
        out: *mut *mut QymShape,
    ) -> QymStatus;

    /// A trim: the piece nearest a point kept.
    pub(crate) fn qym_build_trim(cx: *const QymContext, ask: *const QymTrimAsk, out: *mut *mut QymShape) -> QymStatus;

    /// Faces copied into a sheet.
    pub(crate) fn qym_build_copy_faces(
        cx: *const QymContext,
        ask: *const QymFaceSetAsk,
        out: *mut *mut QymShape,
    ) -> QymStatus;

    /// A surface spanned over edges.
    pub(crate) fn qym_build_patch(cx: *const QymContext, ask: *const QymPatchAsk, out: *mut *mut QymShape)
    -> QymStatus;

    /// Faces replaced by a sheet.
    pub(crate) fn qym_build_replace_faces(
        cx: *const QymContext,
        ask: *const QymReplaceAsk,
        out: *mut *mut QymShape,
    ) -> QymStatus;

    /// Sheets stitched into one.
    pub(crate) fn qym_build_stitch(
        cx: *const QymContext,
        ask: *const QymStitchAsk,
        out: *mut *mut QymShape,
    ) -> QymStatus;

    // --- helical.cpp ------------------------------------------------------------------------------------------------

    /// A helical groove or rib.
    pub(crate) fn qym_build_helical(
        cx: *const QymContext,
        ask: *const QymHelicalAsk,
        out: *mut *mut QymShape,
    ) -> QymStatus;

    // --- mesh.cpp: triangles in and out -----------------------------------------------------------------------------

    /// A shape triangulated: faces in the order of the shape's unique faces, normals of the surface at every vertex.
    pub(crate) fn qym_mesh_tessellate(
        cx: *const QymContext,
        ask: *const QymTessellateAsk,
        out: *mut *mut QymMesh,
    ) -> QymStatus;

    /// What a tessellation holds.
    pub(crate) fn qym_mesh_view(mesh: *const QymMesh, view: *mut QymMeshView) -> QymStatus;

    /// Free a tessellation.
    pub(crate) fn qym_mesh_free(mesh: *mut QymMesh) -> QymStatus;

    /// The edges of a shape with all the kernel knows of them.
    pub(crate) fn qym_edges_list(cx: *const QymContext, shape: *const QymShape, out: *mut *mut QymEdges) -> QymStatus;

    /// What an edge listing holds.
    pub(crate) fn qym_edges_view(edges: *const QymEdges, view: *mut QymEdgesView) -> QymStatus;

    /// Free an edge listing.
    pub(crate) fn qym_edges_free(edges: *mut QymEdges) -> QymStatus;

    /// A mesh made a body of its flat faces.
    pub(crate) fn qym_build_from_mesh(
        cx: *const QymContext,
        ask: *const QymFromMeshAsk,
        out: *mut *mut QymShape,
    ) -> QymStatus;

    // --- recognised.cpp ---------------------------------------------------------------------------------------------

    /// Recognised faces built on their surfaces and sewn; what came of it reported beside.
    pub(crate) fn qym_build_recognised(
        cx: *const QymContext,
        ask: *const QymRecognisedAsk,
        out: *mut *mut QymShape,
        report: *mut QymRecognisedOut,
    ) -> QymStatus;

    /// Every face of a recognition built on its surface and the faces sewn as `qym_build_recognised` sews them, to tell
    /// face by face what each came to: rows of [`QymFaceTriedRow`], one per face of the ask, in its order. Nothing else
    /// is handed out.
    pub(crate) fn qym_try_recognised(
        cx: *const QymContext,
        ask: *const QymRecognisedAsk,
        rows: *mut *mut QymRows,
    ) -> QymStatus;

    // --- naming.cpp: the facts the naming reads and the labels it writes --------------------------------------------

    /// Everything the naming asks of a shape, in one walk.
    pub(crate) fn qym_naming_facts(
        cx: *const QymContext,
        shape: *const QymShape,
        out: *mut *mut QymNamingFacts,
    ) -> QymStatus;

    /// What naming facts hold.
    pub(crate) fn qym_naming_facts_view(facts: *const QymNamingFacts, view: *mut QymNamingFactsView) -> QymStatus;

    /// Free naming facts.
    pub(crate) fn qym_naming_facts_free(facts: *mut QymNamingFacts) -> QymStatus;

    /// Which side of each face beside it a piece of a split face lies on: rows of [`QymPieceSideRow`].
    pub(crate) fn qym_naming_piece_sides(
        cx: *const QymContext,
        ask: *const QymPieceSidesAsk,
        rows: *mut *mut QymRows,
    ) -> QymStatus;

    /// Labels replaced in place on a shape the caller owns; the split and absorbed records cleared.
    pub(crate) fn qym_naming_relabel(
        cx: *const QymContext,
        ask: *const QymRelabelAsk,
        out: *mut QymRelabelOut,
    ) -> QymStatus;

    /// One label, one edge: every edge wearing a label another edge also wears gets a Positional label of its own,
    /// in place, on a shape the caller owns.
    pub(crate) fn qym_naming_unshare_edges(
        cx: *const QymContext,
        shape: *mut QymShape,
        out: *mut QymUnshareOut,
    ) -> QymStatus;

    // --- heal.cpp: the cleaning of a result -------------------------------------------------------------------------

    /// Pinched faces (one face lying in two places under one label) resolved in place on a shape the caller owns.
    pub(crate) fn qym_heal_pinched(cx: *const QymContext, shape: *mut QymShape, out: *mut QymHealOut) -> QymStatus;

    /// Faces narrower than a width taken out in place, their neighbours meeting where they met.
    pub(crate) fn qym_heal_drop_slivers(
        cx: *const QymContext,
        ask: *const QymSliverAsk,
        out: *mut QymHealOut,
    ) -> QymStatus;

    /// A shape repaired (`ShapeFix_Shape`), labels carried through the repair's record; one that stays broken
    /// refused with `BrokenSolid`.
    pub(crate) fn qym_heal_fix(cx: *const QymContext, shape: *const QymShape, out: *mut *mut QymShape) -> QymStatus;

    // --- exchange.cpp: exact files as bytes -------------------------------------------------------------------------

    /// An exact file read from its bytes into its tree and solids.
    pub(crate) fn qym_exchange_read(
        cx: *const QymContext,
        ask: *const QymReadAsk,
        out: *mut *mut QymImport,
    ) -> QymStatus;

    /// What an import holds.
    pub(crate) fn qym_import_view(import: *const QymImport, view: *mut QymImportView) -> QymStatus;

    /// Free an import and its solids.
    pub(crate) fn qym_import_free(import: *mut QymImport) -> QymStatus;

    /// A tree written as the bytes of a file: rows of `u8`.
    pub(crate) fn qym_exchange_write(
        cx: *const QymContext,
        ask: *const QymWriteAsk,
        bytes: *mut *mut QymRows,
    ) -> QymStatus;

    // --- blob.cpp: the one blob version -----------------------------------------------------------------------------

    /// A shape as blob bytes (the exact shape and its labels, no triangulation): rows of `u8`.
    pub(crate) fn qym_blob_write(cx: *const QymContext, shape: *const QymShape, bytes: *mut *mut QymRows) -> QymStatus;

    /// A shape from blob bytes; bytes of another version or damaged refused with `ShapeBytesUnreadable`.
    pub(crate) fn qym_blob_read(cx: *const QymContext, ask: *const QymBytesAsk, out: *mut *mut QymShape) -> QymStatus;

    /// A shape from the blob of the released kernel, each descriptor beside its faces and edges labelled by the name it
    /// translates to; bytes of no released version refused with `ShapeBytesUnreadable`.
    pub(crate) fn qym_blob_read_released(
        cx: *const QymContext,
        ask: *const QymReleasedAsk,
        out: *mut *mut QymShape,
    ) -> QymStatus;

    /// The state of a shape as bytes that do not depend on the order of its elements: rows of `u8`.
    pub(crate) fn qym_blob_state(cx: *const QymContext, shape: *const QymShape, bytes: *mut *mut QymRows) -> QymStatus;
}
