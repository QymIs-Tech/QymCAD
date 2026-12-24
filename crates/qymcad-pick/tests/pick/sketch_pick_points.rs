//! THE PLACES OF A SKETCH PICKED AS THEIR OWN THINGS: the middle of a line is taken as the line at its middle and a
//! click elsewhere on it as the line; the centre lines of a whole circle are laid a quarter of the radius past its rim
//! and the cursor snaps to them; the part of a fillet's circle the arc does not run over is no snap; the sharp of a
//! rounded corner is a point that is picked; a click at zero takes the person's point over the origin; a click on an
//! axis of the sheet, away from the geometry, takes the axis.

use qymcad_curve2::{Arc2, Curve, Segment2, Sweep};
use qymcad_doc::{EntityRec, EntityUse, Id};
use qymcad_math::{Angle, Point2};
use qymcad_pick::{CentreWay, Hit, SheetAxis, SketchHit, SketchKind, SnapKind, centre_lines, pick_sheet, snap_sheet};
use qymcad_select::PickedAt;

use crate::kit::{Board, Lands, NORMAL, SAME_PLACE, SnapRow, lands, sheet_wants, snap_ask, snap_faults};

/// What the arrow takes on the sheet: a point, a curve, the middle of a line, a text, a note, the handle of a spline.
const ARROW: [SketchKind; 6] = [
    SketchKind::Point,
    SketchKind::Curve,
    SketchKind::Midpoint,
    SketchKind::Text,
    SketchKind::Note,
    SketchKind::Handle,
];

/// What the dimension tool takes on the sheet: a point, a quadrant, a curve, the middle of a line, an axis.
const DIMENSION: [SketchKind; 5] =
    [SketchKind::Point, SketchKind::Quadrant, SketchKind::Curve, SketchKind::Midpoint, SketchKind::Axis];

/// The middle of a line, where a click takes the line at its middle.
struct Middle {
    line: Id<EntityRec>,
    at: Point2,
}

/// A sketch and the middles clicked on it.
struct Clicked<'b> {
    board: &'b Board,
    middles: Vec<Middle>,
}

/// A centre line and a place it runs through.
struct Through {
    way: CentreWay,
    on: Point2,
}

/// An axis of the sheet and a place on it away from the geometry.
struct OnAxis {
    axis: SheetAxis,
    on: Point2,
}

#[test]
fn the_middle_of_a_line_is_taken_at_its_middle_and_elsewhere_the_line() {
    // a line from (0, 0) to (40, 0) and a circle about (25, 30), the arrow in hand
    let mut board = Board::new();
    board.origin();
    let line = board.curve(Curve::Line(Segment2 { from: Point2::ORIGIN, to: p!(40.0, 0.0) }), EntityUse::Geometry);
    board.curve(
        Curve::Round(Arc2 { centre: p!(25.0, 30.0), radius: 5.0, start: Angle::ZERO, sweep: Sweep::Whole }),
        EntityUse::Geometry,
    );
    // two lines of another sketch, (0, 0)-(40, 4) and (0, 20)-(40, 25), clicked at their middles (20, 2) and (20, 22.5)
    let mut pair = Board::new();
    pair.origin();
    let lower = pair.curve(Curve::Line(Segment2 { from: Point2::ORIGIN, to: p!(40.0, 4.0) }), EntityUse::Geometry);
    let upper = pair.curve(Curve::Line(Segment2 { from: p!(0.0, 20.0), to: p!(40.0, 25.0) }), EntityUse::Geometry);
    let wants = sheet_wants(&ARROW);
    let mut faults = Vec::new();
    let sketches = [
        Clicked { board: &board, middles: vec![Middle { line, at: p!(20.0, 0.0) }] },
        Clicked {
            board: &pair,
            middles: vec![Middle { line: lower, at: p!(20.0, 2.0) }, Middle { line: upper, at: p!(20.0, 22.5) }],
        },
    ];
    for clicked in &sketches {
        let scene = clicked.board.scene();
        for middle in &clicked.middles {
            let hit = pick_sheet(&scene, clicked.board.pointer(middle.at), &wants, &NORMAL);
            let at_middle = matches!(
                hit,
                Some(Hit::Sketch { sketch: _, hit: SketchHit::Midpoint { line: taken, at } })
                    if taken == middle.line && at.distance(middle.at) <= SAME_PLACE
            );
            let held = hit.and_then(|hit| hit.picked_at()).map(|placed| placed.at);
            if !at_middle || held != Some(PickedAt::Middle) {
                faults.push(format!("the middle {:?} of {:?}: {hit:?}, held at {held:?}", middle.at, middle.line));
            }
        }
    }
    let scene = board.scene();
    let quarter = p!(10.0, 0.0);
    let hit = pick_sheet(&scene, board.pointer(quarter), &wants, &NORMAL);
    let on_line =
        matches!(hit, Some(Hit::Sketch { sketch: _, hit: SketchHit::Curve { curve, at: _ } }) if curve == line);
    if !on_line || hit.and_then(|hit| hit.picked_at()).is_some() {
        faults.push(format!("a quarter along the line, off its middle: {hit:?}, want the line itself"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_whole_circle_lays_its_centre_lines_and_the_cursor_snaps_to_them() {
    // a circle of R 10 about (50, 30): its centre lines run 12.5 either way of the centre, so (50, 41.5) is on the
    // upright one and (61.5, 30) on the level one; an arc has none
    let mut board = Board::new();
    let circle = board.curve(
        Curve::Round(Arc2 { centre: p!(50.0, 30.0), radius: 10.0, start: Angle::ZERO, sweep: Sweep::Whole }),
        EntityUse::Geometry,
    );
    board.curve(
        Curve::Round(Arc2 {
            centre: p!(-50.0, 30.0),
            radius: 10.0,
            start: Angle::ZERO,
            sweep: Sweep::Part(Angle::degrees(120.0)),
        }),
        EntityUse::Geometry,
    );
    let lines = centre_lines(&board.sketch.curves).collect::<Vec<_>>();
    let mut faults = Vec::new();
    if lines.len() != 2 || lines.iter().any(|line| line.circle != circle) {
        faults.push(format!("two centre lines of the whole circle and none of the arc: {lines:?}"));
    }
    let places = [
        Through { way: CentreWay::Upright, on: p!(50.0, 41.5) },
        Through { way: CentreWay::Level, on: p!(61.5, 30.0) },
    ];
    for Through { way, on } in places {
        let runs_through = lines
            .iter()
            .any(|line| line.way == way && Curve::Line(line.piece).nearest(on).point.distance(on) <= SAME_PLACE);
        if !runs_through {
            faults.push(format!("the {way:?} centre line does not run through {on:?}: {lines:?}"));
        }
    }
    // a circle about (50.5, 30.5), off the nodes of the grid: a line started at (50.7, 36) starts on x = 50.5, where
    // the grid alone would have put it on 51 or left it at 50.7
    let mut off_grid = Board::new();
    off_grid.origin();
    let round = off_grid.curve(
        Curve::Round(Arc2 { centre: p!(50.5, 30.5), radius: 10.0, start: Angle::ZERO, sweep: Sweep::Whole }),
        EntityUse::Geometry,
    );
    let rows = [SnapRow {
        what: "a line started at (50.7, 36), beside the upright centre line",
        pointer: p!(50.7, 36.0),
        from: None,
        kind: SnapKind::OnCentreLine { circle: round },
        point: p!(50.5, 36.0),
    }];
    faults.extend(snap_faults(&off_grid, &rows));
    let scene = off_grid.scene();
    let snapped = snap_sheet(&scene, &snap_ask(off_grid.pointer(p!(50.7, 36.0)), None), &NORMAL);
    if lands(&snapped.hit(&scene)) != Lands::Sheet {
        faults.push(format!("the point laid on the centre line is no place of the sheet: {:?}", snapped.hit(&scene)));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn the_part_of_a_fillet_circle_the_arc_does_not_run_over_is_no_snap() {
    // Reported behaviour: a snap mark showed, and the cursor stuck to it, beside a fillet where no arc is drawn. The
    // corner of two lines along the axes rounded R 20 leaves a quarter arc about (20, 20) from (0, 20) to (20, 0); the
    // cursor rests on the same circle at 20 deg, its far side, off the nodes of the grid
    let mut board = Board::new();
    board.origin();
    board.curve(Curve::Line(Segment2 { from: p!(20.0, 0.0), to: p!(40.0, 0.0) }), EntityUse::Geometry);
    board.curve(Curve::Line(Segment2 { from: p!(0.0, 20.0), to: p!(0.0, 40.0) }), EntityUse::Geometry);
    board.curve(
        Curve::Round(Arc2 {
            centre: p!(20.0, 20.0),
            radius: 20.0,
            start: Angle::degrees(180.0),
            sweep: Sweep::Part(Angle::degrees(90.0)),
        }),
        EntityUse::Geometry,
    );
    let turn = 20f64.to_radians();
    let far = p!(20.0 + 20.0 * turn.cos(), 20.0 + 20.0 * turn.sin());
    let scene = board.scene();
    let snapped = snap_sheet(&scene, &snap_ask(board.pointer(far), None), &NORMAL);
    assert!(
        snapped.point.distance(far) > 1e-3,
        "the cursor snapped to the hidden part of the fillet circle at {far:?}: {snapped:?}"
    );
}

#[test]
fn the_sharp_of_a_rounded_corner_is_a_point_picked() {
    // the corner (40, 30) of a rectangle from (0, 0) rounded R 3: its sides stop at (37, 30) and (40, 27), the arc
    // about (37, 27) joins them, and the sharp stays a point drawn where no curve runs
    let mut board = Board::new();
    board.origin();
    board.curve(Curve::Line(Segment2 { from: p!(3.0, 30.0), to: p!(37.0, 30.0) }), EntityUse::Geometry);
    board.curve(Curve::Line(Segment2 { from: p!(40.0, 3.0), to: p!(40.0, 27.0) }), EntityUse::Geometry);
    board.curve(
        Curve::Round(Arc2 {
            centre: p!(37.0, 27.0),
            radius: 3.0,
            start: Angle::ZERO,
            sweep: Sweep::Part(Angle::degrees(90.0)),
        }),
        EntityUse::Geometry,
    );
    let sharp = board.point(p!(40.0, 30.0));
    let scene = board.scene();
    let hit = pick_sheet(&scene, board.pointer(p!(40.0, 30.0)), &sheet_wants(&ARROW), &NORMAL);
    let want = Hit::Sketch { sketch: board.sketch.sketch, hit: SketchHit::Point(sharp) };
    assert_eq!(hit, Some(want), "the cursor on the sharp of the rounded corner does not take it");
}

#[test]
fn a_click_at_zero_takes_the_persons_point_and_on_an_axis_the_axis() {
    // the origin at zero and the person's own line drawn from zero: the anchor and the guides of the frame are never
    // points of a sheet, and the origin yields to the person's point standing on it
    let mut board = Board::new();
    let origin = board.origin();
    board.curve(Curve::Line(Segment2 { from: Point2::ORIGIN, to: p!(20.0, 0.0) }), EntityUse::Geometry);
    // the circle a dimension is taken from, about (40, 60)
    board.curve(
        Curve::Round(Arc2 { centre: p!(40.0, 60.0), radius: 10.0, start: Angle::ZERO, sweep: Sweep::Whole }),
        EntityUse::Geometry,
    );
    let mine = board.stands_at(Point2::ORIGIN).expect("the start of the line");
    let sketch = board.sketch.sketch;
    let wants = sheet_wants(&DIMENSION);
    let scene = board.scene();
    let mut faults = Vec::new();
    let at_zero = pick_sheet(&scene, board.pointer(Point2::ORIGIN), &wants, &NORMAL);
    if at_zero != Some(Hit::Sketch { sketch, hit: SketchHit::Point(mine) }) {
        faults.push(format!("a click at zero took {at_zero:?}, not the person's point {mine:?}; origin {origin:?}"));
    }
    let axes = [OnAxis { axis: SheetAxis::X, on: p!(-30.0, 0.0) }, OnAxis { axis: SheetAxis::Y, on: p!(0.0, -30.0) }];
    for OnAxis { axis, on } in axes {
        let hit = pick_sheet(&scene, board.pointer(on), &wants, &NORMAL);
        if hit != Some(Hit::Sketch { sketch, hit: SketchHit::Axis(axis) }) {
            faults.push(format!("a click on the {axis:?} axis at {on:?}, away from the geometry, took {hit:?}"));
        }
    }
    // a circle drawn at zero: the snap there is the origin, which the drawing tool ties the centre it lays to
    let snapped = snap_sheet(&scene, &snap_ask(board.pointer(Point2::ORIGIN), None), &NORMAL);
    if !matches!(snapped.kind, SnapKind::End(point) if point == mine || point == origin) {
        faults.push(format!("the snap at zero is no point standing there: {snapped:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A CIRCLE DRAGGED IS NOT SNAPPED TO WHERE ITS CENTRE LINES STOOD: with the pointer beside the level centre line of a
/// circle, the cursor snaps to it while the circle stands and never while the circle is what the drag moves.
#[test]
fn the_centre_lines_of_a_circle_dragged_catch_nothing() {
    let mut board = Board::new();
    let circle = Arc2 { centre: p!(50.5, 30.5), radius: 10.0, start: Angle::ZERO, sweep: Sweep::Whole };
    board.curve(Curve::Round(circle), EntityUse::Geometry);
    let mut ask = snap_ask(board.pointer(p!(62.3, 30.7)), None);
    let snapped = |ask: &qymcad_pick::SnapAsk| snap_sheet(&board.scene(), ask, &NORMAL).point;
    assert!((snapped(&ask).y - 30.5).abs() < SAME_PLACE, "GUARD: the centre line catches while the circle stands");
    ask.moving = board.sketch.points.iter().map(|point| point.id).collect();
    assert!((snapped(&ask).y - 30.5).abs() > SAME_PLACE, "the centre line the circle left catches the drag");
}
