//! The cleaning of a result before it lands: pinched faces resolved, faces narrower than a width taken out, a broken
//! shape repaired. Wraps the entries of `heal.cpp`.

#![expect(
    unsafe_code,
    reason = "the heal entries of `crate::ffi`, called on shapes the caller owns and borrows mutably for the call"
)]

use qymcad_math::Length;

use crate::ffi::{QymHealOut, QymSliverAsk, qym_heal_drop_slivers, qym_heal_fix, qym_heal_pinched};

use super::handles::shape_out;
use super::status::{Refused, check};
use super::{Context, Shape};

/// Pinched faces (one face lying in two places under one label) resolved in place; how many faces changed.
pub(crate) fn pinched(cx: &Context, shape: &mut Shape) -> Result<u32, Refused> {
    let mut out = QymHealOut { changed: 0 };
    // SAFETY: the shape is owned by the caller, not landed, and borrowed mutably for the call; `out` is a local.
    let status = unsafe { qym_heal_pinched(cx.record(), shape.ptr_mut(), &raw mut out) };
    check(&status, "clean/pinched")?;
    Ok(out.changed)
}

/// Faces narrower than `width` taken out in place, their neighbours meeting where they met; how many were taken.
pub(crate) fn drop_slivers(cx: &Context, shape: &mut Shape, width: Length) -> Result<u32, Refused> {
    let ask = QymSliverAsk { shape: shape.ptr_mut(), width: width.mm };
    let mut out = QymHealOut { changed: 0 };
    // SAFETY: the shape is owned by the caller, not landed, and borrowed mutably for the call; the request and `out`
    // are locals.
    let status = unsafe { qym_heal_drop_slivers(cx.record(), &raw const ask, &raw mut out) };
    check(&status, "clean/slivers")?;
    Ok(out.changed)
}

/// A repaired copy of `shape`, labels carried; one that stays broken refused with `BrokenSolid`, one the repair left
/// past the ceiling of a result's tolerance refused with `ToleranceOverCeiling`.
pub(crate) fn fix(cx: &Context, shape: &Shape) -> Result<Shape, Refused> {
    shape_out("clean/fix", |out| {
        // SAFETY: the context and the shape live for the call; `out` points at a local the entry writes once.
        unsafe { qym_heal_fix(cx.record(), shape.ptr(), out) }
    })
}
