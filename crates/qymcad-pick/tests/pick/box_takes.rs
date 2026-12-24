//! WHAT A BOX ON THE SHEET TAKES IS WHAT ITS CURVES READ POINT BY POINT SAY, and a curve wholly inside or wholly
//! outside the box is told without being crossed with its edges.

use qymcad_curve2::{Arc2, Closure, Curve, Segment2, SplineThrough, Sweep};
use qymcad_doc::{EntityRec, EntityUse, Id};
use qymcad_math::work::{WorkKind, counted};
use qymcad_math::{Angle, Point2};
use qymcad_pick::{BoxRule, Hit, ScreenBox, SketchHit, SketchKind, in_box_sheet};

use crate::kit::{Board, sheet_wants};

/// The corners of the box on the sheet, mm.
const LOW: Point2 = Point2 { x: -20.0, y: -15.0 };
/// The far corner of the box.
const HIGH: Point2 = Point2 { x: 25.0, y: 18.0 };
/// The points each curve is read at.
const READ: u32 = 4000;
/// A curve that comes this near an edge of the box without a point of it told in or out is left to the exact judgement,
/// mm.
const DOUBTFUL: f64 = 0.02;

/// A box drawn over the sheet, from the corner pressed to the one let go at.
#[derive(Clone, Copy)]
struct Drawn {
    from: Point2,
    to: Point2,
}

/// A window: drawn from the left to the right.
const WINDOW: Drawn = Drawn { from: LOW, to: HIGH };
/// A crossing box: drawn from the right to the left.
const CROSSING: Drawn = Drawn { from: HIGH, to: LOW };

/// The box `of` on the screen of `board`.
fn drawn(board: &Board, of: Drawn) -> ScreenBox {
    ScreenBox { from: board.sheet.project(of.from), to: board.sheet.project(of.to) }
}

/// The curves a box takes.
fn taken(board: &Board, frame: ScreenBox) -> Vec<Id<EntityRec>> {
    in_box_sheet(&board.scene(), frame, &sheet_wants(&[SketchKind::Curve]))
        .into_iter()
        .filter_map(
            |hit| {
                if let Hit::Sketch { hit: SketchHit::Curve { curve, .. }, .. } = hit { Some(curve) } else { None }
            },
        )
        .collect()
}

/// How deep `p` lies inside the box, mm; negative outside.
fn depth(p: Point2) -> f64 {
    (p.x - LOW.x).min(HIGH.x - p.x).min(p.y - LOW.y).min(HIGH.y - p.y)
}

/// A curve of each kind about `at`, of the size `size`.
fn curves_at(at: Point2, size: f64) -> [Curve; 4] {
    let step = |x: f64, y: f64| Point2 { x: at.x + x * size, y: at.y + y * size };
    let nodes = vec![at, step(0.7, 1.1), step(1.6, -0.4), step(2.2, 0.9)];
    let through = SplineThrough { nodes, handles: Vec::new(), closure: Closure::Open };
    let part = Sweep::Part(Angle::degrees(140.0));
    [
        Curve::Line(Segment2 { from: at, to: step(1.7, 0.8) }),
        Curve::Round(Arc2 { centre: at, radius: size, start: Angle::ZERO, sweep: Sweep::Whole }),
        Curve::Round(Arc2 { centre: at, radius: size, start: Angle::degrees(35.0), sweep: part }),
        Curve::Spline(qymcad_curve2::BSpline::through(&through).expect("a spline through its nodes")),
    ]
}

#[test]
fn a_box_takes_what_every_point_of_a_curve_says() {
    let mut faults = Vec::new();
    let (mut inside, mut across, mut outside) = (0, 0, 0);
    for k in 0..90_u32 {
        let at = Point2 { x: -37.3 + 8.1 * f64::from(k % 10), y: -31.7 + 7.7 * f64::from(k / 10) };
        for curve in curves_at(at, 2.0 + 1.9 * f64::from(k % 7)) {
            let range = curve.range();
            let depths = || {
                (0..=READ)
                    .map(|n| depth(curve.at(range.from + (range.to - range.from) * f64::from(n) / f64::from(READ))))
            };
            let (least, most) = (depths().fold(f64::INFINITY, f64::min), depths().fold(f64::NEG_INFINITY, f64::max));
            if least.abs() < DOUBTFUL || most.abs() < DOUBTFUL {
                continue;
            }
            match (least > 0.0, most > 0.0) {
                (true, _) => inside += 1,
                (false, true) => across += 1,
                (false, false) => outside += 1,
            }
            let mut board = Board::new();
            let id = board.curve(curve.clone(), EntityUse::Geometry);
            let window = drawn(&board, WINDOW);
            let crossing = drawn(&board, CROSSING);
            assert_eq!((window.rule(), crossing.rule()), (BoxRule::Window, BoxRule::Crossing), "GUARD: the rules");
            if taken(&board, window).contains(&id) != (least > 0.0) {
                faults.push(format!("a window and {curve:?}, {least} to {most} mm deep"));
            }
            if taken(&board, crossing).contains(&id) != (most > 0.0) {
                faults.push(format!("a crossing box and {curve:?}, {least} to {most} mm deep"));
            }
        }
    }
    assert!(inside > 20 && across > 20 && outside > 20, "GUARD: {inside} inside, {across} across, {outside} outside");
    assert!(faults.is_empty(), "{} faults: {faults:#?}", faults.len());
}

/// A CURVE THAT REACHES AN EDGE FROM INSIDE IS NOT WHOLLY INSIDE, and one that reaches it from outside is touched.
#[test]
fn a_curve_that_touches_an_edge_of_the_box_touches_the_box() {
    let mut board = Board::new();
    let from_inside = Curve::Line(Segment2 { from: Point2::ORIGIN, to: Point2 { x: HIGH.x, y: 3.0 } });
    let from_outside =
        Curve::Line(Segment2 { from: Point2 { x: HIGH.x + 9.0, y: 5.0 }, to: Point2 { x: HIGH.x, y: 5.0 } });
    let inner = board.curve(from_inside, EntityUse::Geometry);
    let outer = board.curve(from_outside, EntityUse::Geometry);
    assert_eq!(taken(&board, drawn(&board, WINDOW)), Vec::new(), "a window");
    assert_eq!(taken(&board, drawn(&board, CROSSING)), vec![inner, outer], "a crossing box");
}

/// A CURVE CLEAR OF THE EDGES IS NOT CROSSED WITH THEM. Reported behaviour: a box over a drawing of 3 236 splines took
/// 0.4 s to let go.
#[test]
fn a_box_over_splines_clear_of_its_edges_lays_none_of_them() {
    let mut board = Board::new();
    for k in 0..60_u32 {
        let at = Point2 { x: -60.0 + 11.0 * f64::from(k % 12), y: -8.0 + 4.0 * f64::from(k / 12) };
        let [.., spline] = curves_at(at, 1.0);
        let clear = spline.held_in();
        let qymcad_math::Box2::Spanned(held) = clear else { panic!("a spline fills a box") };
        let edges_clear = [LOW.x, HIGH.x].iter().all(|edge| held.max.x < *edge || held.min.x > *edge);
        if edges_clear && held.min.y > LOW.y && held.max.y < HIGH.y {
            board.curve(spline, EntityUse::Geometry);
        }
    }
    let all = board.sketch.curves.len();
    for corners in [WINDOW, CROSSING] {
        let frame = drawn(&board, corners);
        let done = counted(|| taken(&board, frame));
        assert!(done.answer.len() > 10 && done.answer.len() < all, "GUARD: {} of {all} taken", done.answer.len());
        assert_eq!(done.work.of(WorkKind::CurveLaid), 0, "splines laid to be crossed with a box clear of them");
    }
}
