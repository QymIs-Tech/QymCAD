//! HOW FAR A PICK REACHES: the radius of every role comes from the one table, ordered by what aiming at it means, and
//! the person's pick precision narrows or widens every role - checked by a hit, not only by the numbers: a point
//! clicked 12 px past is missed with fine aiming (7 px) and caught with coarse (15 px).
//!
//! The fourth, `no_pick_radius_is_a_number_in_place`, read the source text for typed radii; here a radius exists only
//! in [`ReachTable`], whose roles every hit names.

use qymcad_curve2::{Curve, Segment2};
use qymcad_doc::EntityUse;
use qymcad_math::Point2;
use qymcad_pick::{Hit, PointerAt, Reach, ReachTable, SketchHit, SketchKind, pick_sheet};
use qymcad_settings::PickPrecision;
use qymcad_view::ScreenVec;

use crate::kit::{Board, NORMAL, sheet_wants};

/// The radius of `role` at `precision`, in logical points.
fn radius(precision: PickPrecision, role: Reach) -> f64 {
    ReachTable { precision }.px(role).points
}

#[test]
fn the_roles_are_ordered_the_way_aiming_works() {
    let mut faults = Vec::new();
    if radius(PickPrecision::Normal, Reach::Point) <= radius(PickPrecision::Normal, Reach::Curve) {
        faults.push("a point is harder to aim at than a line: its radius must be the larger".to_owned());
    }
    if radius(PickPrecision::Normal, Reach::Guide) >= radius(PickPrecision::Normal, Reach::Curve) {
        faults.push("a guide runs across the sheet: a curve's radius takes clicks off geometry".to_owned());
    }
    for role in Reach::ALL {
        let points = NORMAL.px(role).points;
        let sensible = points > 0.0 && points < 40.0;
        if !sensible {
            faults.push(format!("the radius of {role:?} is outside common sense: {points} px"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn the_precision_setting_scales_every_role() {
    let mut faults = Vec::new();
    for role in Reach::ALL {
        let fine = radius(PickPrecision::Fine, role);
        let normal = radius(PickPrecision::Normal, role);
        let coarse = radius(PickPrecision::Coarse, role);
        if fine >= normal || coarse <= normal {
            faults.push(format!("{role:?}: fine {fine}, normal {normal}, coarse {coarse} px"));
        }
    }
    assert!(faults.is_empty(), "the precision does not narrow and widen every role: {faults:#?}");
}

#[test]
fn the_setting_actually_reaches_the_picking() {
    // a line from zero: its end at zero is what is caught, the click 12 px past it along the line
    let mut board = Board::new();
    board.curve(Curve::Line(Segment2 { from: Point2::ORIGIN, to: p!(20.0, 0.0) }), EntityUse::Geometry);
    let end = board.stands_at(Point2::ORIGIN).expect("the start of the line");
    let zero = board.pointer(Point2::ORIGIN);
    let miss = PointerAt { screen: zero.screen.moved(ScreenVec { x: 12.0, y: 0.0 }), modifiers: zero.modifiers };
    let wants = sheet_wants(&[SketchKind::Point]);
    let scene = board.scene();
    let caught = Some(Hit::Sketch { sketch: board.sketch.sketch, hit: SketchHit::Point(end) });
    let fine = pick_sheet(&scene, miss, &wants, &ReachTable { precision: PickPrecision::Fine });
    let coarse = pick_sheet(&scene, miss, &wants, &ReachTable { precision: PickPrecision::Coarse });
    let mut faults = Vec::new();
    if fine.is_some() {
        let points = radius(PickPrecision::Fine, Reach::Point);
        faults.push(format!("with fine aiming a click 12 px away caught {fine:?} (radius {points} px)"));
    }
    if coarse != caught {
        let points = radius(PickPrecision::Coarse, Reach::Point);
        faults.push(format!("with coarse aiming a click 12 px away took {coarse:?}, not the end (radius {points} px)"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
