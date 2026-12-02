//! A DIMENSION ON A TURNED SHEET STANDS ON WHAT IT MEASURES: the view of a sheet turned by any quarter, the line of a
//! diameter led at any angle runs across the circle from the rim to the rim through the centre, where the sketch puts
//! them on the screen.

use qymcad_doc::{DimLabel, LabelAlong, LabelStand, RoundSize};
use qymcad_math::{Angle, Length, Point2, Vec2};
use qymcad_pick::{
    BadgeGlyph, CaptionSize, DimensionOf, Hit, LayoutId, RadialDimension, SheetAxis, Showing, SketchHit, SketchKind,
    pick_sheet, snap_sheet,
};
use qymcad_view::SheetTurn;

use crate::kit::{Board, NORMAL, sheet_wants, snap_ask};

/// THE DIAMETER ACROSS ITS CIRCLE AT EVERY TURN OF THE VIEW: a circle of radius 10 about (12, -5), its diameter led at
/// 0, 35, 90, 200 and 300 deg, on the sheet turned by each quarter - the ends of its line stand where the sketch's
/// points of the rim at that angle and at its opposite are projected. A leader laid as if the view stood unturned
/// runs off the circle by up to 2 r at a quarter.
#[test]
fn the_line_of_a_diameter_runs_across_its_circle_at_every_turn_of_the_view() {
    let centre = Point2 { x: 12.0, y: -5.0 };
    let radius = 10.0;
    let mut faults = Vec::new();
    for turn in TURNS {
        let mut board = Board::new();
        board.sheet.turn = turn;
        for deg in [0.0, 35.0, 90.0, 200.0, 300.0] {
            let toward = Angle::degrees(deg);
            let dimension = RadialDimension {
                layout: LayoutId { number: 3 },
                of: DimensionOf::Draft,
                centre,
                radius: Length::mm(radius),
                size: RoundSize::Diameter,
                label: DimLabel { stand: LabelStand::Toward(toward), along: LabelAlong::Default },
                caption: CaptionSize { width: 20.0, height: 10.0 },
                shown: Showing::Shown,
            };
            let line = dimension.lay(&board.sheet).line();
            let way = Vec2::at_heading(toward) * radius;
            let near = board.sheet.project(centre + way);
            let far = board.sheet.project(centre - way);
            let ends = [line.from, line.to];
            let stands = |at: qymcad_view::ScreenPoint| ends.iter().any(|end| end.distance(at) < 1e-6);
            if !stands(near) || !stands(far) {
                faults.push(format!("{turn:?} at {deg} deg: the line {ends:?}, the rim at {near:?} and {far:?}"));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Every turn of a sheet's view.
const TURNS: [SheetTurn; 4] = [SheetTurn::Square, SheetTurn::Quarter, SheetTurn::Half, SheetTurn::ThreeQuarters];

/// A place on an axis of the sheet.
struct OnAxis {
    axis: SheetAxis,
    on: Point2,
}

/// THE AXES OF A TURNED SHEET ARE TAKEN WHERE THEY ARE DRAWN, at every turn of the view: on an empty sheet the pointer
/// 1 px off the X axis at x = 20 takes the X axis and snaps onto it (y = 0), 1 px off the Y axis at y = 20 takes the
/// Y axis and snaps onto it (x = 0). Read as if unturned, a quarter turn took the X axis for the Y axis.
#[test]
fn the_axes_of_a_turned_sheet_are_picked_and_snapped_where_they_are_drawn() {
    let wants = sheet_wants(&[SketchKind::Axis]);
    let mut faults = Vec::new();
    for turn in TURNS {
        let mut board = Board::new();
        board.sheet.turn = turn;
        let scene = board.scene();
        for OnAxis { axis, on } in [
            OnAxis { axis: SheetAxis::X, on: Point2 { x: 20.0, y: 0.0 } },
            OnAxis { axis: SheetAxis::Y, on: Point2 { x: 0.0, y: 20.0 } },
        ] {
            // a point off the axis by 1 px on the screen, square to the axis as drawn
            let across = if axis == SheetAxis::X { Vec2 { x: 0.0, y: 0.25 } } else { Vec2 { x: 0.25, y: 0.0 } };
            let pointer = board.pointer(on + across);
            let picked = pick_sheet(&scene, pointer, &wants, &NORMAL);
            if !matches!(picked, Some(Hit::Sketch { hit: SketchHit::Axis(got), .. }) if got == axis) {
                faults.push(format!("{turn:?}: off the {axis:?} axis the pick took {picked:?}"));
            }
            let snapped = snap_sheet(&scene, &snap_ask(pointer, None), &NORMAL);
            if snapped.point.distance(on) > 1e-9 {
                faults.push(format!("{turn:?}: off the {axis:?} axis the snap landed at {:?}", snapped.point));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A LEVEL AND AN UPRIGHT TIE SHOW THEIR BAR AS THE VIEW SHOWS THEM: unturned and at a half turn the level tie shows
/// the level bar and the upright one the upright bar; at a quarter either way they trade; every other glyph is the
/// same at every turn.
#[test]
fn a_level_and_an_upright_tie_show_their_bar_as_the_turned_view_shows_them() {
    let mut faults = Vec::new();
    for turn in TURNS {
        let level = BadgeGlyph::Horizontal.as_seen(turn);
        let upright = BadgeGlyph::Vertical.as_seen(turn);
        let wanted_level = if turn.upright() { BadgeGlyph::Vertical } else { BadgeGlyph::Horizontal };
        let wanted_upright = if turn.upright() { BadgeGlyph::Horizontal } else { BadgeGlyph::Vertical };
        if level != wanted_level
            || upright != wanted_upright
            || BadgeGlyph::Tangent.as_seen(turn) != BadgeGlyph::Tangent
        {
            faults.push(format!("{turn:?}: level shows {level:?}, upright {upright:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
