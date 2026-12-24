//! The lifecycle of what the bridge hands out: [`Shape`], a shape the C++ side holds for the Rust side and frees on
//! drop, and the row list guard that copies the rows of an answer out and frees them. Wraps `handles.cpp`.

#![expect(
    unsafe_code,
    reason = "the handles own pointers the C++ side handed out and free each exactly once; every call is to an entry \
              of `crate::ffi` with records that live for the call"
)]

use core::ptr::{self, NonNull};
use std::sync::{Arc, OnceLock};

use qymcad_kernel_port::ShapeBytes;

use crate::ffi::{
    Code, QymRow, QymRows, QymRowsView, QymShape, QymStatus, qym_rows_free, qym_rows_view, qym_shape_again,
    qym_shape_copy, qym_shape_free,
};

use super::status::{Refused, check};
use super::{Context, TrianglesHeld};

/// A shape the C++ side holds, owned by one Rust value: freed by `qym_shape_free` when dropped, never twice, never
/// one an import owns.
///
/// `Send` and not `Sync`: a shape moves to another thread only inside a parcel whose shapes share no sub-shape with any
/// other parcel (the session asks `qym_ask_shares` before it splits), so the thread it moves to is the only one that
/// touches its geometry; it is never read from two threads at once.
#[derive(Debug)]
pub(crate) struct Shape {
    /// The shape.
    ptr: NonNull<QymShape>,
    /// Its blob as it settles once written (`blob::settled`), or the settled bytes it was read from; let go when the
    /// shape is changed in place.
    settled: Settled,
}

/// The settled blob of a shape, once known, one for a shape held under several keys ([`Shape::again`]): settled by the
/// save of the first of them, it is written for all; a debug print tells its length, not its bytes.
#[derive(Default)]
pub(super) struct Settled(Arc<OnceLock<ShapeBytes>>);

impl Settled {
    /// The cell.
    pub(super) fn cell(&self) -> &OnceLock<ShapeBytes> {
        &self.0
    }
}

impl core::fmt::Debug for Settled {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self.0.get() {
            Some(bytes) => write!(f, "settled blob of {} bytes", bytes.bytes().len()),
            None => f.write_str("blob not settled"),
        }
    }
}

// SAFETY: the C++ shape is plain data owned by this value alone (no thread-local state, no back pointer to the thread
// that made it); the session moves a shape between threads only in a parcel whose shapes share no sub-shape with the
// shapes left behind, so after the move no other thread reaches its geometry. `Sync` is not implied.
unsafe impl Send for Shape {}

impl Shape {
    /// The shape an entry handed out under `Ok`; a null pointer, which the contract never returns with `Ok`, is a
    /// fault.
    pub(super) fn from_handed(handed: *mut QymShape, step: &'static str) -> Result<Shape, Refused> {
        NonNull::new(handed)
            .map(|ptr| Shape { ptr, settled: Settled::default() })
            .ok_or_else(|| Refused::fault(step, "Ok with a null shape"))
    }

    /// The shape for a call that only reads it.
    pub(super) fn ptr(&self) -> *const QymShape {
        self.ptr.as_ptr().cast_const()
    }

    /// The shape for a call that changes it in place (the heal and naming entries); its settled blob let go.
    pub(super) fn ptr_mut(&mut self) -> *mut QymShape {
        self.settled = Settled::default();
        self.ptr.as_ptr()
    }

    /// Its settled blob, once known.
    pub(super) fn settled(&self) -> &OnceLock<ShapeBytes> {
        self.settled.cell()
    }

    /// A copy of its own (`BRepBuilderAPI_Copy`), every label and what is remembered of it (volumes, validity, exact
    /// box) carried, its triangles as `held` says: what a question, a trial, a parcel and an answer of the memory of
    /// blends work on.
    pub(crate) fn copy(&self, cx: &Context, held: TrianglesHeld) -> Result<Shape, Refused> {
        let step = "shape/copy";
        shape_out(step, |out| {
            // SAFETY: the context and the shape live for the call; `out` points at a local the entry writes once.
            unsafe { qym_shape_copy(cx.record(), self.ptr(), held.code(), out) }
        })
    }

    /// THE VERY SAME SHAPE HELD A SECOND TIME: its geometry, triangles, labels and settled blob shared, not copied.
    /// The two share every sub-shape, so a wave keeps them in one parcel (`session::parcels`).
    pub(crate) fn again(&self) -> Result<Shape, Refused> {
        let mut again = shape_out("shape/again", |out| {
            // SAFETY: the shape lives for the call; `out` points at a local the entry writes once.
            unsafe { qym_shape_again(self.ptr(), out) }
        })?;
        again.settled = Settled(Arc::clone(&self.settled.0));
        Ok(again)
    }
}

impl Drop for Shape {
    fn drop(&mut self) {
        // SAFETY: the pointer was handed out by an entry and is owned by this value alone, so it is freed once; a
        // status other than `Ok` (a pointer the C++ side does not know) cannot be acted on in a drop.
        let _freed: QymStatus = unsafe { qym_shape_free(self.ptr.as_ptr()) };
    }
}

/// A row list an entry handed out, freed when dropped.
pub(super) struct Rows {
    /// The list.
    ptr: NonNull<QymRows>,
}

impl Rows {
    /// The rows copied out as records of `R`; rows of another kind or size, or a broken view, are a fault.
    pub(super) fn read<R: QymRow>(&self, step: &'static str) -> Result<Vec<R>, Refused> {
        let mut view = QymRowsView { kind: Code::of(R::KIND), row_size: 0, count: 0, data: ptr::null() };
        // SAFETY: the rows were handed out by an entry and are alive until `self` drops; the view is a local.
        let status = unsafe { qym_rows_view(self.ptr.as_ptr().cast_const(), &raw mut view) };
        check(&status, step)?;
        // SAFETY: the view was written by `qym_rows_view` for rows alive and unchanged while `self` lives, and the
        // rows are copied out before `self` drops.
        let rows = unsafe { view.rows::<R>() };
        rows.map(<[R]>::to_vec).ok_or_else(|| Refused::fault(step, "rows of another kind or behind a broken pointer"))
    }
}

impl Drop for Rows {
    fn drop(&mut self) {
        // SAFETY: the rows were handed out by an entry and are owned by this value alone, so they are freed once.
        let _freed: QymStatus = unsafe { qym_rows_free(self.ptr.as_ptr()) };
    }
}

/// The shape an entry writing one shape hands out: `call` makes the call with the output pointer, the status is
/// checked, the shape taken.
pub(super) fn shape_out(
    step: &'static str,
    call: impl FnOnce(*mut *mut QymShape) -> QymStatus,
) -> Result<Shape, Refused> {
    let mut out: *mut QymShape = ptr::null_mut();
    let status = call(&raw mut out);
    check(&status, step)?;
    Shape::from_handed(out, step)
}

/// The rows an entry writing one row list hands out, copied out as records of `R`.
pub(super) fn rows_out<R: QymRow>(
    step: &'static str,
    call: impl FnOnce(*mut *mut QymRows) -> QymStatus,
) -> Result<Vec<R>, Refused> {
    let mut out: *mut QymRows = ptr::null_mut();
    let status = call(&raw mut out);
    check(&status, step)?;
    let rows = NonNull::new(out).map(|ptr| Rows { ptr }).ok_or_else(|| Refused::fault(step, "Ok with null rows"))?;
    rows.read(step)
}

/// The rows of an entry that writes an answer beside its rows: the answer `A`, then the rows.
pub(super) fn answer_and_rows<A, R: QymRow>(
    step: &'static str,
    answer: A,
    call: impl FnOnce(*mut A, *mut *mut QymRows) -> QymStatus,
) -> Result<Answered<A, R>, Refused> {
    let mut answer = answer;
    let mut out: *mut QymRows = ptr::null_mut();
    let status = call(&raw mut answer, &raw mut out);
    check(&status, step)?;
    let rows = NonNull::new(out).map(|ptr| Rows { ptr }).ok_or_else(|| Refused::fault(step, "Ok with null rows"))?;
    Ok(Answered { answer, rows: rows.read(step)? })
}

/// An answer written beside its rows.
pub(super) struct Answered<A, R> {
    /// The answer.
    pub(super) answer: A,
    /// The rows.
    pub(super) rows: Vec<R>,
}
