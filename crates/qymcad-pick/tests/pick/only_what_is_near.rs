//! What stands far from the pointer costs a pick and a snap nothing and changes no answer of theirs; a crossing under
//! a point nearer than it is not looked for.

use qymcad_curve2::{Arc2, BSpline, Closure, Curve, Segment2, SplineThrough, Sweep};
use qymcad_doc::{BodyRef, BodySlot, EntityUse, ItemRef, NameId, Node};
use qymcad_math::work::{Counted, WorkKind, counted};
use qymcad_math::{Angle, Frame3, Point2, Vec2};
use qymcad_pick::{
    Hit, PickScope, ReferencePoint, SheetReference, SketchHit, SketchKind, WantKind, Wants, pick_sheet, snap_sheet,
};
use qymcad_select::SubRef;

use crate::kit::{Board, NORMAL, sheet_wants, snap_ask};

/// The spline through `nodes`.
fn spline(nodes: Vec<Point2>) -> Curve {
    let through = SplineThrough { nodes, handles: Vec::new(), closure: Closure::Open };
    Curve::Spline(BSpline::through(&through).expect("a spline through its nodes"))
}

/// A sheet with two splines crossing, a line and a circle about its zero, and `far` curves of three kinds a hundred
/// millimetres off and farther.
fn board(far: u32) -> Board {
    let mut board = Board::new();
    let near = [
        spline(vec![p!(-20.0, -10.0), p!(0.0, 1.0), p!(20.0, 10.0)]),
        spline(vec![p!(-20.0, 10.0), p!(0.0, -1.0), p!(20.0, -10.0)]),
        Curve::Line(Segment2 { from: p!(-20.0, 14.3), to: p!(17.0, 14.3) }),
        Curve::Round(Arc2 { centre: p!(0.4, 30.2), radius: 6.0, start: Angle::ZERO, sweep: Sweep::Whole }),
    ];
    for curve in near {
        board.curve(curve, EntityUse::Geometry);
    }
    for k in 0..far {
        let at = p!(100.0 + 9.0 * f64::from(k % 20), 100.0 + 9.0 * f64::from(k / 20));
        let curve = match k % 3 {
            0 => Curve::Line(Segment2 { from: at, to: p!(at.x + 3.3, at.y + 2.1) }),
            1 => Curve::Round(Arc2 { centre: at, radius: 2.0, start: Angle::ZERO, sweep: Sweep::Whole }),
            _ => spline(vec![at, p!(at.x + 2.0, at.y + 3.0), p!(at.x + 4.0, at.y)]),
        };
        board.curve(curve, EntityUse::Geometry);
    }
    board
}

/// WHAT STANDS FAR OFF IS NOT MEASURED: the pointer on a point, a curve, a crossing, a middle, a quadrant and nothing
/// takes and snaps to the same over ten far curves and over four hundred, for the same work. Reported behaviour: over
/// an imported drawing of 3 236 splines every move of the pointer measured every point and curve of it.
#[test]
fn a_pick_and_a_snap_measure_what_is_near_the_pointer_alone() {
    let few = board(10);
    let many = board(400);
    let wants = sheet_wants(&[
        SketchKind::Point,
        SketchKind::Curve,
        SketchKind::Crossing,
        SketchKind::Midpoint,
        SketchKind::Quadrant,
    ]);
    let places = [
        ("an end", p!(-20.2, 14.1), 1),
        ("a line", p!(9.0, 14.5), 1),
        ("a middle", p!(-1.4, 14.4), 1),
        ("a crossing", p!(-1.8, 0.3), 1),
        ("a quadrant", p!(6.5, 30.4), 1),
        ("a spline", p!(12.0, 6.7), 0),
        ("nothing", p!(-40.0, -33.4), 0),
    ];
    let mut faults = Vec::new();
    for (what, at, least) in places {
        let picked = |board: &Board| counted(|| pick_sheet(&board.scene(), board.pointer(at), &wants, &NORMAL));
        let snapped =
            |board: &Board| counted(|| snap_sheet(&board.scene(), &snap_ask(board.pointer(at), None), &NORMAL));
        faults.extend(told(what, &Boards { few: picked(&few), many: picked(&many) }, least));
        faults.extend(told(what, &Boards { few: snapped(&few), many: snapped(&many) }, least));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The edge numbered `k` of `body` laid on the sheet from `at`: a run of three pieces.
fn edge(body: BodyRef, k: u32, at: Point2) -> SheetReference {
    let along = [p!(at.x, at.y), p!(at.x + 3.0, at.y + 1.0), p!(at.x + 6.0, at.y + 1.0), p!(at.x + 9.0, at.y)];
    let points = along.map(|on_sheet| ReferencePoint { on_sheet, in_world: Frame3::WORLD.lift(on_sheet) }).to_vec();
    SheetReference::new(ItemRef::Body(body), SubRef::edge(body, NameId::from_bits(u64::from(k) + 1)), points)
}

/// THE EDGES OF A BODY FAR FROM THE POINTER ARE NOT MEASURED: a tool that projects edges takes the edge under the
/// pointer, and nothing on an empty place, for the same work whether the body has ten more edges or four hundred.
#[test]
fn a_pick_of_an_edge_measures_the_edges_near_the_pointer_alone() {
    let with = |far: u32| {
        let mut board = Board::new();
        let body = BodyRef { node: board.fresh::<Node>(), slot: BodySlot::OWN };
        board.sketch.references.push(edge(body, 0, p!(-4.0, 6.0)));
        let off = |k: u32| p!(100.0 + 12.0 * f64::from(k % 20), 100.0 + 9.0 * f64::from(k / 20));
        board.sketch.references.extend((1..=far).map(|k| edge(body, k, off(k))));
        board
    };
    let (few, many) = (with(10), with(400));
    let wants = Wants { kinds: vec![WantKind::Edge], scope: PickScope::InContext };
    let mut faults = Vec::new();
    for (what, at, least) in [("an edge", p!(0.5, 7.2), 1), ("nothing", p!(-40.0, -33.4), 0)] {
        let picked = |board: &Board| counted(|| pick_sheet(&board.scene(), board.pointer(at), &wants, &NORMAL));
        let asked = Boards { few: picked(&few), many: picked(&many) };
        if (least > 0) != matches!(asked.few.answer, Some(Hit::Edge { .. })) {
            faults.push(format!("GUARD: {what}: {:?}", asked.few.answer));
        }
        faults.extend(told(what, &asked, least));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// One question answered over few far curves and over many.
struct Boards<T> {
    few: Counted<T>,
    many: Counted<T>,
}

/// What is wrong with the answer over many curves against that over few: another answer, more work of any kind, or
/// fewer than `least` places measured by either, where the count would hold nothing.
fn told<T: PartialEq + std::fmt::Debug>(what: &str, asked: &Boards<T>, least: u64) -> Vec<String> {
    let Boards { few, many } = asked;
    let mut faults = Vec::new();
    if few.answer != many.answer {
        faults.push(format!("{what}: {:?} over few, {:?} over many", few.answer, many.answer));
    }
    let grown = many.work.grown_past(few.work, 1);
    if !grown.is_empty() {
        faults.push(format!("{what}: {grown:?}"));
    }
    if few.work.of(WorkKind::PlaceTried) < least {
        faults.push(format!("GUARD: {what}: nothing measured"));
    }
    faults
}

/// A CROSSING FARTHER THAN THE POINT UNDER THE POINTER IS NOT LOOKED FOR: a point alone, splines running out from a
/// ring 6 px about it, the pointer on the point - the point is taken and no spline is met.
#[test]
fn over_a_point_no_crossing_farther_than_it_is_looked_for() {
    let mut board = Board::new();
    let hub = board.point(Point2::ORIGIN);
    for k in 0..24_u32 {
        let way = |part: f64, reach: f64| {
            Point2::ORIGIN + Vec2::at_heading(Angle::degrees(15.0 * (f64::from(k) + part))) * reach
        };
        board.curve(spline(vec![way(0.0, 1.5), way(0.3, 10.0), way(0.0, 20.0)]), EntityUse::Geometry);
    }
    let wants = sheet_wants(&[SketchKind::Point, SketchKind::Crossing]);
    let done = counted(|| pick_sheet(&board.scene(), board.pointer(Point2::ORIGIN), &wants, &NORMAL));
    assert_eq!(done.answer, Some(Hit::Sketch { sketch: board.sketch.sketch, hit: SketchHit::Point(hub) }));
    assert_eq!(done.work.of(WorkKind::CurveLaid), 0, "splines laid to be met under a point nearer than they pass");
}
