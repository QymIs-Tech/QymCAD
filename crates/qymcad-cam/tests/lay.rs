//! A PART LAID WHERE THE PERSON WANTS IT: one copy moved along the table and turned about its upright line, the others
//! where they were; its box, its outline and its placement turned and moved alike; laid back, it stands where it stood;
//! saved and read, and brought in again, it keeps its turn; a part of any outline turns about a point of its own; a
//! move of no number or of no part is refused.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{Brought, bring_of, brought, span};
use proptest::prelude::*;
use qymcad_cam::{CamOp, CamRefusal, Lay, LayAsk, PartExtent, ReimportAsk, apply, read_section, write_section};
use qymcad_math::{Angle, Box3, Placement, Point3, Rotation3, Span3, Unit3, Vec3, XyzTurns};

/// A tip by hand and a turn in the CAD, one row of a table.
#[derive(Clone, Copy)]
struct Pair {
    tip: Rotation3,
    turn: Rotation3,
}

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
        let lay = Lay { by: Vec3 { x, y, z: 0.0 }, turn: Angle::degrees(turn), tip: Rotation3::IDENTITY };
        let laid = LayAsk { part: parts[0], drawn: Vec::new(), lay };
        let after = apply(&section, &CamOp::Lay(laid)).expect("laid").section;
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
        let back_move = Lay { by: Vec3 { x: -x, y: -y, z: 0.0 }, turn: Angle::ZERO, tip: Rotation3::IDENTITY };
        let laid = LayAsk { part: parts[0], drawn: Vec::new(), lay: back_move };
        let moved_back = apply(&after, &CamOp::Lay(laid)).expect("moved").section;
        let back_turn = Lay { by: Vec3::ZERO, turn: Angle::degrees(-turn), tip: Rotation3::IDENTITY };
        let laid = LayAsk { part: parts[0], drawn: Vec::new(), lay: back_turn };
        let back = apply(&moved_back, &CamOp::Lay(laid)).expect("back").section;
        let again = back.part(parts[0]).expect("back").clone();
        prop_assert!(near(again.placed.point(local) - before.placed.point(local)), "not back: {:?}", again.placed);
        prop_assert!(near(measured(again.extent).min - was.min) && near(measured(again.extent).max - was.max));
    }
}

#[test]
fn a_part_turned_keeps_its_turn_saved_and_read_and_brought_in_again() {
    let unit = span(Point3 { x: 0.0, y: 0.0, z: 0.0 }, Vec3 { x: 40.0, y: 10.0, z: 5.0 });
    let Brought { section, parts } = brought(&[unit]);
    let lay = Lay { by: Vec3 { x: 15.0, y: -5.0, z: 0.0 }, turn: Angle::degrees(90.0), tip: Rotation3::IDENTITY };
    let laid = apply(&section, &CamOp::Lay(LayAsk { part: parts[0], drawn: Vec::new(), lay })).expect("laid").section;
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

/// BROUGHT IN AGAIN AFTER ITS PART WAS TURNED IN THE CAD, THE COPY LIES AS THE PART STANDS NOW, whatever turn the
/// person gave it on the table: a turn about X, Y or Z in the CAD keeps the shape and the recipe, yet is a change; no
/// turn in the CAD is no change and is refused so. Reported behaviour: a part turned in the CAD and brought in again
/// stayed as it was, while taken out and brought in anew it lay turned.
#[test]
fn a_part_turned_in_the_cad_is_brought_in_again_turned_and_one_not_turned_is_unchanged() {
    let unit = span(Point3::ORIGIN, Vec3 { x: 40.0, y: 10.0, z: 5.0 });
    let in_cad = [
        Rotation3::IDENTITY,
        Rotation3::about(Unit3::X, Angle::degrees(90.0)),
        Rotation3::about(Unit3::Y, Angle::degrees(90.0)),
        Rotation3::about(Unit3::Z, Angle::degrees(30.0)),
    ];
    let tips = [Rotation3::IDENTITY, Rotation3::about(Unit3::X, Angle::degrees(90.0))];
    for by_hand in [0.0, 90.0, 37.0] {
        for turn in tips.into_iter().flat_map(|tip| in_cad.map(|turn| Pair { tip, turn })) {
            let Pair { tip, turn } = turn;
            let Brought { section, parts } = brought(&[unit]);
            let lay = Lay { by: Vec3::ZERO, turn: Angle::degrees(by_hand), tip };
            let laid =
                apply(&section, &CamOp::Lay(LayAsk { part: parts[0], drawn: Vec::new(), lay })).expect("laid").section;
            let held = laid.part(parts[0]).expect("laid").clone();
            let placed = Placement { rotation: turn, shift: Vec3::ZERO };
            let body = qymcad_cam::Bring { placed, ..bring_of(held.source, unit) };
            let again = apply(&laid, &CamOp::Reimport(ReimportAsk { part: parts[0], body }));
            if turn.is_identity() {
                assert_eq!(again.err(), Some(CamRefusal::Unchanged { part: parts[0] }), "{by_hand} deg by hand");
            } else {
                let part = again.unwrap_or_else(|why| panic!("{by_hand} deg by hand, {turn:?}: {why:?}")).section;
                let now = part.part(parts[0]).expect("again").placed.rotation;
                let wanted = Rotation3::about(Unit3::Z, Angle::degrees(by_hand)).after(tip).after(turn);
                let apart = wanted.inverse().after(now).vector().length();
                assert!(apart < 1e-9, "{by_hand} deg by hand, {turn:?}: the copy lies {apart} rad off");
            }
        }
    }
}

/// A PART TIPPED OVER ONTO ANOTHER SIDE LIES ON THE TABLE AS LOW AS IT LAY: its box turned with it - a quarter turn
/// about X swaps its depth and its height, about Y its width and its height - its middle kept along X and Y, its
/// bottom at the height it had; tipped back, it stands where it stood. Reported behaviour: a cylinder could not be
/// laid on its side in the vice, the tool offering no turn but about the upright line.
#[test]
fn a_part_tipped_over_lies_on_another_side_as_low_as_it_lay_and_tipped_back_stands_as_it_stood() {
    let unit = span(Point3 { x: 10.0, y: 20.0, z: 3.0 }, Vec3 { x: 40.0, y: 10.0, z: 5.0 });
    for axis in [Unit3::X, Unit3::Y] {
        for quarter in [90.0, -90.0, 270.0] {
            let Brought { section, parts } = brought(&[unit]);
            let held = section.part(parts[0]).expect("brought").clone();
            let was = measured(held.extent);
            let tip = Rotation3::about(axis, Angle::degrees(quarter));
            let lay = Lay { by: Vec3::ZERO, turn: Angle::ZERO, tip };
            let tipped = apply(&section, &CamOp::Lay(LayAsk { part: parts[0], drawn: Vec::new(), lay }))
                .expect("tipped")
                .section;
            let part = tipped.part(parts[0]).expect("tipped").clone();
            let now = measured(part.extent);
            let size = |box3: Span3| box3.max - box3.min;
            let swapped = if axis == Unit3::X {
                Vec3 { x: size(was).x, y: size(was).z, z: size(was).y }
            } else {
                Vec3 { x: size(was).z, y: size(was).y, z: size(was).x }
            };
            assert!(near(size(now) - swapped), "{axis:?} {quarter} deg: {now:?} against {swapped:?}");
            assert!((now.min.z - was.min.z).abs() < NEAR, "{axis:?} {quarter} deg: lifted or sunk to {now:?}");
            let middle = now.centre() - was.centre();
            assert!(middle.x.abs() < NEAR && middle.y.abs() < NEAR, "{axis:?} {quarter} deg: moved by {middle:?}");
            let back = Lay { by: Vec3::ZERO, turn: Angle::ZERO, tip: tip.inverse() };
            let again = apply(&tipped, &CamOp::Lay(LayAsk { part: parts[0], drawn: Vec::new(), lay: back }))
                .expect("back")
                .section;
            let stood = again.part(parts[0]).expect("back").clone();
            assert!(stood.placed.rotation.inverse().after(held.placed.rotation).is_identity(), "{axis:?} {quarter}");
            assert!(near(measured(stood.extent).min - was.min) && near(measured(stood.extent).max - was.max));
            assert!(stood.tipped.is_identity(), "{axis:?} {quarter} deg: still tipped {:?}", stood.tipped);
        }
    }
}

/// A PART LAID TO A TIP ASKED LIES TIPPED AS ASKED, whatever it lay tipped and turned before: the tip from where it
/// lies to the one asked ([`qymcad_cam::ImportedPart::tip_to`]) leaves it tipped as asked, and the tip to the one it
/// has changes nothing. Reported behaviour: the turns about X and Y of the tool showed 0 after a part was laid on its
/// side, as if the tip was not kept.
#[test]
fn a_part_laid_to_the_tip_asked_lies_tipped_as_asked_from_any_tip_and_turn() {
    let unit = span(Point3 { x: 10.0, y: 20.0, z: 3.0 }, Vec3 { x: 40.0, y: 10.0, z: 5.0 });
    let turns =
        |x: f64, y: f64| Rotation3::from_turns(XyzTurns { x: Angle::degrees(x), y: Angle::degrees(y), z: Angle::ZERO });
    for before in [turns(0.0, 0.0), turns(90.0, 0.0), turns(0.0, -90.0), turns(30.0, 45.0)] {
        for turn in [0.0, 35.0, -90.0] {
            for asked in [turns(0.0, 0.0), turns(90.0, 0.0), turns(-90.0, 90.0), turns(15.0, -60.0)] {
                let Brought { section, parts } = brought(&[unit]);
                let lay = |section: &qymcad_cam::CamSection, lay| {
                    apply(section, &CamOp::Lay(LayAsk { part: parts[0], drawn: Vec::new(), lay }))
                        .expect("laid")
                        .section
                };
                let first = Lay { by: Vec3::ZERO, turn: Angle::degrees(turn), tip: before };
                let laid = lay(&section, first);
                let held = laid.part(parts[0]).expect("laid").clone();
                assert!(held.tip_to(held.tipped).is_identity(), "{turn} deg: the tip it has moves it");
                let to = Lay { by: Vec3::ZERO, turn: Angle::ZERO, tip: held.tip_to(asked) };
                let now = lay(&laid, to).part(parts[0]).expect("laid").clone();
                assert!(now.tipped.inverse().after(asked).is_identity(), "{turn} deg: tipped {:?}", now.tipped);
                assert!((now.turned.to_degrees() - held.turned.to_degrees()).abs() < 1e-9, "{turn} deg: turned");
            }
        }
    }
}

/// The corners of a wedge in its own frame: a right triangle 40 along X and 30 up, 20 deep along Y.
fn wedge() -> Vec<Point3> {
    let side = |y: f64| [Point3 { x: 0.0, y, z: 0.0 }, Point3 { x: 40.0, y, z: 0.0 }, Point3 { x: 0.0, y, z: 30.0 }];
    side(0.0).into_iter().chain(side(20.0)).collect()
}

/// A COPY TIPPED OVER RESTS ON ITS OWN SHAPE AND IS MEASURED BY IT, whatever its tip and its turn: a wedge laid with
/// its corners known - its box is the box of its corners as they lie, its bottom where it was, its middle moved by the
/// move alone - and laid back it is the wedge it was, box for box. Laid on its slope it is 24 high, 50 along that
/// slope. Reported behaviour: a part laid on a slanted face would hang over the table by what the prism of its outline
/// has more than the part.
#[test]
fn a_wedge_tipped_over_rests_on_its_own_corners_and_laid_back_is_as_it_was() {
    let angles = |x: f64, y: f64| XyzTurns { x: Angle::degrees(x), y: Angle::degrees(y), z: Angle::ZERO };
    let slope = (30.0_f64 / 40.0).atan().to_degrees();
    let unit = span(Point3::ORIGIN, Vec3 { x: 40.0, y: 20.0, z: 30.0 });
    for turns in [angles(180.0, slope), angles(0.0, 37.0), angles(90.0, 0.0), angles(20.0, -65.0)] {
        for turn in [0.0, 35.0] {
            let Brought { section, parts } = brought(&[unit]);
            let held = section.part(parts[0]).expect("brought").clone();
            let was = measured(held.extent);
            let laid = |section: &qymcad_cam::CamSection, lay| {
                let ask = LayAsk { part: parts[0], drawn: wedge(), lay };
                apply(section, &CamOp::Lay(ask)).expect("laid").section
            };
            let by = Vec3 { x: 15.0, y: -5.0, z: 0.0 };
            let tipped = laid(&section, Lay { by, turn: Angle::degrees(turn), tip: Rotation3::from_turns(turns) });
            let part = tipped.part(parts[0]).expect("tipped").clone();
            let now = measured(part.extent);
            let Box3::Spanned(own) = Box3::of_points(wedge().into_iter().map(|at| part.placed.point(at))) else {
                panic!("the wedge has corners")
            };
            assert!(near(own.min - now.min) && near(own.max - now.max), "{turns:?} {turn}: {now:?}, it is {own:?}");
            assert!((own.min.z - was.min.z).abs() < NEAR, "{turns:?} {turn}: it rests at {}", own.min.z);
            let goes = part.middle() - held.middle() - by;
            assert!(goes.x.abs() < NEAR && goes.y.abs() < NEAR, "{turns:?} {turn}: its middle is off by {goes:?}");
            if turns == angles(180.0, slope) && turn.abs() < NEAR {
                let size = now.max - now.min;
                assert!(near(size - Vec3 { x: 50.0, y: 20.0, z: 24.0 }), "on its slope it is {size:?}");
            }
            let back = Lay { by: -by, turn: Angle::degrees(-turn), tip: part.tip_to(Rotation3::IDENTITY) };
            let stood = measured(laid(&tipped, back).part(parts[0]).expect("back").extent);
            assert!(near(stood.min - was.min) && near(stood.max - was.max), "{turns:?} {turn}: back it is {stood:?}");
        }
    }
}

#[test]
fn a_move_of_no_number_or_of_no_part_is_refused() {
    let unit = span(Point3 { x: 0.0, y: 0.0, z: 0.0 }, Vec3 { x: 10.0, y: 10.0, z: 5.0 });
    let Brought { section, parts } = brought(&[unit]);
    let wrong = Lay { by: Vec3 { x: f64::NAN, y: 0.0, z: 0.0 }, turn: Angle::ZERO, tip: Rotation3::IDENTITY };
    let refused = apply(&section, &CamOp::Lay(LayAsk { part: parts[0], drawn: Vec::new(), lay: wrong })).err();
    assert_eq!(refused, Some(CamRefusal::NotLaid));
    let gone = apply(&section, &CamOp::Remove(qymcad_cam::RemoveAsk { part: parts[0] })).expect("out").section;
    let still = Lay { by: Vec3::ZERO, turn: Angle::ZERO, tip: Rotation3::IDENTITY };
    let refused = apply(&gone, &CamOp::Lay(LayAsk { part: parts[0], drawn: Vec::new(), lay: still })).err();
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
        let turned = part.laid(Lay { by: Vec3::ZERO, turn: Angle::degrees(first), tip: Rotation3::IDENTITY });
        prop_assert!(near(turned.middle() - middle), "{:?} against {:?}", turned.middle(), middle);
        let along = Vec3 { x, y: 0.0, z: 0.0 };
        let moved = turned.laid(Lay { by: along, turn: Angle::degrees(second), tip: Rotation3::IDENTITY });
        let goes = middle + Vec3 { x, y: 0.0, z: 0.0 };
        prop_assert!(near(moved.middle() - goes), "{:?} against {:?}", moved.middle(), goes);
        let all_back = Angle::degrees(-first - second);
        let back = moved.laid(Lay { by: Vec3 { x: -x, y: 0.0, z: 0.0 }, turn: all_back, tip: Rotation3::IDENTITY });
        // every corner of the outline has come back where it was
        let farthest = part
            .outline
            .iter()
            .map(|was| back.outline.iter().map(|now| (*was - *now).length()).fold(f64::INFINITY, f64::min))
            .fold(0.0, f64::max);
        prop_assert!(farthest < NEAR, "a corner came back {farthest} mm away: {:?}", back.outline);
        let whole_turn = Lay { by: Vec3::ZERO, turn: Angle::degrees(360.0), tip: Rotation3::IDENTITY };
        let hundredth = Lay { by: Vec3 { x: 0.01, y: 0.0, z: 0.0 }, turn: Angle::ZERO, tip: Rotation3::IDENTITY };
        prop_assert!(whole_turn.is_still(), "a whole turn moves the part");
        prop_assert!(!hundredth.is_still(), "a hundredth of a mm leaves the part still");
    }
}
