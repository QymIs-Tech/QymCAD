//! The records every entry shares: geometry, borrowed slices and text, names and labels, optional values, the context
//! of a call, the status every entry returns, the row lists and the opaque handles. Mirrored field for field by
//! `cpp/ffi_records.hpp`; every record carries its size, alignment and offsets as compile-time checks on both sides.
//!
//! Units: every length is millimetres, every angle radians, every volume mm^3, as the port holds them.

use core::ffi::c_void;
use core::marker::PhantomData;

use qymcad_kernel_port::FaceRole;

use super::{
    Code, QymBlendCame, QymEdgeScope, QymHas, QymHelixStage, QymInput, QymLabelKind, QymLabelSource, QymNamed,
    QymParallel, QymPathFault, QymPushStage, QymReason, QymRecogniseStage, QymRow, QymRowKind, QymShellStage,
    QymSizeName,
};

/// A point in space.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct QymPoint3 {
    /// X.
    pub(crate) x: f64,
    /// Y.
    pub(crate) y: f64,
    /// Z.
    pub(crate) z: f64,
}
layout!(QymPoint3, size 24, align 8, x @ 0, y @ 8, z @ 16);

/// A direction or a displacement in space. A direction the C++ side needs as a unit is refused there when its length
/// is not above `gp::Resolution()`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct QymVec3 {
    /// X.
    pub(crate) x: f64,
    /// Y.
    pub(crate) y: f64,
    /// Z.
    pub(crate) z: f64,
}
layout!(QymVec3, size 24, align 8, x @ 0, y @ 8, z @ 16);

/// A right-handed frame: [`qymcad_math::Frame3`]. Its third axis is `x cross y`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct QymFrame3 {
    /// The origin.
    pub(crate) origin: QymPoint3,
    /// The first in-plane axis, a unit.
    pub(crate) x: QymVec3,
    /// The second in-plane axis, a unit square to `x`.
    pub(crate) y: QymVec3,
}
layout!(QymFrame3, size 72, align 8, origin @ 0, x @ 24, y @ 48);

/// An infinite plane: [`qymcad_math::Plane`].
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct QymPlane {
    /// A point of the plane.
    pub(crate) origin: QymPoint3,
    /// The normal, a unit.
    pub(crate) normal: QymVec3,
}
layout!(QymPlane, size 48, align 8, origin @ 0, normal @ 24);

/// An infinite line with a direction: [`qymcad_math::AxisLine`].
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct QymAxis {
    /// A point of the line.
    pub(crate) origin: QymPoint3,
    /// The direction, a unit.
    pub(crate) direction: QymVec3,
}
layout!(QymAxis, size 48, align 8, origin @ 0, direction @ 24);

/// A rigid placement: [`qymcad_math::Placement`] as the images of the three axes and the shift. A point `p` goes to
/// `x_axis * p.x + y_axis * p.y + z_axis * p.z + shift`; as a `gp_Trsf` the axes are the first three columns and the
/// shift the fourth.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct QymPlacement {
    /// Where the X axis goes.
    pub(crate) x_axis: QymVec3,
    /// Where the Y axis goes.
    pub(crate) y_axis: QymVec3,
    /// Where the Z axis goes.
    pub(crate) z_axis: QymVec3,
    /// The shift, applied after the rotation.
    pub(crate) shift: QymVec3,
}
layout!(QymPlacement, size 96, align 8, x_axis @ 0, y_axis @ 24, z_axis @ 48, shift @ 72);

/// A colour in the standard RGB space, one byte a channel: [`qymcad_math::Rgb`].
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct QymRgb {
    /// Red.
    pub(crate) r: u8,
    /// Green.
    pub(crate) g: u8,
    /// Blue.
    pub(crate) b: u8,
}
layout!(QymRgb, size 3, align 1, r @ 0, g @ 1, b @ 2);

/// One triangle of a mesh: its three vertex places in winding order, counter-clockwise seen from outside. The
/// corners are an array for the reason [`qymcad_mesh::Triangle`] gives: their order is the winding.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct QymTriangle {
    /// The vertex places.
    pub(crate) corners: [u32; 3],
}
layout!(QymTriangle, size 12, align 4, corners @ 0);

/// A list borrowed for the length of one call (Rust -> C++), or held by a C++ result object until it is freed
/// (C++ -> Rust). An empty list may have a null `ptr`; a list of one or more never has.
#[repr(C)]
pub(crate) struct QymSlice<T> {
    /// The first item.
    pub(crate) ptr: *const T,
    /// How many items.
    pub(crate) len: usize,
}
layout!(QymSlice<u8>, size 16, align 8, ptr @ 0, len @ 8);

impl<T> Clone for QymSlice<T> {
    fn clone(&self) -> QymSlice<T> {
        *self
    }
}

impl<T> Copy for QymSlice<T> {}

/// Text as length-prefixed UTF-8, the only way text crosses the bridge: borrowed for one call (Rust -> C++), or held
/// by a C++ result object until it is freed (C++ -> Rust). No terminating zero is written or read.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymStr {
    /// The first byte.
    pub(crate) ptr: *const u8,
    /// How many bytes.
    pub(crate) len: usize,
}
layout!(QymStr, size 16, align 8, ptr @ 0, len @ 8);

/// A name of the document: the bits of a [`qymcad_kernel_port::NameId`].
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct QymName {
    /// The 64-bit content hash.
    pub(crate) bits: u64,
}
layout!(QymName, size 8, align 8, bits @ 0);

/// What the C++ side calls a face or an edge of a shape it holds. Every face and edge of every shape an entry returns
/// carries one.
///
/// - [`QymLabelKind::Positional`]: `index` is the number; the other fields are not read.
/// - [`QymLabelKind::Role`] (faces only): `role`, `index`, `piece`, `source` as `ffi.hpp` tabulates per role, and
///   `name` when `source` is [`QymLabelSource::Name`].
/// - [`QymLabelKind::Named`]: `name` is the name; the other fields are not read.
///
/// When two labelled faces merge into one, the label that wins is the Named one over a Role one over a Positional
/// one, and between two of one kind the smaller by (`name`, `role`, `index`, `piece`); a Named loser is recorded as
/// absorbed by the winner.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymLabel {
    /// What the label is.
    pub(crate) kind: Code<QymLabelKind>,
    /// The role of a Role label.
    pub(crate) role: Code<FaceRole>,
    /// The number of a Positional label; the first place of a Role label.
    pub(crate) index: u32,
    /// The second place of a Role label.
    pub(crate) piece: u32,
    /// What `index`, `piece` and `name` of a Role label are taken from.
    pub(crate) source: Code<QymLabelSource>,
    /// The name of a Named label; the source name of a Role label made after a name.
    pub(crate) name: QymName,
}
layout!(QymLabel, size 32, align 8, kind @ 0, role @ 4, index @ 8, piece @ 12, source @ 16, name @ 24);

/// A place in a list that may hold none: a parent, a solid, a repeated node, a vertex.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymOptIndex {
    /// Whether it holds one.
    pub(crate) state: Code<QymHas>,
    /// The place, from 0.
    pub(crate) index: u32,
}
layout!(QymOptIndex, size 8, align 4, state @ 0, index @ 4);

impl QymOptIndex {
    /// The place it holds, `None` where it holds none.
    pub(crate) fn held(self) -> Option<u32> {
        match self.state.get() {
            Some(QymHas::Present) => Some(self.index),
            Some(QymHas::Absent) | None => None,
        }
    }
}

/// A colour that may be absent.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymOptRgb {
    /// Whether it holds one.
    pub(crate) state: Code<QymHas>,
    /// The colour.
    pub(crate) rgb: QymRgb,
}
layout!(QymOptRgb, size 8, align 4, state @ 0, rgb @ 4);

impl QymOptRgb {
    /// The colour it holds, `None` where it holds none.
    pub(crate) fn held(self) -> Option<QymRgb> {
        match self.state.get() {
            Some(QymHas::Present) => Some(self.rgb),
            Some(QymHas::Absent) | None => None,
        }
    }
}

/// Text that may be absent.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymOptStr {
    /// Whether it holds one.
    pub(crate) state: Code<QymHas>,
    /// The text.
    pub(crate) text: QymStr,
}
layout!(QymOptStr, size 24, align 8, state @ 0, text @ 8);

impl QymOptStr {
    /// The text it holds, `None` where it holds none.
    pub(crate) fn held(self) -> Option<QymStr> {
        match self.state.get() {
            Some(QymHas::Present) => Some(self.text),
            Some(QymHas::Absent) | None => None,
        }
    }
}

/// A direction that may be absent.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymOptVec3 {
    /// Whether it holds one.
    pub(crate) state: Code<QymHas>,
    /// The direction.
    pub(crate) value: QymVec3,
}
layout!(QymOptVec3, size 32, align 8, state @ 0, value @ 8);

impl QymOptVec3 {
    /// The direction it holds, `None` where it holds none.
    pub(crate) fn held(self) -> Option<QymVec3> {
        match self.state.get() {
            Some(QymHas::Present) => Some(self.value),
            Some(QymHas::Absent) | None => None,
        }
    }
}

/// A shape that may be absent: the body of an export node.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymOptShape {
    /// Whether it holds one.
    pub(crate) state: Code<QymHas>,
    /// The shape; not null when present.
    pub(crate) shape: *const QymShape,
}
layout!(QymOptShape, size 16, align 8, state @ 0, shape @ 8);

/// The tolerances of sameness the C++ side compares by, handed in from [`qymcad_math::tol`] so the bridge owns no
/// tolerance that decides geometric sameness. A constant internal to one algorithm stays a named constant of its C++
/// file with the measurement that chose it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct QymTolerances {
    /// Two points this close are one: `tol::SAME_POINT`.
    pub(crate) same_point: f64,
    /// The ends of profile edges this close are joined: `tol::PROFILE_WELD`.
    pub(crate) profile_weld: f64,
    /// The gap a sewing of faces closes: `tol::WELD`.
    pub(crate) weld: f64,
    /// The share a volume read to a percent may stand off the exact one: `tol::ROUGH_VOLUME`.
    pub(crate) rough_volume: f64,
}
layout!(QymTolerances, size 32, align 8, same_point @ 0, profile_weld @ 8, weld @ 16, rough_volume @ 24);

/// What every working entry is called with, from the session: how its booleans run and the tolerances it compares
/// by. There is no process-wide switch: the session hands its own values to every call.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymContext {
    /// Whether the booleans of the call run on the pool.
    pub(crate) parallel: Code<QymParallel>,
    /// The tolerances.
    pub(crate) tolerances: QymTolerances,
}
layout!(QymContext, size 40, align 8, parallel @ 0, tolerances @ 8);

/// The bytes the detail of a status holds, so a record of 1024 bytes in all carries its length and text.
pub(crate) const QYM_DETAIL_TEXT: usize = 1020;

/// Developer detail of a status, in the kernel's own words (`"fillet/build: BRepFilletAPI: ..."`): for the
/// diagnostics, never for the person. Written into the record itself, so a `catch` writing it allocates nothing and
/// cannot throw; cut at the last whole UTF-8 character that fits.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymDetail {
    /// How many bytes of `text` are written.
    pub(crate) len: u32,
    /// The text, UTF-8.
    pub(crate) text: [u8; QYM_DETAIL_TEXT],
}
layout!(QymDetail, size 1024, align 4, len @ 0, text @ 4);

/// The payload of a [`QymReason`] that names its target.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymInputFacts {
    /// Which input.
    pub(crate) input: Code<QymInput>,
}
layout!(QymInputFacts, size 4, align 4, input @ 0);

/// The payload of `NotAboveZero`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymSizeFacts {
    /// Which size.
    pub(crate) size: Code<QymSizeName>,
}
layout!(QymSizeFacts, size 4, align 4, size @ 0);

/// The payload of `NothingNamed`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymNamedFacts {
    /// What was named none of.
    pub(crate) what: Code<QymNamed>,
}
layout!(QymNamedFacts, size 4, align 4, what @ 0);

/// The payload of `EdgesNotFound` and `FacesNotFound`. The lost names themselves are asked of `qym_ask_names_held`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymLostFacts {
    /// How many names asked are not on the body.
    pub(crate) missing: u32,
    /// How many elements of that kind the body holds under a name of the document.
    pub(crate) held: u32,
}
layout!(QymLostFacts, size 8, align 4, missing @ 0, held @ 4);

/// The payload of `PathEdgesLost`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymPathLostFacts {
    /// How many path edges are not on the body.
    pub(crate) missing: u32,
}
layout!(QymPathLostFacts, size 4, align 4, missing @ 0);

/// The scalar payload of `FilletRadiusTooBig` (set by the Rust door only; the issues are its own).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymFilletTooBigFacts {
    /// The radius asked.
    pub(crate) radius: f64,
    /// How many smooth junctions were passed over.
    pub(crate) smooth_skipped: u32,
}
layout!(QymFilletTooBigFacts, size 16, align 8, radius @ 0, smooth_skipped @ 8);

/// A radius: `FilletEdgesOneByOne`, `OffsetPastRadius`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymRadiusFacts {
    /// The radius.
    pub(crate) radius: f64,
}
layout!(QymRadiusFacts, size 8, align 8, radius @ 0);

/// The payload of `ChamferTooBig`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymLegFacts {
    /// The leg asked.
    pub(crate) leg: f64,
}
layout!(QymLegFacts, size 8, align 8, leg @ 0);

/// The payload of `BlendNotBuilt`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymScopeFacts {
    /// How much of the blend.
    pub(crate) scope: Code<QymEdgeScope>,
    /// How far it came.
    pub(crate) came: Code<QymBlendCame>,
}
layout!(QymScopeFacts, size 8, align 4, scope @ 0, came @ 4);

/// The payload of `BlendPastBody`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymBeyondFacts {
    /// How far past the body.
    pub(crate) beyond: f64,
}
layout!(QymBeyondFacts, size 8, align 8, beyond @ 0);

/// A volume before and after: `BlendVolumeWrong`, `NothingRemoved`, `NothingAdded`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymVolumeFacts {
    /// The volume before.
    pub(crate) before: f64,
    /// The volume after.
    pub(crate) after: f64,
}
layout!(QymVolumeFacts, size 16, align 8, before @ 0, after @ 8);

/// The payload of `ShellThicknessOverRound`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymOverRoundFacts {
    /// The thickness asked.
    pub(crate) thickness: f64,
    /// The smallest rounding radius of the body.
    pub(crate) round: f64,
}
layout!(QymOverRoundFacts, size 16, align 8, thickness @ 0, round @ 8);

/// The payload of `ShellOfMultiShellBody`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymShellsFacts {
    /// How many shells.
    pub(crate) shells: u32,
}
layout!(QymShellsFacts, size 4, align 4, shells @ 0);

/// The payload of `ShellNotBuilt`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymShellStageFacts {
    /// The step.
    pub(crate) stage: Code<QymShellStage>,
}
layout!(QymShellStageFacts, size 4, align 4, stage @ 0);

/// The payload of `PushNotBuilt`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymPushStageFacts {
    /// The step.
    pub(crate) stage: Code<QymPushStage>,
}
layout!(QymPushStageFacts, size 4, align 4, stage @ 0);

/// The payload of `HelixNotBuilt`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymHelixStageFacts {
    /// The step.
    pub(crate) stage: Code<QymHelixStage>,
}
layout!(QymHelixStageFacts, size 4, align 4, stage @ 0);

/// The payload of `MeshNotRecognised`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymRecogniseStageFacts {
    /// The step.
    pub(crate) stage: Code<QymRecogniseStage>,
}
layout!(QymRecogniseStageFacts, size 4, align 4, stage @ 0);

/// An angle: `DraftFailed`, `DraftFaceCannotTilt`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymAngleFacts {
    /// The angle asked.
    pub(crate) angle: f64,
}
layout!(QymAngleFacts, size 8, align 8, angle @ 0);

/// The payload of `SplitPieceCount` (set by the Rust door only).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymPieceCountFacts {
    /// The pieces asked.
    pub(crate) asked: u32,
    /// The pieces it fell into.
    pub(crate) got: u32,
}
layout!(QymPieceCountFacts, size 8, align 4, asked @ 0, got @ 4);

/// The payload of `SolidMissing`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymSolidMissingFacts {
    /// The place asked.
    pub(crate) solid: u32,
    /// How many solids the body has.
    pub(crate) solids: u32,
}
layout!(QymSolidMissingFacts, size 8, align 4, solid @ 0, solids @ 4);

/// The payload of `SurfaceDoesNotClose`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymFreeFacts {
    /// The edges left free.
    pub(crate) free: u32,
}
layout!(QymFreeFacts, size 4, align 4, free @ 0);

/// The payload of `PatchBoundaryOpen`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymBoundaryFacts {
    /// The edges found on the body.
    pub(crate) found: u32,
    /// The edges named.
    pub(crate) asked: u32,
}
layout!(QymBoundaryFacts, size 8, align 4, found @ 0, asked @ 4);

/// The payload of `TooManyStarts`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymStartsFacts {
    /// The starts asked.
    pub(crate) starts: u32,
    /// The most the builder takes.
    pub(crate) limit: u32,
}
layout!(QymStartsFacts, size 8, align 4, starts @ 0, limit @ 4);

/// The payload of `RecessNotWider`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymRecessFacts {
    /// The recess diameter.
    pub(crate) recess: f64,
    /// The hole diameter.
    pub(crate) hole: f64,
}
layout!(QymRecessFacts, size 16, align 8, recess @ 0, hole @ 8);

/// The payload of a size told against the size of what it is asked of: `HoleWiderThanFace` (the hole's diameter
/// against the width of its face), `AugerOuterNotAboveShaft` (the outer diameter against the shaft's),
/// `ThreadNotOfFace` (the nominal diameter against the face's).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymSizeAgainstFacts {
    /// The size asked.
    pub(crate) asked: f64,
    /// The size it is told against.
    pub(crate) against: f64,
}
layout!(QymSizeAgainstFacts, size 16, align 8, asked @ 0, against @ 8);

/// The payload of `WireVersion`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymWireVersionFacts {
    /// The version received.
    pub(crate) got: u32,
}
layout!(QymWireVersionFacts, size 4, align 4, got @ 0);

/// The payload of `LoftNeedsTwoSections`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymSectionsFacts {
    /// The sections given.
    pub(crate) given: u32,
}
layout!(QymSectionsFacts, size 4, align 4, given @ 0);

/// The payload of `SectionNotClosed`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymSectionFacts {
    /// Which section, from 1.
    pub(crate) section: u32,
    /// Of how many.
    pub(crate) of: u32,
}
layout!(QymSectionFacts, size 8, align 4, section @ 0, of @ 4);

/// The payload of `PathBroken`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymPathFaultFacts {
    /// What is wrong.
    pub(crate) fault: Code<QymPathFault>,
}
layout!(QymPathFaultFacts, size 4, align 4, fault @ 0);

/// The facts of a status: one member per [`QymReason`] that carries a payload, named after it in snake case. The C++
/// side value-initialises the whole status (`QymStatus s{}`, every byte zero) and then assigns the fields of the one
/// member of its reason one by one, so every byte of the union is initialised whichever member is read.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) union QymReasonFacts {
    /// `BodyNotHeld`.
    pub(crate) body_not_held: QymInputFacts,
    /// `NotAboveZero`.
    pub(crate) not_above_zero: QymSizeFacts,
    /// `NothingNamed`.
    pub(crate) nothing_named: QymNamedFacts,
    /// `EdgesNotFound`.
    pub(crate) edges_not_found: QymLostFacts,
    /// `FacesNotFound`.
    pub(crate) faces_not_found: QymLostFacts,
    /// `PathEdgesLost`.
    pub(crate) path_edges_lost: QymPathLostFacts,
    /// `FilletRadiusTooBig`.
    pub(crate) fillet_radius_too_big: QymFilletTooBigFacts,
    /// `FilletEdgesOneByOne`.
    pub(crate) fillet_edges_one_by_one: QymRadiusFacts,
    /// `ChamferTooBig`.
    pub(crate) chamfer_too_big: QymLegFacts,
    /// `BlendNotBuilt`.
    pub(crate) blend_not_built: QymScopeFacts,
    /// `BlendPastBody`.
    pub(crate) blend_past_body: QymBeyondFacts,
    /// `BlendVolumeWrong`.
    pub(crate) blend_volume_wrong: QymVolumeFacts,
    /// `ShellThicknessOverRound`.
    pub(crate) shell_thickness_over_round: QymOverRoundFacts,
    /// `ShellOfMultiShellBody`.
    pub(crate) shell_of_multi_shell_body: QymShellsFacts,
    /// `ShellNotBuilt`.
    pub(crate) shell_not_built: QymShellStageFacts,
    /// `DraftFailed`.
    pub(crate) draft_failed: QymAngleFacts,
    /// `DraftFaceCannotTilt`.
    pub(crate) draft_face_cannot_tilt: QymAngleFacts,
    /// `PushNotBuilt`.
    pub(crate) push_not_built: QymPushStageFacts,
    /// `SplitPieceCount`.
    pub(crate) split_piece_count: QymPieceCountFacts,
    /// `SolidMissing`.
    pub(crate) solid_missing: QymSolidMissingFacts,
    /// `OffsetPastRadius`.
    pub(crate) offset_past_radius: QymRadiusFacts,
    /// `SurfaceDoesNotClose`.
    pub(crate) surface_does_not_close: QymFreeFacts,
    /// `PatchBoundaryOpen`.
    pub(crate) patch_boundary_open: QymBoundaryFacts,
    /// `HelixNotBuilt`.
    pub(crate) helix_not_built: QymHelixStageFacts,
    /// `TooManyStarts`.
    pub(crate) too_many_starts: QymStartsFacts,
    /// `RecessNotWider`.
    pub(crate) recess_not_wider: QymRecessFacts,
    /// `WireVersion`.
    pub(crate) wire_version: QymWireVersionFacts,
    /// `LoftNeedsTwoSections`.
    pub(crate) loft_needs_two_sections: QymSectionsFacts,
    /// `SectionNotClosed`.
    pub(crate) section_not_closed: QymSectionFacts,
    /// `PathBroken`.
    pub(crate) path_broken: QymPathFaultFacts,
    /// `NothingRemoved`.
    pub(crate) nothing_removed: QymVolumeFacts,
    /// `NothingAdded`.
    pub(crate) nothing_added: QymVolumeFacts,
    /// `MeshNotRecognised`.
    pub(crate) mesh_not_recognised: QymRecogniseStageFacts,
    /// `HoleWiderThanFace`.
    pub(crate) hole_wider_than_face: QymSizeAgainstFacts,
    /// `AugerOuterNotAboveShaft`.
    pub(crate) auger_outer_not_above_shaft: QymSizeAgainstFacts,
    /// `ThreadNotOfFace`.
    pub(crate) thread_not_of_face: QymSizeAgainstFacts,
}
layout!(QymReasonFacts, size 16, align 8);

/// What every entry returns: the reason (`Ok` or why not), its facts, and the kernel's own words. An entry that
/// returns anything but `Ok` wrote no output; an entry that returns `Ok` wrote every output it was handed, and every
/// shape or result object it hands out is not null.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct QymStatus {
    /// Why.
    pub(crate) reason: Code<QymReason>,
    /// The facts of the reason.
    pub(crate) facts: QymReasonFacts,
    /// The kernel's own words.
    pub(crate) detail: QymDetail,
}
layout!(QymStatus, size 1048, align 8, reason @ 0, facts @ 8, detail @ 24);

/// A shape the C++ side holds: an OCCT shape with the labels of its faces and edges and what is remembered of it.
/// Owned by whoever an entry handed it to and freed by `qym_shape_free`; an entry never changes a shape it is handed
/// as `*const`. Opaque: Rust only holds the pointer.
#[repr(C)]
pub(crate) struct QymShape {
    /// No size: the record is the C++ side's.
    _opaque: [u8; 0],
    /// Not `Send`, not `Sync` by itself: the safe wrapper says when it may move.
    _owned_there: PhantomData<*mut u8>,
}

/// A list of fixed-size rows an entry hands out (a question's answer, the bytes of a blob or a file). Opaque; read
/// through `qym_rows_view` and freed by `qym_rows_free`.
#[repr(C)]
pub(crate) struct QymRows {
    /// No size: the record is the C++ side's.
    _opaque: [u8; 0],
    /// Not `Send`, not `Sync`.
    _owned_there: PhantomData<*mut u8>,
}

/// What a [`QymRows`] holds: the kind and size of its rows, checked against the record expected before the rows are
/// read, and the rows themselves, aligned for their record and valid until the rows are freed.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymRowsView {
    /// The record of every row.
    pub(crate) kind: Code<QymRowKind>,
    /// The size of one row in bytes: `sizeof` of the record on the C++ side.
    pub(crate) row_size: usize,
    /// How many rows.
    pub(crate) count: usize,
    /// The first row; null when there are none.
    pub(crate) data: *const c_void,
}

impl QymRowsView {
    /// The rows as records of `R`; `None` when the kind or the size of a row is not `R`'s, or rows stand behind a
    /// null or misaligned pointer (a fault of the C++ side).
    ///
    /// # Safety
    ///
    /// `self` was written by `qym_rows_view` for rows that stay alive and unchanged for `'a`.
    pub(crate) unsafe fn rows<'a, R: QymRow>(&self) -> Option<&'a [R]> {
        if self.kind.get() != Some(R::KIND) || self.row_size != size_of::<R>() {
            return None;
        }
        if self.count == 0 {
            return Some(&[]);
        }
        let first = self.data.cast::<R>();
        if first.is_null() || !first.is_aligned() {
            return None;
        }
        // SAFETY: the kind and the row size are `R`'s (checked above), the pointer is not null and aligned (checked
        // above), and `count` rows stay alive for `'a` (the caller's promise).
        Some(unsafe { core::slice::from_raw_parts(first, self.count) })
    }
}
layout!(QymRowsView, size 32, align 8, kind @ 0, row_size @ 8, count @ 16, data @ 24);

/// What the process is set up with, once, by the factory.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymProcessInit {
    /// The threads of OCCT's own pool (`OSD_ThreadPool::DefaultPool`): `ThreadBudget::occt_share` of the program's
    /// one thread budget. The first call sizes the pool; a later call changes nothing and returns `Ok` - a call holding
    /// another budget whole sizes it again (`qym_pool_fit`).
    pub(crate) pool_threads: u32,
}
layout!(QymProcessInit, size 4, align 4, pool_threads @ 0);

/// The version of the OCCT the bridge was built against, for the diagnostics.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymVersionOut {
    /// `OCC_VERSION_MAJOR`.
    pub(crate) major: u32,
    /// `OCC_VERSION_MINOR`.
    pub(crate) minor: u32,
    /// `OCC_VERSION_MAINTENANCE`.
    pub(crate) maintenance: u32,
}
layout!(QymVersionOut, size 12, align 4, major @ 0, minor @ 4, maintenance @ 8);
