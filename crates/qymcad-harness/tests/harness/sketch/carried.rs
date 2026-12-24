//! A POINT STANDING ALONE IS CARRIED BY MOVE, COPY AND ROTATE AS A CURVE IS: a point put at (5, 20) beside the line of
//! the fixture, taken by the move with nothing selected, follows the pointer as a dot of the ghost from the base point
//! and lands where the target is clicked; turned 90 deg about the origin it stands at (-20, 5).

use qymcad_doc::{Id, SketchPointRec};
use qymcad_harness::{Button, DragPath, Driver, Fixture, ToolUse};
use qymcad_math::work::{WorkKind, counted};
use qymcad_math::{Point2, tol};
use qymcad_raster::{Anchor, GlyphPiece, Overlay, OverlayRole};
use qymcad_tool::{Aim, FieldKey, code};

use super::open_sketch;
use crate::start;

/// Where the point put alone stands.
const ALONE: Point2 = Point2 { x: 5.0, y: 20.0 };

/// The line of the fixture and a point put alone at [`ALONE`] with the point tool; the point's id.
fn point_beside_the_line(driver: &mut Driver) -> Id<SketchPointRec> {
    Fixture::LineInSketch.build(driver).expect("the line");
    let point = driver.tool("sketch", code!("point")).expect("the point tool");
    driver.take(&point).expect("taken");
    driver.click_aim(&Aim::Sheet(ALONE)).expect("the point put");
    driver.put_down().expect("put down");
    driver.settle().expect("settled");
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            read.doc()
                .sketch(sketch)
                .and_then(|held| held.points.iter().find(|p| p.at.distance(ALONE) < 1e-6).map(|p| p.id))
        })
        .flatten()
        .expect("the point stands alone at (5, 20)")
}

/// Where `point` of the open sketch stands now.
fn standing(driver: &mut Driver, point: Id<SketchPointRec>) -> Option<Point2> {
    let sketch = open_sketch(driver);
    driver.harness().read(|read| read.doc().sketch(sketch).and_then(|held| held.point_at(point))).flatten()
}

#[test]
fn a_point_alone_follows_the_move_as_a_dot_and_lands_on_the_target() {
    let mut driver = start("carried-point-moved");
    let point = point_beside_the_line(&mut driver);
    let mover = driver.tool("sketch", code!("move")).expect("the move tool");
    driver.take(&mover).expect("taken");
    driver.click_aim(&Aim::Sheet(ALONE)).expect("the point taken");
    driver.click_aim(&Aim::Sheet(ALONE)).expect("the base point");
    let target = Point2 { x: 15.0, y: 20.0 };
    let over = driver.aim(&Aim::Sheet(target)).expect("on screen");
    driver.rest_over(over);
    let dots: Vec<Point2> = driver
        .harness()
        .held(|tool| {
            let Some(ghost) = tool.follow.ghost() else { return Vec::new() };
            ghost
                .items
                .iter()
                .filter_map(|item| {
                    // a ring in the colour of the move, as the released move drew a point it carried
                    let Overlay::Glyph { at: Anchor::Sketch { at, .. }, glyph, role: OverlayRole::Highlight } = item
                    else {
                        return None;
                    };
                    glyph.pieces.iter().any(|piece| matches!(piece, GlyphPiece::Ring { .. })).then_some(*at)
                })
                .collect()
        })
        .unwrap_or_default();
    driver.click_aim(&Aim::Sheet(target)).expect("the target");
    driver.settle().expect("settled");
    let landed = standing(&mut driver, point);
    driver.quit();
    let mut faults = Vec::new();
    if !dots.iter().any(|at| at.distance(target) < 1e-6) {
        faults.push(format!("the ghost of the move holds no dot of the point at the pointer: {dots:?}"));
    }
    if landed.is_none_or(|at| at.distance(target) > 1e-6) {
        faults.push(format!("the point moved stands at {landed:?}, not at the target {target:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_point_alone_is_turned_about_the_centre() {
    let mut driver = start("carried-point-turned");
    let point = point_beside_the_line(&mut driver);
    driver.click_aim(&Aim::Sheet(ALONE)).expect("the point selected");
    let tool = driver.tool("sketch", code!("rotate")).expect("rotate");
    driver.take(&tool).expect("taken with the point");
    driver.click_aim(&Aim::Sheet(Point2::ORIGIN)).expect("the centre");
    driver.type_text("90").expect("typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let turned = standing(&mut driver, point);
    driver.quit();
    let want = Point2 { x: -20.0, y: 5.0 };
    assert!(turned.is_some_and(|at| at.distance(want) < 1e-6), "the point turned 90 deg stands at {turned:?}");
}

/// THE MOVE AND THE COPY SHOW WHAT THEY CARRY FROM WHERE: the line along X taken, its base point clicked at (10, 0) and
/// the pointer resting at (10, 20), the ghost of the move and of the copy holds a dot at the base point and a line from
/// it to the pointer, in the colour of the highlight for the move and of the clipboard for the copy, as the released
/// move and copy drew them. Reported behaviour: the move and the copy did not show the carry.
#[test]
fn the_move_and_the_copy_show_what_they_carry_from_where() {
    let mut faults = Vec::new();
    for (tool, shade) in [(code!("move"), OverlayRole::Highlight), (code!("copy"), OverlayRole::Clip)] {
        let mut driver = start("carried-line");
        Fixture::LineInSketch.build(&mut driver).expect("a line along X");
        let id = driver.tool("sketch", tool.clone()).expect("the tool");
        driver.take(&id).expect("taken");
        let base = Point2 { x: 10.0, y: 0.0 };
        driver.click_aim(&Aim::Sheet(base)).expect("the line taken");
        driver.click_aim(&Aim::Sheet(base)).expect("the base point");
        let target = Point2 { x: 10.0, y: 20.0 };
        let over = driver.aim(&Aim::Sheet(target)).expect("on screen");
        driver.rest_over(over);
        let dot = driver
            .harness()
            .held(|held| {
                held.follow.ghost().is_some_and(|ghost| {
                    ghost.items.iter().any(|item| {
                        matches!(item, Overlay::Glyph { at: Anchor::Sketch { at, .. }, role, .. }
                            if at.distance(base) < 1e-6 && *role == shade)
                    })
                })
            })
            .unwrap_or_default();
        let line = driver
            .harness()
            .held(|held| {
                held.follow.ghost().is_some_and(|ghost| {
                    ghost.items.iter().any(|item| {
                        matches!(item, Overlay::Lines { points, role, .. } if points.len() == 2 && *role == shade
                            && (points[0].x - base.x).abs() < 1e-6 && (points[0].y - base.y).abs() < 1e-6)
                    })
                })
            })
            .unwrap_or_default();
        driver.quit();
        if !dot || !line {
            faults.push(format!("{tool}: a dot at the base point {dot}, a line from it to the pointer {line}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A TEXT MOVED FOLLOWS THE POINTER BY ITS OUTLINES, as the released move drew the letters it carried with the curves:
/// the line along X and a text "words" laid at (30, 10), the move taken with the text standing selected, the line
/// clicked with Shift, the base point clicked at (10, 0) and the pointer resting at (10, 20) - the ghost holds the
/// loops of the letters beside the line.
/// Reported behaviour: the texts carried were not shown.
#[test]
fn a_text_moved_follows_the_pointer_by_its_outlines() {
    let mut driver = start("carried-text");
    Fixture::LineInSketch.build(&mut driver).expect("a line along X");
    let text = driver.tool("sketch", code!("text")).expect("the text tool");
    driver.take(&text).expect("taken");
    driver.type_field(&FieldKey::of(code!("words")), "words").expect("the words typed");
    driver.click_aim(&Aim::Sheet(Point2 { x: 30.0, y: 10.0 })).expect("the words placed");
    driver.settle().expect("settled");
    if driver.tool_in_hand().is_some() {
        driver.put_down().expect("nothing in hand");
    }
    // the text laid stands selected, and the move takes it at once
    let id = driver.tool("sketch", code!("move")).expect("the move");
    driver.take(&id).expect("taken");
    let line = driver.aim(&Aim::Sheet(Point2 { x: 5.0, y: 0.0 })).expect("the line on screen");
    driver.click_holding(line, egui::Modifiers::SHIFT).expect("the line taken with Shift");
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 0.0 })).expect("the base point");
    let over = driver.aim(&Aim::Sheet(Point2 { x: 10.0, y: 20.0 })).expect("on screen");
    driver.rest_over(over);
    let laid = driver
        .harness()
        .held(|held| {
            held.follow.ghost().map_or(0, |ghost| {
                ghost
                    .items
                    .iter()
                    .filter(|item| {
                        matches!(item, Overlay::Curves { role: OverlayRole::Highlight, .. })
                            && item.line_points(tol::SAG_MAX).is_some_and(|points| points.len() > 2)
                    })
                    .count()
            })
        })
        .unwrap_or_default();
    driver.quit();
    assert!(laid >= 1, "the move carrying a text drew {laid} outlines of more than two points");
}

/// THE CENTRE OF A TURN IS MARKED WHILE ITS ANGLE IS TYPED, as the released turn drew a dot with a ring at its centre
/// in the colour of an axis of a preview: the point alone selected, the turn taken with it, its centre clicked at the
/// origin and the pointer resting at (10, 10) - the ghost holds the mark at the origin. Reported behaviour: the turn
/// drew no ghost of its own.
#[test]
fn the_centre_of_a_turn_is_marked_while_its_angle_is_typed() {
    let mut driver = start("turn-centre-marked");
    point_beside_the_line(&mut driver);
    driver.click_aim(&Aim::Sheet(ALONE)).expect("the point selected");
    let tool = driver.tool("sketch", code!("rotate")).expect("rotate");
    driver.take(&tool).expect("taken with the point");
    driver.click_aim(&Aim::Sheet(Point2::ORIGIN)).expect("the centre");
    let over = driver.aim(&Aim::Sheet(Point2 { x: 10.0, y: 10.0 })).expect("on screen");
    driver.rest_over(over);
    let marks: Vec<Point2> = driver
        .harness()
        .held(|tool| {
            let Some(ghost) = tool.follow.ghost() else { return Vec::new() };
            ghost
                .items
                .iter()
                .filter_map(|item| {
                    let Overlay::Glyph { at: Anchor::Sketch { at, .. }, glyph: _, role: OverlayRole::PreviewAxis } =
                        item
                    else {
                        return None;
                    };
                    Some(*at)
                })
                .collect()
        })
        .unwrap_or_default();
    driver.quit();
    assert!(
        marks.len() == 1 && marks.iter().all(|at| at.distance(Point2::ORIGIN) < 1e-6),
        "the marks of the centre of the turn: {marks:?}"
    );
}

/// The records of the sketch a frame of the move walks with `lines` lines selected by a box, their ends with them.
fn walked_with(lines: u32) -> u64 {
    let mut driver = start("move-many");
    Fixture::LineInSketch.build(&mut driver).expect("a line along X");
    let line = driver.tool("sketch", code!("line")).expect("the line tool");
    // four in a row, each farther from the others than a point is caught from
    for k in 0..lines {
        let (x, y) = (6.0 + 20.0 * f64::from(k % 4), 8.0 + 8.0 * f64::from(k / 4));
        let ends = [Point2 { x, y }, Point2 { x: x + 12.0, y: y + 2.0 }].map(Aim::Sheet).to_vec();
        driver.use_tool(&ToolUse::drawn(line.clone(), ends)).expect("a line");
    }
    driver.clear_selection().expect("nothing selected");
    let corner = |driver: &mut Driver, at: Point2| driver.aim(&Aim::Sheet(at)).expect("on screen");
    // begun far from the origin and the first line, so the press catches neither
    let from = corner(&mut driver, Point2 { x: 2.0, y: 38.0 });
    let to = corner(&mut driver, Point2 { x: 84.0, y: 4.0 });
    driver.drag(&DragPath { from, to, button: Button::Primary, steps: None }).expect("the box");
    let picked = driver.harness().read(|read| read.selection().items().len()).unwrap_or_default();
    assert!(picked >= usize::try_from(3 * lines).expect("few"), "GUARD: {picked} things of {lines} lines selected");
    driver.run_named("sketch", code!("move")).expect("the move");
    driver.click_aim(&Aim::Sheet(Point2 { x: 25.0, y: 10.0 })).expect("the base point");
    let over = corner(&mut driver, Point2 { x: 30.0, y: 14.0 });
    let work = counted(|| driver.move_to(over)).work.of(WorkKind::RecordWalked);
    driver.quit();
    work
}

/// A MOVE OF MANY THINGS WALKS THE SKETCH A FEW TIMES A FRAME, not once for each point held: with four times the lines
/// selected by a box a frame walks four times the records, not sixteen. Reported behaviour: 3 236 curves selected by a
/// box and led by the move followed the pointer two seconds behind it.
#[test]
fn a_frame_of_the_move_walks_as_many_records_as_its_drawing_is_large() {
    let (few, many) = (walked_with(4), walked_with(16));
    assert!(few > 0, "GUARD: the walks of the sketch are counted");
    assert!(many <= few * 5, "a frame walks {few} records with 4 lines held and {many} with 16");
}

/// How many circles the drawing of [`a_point_led_draws_the_curves_near_it_in_the_list_again_and_no_other`] has beside
/// the line led.
const CIRCLES: &str = "200";

/// A POINT LED DRAWS THE CURVES OF ITS LIST AGAIN AND NO OTHER: a row of two hundred circles and a line, the end of the
/// line led - each frame lays the few curves its line is drawn among, not the drawing. Reported behaviour: a point of
/// an imported drawing of 3 236 curves led by the hand took 60-70 ms a frame.
#[test]
fn a_point_led_draws_the_curves_near_it_in_the_list_again_and_no_other() {
    let mut driver = start("point-led-in-a-drawing");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    crate::circle_drawn(&mut driver, Point2 { x: -20.0, y: -30.0 }, 2.0);
    driver.click_aim(&Aim::Sheet(Point2 { x: -18.0, y: -30.0 })).expect("the circle selected");
    let pattern = driver.tool("sketch", code!("pattern-linear")).expect("the linear pattern");
    driver.take(&pattern).expect("taken");
    driver.type_field(&FieldKey::of(code!("count")), CIRCLES).expect("the count typed");
    driver.type_field(&FieldKey::of(code!("spacing")), "6").expect("the spacing typed");
    driver.type_field(&FieldKey::of(code!("angle")), "0").expect("the angle typed");
    driver.enter().expect("laid");
    driver.settle().expect("settled");
    driver.put_down().expect("put down");
    driver.clear_selection().expect("nothing selected");
    let line = driver.tool("sketch", code!("line")).expect("the line tool");
    let from = Point2 { x: -31.0, y: 14.0 };
    let to = Point2 { x: -12.0, y: 27.0 };
    driver.use_tool(&ToolUse::drawn(line, vec![Aim::Sheet(from), Aim::Sheet(to)])).expect("a slanted line");
    driver.clear_selection().expect("nothing selected");
    let path = DragPath {
        from: driver.aim(&Aim::Sheet(to)).expect("on screen"),
        to: driver.aim(&Aim::Sheet(Point2 { x: 4.0, y: 35.0 })).expect("on screen"),
        button: Button::Primary,
        steps: Some(6),
    };
    let half = path.from.lerp(path.to, 0.5);
    let mut frames = 0_u32;
    let mut drawn = None;
    driver
        .drag_seen(&path, egui::Modifiers::NONE, |driver| {
            frames += 1;
            if frames == 3 {
                drawn = Some(counted(|| driver.move_to(half)).work.of(WorkKind::CurveDrawn));
            }
        })
        .expect("the drag");
    driver.quit();
    let drawn = drawn.expect("GUARD: a frame of the drag was counted");
    assert!(drawn > 0, "GUARD: the line led is drawn again");
    assert!(drawn <= 130, "a frame with one point led drew {drawn} curves of 202");
}
