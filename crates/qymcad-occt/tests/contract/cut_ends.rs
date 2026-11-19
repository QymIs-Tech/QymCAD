//! The ends of a one-sided cut met with a body whose far side is curved: a cut as deep as the body, to within a
//! thousandth of its span, is carried through it; a pocket short of the far side keeps its depth. The far side of a
//! cylinder lying on its side is where the box of the poles of its surface and its exact box part, so both ways of
//! finding the far side are crossed: the end near it reads the exact box, the end clear of it does not need to.

use std::f64::consts::PI;

use qymcad_kernel_port::{
    Combine, Intent, PrimitiveAsk, PrimitiveShape, PrismAsk, PrismReach, Profiles, ToolEnds, ToolSpan, Way, Work,
};
use qymcad_math::{Angle, AxisLine, Frame3, Length, Placement, Point2, Point3, Span2, Unit3};

use super::cross::OUT;
use super::fixture::{Ask, Kernel, Lands, rectangle};

/// The lying cylinder.
const LYING: u64 = 1;

/// Its radius and length, mm.
const RADIUS: f64 = 5.0;
const LONG: f64 = 10.0;

/// A cylinder of [`RADIUS`] and [`LONG`] turned onto its side: its axis along y, its lowest line on z = -5.
fn lying(k: &mut Kernel) {
    let shape = PrimitiveShape::Cylinder { radius: Length::mm(RADIUS), height: Length::mm(LONG) };
    let turn = Placement::about_line(
        AxisLine { origin: Point3 { x: 0.0, y: 0.0, z: 0.0 }, direction: Unit3::X },
        Angle::degrees(90.0),
    );
    let work = Work::Primitive(PrimitiveAsk { shape, placement: turn, combine: Combine::NewBody });
    k.apply(Ask::new_body(LYING, work)).expect("a lying cylinder");
}

/// The work of a square of side 2 under the lying cylinder cut through all of it, upwards from z = -5.
fn through_all() -> Work {
    let plane = Frame3 { origin: Point3 { x: 0.0, y: 0.0, z: -RADIUS }, ..Frame3::WORLD };
    let square = rectangle(Span2 { min: Point2 { x: -1.0, y: -6.0 }, max: Point2 { x: 1.0, y: -4.0 } });
    Work::Prism(PrismAsk {
        profiles: Profiles { plane, regions: vec![square] },
        reach: PrismReach::ThroughAll { way: Way::Forward },
        combine: Combine::Cut,
    })
}

/// A cut through all of a body reads the exact box of the body; the session remembers it for a body of the same
/// blob. The cut made again on the body built again answers to the bit as the first, and as a session that never
/// saw the body.
#[test]
fn a_cut_through_all_answers_alike_with_the_box_remembered() {
    let first = {
        let mut k = Kernel::new();
        lying(&mut k);
        k.apply(Ask::on(Lands { body: OUT, from: LYING }, through_all(), Intent::RemovesVolumeInside)).expect("a cut");
        let once = k.volume(OUT);
        lying(&mut k);
        k.apply(Ask::on(Lands { body: OUT, from: LYING }, through_all(), Intent::RemovesVolumeInside)).expect("again");
        (once, k.volume(OUT))
    };
    let fresh = {
        let mut k = Kernel::new();
        lying(&mut k);
        k.apply(Ask::on(Lands { body: OUT, from: LYING }, through_all(), Intent::RemovesVolumeInside)).expect("a cut");
        k.volume(OUT)
    };
    assert_eq!(first.0.to_bits(), first.1.to_bits(), "the cut again: {} against {}", first.1, first.0);
    assert_eq!(first.0.to_bits(), fresh.to_bits(), "a fresh session: {fresh} against {}", first.0);
    assert!(first.0 < PI * RADIUS * RADIUS * LONG - 10.0, "the cut took the square through: {}", first.0);
}

/// The volume left by a square of side 2 under the cylinder cut upwards from z = -5 by `length` with `ends`.
fn cut_by(length: f64, ends: ToolEnds) -> f64 {
    let mut k = Kernel::new();
    lying(&mut k);
    let plane = Frame3 { origin: Point3 { x: 0.0, y: 0.0, z: -RADIUS }, ..Frame3::WORLD };
    let square = rectangle(Span2 { min: Point2 { x: -1.0, y: -6.0 }, max: Point2 { x: 1.0, y: -4.0 } });
    let reach = PrismReach::Span(ToolSpan { start: Length::mm(0.0), length: Length::mm(length), ends });
    let work =
        Work::Prism(PrismAsk { profiles: Profiles { plane, regions: vec![square] }, reach, combine: Combine::Cut });
    k.apply(Ask::on(Lands { body: OUT, from: LYING }, work, Intent::RemovesVolumeInside)).expect("the cut");
    k.volume(OUT)
}

/// A cut that ends a hundred-thousandth of a millimetre short of the curved far side is carried through it: it takes
/// as much as a cut well past it.
#[test]
fn a_cut_as_deep_as_a_curved_body_goes_through_it() {
    let through = cut_by(2.0 * RADIUS + 3.0, ToolEnds::OneSidedCut);
    let as_deep = cut_by(2.0 * RADIUS - 1e-5, ToolEnds::OneSidedCut);
    assert!((through - as_deep).abs() < 1e-6, "through {through}, as deep as the body {as_deep}");
}

/// A pocket a millimetre short of the curved far side keeps its depth: it takes what a tool of that span takes.
#[test]
fn a_pocket_short_of_a_curved_far_side_keeps_its_depth() {
    let pocket = cut_by(2.0 * RADIUS - 1.0, ToolEnds::OneSidedCut);
    let kept = cut_by(2.0 * RADIUS - 1.0, ToolEnds::Kept);
    let through = cut_by(2.0 * RADIUS + 3.0, ToolEnds::OneSidedCut);
    assert!((pocket - kept).abs() < 1e-6, "the pocket {pocket}, the tool as it is {kept}");
    assert!(pocket > through + 1e-3, "the pocket {pocket} left more than the cut through {through}");
}
