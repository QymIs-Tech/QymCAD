//! WHAT A PRESS OF THE ARROW DRAGS IN AN OPEN SKETCH: a point by itself goes where the pointer leads it, an end of an
//! arc too (kept on its arc), but not a point a midpoint holds at the middle of a line; the curve of an arc sizes it.
//! While a point is led the sketch is not read again on every frame: its freedom and the standing of its constraints
//! stay as read before the press until the button goes up: the sketch is coloured again once the action is over.

use qymcad_doc::{EntityKind, Id, SketchPointRec};
use qymcad_harness::{Button, DragPath, Driver, Fixture, ToolUse};
use qymcad_math::work::{WorkKind, counted};
use qymcad_math::{Point2, tol};
use qymcad_tool::{Aim, code};

use super::open_sketch;
use crate::start;

/// A point of the sketch and where it stands.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Standing {
    id: Id<SketchPointRec>,
    at: Point2,
}

/// Where every point of the open sketch stands.
fn standing(driver: &mut Driver) -> Vec<Standing> {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            read.doc().sketch(sketch).map(|held| held.points.iter().map(|p| Standing { id: p.id, at: p.at }).collect())
        })
        .flatten()
        .unwrap_or_default()
}

/// Leads what stands at the start of `way` to its end with the first button, nothing in hand.
fn lead(driver: &mut Driver, way: qymcad_curve2::Segment2) {
    let start = driver.aim(&Aim::Sheet(way.from)).expect("on screen");
    let end = driver.aim(&Aim::Sheet(way.to)).expect("on screen");
    driver.drag(&DragPath { from: start, to: end, button: Button::Primary, steps: Some(12) }).expect("the drag");
    driver.settle().expect("settled");
}

/// The centre, the radius and the ends of the one arc of the open sketch.
#[derive(Debug)]
struct ArcNow {
    centre: Point2,
    start: Point2,
    end: Point2,
}

/// The one arc of the open sketch as it stands.
fn arc_now(driver: &mut Driver) -> Option<ArcNow> {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch)?;
            let arc =
                held.entities.iter().find_map(|e| if let EntityKind::Arc(arc) = e.kind { Some(arc) } else { None })?;
            Some(ArcNow {
                centre: held.point_at(arc.centre)?,
                start: held.point_at(arc.start)?,
                end: held.point_at(arc.end)?,
            })
        })
        .flatten()
}

/// AN ARC IS STRETCHED BY ITS END AND SIZED BY ITS MIDDLE: the quarter arc of R20 about the origin from (20, 0) to
/// (0, 20); its end (20, 0) led to (25, 5) goes there or near, both ends standing as far from the centre; pressed at
/// its middle and led out along its ray to 25, its centre held on the origin, it stands 25 round, each end on its own
/// ray. An arc of R20 drawn about (50, 30) from 20 to 110 deg, its centre free, pressed at its middle and led out to 25
/// passes through the pointer with its ends standing where they stood - an arc through three points; led on across
/// the line of its ends, it never turns inside out: its middle stays on the side it bulged to. Reported behaviour: an
/// arc had no points to drag at its ends and its middle - it could not be stretched by its ends nor its radius changed
/// by its middle with its ends kept.
#[test]
fn an_arc_is_stretched_by_its_end_and_sized_by_its_middle() {
    let mut faults = Vec::new();
    let mut driver = start("drag-arc-end");
    Fixture::ArcInSketch.build(&mut driver).expect("an arc");
    let before = arc_now(&mut driver);
    lead(&mut driver, qymcad_curve2::Segment2 { from: Point2 { x: 20.0, y: 0.0 }, to: Point2 { x: 25.0, y: 5.0 } });
    let after = arc_now(&mut driver);
    match (&before, &after) {
        (Some(was), Some(now)) => {
            let went = now.start.distance(was.start).max(now.end.distance(was.end));
            let round = (now.start.distance(now.centre) - now.end.distance(now.centre)).abs();
            if went < 1.0 || round > 1e-6 {
                faults.push(format!("the end led: {was:?} became {now:?}"));
            }
        }
        _ => faults.push(format!("GUARD the arc: {before:?}, {after:?}")),
    }
    driver.quit();
    let half = core::f64::consts::FRAC_1_SQRT_2;
    let mut driver = start("drag-arc-rim");
    Fixture::ArcInSketch.build(&mut driver).expect("an arc");
    lead(
        &mut driver,
        qymcad_curve2::Segment2 {
            from: Point2 { x: 20.0 * half, y: 20.0 * half },
            to: Point2 { x: 25.0 * half, y: 25.0 * half },
        },
    );
    let held = arc_now(&mut driver);
    driver.quit();
    let on_rays = |now: &ArcNow| {
        let r = |p: Point2| p.distance(now.centre);
        (r(now.start) - 25.0).abs() < 0.05 && (r(now.end) - 25.0).abs() < 0.05
    };
    if !held.as_ref().is_some_and(on_rays) {
        faults.push(format!("the arc about the origin led out by its middle to 25: {held:?}"));
    }
    let mut driver = start("drag-arc-three");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let arc = driver.tool("sketch", code!("arc")).expect("the arc tool");
    // off every axis and off the level and the upright of its centre, so no tie of the drawing binds its centre
    let on_arc = |radius: f64, degrees: f64| {
        let turn = f64::to_radians(degrees);
        Point2 { x: 50.0 + radius * turn.cos(), y: 30.0 + radius * turn.sin() }
    };
    let clicks = [Point2 { x: 50.0, y: 30.0 }, on_arc(20.0, 20.0), on_arc(20.0, 110.0)];
    driver.use_tool(&ToolUse::drawn(arc, clicks.into_iter().map(Aim::Sheet).collect())).expect("the arc drawn");
    let drawn = arc_now(&mut driver).expect("GUARD: the arc drawn");
    let drawn_side = (drawn.end - drawn.start).cross(on_arc(20.0, 65.0) - drawn.start).signum();
    let pointer = on_arc(25.0, 65.0);
    lead(&mut driver, qymcad_curve2::Segment2 { from: on_arc(20.0, 65.0), to: pointer });
    let free = arc_now(&mut driver);
    // across the line of its ends, past the centre: the arc keeps the side it bulges to
    lead(&mut driver, qymcad_curve2::Segment2 { from: pointer, to: on_arc(10.0, 245.0) });
    let crossed = arc_now(&mut driver);
    driver.quit();
    let side = |now: &ArcNow| {
        let middle = qymcad_curve2::Arc2::from_ends(
            now.centre,
            qymcad_curve2::Ends2 { start: now.start, end: now.end },
            qymcad_curve2::Winding::CounterClockwise,
        )
        .map(|arc| qymcad_curve2::Curve::Round(arc).half_way().point);
        middle.map(|m| (now.end - now.start).cross(m - now.start).signum())
    };
    if crossed.as_ref().and_then(side) != Some(drawn_side) {
        faults.push(format!("the arc led across the line of its ends turned inside out: {crossed:?}"));
    }
    let through = |now: &ArcNow| {
        let r = |p: Point2| p.distance(now.centre);
        let kept = now.start.distance(drawn.start) < 1e-6 && now.end.distance(drawn.end) < 1e-6;
        kept && (r(pointer) - r(now.start)).abs() < 0.05 && (r(now.start) - r(now.end)).abs() < 1e-6
    };
    if !free.as_ref().is_some_and(through) {
        faults.push(format!("the arc with a free centre led out by its middle to {pointer:?}: {free:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A POINT HELD AT THE MIDDLE OF A LINE IS NOT DRAGGED BY ITSELF: a point laid at the middle (15, 0) of the line from
/// the origin to (30, 0) led 0, 6 leaves every point where it stood. Reported behaviour: the middle went 0.04 mm and
/// took the line with it.
#[test]
fn a_point_held_at_a_middle_is_not_dragged_alone() {
    let mut faults = Vec::new();
    let mut driver = start("drag-held-middle");
    Fixture::TwoLinesInSketch.build(&mut driver).expect("two lines");
    let point = driver.tool("sketch", code!("point")).expect("the point tool");
    driver.take(&point).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 15.0, y: 0.0 })).expect("the point at the middle");
    driver.put_down().expect("put down");
    let sketch = open_sketch(&mut driver);
    let held = driver
        .harness()
        .read(|read| {
            read.doc().sketch(sketch).is_some_and(|held| {
                held.constraints.iter().any(|c| matches!(c.kind, qymcad_doc::ConstraintKind::Midpoint { .. }))
            })
        })
        .unwrap_or(false);
    let before = standing(&mut driver);
    lead(&mut driver, qymcad_curve2::Segment2 { from: Point2 { x: 15.0, y: 0.0 }, to: Point2 { x: 15.0, y: 6.0 } });
    let after = standing(&mut driver);
    let curves = driver
        .harness()
        .read(|read| {
            read.doc()
                .sketch(sketch)
                .map(|s| s.entities.iter().filter(|e| matches!(e.kind, EntityKind::Line(_))).count())
        })
        .flatten();
    driver.quit();
    assert!(held, "GUARD: the point laid at the middle is held there by a midpoint ({curves:?} lines)");
    if before != after {
        faults.push(format!("the middle led: {before:?} became {after:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A POINT OF A PROJECTION THAT FOLLOWS ITS BODY IS NOT DELETED BY ITSELF: on the sketch seated on the top of the
/// block, the near edge of the top projected, the end of the projection at the corner (40, 0, 10) clicked and Delete
/// pressed leaves every point and curve of the sketch.
#[test]
fn a_point_of_a_projection_is_not_deleted_by_itself() {
    let mut driver = start("projected-point-kept");
    let fixture = Fixture::of(&qymcad_tool::FixtureRef::Builtin(
        qymcad_tool::FixtureCode::new("sketch-on-block-top").expect("a fixture code"),
    ))
    .expect("a known fixture");
    fixture.build(&mut driver).expect("a sketch on the top of the block");
    let tool = driver.tool("sketch", code!("project")).expect("the projection");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Edge(qymcad_math::Point3 { x: 20.0, y: 0.0, z: 10.0 })).expect("the near edge");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let sketch = open_sketch(&mut driver);
    let count = |driver: &Driver| {
        driver
            .harness()
            .read(|read| read.doc().sketch(sketch).map(|s| [s.points.len(), s.entities.len()]))
            .flatten()
            .unwrap_or_default()
    };
    let before = count(&driver);
    let corner = driver.on_screen(qymcad_math::Point3 { x: 40.0, y: 0.0, z: 10.0 }).expect("the corner on screen");
    driver.click(corner).expect("the end clicked");
    let picked = driver.harness().read(|read| read.selection().items().len()).unwrap_or(0);
    driver.key(egui::Key::Delete).expect("Delete");
    driver.settle().expect("settled");
    let after = count(&driver);
    driver.quit();
    assert_eq!(picked, 1, "GUARD: the end of the projection selected");
    assert_eq!(after, before, "points and curves before and after Delete");
}

/// A CHORD OF THE LEFT BUTTON WITH THE RIGHT MOVES THE SHEET AND DRAGS NOTHING: in the layout of the mouse where the
/// two buttons together move the view (Blender), the left pressed on the end (20, 0) of the line, the right beside it
/// and both carried 60, 40 px: the end stays at (20, 0) and the sheet moves under the hand.
/// Red before: the end went with the hand.
#[test]
fn a_chord_of_the_left_and_the_right_button_moves_the_sheet_and_drags_nothing() {
    let mut driver = start("chord-moves-the-sheet");
    driver.settings_page(qymcad_phrase::key!("settings-sec-mouse")).expect("the page of the mouse");
    driver.settle().expect("settled");
    // the list of the layouts is a box showing the layout chosen as its value
    let chosen = driver.say(qymcad_phrase::key!("settings-mouse-qymcad"));
    let blender = driver.say(qymcad_phrase::key!("settings-mouse-blender"));
    driver.choose_in_list(qymcad_harness::ListChoice { showing: &chosen, choice: &blender }).expect("Blender chosen");
    driver.close_settings_if_open().expect("Settings closed");
    let layout = driver.harness().settings().map(|settings| settings.viewport.mouse);
    Fixture::LineInSketch.build(&mut driver).expect("a line");
    let end = Point2 { x: 20.0, y: 0.0 };
    let before = standing(&mut driver);
    let from = driver.aim(&Aim::Sheet(end)).expect("on screen");
    let to = egui::pos2(from.x + 60.0, from.y + 40.0);
    driver
        .chord_drag(&DragPath { from, to, button: Button::Primary, steps: Some(12) }, Button::Secondary)
        .expect("chord");
    driver.settle().expect("settled");
    let after = standing(&mut driver);
    let moved = driver.sheet_on_screen(end).ok().flatten();
    driver.quit();
    assert_eq!(layout, Some(qymcad_settings::MouseNav::Blender), "GUARD: the layout chosen");
    assert_eq!(after, before, "the points after the chord");
    assert!(
        moved.is_some_and(|at| at.distance(from) > 30.0),
        "the end stands at {moved:?} on screen, pressed at {from:?}"
    );
}

/// A BOX DRAWN WITH A CONSTRAINT WAITING GIVES IT WHAT IT TOOK: Parallel taken with nothing selected, a box drawn from
/// left to right round the two lines of the fixture makes them parallel, one constraint, as two clicks would,
/// the ends of the lines going with them and
/// nothing refused. Red before: the box selected the lines and the tool waited on, nothing laid.
#[test]
fn a_box_drawn_with_a_constraint_waiting_gives_it_what_it_took() {
    let mut driver = start("box-to-waiting-tool");
    Fixture::TwoLinesInSketch.build(&mut driver).expect("two lines");
    driver.clear_selection().expect("nothing selected");
    driver.run_named("sketch", code!("con-parallel")).expect("Parallel");
    let waiting = driver.tool_in_hand();
    let from = driver.sheet_on_screen(Point2 { x: -5.0, y: -5.0 }).ok().flatten().expect("on screen");
    let to = driver.sheet_on_screen(Point2 { x: 35.0, y: 25.0 }).ok().flatten().expect("on screen");
    driver.drag(&DragPath { from, to, button: Button::Primary, steps: None }).expect("the box");
    driver.settle().expect("settled");
    let sketch = open_sketch(&mut driver);
    let parallels = driver
        .harness()
        .read(|read| {
            read.doc().sketch(sketch).map_or(0, |held| {
                held.constraints
                    .iter()
                    .filter(|c| matches!(c.kind, qymcad_doc::ConstraintKind::Parallel { .. }))
                    .count()
            })
        })
        .unwrap_or(0);
    let refusal = qymcad_phrase::Phrase::new(qymcad_phrase::key!("sk-constraint-not-for-pick"))
        .with("takes", qymcad_phrase::Arg::Text("\u{1}".to_owned()));
    let said = driver.harness().say(&refusal);
    let refused = said.split('\u{1}').next().unwrap_or_default().to_owned();
    let told: Vec<String> = driver.harness().told().iter().map(|t| t.words.clone()).collect();
    driver.quit();
    assert!(!told.iter().any(|words| words.starts_with(refused.as_str())), "said {told:?}");
    assert!(waiting.is_some(), "GUARD: Parallel waits in hand");
    assert_eq!(parallels, 1, "Parallel constraints after the box");
}

/// THE FIRST NODE OF A SPLINE BEING DRAWN IS A VERTEX OF THE SNAP: three nodes laid at (-20, 0), (0, 20) and (20, 0),
/// a click 7 px of the screen off the first node - farther than the 0.4 mm a click on it was taken within - closes the
/// spline on its three nodes. Red before: a fourth node laid
/// there, the spline open.
#[test]
fn the_first_node_of_a_spline_being_drawn_is_snapped_to_and_closes_it() {
    let mut driver = start("spline-closes-by-snap");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", code!("spline")).expect("the spline tool");
    driver.take(&tool).expect("taken");
    for node in [Point2 { x: -20.0, y: 10.0 }, Point2 { x: 0.0, y: 30.0 }, Point2 { x: 20.0, y: 10.0 }] {
        driver.click_aim(&Aim::Sheet(node)).expect("a node");
    }
    let first = driver.sheet_on_screen(Point2 { x: -20.0, y: 10.0 }).ok().flatten().expect("on screen");
    driver.click(egui::pos2(first.x + 5.0, first.y + 5.0)).expect("the click near the first node");
    driver.settle().expect("settled");
    let sketch = open_sketch(&mut driver);
    let splines = driver
        .harness()
        .read(|read| {
            read.doc().sketch(sketch).map(|held| {
                held.entities
                    .iter()
                    .filter_map(|entity| match &entity.kind {
                        EntityKind::Spline { nodes, ends } => Some(format!("{} nodes, {ends:?}", nodes.len())),
                        EntityKind::Line(_)
                        | EntityKind::Arc(_)
                        | EntityKind::Circle { .. }
                        | EntityKind::Ellipse { .. } => None,
                    })
                    .collect::<Vec<String>>()
            })
        })
        .flatten()
        .unwrap_or_default();
    let told: Vec<String> = driver.harness().told().iter().map(|t| t.words.clone()).collect();
    driver.quit();
    assert_eq!(splines, vec!["3 nodes, Closed".to_owned()], "the splines laid; said {told:?}");
}

/// The spline of the open sketch, where its second node stands, where the end of the node's tangent handle stands (the
/// node plus the tangent the spline leaves it by, the span a unit of its own parameter) and the tangent the node is
/// given, `None` for the automatic one.
#[derive(Clone, Copy, Debug)]
struct SecondNode {
    spline: Id<qymcad_doc::EntityRec>,
    at: Point2,
    handle: Point2,
    given: Option<qymcad_curve2::NodeTangents>,
}

/// The second node of the one spline of the open sketch as it stands.
fn second_node(driver: &mut Driver) -> Option<SecondNode> {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch)?;
            let spline = held.entities.iter().find(|e| matches!(e.kind, EntityKind::Spline { .. }))?;
            let EntityKind::Spline { nodes, .. } = &spline.kind else { return None };
            let node = nodes.get(1)?;
            let Some(qymcad_curve2::Curve::Spline(curve)) = held.curve(spline) else { return None };
            let piece = *curve.beziers().get(1)?;
            let at = held.points.get(node.point)?.at;
            let handle = at + (piece.start_pull - piece.start) * 3.0;
            Some(SecondNode { spline: spline.id, at, handle, given: node.tangents() })
        })
        .flatten()
}

/// THE HANDLES OF A SPLINE SHOW WHILE A NODE OF IT IS PICKED, AND A HANDLE DRAGGED TURNS THE TANGENT OF ITS NODE: on
/// the spline through (-20, 0), (-10, 10), (10, -10), (20, 0), the node (-10, 10) clicked with nothing in hand draws
/// the handle of every node, a green dot at the end of the tangent the spline leaves the node by;
/// that end pressed and led 5 mm right and 5 mm up gives the node
/// the tangent from it to where the end was led, arriving and leaving by it, no point of the sketch moved, and one undo
/// gives the automatic tangent back.
/// Red before: no dot drawn, the press there drew a box and the tangent stayed automatic.
#[test]
fn the_handles_of_a_spline_picked_show_and_a_handle_dragged_turns_the_tangent_of_its_node() {
    let mut driver = start("spline-handle");
    Fixture::SplineInSketch.build(&mut driver).expect("a spline");
    let node = second_node(&mut driver).expect("the second node of the spline");
    let handle = driver.aim(&Aim::Sheet(node.handle)).expect("on screen");
    let away = driver.aim(&Aim::Sheet(Point2 { x: 60.0, y: 60.0 })).expect("on screen");
    let unpicked = super::resting_at(&mut driver, away);
    driver.click_aim(&Aim::Sheet(node.at)).expect("the node picked");
    let picked = super::resting_at(&mut driver, away);
    let green = driver.role_colour(qymcad_scheme::Role::DimHelper).expect("the colours of the scheme");
    let dot = super::painted_near(
        &super::Shots { before: &unpicked, after: &picked },
        handle,
        super::Band { inner: 0.0, outer: 2.0 },
        green,
    );
    let before = standing(&mut driver);
    let led = Point2 { x: node.handle.x + 5.0, y: node.handle.y + 5.0 };
    lead(&mut driver, qymcad_curve2::Segment2 { from: node.handle, to: led });
    let turned = second_node(&mut driver).and_then(|now| now.given);
    let after = standing(&mut driver);
    driver.undo().expect("undo");
    driver.settle().expect("settled");
    let undone = second_node(&mut driver).map(|now| now.given);
    driver.quit();
    let mut faults = Vec::new();
    if dot < 8 {
        faults.push(format!("the dot of the handle at {:?} painted {dot} pixels of {green:?}", node.handle));
    }
    let wanted = led - node.at;
    let given = turned;
    let near = |v: qymcad_math::Vec2| (v - wanted).length() <= 0.2;
    if !given.is_some_and(|t| near(t.arrive) && near(t.leave)) {
        faults.push(format!("the handle of {:?} led to {led:?}: the tangent {given:?}, not {wanted:?}", node.spline));
    }
    if before != after {
        faults.push(format!("the points moved: {before:?} became {after:?}"));
    }
    if node.given.is_some() || undone != Some(None) {
        faults.push(format!("the tangent before {:?}, after one undo {undone:?}, not automatic", node.given));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A CURVE NOT SELECTED IS NOT DRAGGED, ITS PRESS MOVES THE SHEET; A CURVE SELECTED IS DRAGGED WITH THE SELECTION: the
/// line from (-20, 0) to (20, 0), nothing selected, pressed at (10, 0) and led 20 mm right leaves every point where it
/// stood and the sheet goes with the hand - the place (10, 0) stands where the pointer was let go, short by the 6 px
/// the press took to become a drag; clicked first, the line
/// led the same way goes 20 mm right along the X axis it is held on. Red with the press taking everything the click
/// takes, as before: the sheet stood where it was pressed.
#[test]
fn a_curve_not_selected_pressed_moves_the_sheet_and_a_curve_selected_goes_with_the_hand() {
    let mut driver = start("drag-curve-not-selected");
    Fixture::LineInSketch.build(&mut driver).expect("a line");
    driver.clear_selection().expect("nothing selected");
    let on = Point2 { x: 10.0, y: 0.0 };
    let before = standing(&mut driver);
    let from = driver.aim(&Aim::Sheet(on)).expect("on screen");
    let to = driver.aim(&Aim::Sheet(Point2 { x: 30.0, y: 0.0 })).expect("on screen");
    driver.drag(&DragPath { from, to, button: Button::Primary, steps: Some(12) }).expect("the drag");
    driver.settle().expect("settled");
    let after_unselected = standing(&mut driver);
    let moved = driver.sheet_on_screen(on).ok().flatten();
    driver.click_aim(&Aim::Sheet(on)).expect("the line clicked");
    let before_selected = standing(&mut driver);
    lead(&mut driver, qymcad_curve2::Segment2 { from: on, to: Point2 { x: 30.0, y: 0.0 } });
    let after_selected = standing(&mut driver);
    driver.quit();
    assert_eq!(after_unselected, before, "the points after a press on the line not selected");
    // the sheet goes with the hand from the moment the press is a drag, 6 px from where it went down, as the released
    // pan by the frames' motion after egui decided the drag
    assert!(
        moved.is_some_and(|at| at.distance(to) <= 7.0 && at.distance(from) > 60.0),
        "the place pressed stands at {moved:?} on screen, pressed at {from:?}, the pointer let go at {to:?}"
    );
    let went: Vec<f64> = before_selected
        .iter()
        .zip(&after_selected)
        .map(|(was, now)| ((now.at.x - was.at.x) * 1000.0).round() / 1000.0)
        .collect();
    // the ends of the line, held on the X axis, slide along it; the points of the frame stay
    let ends: Vec<f64> = went.iter().copied().filter(|dx| dx.abs() > 1e-9).collect();
    assert!(
        ends.len() == 2 && ends.iter().all(|dx| (dx - 20.0).abs() < 0.05),
        "how far each point went right: {went:?}"
    );
}

/// THE CENTRE OF A CIRCLE IS DRAWN: the window about (43, 27) of the sheet pictured before and after a circle about it
/// through a point 10 away - the pixels about the centre change, the dot of the centre drawn there (the circle itself
/// passes 10 mm off). Reported behaviour: the centres of circles and polygons were gone, and a shape could not be
/// found to be dragged by its centre.
#[test]
fn the_centre_of_a_circle_is_drawn() {
    let mut driver = start("circle-centre-drawn");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let centre = Point2 { x: 43.0, y: 27.0 };
    let tool = driver.tool("sketch", code!("circle")).expect("the circle tool");
    driver.take(&tool).expect("taken");
    let at = driver.aim(&Aim::Sheet(centre)).expect("the centre on screen");
    let away = driver.aim(&Aim::Sheet(Point2 { x: -40.0, y: -30.0 })).expect("on screen");
    driver.move_to(away);
    driver.settle().expect("settled");
    let before = driver.harness().window_picture().expect("a picture").picture;
    driver.click_aim(&Aim::Sheet(centre)).expect("the centre");
    driver.click_aim(&Aim::Sheet(Point2 { x: 53.0, y: 27.0 })).expect("the rim");
    driver.put_down().expect("put down");
    driver.move_to(away);
    driver.settle().expect("settled");
    let after = driver.harness().window_picture().expect("a picture").picture;
    driver.quit();
    let square_of = |shot: &qymcad_raster::Picture| -> Vec<Option<qymcad_raster::Rgba8>> {
        crate::pixels_about(at, 3).into_iter().map(|pixel| shot.at(pixel)).collect()
    };
    assert_ne!(square_of(&before), square_of(&after), "nothing is drawn at the centre of the circle");
}

/// THE FREEDOM OF A SKETCH IS NOT READ AGAIN ON EVERY FRAME OF A DRAG: a corner of the rectangle 40 x 30 led 6, 4 in
/// twelve frames, the button held, reads fewer sketch problems anew than half its frames - the reading of the head
/// held until the release, and the release read once. Read on every frame, each frame is a problem of its own.
#[test]
fn a_drag_reads_the_freedom_of_its_sketch_once_and_not_on_every_frame() {
    const FRAMES: u32 = 12;
    let mut driver = start("drag-reads-once");
    Fixture::RectangleInSketch.build(&mut driver).expect("a rectangle");
    driver.settle().expect("settled");
    let anew = |driver: &Driver| driver.harness().read(|read| read.sketch_readings_anew()).unwrap_or(0);
    let before = anew(&driver);
    let start_at = driver.aim(&Aim::Sheet(Point2 { x: 40.0, y: 30.0 })).expect("on screen");
    let end_at = driver.aim(&Aim::Sheet(Point2 { x: 46.0, y: 34.0 })).expect("on screen");
    driver
        .drag(&DragPath { from: start_at, to: end_at, button: Button::Primary, steps: Some(FRAMES) })
        .expect("the drag");
    driver.settle().expect("settled");
    let read = anew(&driver).saturating_sub(before);
    driver.quit();
    assert!(read < u64::from(FRAMES / 2), "a drag of {FRAMES} frames read {read} sketch problems anew");
}

/// THE MIDDLE OF AN ARC IS DRAWN, A POINT ON THE ARC: the quarter arc of R20 about the origin from (20, 0) to (0, 20),
/// the pointer away - 2 px out from the arc along its radius, at its middle (45 deg) the colour is the colour on the
/// arc there (the dot, wider than the curve, covers it), and at 30 deg, where the curve alone passes, it is not.
/// Reported behaviour: an arc showed its ends and its centre but no point on itself to drag its radius by.
#[test]
fn the_middle_of_an_arc_is_drawn_a_point_on_the_arc() {
    let mut driver = start("arc-middle-drawn");
    Fixture::ArcInSketch.build(&mut driver).expect("an arc");
    let away = driver.aim(&Aim::Sheet(Point2 { x: -40.0, y: -30.0 })).expect("on screen");
    driver.move_to(away);
    driver.settle().expect("settled");
    let at = |driver: &mut Driver, radius: f64, degrees: f64| {
        let turn = degrees.to_radians();
        driver.aim(&Aim::Sheet(Point2 { x: radius * turn.cos(), y: radius * turn.sin() })).expect("on screen")
    };
    let per_mm = at(&mut driver, 20.0, 45.0).distance(at(&mut driver, 21.0, 45.0));
    let out = 20.0 + 2.0 / f64::from(per_mm);
    let spots = [45.0, 30.0].map(|degrees| [at(&mut driver, 20.0, degrees), at(&mut driver, out, degrees)]);
    let shot = driver.harness().window_picture().expect("a picture").picture;
    driver.quit();
    let colour = |pos: egui::Pos2| shot.at(crate::pixels_about(pos, 0)[0]);
    let covered = spots.map(|[on, off]| colour(on) == colour(off));
    assert_eq!(covered, [true, false], "2 px out from the arc covered as on it: at its middle, at 30 deg");
}

/// What the pointer draws over a spline being drawn: the lines of its ghost, by their counts of points, and the dots.
#[derive(Debug, Default)]
struct SplineGhost {
    lines: Vec<usize>,
    dots: usize,
}

/// A SPLINE BEING DRAWN SHOWS ITS NODES AND ONE LINE TO THE POINTER: three nodes laid at (-20, 10), (0, 30) and
/// (20, 10), the pointer resting at (40, 20) - the ghost is one line of two points, from the last node to the pointer,
/// and a dot at each of the three nodes. Reported behaviour: a line ran from node to node over the spline drawn
/// through them, and the nodes laid were not shown.
#[test]
fn a_spline_being_drawn_shows_its_nodes_and_one_line_to_the_pointer() {
    use qymcad_raster::{Overlay, OverlayRole};
    let mut driver = start("spline-ghost-tail");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", code!("spline")).expect("the spline tool");
    driver.take(&tool).expect("taken");
    for node in [Point2 { x: -20.0, y: 10.0 }, Point2 { x: 0.0, y: 30.0 }, Point2 { x: 20.0, y: 10.0 }] {
        driver.click_aim(&Aim::Sheet(node)).expect("a node");
    }
    let over = driver.aim(&Aim::Sheet(Point2 { x: 40.0, y: 20.0 })).expect("on screen");
    driver.rest_over(over);
    let seen = driver
        .harness()
        .held(|tool| {
            let Some(ghost) = tool.follow.ghost() else { return SplineGhost::default() };
            let mut seen = SplineGhost::default();
            for item in &ghost.items {
                if let Some(points) = item.line_points(tol::SAG_MAX) {
                    seen.lines.push(points.len());
                } else if matches!(item, Overlay::Glyph { role: OverlayRole::SketchPointFree, .. }) {
                    seen.dots += 1;
                }
            }
            seen
        })
        .unwrap_or_default();
    driver.quit();
    assert!(seen.lines == vec![2] && seen.dots == 3, "the ghost of the spline: {seen:?}");
}

/// EVERYTHING SELECTED GOES WHOLE BY WHATEVER PLACE IT IS TAKEN: a rectangle 40 x 30 tied to nothing selected whole and
/// led 6, 4 by a corner, by its centre and by a side goes there as it was drawn, every point by as much; with one side
/// selected, or nothing, its corner is led and the rectangle changes its size. Reported behaviour: an imported drawing
/// selected whole and dragged was torn at the point the press fell on, its closed contours bent.
#[test]
fn a_shape_selected_whole_is_dragged_whole_by_its_corner_its_centre_and_its_side() {
    /// What is selected before the press.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Chosen {
        Whole,
        OneSide,
        Nothing,
    }
    /// What is selected and where the drag begins.
    struct Row {
        chosen: Chosen,
        from: Point2,
    }
    let by = qymcad_math::Vec2 { x: 6.0, y: 4.0 };
    // off the axes, so the drawing ties it to nothing
    let near = Point2 { x: 13.0, y: 17.0 };
    let corner = Point2 { x: 53.0, y: 47.0 };
    let side = Point2 { x: 53.0, y: 26.0 };
    let rows = [
        Row { chosen: Chosen::Whole, from: corner },
        Row { chosen: Chosen::Whole, from: near.lerp(corner, 0.5) },
        Row { chosen: Chosen::Whole, from: side },
        Row { chosen: Chosen::OneSide, from: corner },
        Row { chosen: Chosen::Nothing, from: corner },
    ];
    let mut faults = Vec::new();
    for (row, Row { chosen, from }) in rows.into_iter().enumerate() {
        let mut driver = start(&format!("drag-whole-{row}"));
        Fixture::LineInSketch.build(&mut driver).expect("a sketch");
        let tool = driver.tool("sketch", code!("rect")).expect("the rectangle tool");
        driver.use_tool(&ToolUse::drawn(tool, vec![Aim::Sheet(near), Aim::Sheet(corner)])).expect("a rectangle");
        driver.settle().expect("settled");
        driver.clear_selection().expect("nothing selected");
        match chosen {
            Chosen::Whole => driver.key_with(egui::Key::A, egui::Modifiers::COMMAND).expect("Ctrl+A"),
            Chosen::OneSide => driver.click_aim(&Aim::Sheet(side)).expect("the side"),
            Chosen::Nothing => {}
        }
        let before = standing(&mut driver);
        lead(&mut driver, qymcad_curve2::Segment2 { from, to: from + by });
        let after = standing(&mut driver);
        driver.quit();
        let frame = |at: Point2| at.x.abs() < 1e-9 && at.y.abs() < 1e-9;
        let moved = before
            .iter()
            .zip(&after)
            .filter(|(was, now)| was.id == now.id && now.at.distance(was.at + by) < 0.6 && !frame(was.at))
            .count();
        let whole = moved >= 4;
        if whole != (chosen == Chosen::Whole) {
            faults.push(format!("{chosen:?} by {from:?}: {moved} points went as led: {before:?} -> {after:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// TWO CURVES SELECTED SHOW NO HANDLES AND GO TOGETHER: beside the spline of the fixture a line is drawn, both
/// selected; the place the handle of a node stood at pressed and led 5, 5 turns no tangent, and the node itself pressed
/// and led 6, 4 takes every point of the two by as much, but the two nodes the X axis holds, which go along it alone.
/// Reported behaviour: an imported drawing of splines selected
/// whole and dragged bent the one spline whose handle the press fell on.
#[test]
fn a_spline_selected_with_another_curve_has_no_handles_and_goes_with_it() {
    let mut driver = start("spline-with-a-line");
    Fixture::SplineInSketch.build(&mut driver).expect("a spline");
    driver.run_named("sketch", code!("line")).expect("the line");
    for at in [Point2 { x: -20.0, y: -30.0 }, Point2 { x: 20.0, y: -33.0 }] {
        driver.click_aim(&Aim::Sheet(at)).expect("an end of the line");
    }
    driver.escape().expect("the chain ended");
    driver.escape().expect("the line put down");
    driver.settle().expect("settled");
    let node = second_node(&mut driver).expect("the second node of the spline");
    driver.key_with(egui::Key::A, egui::Modifiers::COMMAND).expect("Ctrl+A");
    lead(
        &mut driver,
        qymcad_curve2::Segment2 { from: node.handle, to: node.handle + qymcad_math::Vec2 { x: 5.0, y: 5.0 } },
    );
    let turned = second_node(&mut driver).and_then(|now| now.given);
    driver.key_with(egui::Key::A, egui::Modifiers::COMMAND).expect("Ctrl+A");
    let before = standing(&mut driver);
    let by = qymcad_math::Vec2 { x: 6.0, y: 4.0 };
    lead(&mut driver, qymcad_curve2::Segment2 { from: node.at, to: node.at + by });
    let after = standing(&mut driver);
    driver.quit();
    assert!(turned.is_none(), "the tangent of a node was turned: {turned:?}");
    let moved = before.iter().zip(&after).filter(|(was, now)| was.id == now.id && was.at != now.at);
    let mut faults = Vec::new();
    let mut gone = 0_usize;
    for (was, now) in moved {
        gone += 1;
        let on_axis = was.at.y.abs() < 1e-9;
        let wanted = if on_axis { qymcad_math::Vec2 { x: by.x, y: 0.0 } } else { by };
        if (now.at - was.at - wanted).length() > 0.6 {
            faults.push(format!("{was:?} -> {now:?}"));
        }
    }
    assert_eq!(gone, 6, "four nodes and two ends go: {before:?} -> {after:?}");
    assert!(faults.is_empty(), "not by as much: {faults:#?}");
}

/// A DRAWING DRAGGED WHOLE IS SEEN AT THE POINTER ON EVERY FRAME AND COSTS NONE OF THEM ITS CURVES: two circles, a
/// rectangle and a line tied to nothing outside them selected by Ctrl+A and led by a side ([`dragged_as_one`]).
/// Reported behaviour: a drawing of 3 236 curves dragged whole took 120 ms a frame.
#[test]
fn a_drawing_dragged_whole_is_seen_at_the_pointer_and_costs_no_frame_its_curves() {
    dragged_as_one(|driver| driver.key_with(egui::Key::A, egui::Modifiers::COMMAND).expect("Ctrl+A"));
}

/// A PART OF A DRAWING NOTHING TIES TO THE REST IS SEEN AT THE POINTER AS THE WHOLE IS, the rest standing: the circles
/// and the rectangle selected by a box.
#[test]
fn a_part_of_a_drawing_dragged_is_seen_at_the_pointer_and_the_rest_stands() {
    dragged_as_one(|driver| {
        let from = driver.aim(&Aim::Sheet(Point2 { x: 30.0, y: -35.0 })).expect("on screen");
        let to = driver.aim(&Aim::Sheet(Point2 { x: 60.0, y: 20.0 })).expect("on screen");
        driver.drag(&DragPath { from, to, button: Button::Primary, steps: None }).expect("the box");
    });
}

/// Two circles, a rectangle and a line drawn, those `select` selects dragged: on every frame the picture of the view
/// with the button down is the picture of the drawing let go there, and the frames read, lay and solve no curve of it.
fn dragged_as_one(select: impl FnOnce(&mut Driver)) {
    let size = qymcad_raster::PixelSize { width: 480, height: 360 };
    let mut driver = start("drag-whole-drawing");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    driver.key_with(egui::Key::A, egui::Modifiers::COMMAND).expect("Ctrl+A");
    driver.key(egui::Key::Delete).expect("the line of the fixture deleted");
    let line = driver.tool("sketch", code!("line")).expect("the line tool");
    let ends = [Point2 { x: -31.0, y: 14.0 }, Point2 { x: -12.0, y: 27.0 }].map(Aim::Sheet).to_vec();
    driver.use_tool(&ToolUse::drawn(line, ends)).expect("a slanted line");
    crate::circle_drawn(&mut driver, Point2 { x: 45.0, y: 5.0 }, 9.0);
    crate::circle_drawn(&mut driver, Point2 { x: 45.0, y: 5.0 }, 4.0);
    // its sides hold constraints of their own, whose badges go with it
    let rect = driver.tool("sketch", code!("rect")).expect("the rectangle");
    let corners = [Point2 { x: 38.0, y: -29.0 }, Point2 { x: 53.0, y: -17.0 }].map(Aim::Sheet).to_vec();
    driver.use_tool(&ToolUse::drawn(rect, corners)).expect("a rectangle");
    driver.clear_selection().expect("nothing selected");
    select(&mut driver);
    let before = standing(&mut driver);
    let rim = Point2 { x: 54.0, y: 5.0 };
    let by = qymcad_math::Vec2 { x: 14.0, y: 9.0 };
    let path = DragPath {
        from: driver.aim(&Aim::Sheet(rim)).expect("on screen"),
        to: driver.aim(&Aim::Sheet(rim + by)).expect("on screen"),
        button: Button::Primary,
        steps: Some(6),
    };
    let half = path.from.lerp(path.to, 0.5);
    let mut frames = 0_u32;
    let mut carried = None;
    let mut dragged = None;
    let mut work = Vec::new();
    driver
        .drag_seen(&path, egui::Modifiers::NONE, |driver| {
            frames += 1;
            if frames == 3 {
                // a frame that leads the drawing on, not one of a hand at rest
                let since = counted(|| driver.move_to(half)).work;
                work.extend(
                    [WorkKind::CurveRead, WorkKind::CurveDrawn, WorkKind::PartWorked].map(|kind| since.of(kind)),
                );
            }
            carried = driver.harness().read(|read| read.carried_sketch()).flatten();
            dragged = Some(driver.picture(size).expect("the view drawn while the drawing is carried"));
        })
        .expect("the drag");
    let landed = driver.picture(size).expect("the view drawn once the drawing is let go");
    let after = standing(&mut driver);
    driver.quit();
    let mut faults = Vec::new();
    if work.iter().any(|count| *count > 0) {
        faults.push(format!("a frame with the drawing carried read, drew and solved {work:?} of its curves"));
    }
    let Some(carried) = carried else { panic!("the drawing was not carried whole") };
    let moved = before.iter().zip(&after).filter(|pair| pair.0.at.distance(pair.1.at) > 1.0).count();
    let off = before.iter().zip(&after).filter(|pair| carried.by.point(pair.0.at).distance(pair.1.at) < 1e-6).count();
    if moved == 0 || moved != off {
        faults.push(format!("{moved} points moved, {off} of them by {:?}", carried.by));
    }
    let apart = dragged
        .map(|seen| seen.pixels().iter().zip(landed.pixels()).filter(|pair| pair.0.g.abs_diff(pair.1.g) > 48).count());
    // the ring of the point under the pointer and the marks of what is still pressed: a few dozen pixels
    if apart.is_none_or(|pixels| pixels > 60) {
        faults.push(format!("the drawing carried and the drawing let go differ in {apart:?} pixels"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
