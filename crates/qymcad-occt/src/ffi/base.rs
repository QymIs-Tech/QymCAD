//! The records every entry shares: geometry, borrowed slices and text, names and labels, optional values, the context
//! of a call, the status every entry returns, the row lists and the opaque handles. Mirrored field for field by
//! `cpp/ffi_records.hpp`; every record carries its size, alignment and offsets as compile-time checks on both sides.
//!
//! Units: every length is millimetres, every angle radians, every volume mm^3, as the port holds them.

use core::ffi::c_void;
use core::marker::PhantomData;

use qymcad_kernel_port::FaceRole;

use super::{Code, QymHas, QymLabelKind, QymLabelSource, QymParallel, QymReason, QymReasonFacts, QymRow, QymRowKind};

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

/// `value` where `state` says it is present; `None` where it says absent or holds no state.
fn present<T>(state: Code<QymHas>, value: T) -> Option<T> {
    match state.get() {
        Some(QymHas::Present) => Some(value),
        Some(QymHas::Absent) | None => None,
    }
}

impl QymOptIndex {
    /// The place it holds, `None` where it holds none.
    pub(crate) fn held(self) -> Option<u32> {
        present(self.state, self.index)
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
        present(self.state, self.rgb)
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
        present(self.state, self.text)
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
        present(self.state, self.value)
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
    /// The largest tolerance a repair of a result may leave: `tol::HELD`.
    pub(crate) held: f64,
    /// Two directions within this angle are parallel, radians: `tol::PARALLEL`.
    pub(crate) parallel: f64,
    /// Two normals within this angle are one way, radians: `tol::TANGENT`.
    pub(crate) tangent: f64,
}
layout!(
    QymTolerances,
    size 56,
    align 8,
    same_point @ 0,
    profile_weld @ 8,
    weld @ 16,
    rough_volume @ 24,
    held @ 32,
    parallel @ 40,
    tangent @ 48
);

/// What every working entry is called with, from the session: how its booleans run and the tolerances it compares
/// by. There is no process-wide switch: the session hands its own values to every call.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymContext {
    /// Whether the booleans of the call run on the pool.
    pub(crate) parallel: Code<QymParallel>,
    /// The tolerances.
    pub(crate) tolerances: QymTolerances,
    /// Whether the person asked the work of the call to stop.
    pub(crate) stop: QymStopHook,
    /// Where the work of the call is counted; null where nobody counts it.
    pub(crate) tally: *const QymWorkTally,
}
layout!(QymContext, size 88, align 8, parallel @ 0, tolerances @ 8, stop @ 64, tally @ 80);

/// The work a call did, counted by the C++ side from any thread of the pool: the bodies copied whole before a work
/// that may write into them, and what the blends of the kernel did ([`qymcad_math::work::WorkKind::BlendPairMet`]).
#[repr(C)]
#[derive(Debug, Default)]
pub(crate) struct QymWorkTally {
    /// The bodies copied.
    pub(crate) copies: core::sync::atomic::AtomicU64,
    /// The pairs of stripes a blend looked at.
    pub(crate) blend_pairs: core::sync::atomic::AtomicU64,
    /// The curves of faces a blend hatched.
    pub(crate) blend_curves: core::sync::atomic::AtomicU64,
    /// The faces whose bounds or classifier a blend made.
    pub(crate) blend_faces: core::sync::atomic::AtomicU64,
    /// The faces the display mesh laid anew: a face holding the triangles of the step asked is not counted.
    pub(crate) faces_meshed: core::sync::atomic::AtomicU64,
    /// The faces integrated over for a rough volume, or to be told a crack or none: a flat face of straight edges is
    /// measured by its corners and not counted.
    pub(crate) faces_integrated: core::sync::atomic::AtomicU64,
}
layout!(
    QymWorkTally,
    size 48,
    align 8,
    copies @ 0,
    blend_pairs @ 8,
    blend_curves @ 16,
    blend_faces @ 24,
    faces_meshed @ 32,
    faces_integrated @ 40
);

/// Whether the person asked the work of a call to stop: `asked(data)` answers 1, from any thread of OCCT's pool; no
/// hook where nobody can stop the call.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub(crate) struct QymStopHook {
    /// The question, or none.
    pub(crate) asked: Option<unsafe extern "C" fn(data: *const c_void) -> u8>,
    /// What it reads.
    pub(crate) data: *const c_void,
}
layout!(QymStopHook, size 16, align 8, asked @ 0, data @ 8);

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
