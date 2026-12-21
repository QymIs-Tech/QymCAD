//! A PART LAID WHERE THE PERSON WANTS IT: one copy moved along the table and turned about its upright line, the others
//! where they were; its box, its outline and its placement turned and moved alike; laid back, it stands where it stood;
//! saved and read, and brought in again, it keeps its turn; a part of any outline turns about a point of its own; a
//! move of no number or of no part is refused.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{Brought, bring_of, brought, span};
use proptest::prelude::*;
use qymcad_cam::{CamOp, CamRefusal, Lay, LayAsk, PartExtent, ReimportAsk, apply, read_section, write_section};
use qymcad_math::{Angle, Point3, Span3, Vec3};

/// How near two numbers computed by a turn and back are one, mm.
const NEAR: f64 = 1e-6;

/// The box of a part as it is measured.
fn measured(extent: PartExtent) -> Span3 {
    match extent {
        PartExtent::Measured(span) => span,
        PartExtent::Unmeasured => panic!("not measured"),
    }
}

/// Whether two points `gap` apart are one.
fn near(gap: Vec3) -> bool {
    gap.length() < NEAR
}

proptest! {
    #[test]
    fn a_part_laid_moves_and_turns_alone_and_laid_back_stands_where_it_stood(
        x in -500.0_f64..500.0,
        y in -500.0_f64..500.0,
        turn in -360.0_f64..360.0,
        dx in 1.0_f64..100.0,
        dy in 1.0_f64..100.0,
    ) {
        let first = span(Point3 { x: 0.0, y: 0.0, z: 0.0 }, Vec3 { x: dx, y: dy, z: 6.0 });
        let second = span(Point3 { x: 0.0, y: 0.0, z: 0.0 }, Vec3 { x: 30.0, y: 20.0, z: 6.0 });
        let Brought { section, parts } = brought(&[first, second]);
        let before = section.part(parts[0]).expect("the first").clone();
        let other = section.part(parts[1]).expect("the second").clone();
        let lay = Lay { by: Vec3 { x, y, z: 0.0 }, turn: Angle::degrees(turn) };
        let after = apply(&section, &CamOp::Lay(LayAsk { part: parts[0], lay })).expect("laid").section;
        let laid = after.part(parts[0]).expect("the first laid").clone();

        // the other part stays as it was
        prop_assert_eq!(after.part(parts[1]).expect("the second"), &other);
        // the middle of its box moves by the move, the box turned holds its corners turned
        let was = measured(before.extent);
        let now = measured(laid.extent);
        let middle = was.centre() + lay.by;
        prop_assert!(near(now.centre() - middle), "{:?} against {:?}", now.centre(), middle);
        let s = Angle::degrees(turn).to_radians().sin();
        let c = Angle::degrees(turn).to_radians().cos();
        let wide = dx * c.abs() + dy * s.abs();
        let deep = dx * s.abs() + dy * c.abs();
        prop_assert!((now.max.x - now.min.x - wide).abs() < NEAR, "{now:?}");
        prop_assert!((now.max.y - now.min.y - deep).abs() < NEAR, "{now:?}");
        prop_assert!((now.min.z - was.min.z).abs() < NEAR && (now.max.z - was.max.z).abs() < NEAR, "{now:?}");
        // a corner of the copy goes where the turn about the middle and the move take it
        let corner = was.min;
        let local = before.placed.inverse().point(corner);
        let from = corner - was.centre();
        let turned = Point3 {
            x: was.centre().x + from.x * c - from.y * s + x,
            y: was.centre().y + from.x * s + from.y * c + y,
            z: corner.z,
        };
        prop_assert!(near(laid.placed.point(local) - turned), "{:?} against {turned:?}", laid.placed.point(local));
        prop_assert!((laid.turned.to_degrees() - turn).abs() < NEAR, "{:?}", laid.turned);

        // laid back - moved back, then turned back - it stands where it stood
        let back_move = Lay { by: Vec3 { x: -x, y: -y, z: 0.0 }, turn: Angle::ZERO };
        let moved_back = apply(&after, &CamOp::Lay(LayAsk { part: parts[0], lay: back_move })).expect("moved").section;
        let back_turn = Lay { by: Vec3::ZERO, turn: Angle::degrees(-turn) };
        let back = apply(&moved_back, &CamOp::Lay(LayAsk { part: parts[0], lay: back_turn })).expect("back").section;
        let again = back.part(parts[0]).expect("back").clone();
        prop_assert!(near(again.placed.point(local) - before.placed.point(local)), "not back: {:?}", again.placed);
        prop_assert!(near(measured(again.extent).min - was.min) && near(measured(again.extent).max - was.max));
    }
}

#[test]
fn a_part_turned_keeps_its_turn_saved_and_read_and_brought_in_again() {
    let unit = span(Point3 { x: 0.0, y: 0.0, z: 0.0 }, Vec3 { x: 40.0, y: 10.0, z: 5.0 });
    let Brought { section, parts } = brought(&[unit]);
    let lay = Lay { by: Vec3 { x: 15.0, y: -5.0, z: 0.0 }, turn: Angle::degrees(90.0) };
    let laid = apply(&section, &CamOp::Lay(LayAsk { part: parts[0], lay })).expect("laid").section;
    let held = laid.part(parts[0]).expect("laid").clone();
    let read = read_section(&write_section(&laid).expect("written")).expect("read");
    assert_eq!(read.part(parts[0]), Some(&held), "the laying is lost by the file");
    // brought in again as it stands in the CAD, it is laid as far aside and turned as far
    let source = held.source;
    let copy = qymcad_cam::CopyHeld::Taken(std::sync::Arc::from(vec![7u8]));
    let body = qymcad_cam::Bring { recipe: qymcad_math::Bits128::of(7), copy, ..bring_of(source, unit) };
    let again = apply(&laid, &CamOp::Reimport(ReimportAsk { part: parts[0], body })).expect("again").section;
    let part = again.part(parts[0]).expect("again");
    let now = measured(part.extent);
    let was = measured(held.extent);
    assert!(near(now.min - was.min) && near(now.max - was.max), "brought in again it lies elsewhere: {now:?}, {was:?}");
    assert!((part.turned.to_degrees() - 90.0).abs() < NEAR, "its turn is lost: {:?}", part.turned);
}

#[test]
fn a_move_of_no_number_or_of_no_part_is_refused() {
    let unit = span(Point3 { x: 0.0, y: 0.0, z: 0.0 }, Vec3 { x: 10.0, y: 10.0, z: 5.0 });
    let Brought { section, parts } = brought(&[unit]);
    let wrong = Lay { by: Vec3 { x: f64::NAN, y: 0.0, z: 0.0 }, turn: Angle::ZERO };
    let refused = apply(&section, &CamOp::Lay(LayAsk { part: parts[0], lay: wrong })).err();
    assert_eq!(refused, Some(CamRefusal::NotLaid));
    let gone = apply(&section, &CamOp::Remove(qymcad_cam::RemoveAsk { part: parts[0] })).expect("out").section;
    let still = Lay { by: Vec3::ZERO, turn: Angle::ZERO };
    let refused = apply(&gone, &CamOp::Lay(LayAsk { part: parts[0], lay: still })).err();
    assert_eq!(refused, Some(CamRefusal::NoSuchPart { part: parts[0] }));
}

proptest! {
    #[test]
    fn a_part_of_any_outline_turns_about_a_point_of_its_own_and_turned_back_lies_as_it_was(
        tip_x in 0.0_f64..80.0,
        tip_y in 5.0_f64..60.0,
        first in -360.0_f64..360.0,
        second in -360.0_f64..360.0,
        x in -200.0_f64..200.0,
    ) {
        let Brought { section, parts } = brought(&[span(Point3::ORIGIN, Vec3 { x: 80.0, y: 60.0, z: 6.0 })]);
        let mut part = section.part(parts[0]).expect("the part").clone();
        // a triangle leaning to one side: its box's middle moves as it turns, the point it is laid by must not
        part.outline = vec![
            qymcad_math::Point2 { x: 0.0, y: 0.0 },
            qymcad_math::Point2 { x: 80.0, y: 0.0 },
            qymcad_math::Point2 { x: tip_x, y: tip_y },
        ];
        let middle = part.middle();
        let turned = part.laid(Lay { by: Vec3::ZERO, turn: Angle::degrees(first) });
        prop_assert!(near(turned.middle() - middle), "{:?} against {:?}", turned.middle(), middle);
        let moved = turned.laid(Lay { by: Vec3 { x, y: 0.0, z: 0.0 }, turn: Angle::degrees(second) });
        let goes = middle + Vec3 { x, y: 0.0, z: 0.0 };
        prop_assert!(near(moved.middle() - goes), "{:?} against {:?}", moved.middle(), goes);
        let back = moved.laid(Lay { by: Vec3 { x: -x, y: 0.0, z: 0.0 }, turn: Angle::degrees(-first - second) });
        // every corner of the outline has come back where it was
        let farthest = part
            .outline
            .iter()
            .map(|was| back.outline.iter().map(|now| (*was - *now).length()).fold(f64::INFINITY, f64::min))
            .fold(0.0, f64::max);
        prop_assert!(farthest < NEAR, "a corner came back {farthest} mm away: {:?}", back.outline);
        let whole_turn = Lay { by: Vec3::ZERO, turn: Angle::degrees(360.0) };
        let hundredth = Lay { by: Vec3 { x: 0.01, y: 0.0, z: 0.0 }, turn: Angle::ZERO };
        prop_assert!(whole_turn.is_still(), "a whole turn moves the part");
        prop_assert!(!hundredth.is_still(), "a hundredth of a mm leaves the part still");
    }
}
