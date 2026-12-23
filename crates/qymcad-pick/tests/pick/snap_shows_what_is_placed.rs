//! WHAT THE SNAP SHOWS IS WHAT IS PLACED: where the cursor of a drawing tool snaps on the sheet, the kind of place it
//! names, and the hit the tool lays its point at from it ([`Snapped::hit`]) - the end of a line, a line, a circle, a
//! centre, the X and Y axes and the origin; the crossings of a construction circle and a construction line with the
//! axes, exactly; the edge of a circle away from the axes; a corner and the middle of a line standing off the grid, the
//! grid, an axis of the sheet.

use qymcad_curve2::{Arc2, Curve, Segment2, Sweep};
use qymcad_doc::EntityUse;
use qymcad_math::{Angle, Point2};
use qymcad_pick::{CrossedWith, SheetAxis, SnapKind, snap_sheet};

use crate::kit::{Board, Lands, NORMAL, SAME_PLACE, SnapRow, lands, snap_ask, snap_faults};

/// A place a first click of a drawing tool goes on, what the snap there names (when the released glyph named the kind
/// itself and not only the tie), and where the hit lays the point.
struct Target {
    what: &'static str,
    at: Point2,
    kind: Option<SnapKind>,
    lands: Lands,
}

#[test]
fn every_target_snaps_to_what_it_shows_and_the_hit_lays_the_point_there() {
    // the reference geometry of the released probe: a line from (40, 30) to (80, 30), a circle about (60, 80) of R 8
    let mut board = Board::new();
    let origin = board.origin();
    let line = board.curve(Curve::Line(Segment2 { from: p!(40.0, 30.0), to: p!(80.0, 30.0) }), EntityUse::Geometry);
    let circle = board.curve(
        Curve::Round(Arc2 { centre: p!(60.0, 80.0), radius: 8.0, start: Angle::ZERO, sweep: Sweep::Whole }),
        EntityUse::Geometry,
    );
    let end = board.stands_at(p!(40.0, 30.0)).expect("the start of the line");
    let centre = board.stands_at(p!(60.0, 80.0)).expect("the centre of the circle");
    let targets = [
        Target {
            what: "the end of a line",
            at: p!(40.0, 30.0),
            kind: Some(SnapKind::End(end)),
            lands: Lands::Point(end),
        },
        Target { what: "a line", at: p!(50.0, 30.0), kind: None, lands: Lands::OnCurve(line) },
        Target { what: "a circle", at: p!(60.0, 88.0), kind: None, lands: Lands::OnCurve(circle) },
        Target {
            what: "the centre of a circle",
            at: p!(60.0, 80.0),
            kind: Some(SnapKind::Centre(centre)),
            lands: Lands::Point(centre),
        },
        Target { what: "the X axis", at: p!(90.0, 0.0), kind: Some(SnapKind::Axis(SheetAxis::X)), lands: Lands::Sheet },
        Target {
            what: "the Y axis",
            at: p!(0.0, -40.0),
            kind: Some(SnapKind::Axis(SheetAxis::Y)),
            lands: Lands::Sheet,
        },
        Target {
            what: "the origin",
            at: Point2::ORIGIN,
            kind: Some(SnapKind::End(origin)),
            lands: Lands::Point(origin),
        },
    ];
    let scene = board.scene();
    let mut faults = Vec::new();
    for target in &targets {
        let snapped = snap_sheet(&scene, &snap_ask(board.pointer(target.at), None), &NORMAL);
        if snapped.point.distance(target.at) > SAME_PLACE {
            let put = snapped.point;
            faults.push(format!("{}: the snap put the point at {put:?}, not on {:?}", target.what, target.at));
        }
        if target.kind.is_some_and(|kind| kind != snapped.kind) {
            faults.push(format!("{}: the snap names {:?}, not {:?}", target.what, snapped.kind, target.kind));
        }
        let hit = snapped.hit(&scene);
        if lands(&hit) != target.lands {
            let laid = lands(&hit);
            faults.push(format!("{}: the hit {hit:?} lays the point {laid:?}, not {:?}", target.what, target.lands));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn the_axes_take_part_in_snapping_a_construction_circle_and_a_construction_line() {
    // Reported behaviour: a construction circle had a snap, but the cursor was not pulled to the X and Y axes, so the
    // centre of a new circle could not be put where the construction circle crosses an axis. A circle of R 25 centred
    // ON the X axis at x = 40 crosses it at exactly (15, 0) and (65, 0) and does not reach the Y axis.
    let mut circle_board = Board::new();
    circle_board.origin();
    let circle = circle_board.curve(
        Curve::Round(Arc2 { centre: p!(40.0, 0.0), radius: 25.0, start: Angle::ZERO, sweep: Sweep::Whole }),
        EntityUse::Construction,
    );
    let crossing = SnapKind::Crossing { curve: circle, with: CrossedWith::Axis(SheetAxis::X) };
    let half = 25.0 / 2f64.sqrt();
    let circle_rows = [
        SnapRow {
            what: "the circle crosses the X axis at (15, 0), the pointer 0.6 right and 0.5 up of it",
            pointer: p!(15.6, 0.5),
            from: None,
            kind: crossing,
            point: p!(15.0, 0.0),
        },
        SnapRow {
            what: "the far crossing at (65, 0), the pointer 0.6 left and 0.5 up of it",
            pointer: p!(64.4, 0.5),
            from: None,
            kind: crossing,
            point: p!(65.0, 0.0),
        },
    ];
    let mut faults = snap_faults(&circle_board, &circle_rows);
    // away from the axes and from the centre lines of the circle, 45 deg round it, the edge still answers
    let away = p!(40.0 + half + 0.35, half + 0.35);
    let scene = circle_board.scene();
    let snapped = snap_sheet(&scene, &snap_ask(circle_board.pointer(away), None), &NORMAL);
    let off_rim = (snapped.point.distance(p!(40.0, 0.0)) - 25.0).abs();
    if snapped.kind != (SnapKind::OnCurve { curve: circle }) || off_rim >= 0.2 {
        faults.push(format!("45 deg round the circle: snapped {snapped:?}, {off_rim} mm off the rim, want its edge"));
    }
    // a slanted construction line from (-30, 10) to (60, 55) crosses the Y axis at (0, 25), its middle (15, 32.5) far
    // away; the pointer close to the crossing, where a grid line meeting the line is a snap of the same rank
    let mut line_board = Board::new();
    line_board.origin();
    let slant =
        line_board.curve(Curve::Line(Segment2 { from: p!(-30.0, 10.0), to: p!(60.0, 55.0) }), EntityUse::Construction);
    let line_rows = [SnapRow {
        what: "the construction line crosses the Y axis at (0, 25), the pointer 0.15 right and 0.1 up of it",
        pointer: p!(0.15, 25.1),
        from: None,
        kind: SnapKind::Crossing { curve: slant, with: CrossedWith::Axis(SheetAxis::Y) },
        point: p!(0.0, 25.0),
    }];
    faults.extend(snap_faults(&line_board, &line_rows));
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn the_cursor_snaps_to_a_corner_and_a_middle_off_the_grid_to_the_grid_and_to_an_axis() {
    // a rectangle 40.37 wide, from (9.815, 10) to (50.185, 40): its corners and its middles stand off every whole
    // millimetre, so a snap there cannot be the grid's
    let mut board = Board::new();
    board.origin();
    let sides: Vec<_> = [
        Segment2 { from: p!(9.815, 10.0), to: p!(50.185, 10.0) },
        Segment2 { from: p!(50.185, 10.0), to: p!(50.185, 40.0) },
        Segment2 { from: p!(50.185, 40.0), to: p!(9.815, 40.0) },
        Segment2 { from: p!(9.815, 40.0), to: p!(9.815, 10.0) },
    ]
    .into_iter()
    .map(|side| board.curve(Curve::Line(side), EntityUse::Geometry))
    .collect();
    let corner = |at: Point2| board.stands_at(at).expect("a corner of the rectangle");
    let rows = [
        SnapRow {
            what: "a line drawn from (60, 60) to 0.3 past the corner (50.185, 40)",
            pointer: p!(50.485, 40.3),
            from: Some(p!(60.0, 60.0)),
            kind: SnapKind::End(corner(p!(50.185, 40.0))),
            point: p!(50.185, 40.0),
        },
        SnapRow {
            what: "a line drawn from (30, 60) to 0.3 past the middle of the lower side, (30, 10)",
            pointer: p!(30.3, 10.3),
            from: Some(p!(30.0, 60.0)),
            kind: SnapKind::Middle { line: sides[0] },
            point: p!(30.0, 10.0),
        },
        SnapRow {
            what: "the measure clicked 0.3 inside the corner (9.815, 10)",
            pointer: p!(10.115, 10.3),
            from: None,
            kind: SnapKind::End(corner(p!(9.815, 10.0))),
            point: p!(9.815, 10.0),
        },
    ];
    let mut faults = snap_faults(&board, &rows);
    let mut empty = Board::new();
    empty.origin();
    let empty_rows = [
        SnapRow {
            what: "a line started at (10.4, 10.4) lands on the whole millimetre",
            pointer: p!(10.4, 10.4),
            from: None,
            kind: SnapKind::Grid,
            point: p!(10.0, 10.0),
        },
        SnapRow {
            what: "and ended at (20.4, 10.4)",
            pointer: p!(20.4, 10.4),
            from: Some(p!(10.0, 10.0)),
            kind: SnapKind::Grid,
            point: p!(20.0, 10.0),
        },
        SnapRow {
            what: "a line started 0.3 beside the Y axis at height 20 starts on it",
            pointer: p!(0.3, 20.0),
            from: None,
            kind: SnapKind::Axis(SheetAxis::Y),
            point: p!(0.0, 20.0),
        },
    ];
    faults.extend(snap_faults(&empty, &empty_rows));
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A SHEET DRAGGED WHOLE IS NOT WALKED FOR EACH OF ITS POINTS: 900 points led all together, the pointer on one of them,
/// the snap measures the places within its reach alone against the points that move, and still catches nothing that
/// moves. Reported behaviour: an imported drawing could not be moved, every frame of its drag stood still.
#[test]
fn a_drawing_dragged_whole_snaps_without_trying_every_point_against_every_other() {
    let mut board = Board::new();
    let origin = board.origin();
    let count = 450_u32;
    for k in 0..count {
        let at = p!(100.0 + 7.0 * f64::from(k % 25), 100.0 + 7.0 * f64::from(k / 25));
        board.curve(Curve::Line(Segment2 { from: at, to: p!(at.x + 3.3, at.y + 2.1) }), EntityUse::Geometry);
    }
    let scene = board.scene();
    let moving: Vec<_> = scene.sketch.points.iter().map(|p| p.id).filter(|id| *id != origin).collect();
    assert!(moving.len() >= 900, "GUARD: every end of the lines moves");
    let all = moving.len();
    let mut ask = snap_ask(board.pointer(p!(100.0, 100.0)), None);
    ask.moving = moving;
    let done = qymcad_math::work::counted(|| snap_sheet(&scene, &ask, &NORMAL));
    let tried = usize::try_from(done.work.of(qymcad_math::work::WorkKind::PairTried)).expect("a count");
    assert!(tried <= all / 10, "{tried} places tried for {all} points led");
    assert!(!matches!(done.answer.kind, SnapKind::End(_)), "the snap caught a point that moves: {:?}", done.answer);
}
