//! A POINT STANDS OVER THE MARKS DRAWN ACROSS IT: within the reach of a point, the point is taken before the badge of a
//! constraint beside it, and before the middle of a line that stands on it; past that reach the badge is taken.

use qymcad_curve2::{Curve, Segment2};
use qymcad_doc::{ConstraintRec, EntityUse, Id, IdAlloc};
use qymcad_math::{Angle, Point2, Vec2};
use qymcad_pick::{
    BadgeAnchor, BadgeGlyph, BadgeRow, BadgeStanding, ConstraintBadges, HitLayout, LayoutId, Reach, SheetScene,
    ShowConstraints, SketchHit, SketchKind, pick_sheet,
};

use crate::kit::{Board, NORMAL, PX_PER_MM, sheet_wants};

/// What nothing in hand takes on a sheet: points, curves, the middles of lines, the badges.
const ARROW: [SketchKind; 4] = [SketchKind::Point, SketchKind::Curve, SketchKind::Midpoint, SketchKind::Badge];

/// The point every case stands on.
const AT: Point2 = Point2 { x: 20.0, y: 15.0 };

/// What a press at `off` mm from the point takes: the point at (20, 15) with a badge of the middle beside it, and a
/// diagonal from (10, 5) to (30, 25) whose middle is the point.
fn taken(off: Vec2) -> Option<SketchHit> {
    let mut board = Board::new();
    let point = board.point(AT);
    let _diagonal =
        board.curve(Curve::Line(Segment2 { from: p!(10.0, 5.0), to: p!(30.0, 25.0) }), EntityUse::Construction);
    let mut ids = IdAlloc::past(1000, None);
    let badge: Id<ConstraintRec> = ids.fresh();
    let rows = [BadgeRow {
        constraint: badge,
        glyph: BadgeGlyph::Midpoint,
        anchor: BadgeAnchor::Beside(AT),
        standing: BadgeStanding::Plain,
    }];
    let near = std::collections::BTreeSet::new();
    let laid =
        ConstraintBadges { layout: LayoutId { number: 2 }, rows: &rows, show: ShowConstraints::All, near: &near }
            .lay(&board.sheet);
    let layouts: [&dyn HitLayout; 1] = [&laid];
    let scene = SheetScene { sketch: &board.sketch, sheet: &board.sheet, layouts: &layouts };
    match pick_sheet(&scene, board.pointer(AT + off), &sheet_wants(&ARROW), &NORMAL) {
        Some(qymcad_pick::Hit::Sketch { sketch: _, hit: SketchHit::Point(id) }) if id != point => None,
        Some(qymcad_pick::Hit::Sketch { sketch: _, hit }) => Some(hit),
        _other => None,
    }
}

/// THE POINT OVER ITS BADGE AND THE MIDDLE ON IT, every way round: a press within 0.9 of the reach of a point, in eight
/// directions, takes the point; a press on the middle of the badge, past that reach, takes the badge.
#[test]
fn a_point_is_taken_over_the_badge_beside_it_and_the_middle_of_a_line_on_it() {
    let reach_mm = NORMAL.px(Reach::Point).points / PX_PER_MM;
    let mut faults = Vec::new();
    for turn in 0..8 {
        let way = Angle::degrees(45.0 * f64::from(turn));
        for share in [0.0, 0.5, 0.9] {
            let off = Vec2 { x: way.cos(), y: way.sin() } * (reach_mm * share);
            let hit = taken(off);
            if !matches!(hit, Some(SketchHit::Point(_))) {
                faults.push(format!("{share} of the reach at {} deg: {hit:?}", 45 * turn));
            }
        }
    }
    // the middle of the badge stands 8 px right of the point and 8 px over it (the screen's y runs down)
    let badge = taken(Vec2 { x: 8.0 / PX_PER_MM, y: 8.0 / PX_PER_MM });
    let badge_below = taken(Vec2 { x: 8.0 / PX_PER_MM, y: -8.0 / PX_PER_MM });
    if !matches!(badge, Some(SketchHit::Badge(_))) && !matches!(badge_below, Some(SketchHit::Badge(_))) {
        faults.push(format!("the middle of the badge: {badge:?} / {badge_below:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
