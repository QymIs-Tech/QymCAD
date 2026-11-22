//! THE STEP BACK ASKS NO MORE THAN IT MUST: a work that builds at its size is asked once; refused there, the exact
//! limiting construction lands the body as drawn before any step back, the work asked no second time; with no such
//! construction the work lands a hair short, at the finest step that builds; a stop is told at once; refused at every
//! step, the refusal told is the one at the size asked. A work with no size never comes here: the blends alone call
//! the step back.

use std::cell::Cell;

use qymcad_kernel_port::{PrimitiveShape, RefusalReason};
use qymcad_math::{Length, Placement};

use super::{STEPS, Sized, attempt};
use crate::bridge::{Context, Lanes, Refused, Shape, primitive};
use crate::ops::{CRACK, SizeTaken};

/// The size every work here is asked at: a blend of R500, whose strip a step back of 1 - 2e-8 leaves, 4e-5 mm, is
/// wider than a crack.
const SIZE: Length = Length::mm(500.0);

/// A ball: any shape the work lands.
fn ball(cx: &Context) -> Result<Shape, Refused> {
    primitive(cx, PrimitiveShape::Sphere { radius: Length::mm(1.0) }, Placement::IDENTITY)
}

/// The work of a blend refused at its size and building below it, counting how often it is asked.
struct Blend<'a> {
    cx: &'a Context,
    asked: Cell<usize>,
}

impl Blend<'_> {
    fn at(&self, factor: f64) -> Result<Shape, Refused> {
        self.asked.set(self.asked.get() + 1);
        if factor < 1.0 { ball(self.cx) } else { Err(Refused::of(RefusalReason::BrokenSolid, "size check")) }
    }
}

#[test]
fn a_build_that_takes_is_asked_once() {
    let cx = Context::new(Lanes::OneThread);
    let asked = Cell::new(0);
    let limits = Cell::new(0);
    let work = |_: f64| {
        asked.set(asked.get() + 1);
        ball(&cx)
    };
    let limit = || {
        limits.set(limits.get() + 1);
        ball(&cx)
    };
    let got = attempt(&Sized { size: SIZE, work: &work, limit: Some(&limit) }).map(|a| a.size);
    assert!(matches!(got, Ok(SizeTaken::AsAsked)), "a work that builds at its size landed {:?}", got.err());
    assert_eq!(asked.get(), 1, "the fast path asked the work again");
    assert_eq!(limits.get(), 0, "the fast path built the limiting case too");
}

#[test]
fn an_exact_limiting_case_comes_before_the_step_back() {
    let cx = Context::new(Lanes::OneThread);
    let blend = Blend { cx: &cx, asked: Cell::new(0) };
    let work = |factor: f64| blend.at(factor);
    let limit = || ball(&cx);
    let got = attempt(&Sized { size: SIZE, work: &work, limit: Some(&limit) });
    let taken = got.as_ref().map(|a| a.size);
    assert!(matches!(taken, Ok(SizeTaken::AsAsked)), "the limiting case did not land as drawn: {taken:?}");
    assert_eq!(blend.asked.get(), 1, "the work was stepped back over an exact limiting case");
    assert!(got.is_ok_and(|a| a.sliver == CRACK), "a body built as drawn is cleaned of more than cracks");
}

#[test]
fn the_limiting_case_is_built_stepped_back() {
    let cx = Context::new(Lanes::OneThread);
    let blend = Blend { cx: &cx, asked: Cell::new(0) };
    let work = |factor: f64| blend.at(factor);
    let got = attempt(&Sized { size: SIZE, work: &work, limit: None });
    let finest = STEPS[0];
    let taken = got.as_ref().map(|a| a.size);
    assert!(
        matches!(taken, Ok(SizeTaken::SteppedBack { factor }) if (factor - finest).abs() < 1e-12),
        "refused at its size, the work did not land at the finest step {finest}: {taken:?}"
    );
    assert_eq!(blend.asked.get(), 2, "the work was asked at more than its size and the finest step");
    let strip = 4.0 * SIZE.mm * (1.0 - finest);
    assert!(strip > CRACK.mm, "GUARD: the strip of the step back is no wider than a crack");
    let sliver = got.map(|a| a.sliver.mm);
    assert!(
        sliver.as_ref().is_ok_and(|s| (s - strip).abs() < 1e-12),
        "a step back of {finest} on R500 cleans strips under {sliver:?}, not the {strip} mm it leaves"
    );
}

/// A stop, and a refusal of what was asked that no size mends, is told at once: one work, no limit tried, no step back.
#[test]
fn a_stop_and_a_refusal_no_size_mends_are_told_at_once() {
    let cx = Context::new(Lanes::OneThread);
    let told = [
        RefusalReason::Stopped,
        RefusalReason::ChamferReferenceApart { face: qymcad_kernel_port::NameId::from_bits(7) },
        RefusalReason::ChamferAngleOpen {
            angle: qymcad_math::Angle::degrees(50.0),
            most: qymcad_math::Angle::degrees(45.0),
        },
    ];
    for reason in told {
        let asked = Cell::new(0);
        let limits = Cell::new(0);
        let work = |_: f64| {
            asked.set(asked.get() + 1);
            Err(Refused::of(reason.clone(), "size check"))
        };
        let limit = || {
            limits.set(limits.get() + 1);
            ball(&cx)
        };
        let got = attempt(&Sized { size: SIZE, work: &work, limit: Some(&limit) });
        assert_eq!(got.err().map(|r| r.reason()), Some(reason.clone()), "{reason:?} was not told as it is");
        assert_eq!(
            asked.get() + limits.get(),
            1,
            "{reason:?} was tried again: {} works, {} limits",
            asked.get(),
            limits.get()
        );
    }
}

#[test]
fn refused_at_every_step_the_refusal_told_is_the_one_at_the_size() {
    let asked = Cell::new(0);
    let work = |factor: f64| {
        asked.set(asked.get() + 1);
        let reason = if factor < 1.0 { RefusalReason::EmptyResult } else { RefusalReason::BrokenSolid };
        Err(Refused::of(reason, "size check"))
    };
    let got = attempt(&Sized { size: SIZE, work: &work, limit: None });
    assert_eq!(got.err().map(|r| r.reason()), Some(RefusalReason::BrokenSolid), "the refusal told is a step back's");
    assert_eq!(asked.get(), 1 + STEPS.len(), "the work was not asked at its size and every step");
}
