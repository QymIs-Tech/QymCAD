//! The bounds of an arc run on to the end of the piece beside it ([`super::reswept`], [`super::close_joints`]): an end
//! moved along the circle by a little holds exactly, an end farther than [`super::PIECE_GAP`] or past the start does
//! not move the arc, and two arcs meeting are left as they are.

use qymcad_math::{Angle, Point2, tol};

use super::{PIECE_GAP, close_joints, reswept};
use crate::{Arc2, BSpline, Closure, Curve, Ends2, SplineThrough, Sweep, TaggedEdge};

/// The arc of radius 2 about the origin from 0 to `degrees`, counter-clockwise.
fn arc(degrees: f64) -> Arc2 {
    Arc2 { centre: Point2::ORIGIN, radius: 2.0, start: Angle::ZERO, sweep: Sweep::Part(Angle::degrees(degrees)) }
}

/// The point of the circle of radius 2 about the origin at `degrees`.
fn on_circle(degrees: f64) -> Point2 {
    let turn = Angle::degrees(degrees);
    Point2 { x: 2.0 * turn.cos(), y: 2.0 * turn.sin() }
}

/// The ends of `arc`.
fn ends_of(arc: Arc2) -> Ends2 {
    Curve::Round(arc).ends().expect("an arc has ends")
}

#[test]
fn an_end_moved_a_little_along_the_circle_holds_exactly() {
    let was = arc(45.0);
    let start = ends_of(was).start;
    // the end 4e-3 on along the circle, 2e-5 off it, as the copy of a spline met the joint arc of a chain offset
    let wanted = on_circle(45.0 + 0.004_f64.to_degrees() / 2.0) + (on_circle(45.0) - Point2::ORIGIN) * 1e-5;
    let closed = reswept(&was, Ends2 { start, end: wanted }).expect("run on");
    let now = ends_of(closed);
    assert!(now.start.distance(start) < 1e-12 && now.end.distance(wanted) < 1e-12, "{now:?}");
}

#[test]
fn an_end_farther_than_the_gap_of_a_piece_leaves_the_arc() {
    let was = arc(45.0);
    let start = ends_of(was).start;
    let far = 2.0 * PIECE_GAP.mm / 2.0;
    let wanted = on_circle(45.0 + far.to_degrees());
    assert!(reswept(&was, Ends2 { start, end: wanted }).is_none(), "an end {} mm on was taken", 2.0 * far);
}

#[test]
fn a_short_arc_never_turns_the_long_way_round() {
    // an arc of 0.1 deg of radius 2 (3.5e-3 long) asked to end 5e-3 back past its start
    let was = arc(0.1);
    let start = ends_of(was).start;
    let back = on_circle(-(0.005_f64 / 2.0).to_degrees());
    assert!(reswept(&was, Ends2 { start, end: back }).is_none(), "the short arc turned round");
}

#[test]
fn two_arcs_meeting_a_hair_apart_are_left_as_they_are() {
    let first = arc(45.0);
    let second = Arc2 { start: Angle::degrees(45.0 + 1e-10), ..arc(45.0) };
    let mut edges =
        vec![TaggedEdge { curve: Curve::Round(first), tag: 0_u32 }, TaggedEdge { curve: Curve::Round(second), tag: 1 }];
    close_joints(&mut edges, Closure::Open);
    assert_eq!(edges[0].curve, Curve::Round(first), "the first arc was moved");
    assert_eq!(edges[1].curve, Curve::Round(second), "the second arc was moved");
    // beside a spline the same arc is run on to it
    let nodes = vec![on_circle(45.0 + 1e-3), Point2 { x: 0.0, y: 5.0 }, Point2 { x: -3.0, y: 6.0 }];
    let spline =
        BSpline::through(&SplineThrough { nodes, handles: Vec::new(), closure: Closure::Open }).expect("a spline");
    let mut beside = vec![
        TaggedEdge { curve: Curve::Round(first), tag: 0_u32 },
        TaggedEdge { curve: Curve::Spline(spline), tag: 1 },
    ];
    close_joints(&mut beside, Closure::Open);
    let end = beside[0].curve.ends().expect("the arc's ends").end;
    let start = beside[1].curve.ends().expect("the spline's ends").start;
    assert!(end.distance(start) <= tol::SAME_POINT.mm, "beside the spline the arc ends {:e} off", end.distance(start));
}
