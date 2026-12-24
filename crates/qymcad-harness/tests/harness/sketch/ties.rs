//! WHAT A CLICK OF A DRAWING TOOL LANDS ON HOLDS IT.
//!
//! - A point put on a line is tied to it: the start or the end of a new line clicked at the middle of a line is held
//!   by a midpoint, along it by a point on the line.
//! - An arc drawn by its centre ends on itself: the third click gives the direction the arc runs to, and its end lands
//!   on the circle of the start's radius in that direction, wherever along it the click was.
//!
//! - The ties shown while a shape is drawn cost what lies near the shape, not the whole drawing.
//!
//! Reported behaviour: the start of a line put on the middle of another, or along it, was held by nothing; the end
//! of an arc stayed where the third click was, inside or outside the arc.

use qymcad_doc::{ConstraintKind, EntityKind, Id, LinePoints, SketchPointRec};
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_math::work::{WorkDone, WorkKind, counted};
use qymcad_tool::{Aim, ChoiceKey, ModeIs, ModeKey, code};

use super::{chain, line_ends, open_sketch, spline};
use crate::start;

/// What holds a point to a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Held {
    Midpoint,
    OnLine,
}

/// The lines of the open sketch, in the order made, and what holds each point to the one at `base` among them.
fn held_on(driver: &mut Driver, base: usize) -> Lines {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let held = doc.sketch(sketch).expect("the sketch held");
            let lines: Vec<LinePoints> = held
                .entities
                .iter()
                .filter_map(|entity| match &entity.kind {
                    EntityKind::Line(line) => Some(*line),
                    EntityKind::Arc(_)
                    | EntityKind::Circle { .. }
                    | EntityKind::Ellipse { .. }
                    | EntityKind::Spline { .. } => None,
                })
                .collect();
            let base = lines.get(base).copied();
            let ties = held
                .constraints
                .iter()
                .filter_map(|constraint| {
                    if let ConstraintKind::Midpoint { point, of } = &constraint.kind
                        && Some(*of) == base
                    {
                        return Some(HeldPoint { point: *point, by: Held::Midpoint });
                    }
                    if let ConstraintKind::PointOnLine { point, line } = &constraint.kind
                        && Some(*line) == base
                    {
                        return Some(HeldPoint { point: *point, by: Held::OnLine });
                    }
                    None
                })
                .collect();
            Lines { lines, ties }
        })
        .expect("the program runs")
}

/// The lines of a sketch and the points held to one of them.
struct Lines {
    lines: Vec<LinePoints>,
    ties: Vec<HeldPoint>,
}

/// A point and what holds it.
#[derive(Clone, Copy, Debug)]
struct HeldPoint {
    point: Id<SketchPointRec>,
    by: Held,
}

/// Which end of the new line lands on the first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    Start,
    Finish,
}

#[test]
fn the_start_and_the_end_of_a_line_are_tied_to_the_line_they_land_on() {
    let mut faults = Vec::new();
    // the line (0, 20) - (40, 20) first, then a line whose start or end lands on it
    let rows = [
        ("a start at the middle", Point2 { x: 20.0, y: 20.0 }, Point2 { x: 29.0, y: 33.0 }, End::Start, Held::Midpoint),
        ("a start along", Point2 { x: 10.0, y: 20.0 }, Point2 { x: 19.0, y: 43.0 }, End::Start, Held::OnLine),
        ("an end at the middle", Point2 { x: 11.0, y: 37.0 }, Point2 { x: 20.0, y: 20.0 }, End::Finish, Held::Midpoint),
        ("an end along", Point2 { x: 41.0, y: 37.0 }, Point2 { x: 30.0, y: 20.0 }, End::Finish, Held::OnLine),
    ];
    for (name, from, to, end, want) in rows {
        let mut driver = start("point-on-line");
        Fixture::LineInSketch.build(&mut driver).expect("a sketch");
        chain(&mut driver, &[Point2 { x: 0.0, y: 20.0 }, Point2 { x: 40.0, y: 20.0 }]);
        chain(&mut driver, &[from, to]);
        // the fixture's line, the line landed on, the new line
        let Lines { lines, ties } = held_on(&mut driver, 1);
        let [_, _, new] = lines.as_slice() else {
            faults.push(format!("{name}: lines {lines:?}"));
            driver.quit();
            continue;
        };
        let on = match end {
            End::Start => new.start,
            End::Finish => new.end,
        };
        let by = ties.iter().find(|tie| tie.point == on).map(|tie| tie.by);
        if by != Some(want) {
            faults.push(format!("{name}: held by {by:?}, wanted {want:?}"));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "a point put on a line:\n{}", faults.join("\n"));
}

#[test]
fn the_end_of_an_arc_by_its_centre_lands_on_the_arc() {
    let mut faults = Vec::new();
    for click in [Point2 { x: 0.0, y: 50.0 }, Point2 { x: 0.0, y: 75.0 }, Point2 { x: -14.0, y: 44.0 }] {
        let mut driver = start("arc-ends-on-itself");
        Fixture::LineInSketch.build(&mut driver).expect("a sketch");
        let arc = driver.tool("sketch", code!("arc")).expect("the arc tool");
        driver.take(&arc).expect("taken");
        let mode = ModeIs { group: ModeKey::of(code!("mode")), choice: ChoiceKey::of(code!("centre")) };
        let _ = driver.set_mode(&mode);
        let centre = Point2 { x: 0.0, y: 30.0 };
        for at in [centre, Point2 { x: 40.0, y: 30.0 }, click] {
            driver.click_aim(&Aim::Sheet(at)).expect("a click of the arc");
        }
        driver.escape().expect("Esc");
        driver.put_down().expect("put down");
        let sketch = open_sketch(&mut driver);
        let ends = driver
            .harness()
            .read(|read| {
                let doc = read.doc();
                let held = doc.sketch(sketch)?;
                let at = |id| held.point_at(id);
                held.entities.iter().find_map(|entity| match &entity.kind {
                    EntityKind::Arc(arc) => Some([at(arc.centre)?, at(arc.end)?]),
                    EntityKind::Line(_)
                    | EntityKind::Circle { .. }
                    | EntityKind::Ellipse { .. }
                    | EntityKind::Spline { .. } => None,
                })
            })
            .flatten();
        let Some([c, end]) = ends else {
            faults.push(format!("a third click at {click:?} drew no arc"));
            driver.quit();
            continue;
        };
        let toward = Point2 { x: click.x - c.x, y: click.y - c.y };
        let length = toward.x.hypot(toward.y);
        let want = Point2 { x: c.x + 40.0 * toward.x / length, y: c.y + 40.0 * toward.y / length };
        if end.distance(want) > 1e-6 {
            faults.push(format!("a third click at {click:?}: the end stands at {end:?}, not at {want:?}"));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "the end of an arc by its centre:\n{}", faults.join("\n"));
}

/// A POINT PUT WITH "NO TIES" LANDS EXACTLY WHERE IT IS CLICKED, beside a node of the grid, beside an axis of the sheet
/// and beside both, and is tied to nothing: the released switch drew with no snap at all.
///
/// Measured: a line ended beside the Y axis at (1.81, 20.26) with the switch on was drawn to the node (0, 20).
#[test]
fn a_point_put_with_no_ties_lands_where_it_is_clicked_beside_the_grid_and_the_axes() {
    use qymcad_tool::{Lit, SwitchIs, SwitchKey};
    // beside the node (35, 40); beside the Y axis and the node (0, 20); beside the X axis and the node (-25, 0)
    let places = [Point2 { x: 35.21, y: 39.54 }, Point2 { x: 1.81, y: 20.26 }, Point2 { x: -25.37, y: -1.42 }];
    let mut faults = Vec::new();
    for at in places {
        let mut driver = start("no-ties-exact");
        Fixture::LineInSketch.build(&mut driver).expect("a sketch");
        let tool = driver.tool("sketch", code!("point")).expect("the point tool");
        driver.take(&tool).expect("taken");
        let exact = SwitchIs { key: SwitchKey::of(code!("no-ties")), is: Lit::On };
        driver.set_switch(&exact).expect("no ties");
        let before = points_of(&mut driver);
        driver.click_aim(&Aim::Sheet(at)).expect("the point clicked");
        driver.put_down().expect("put down");
        let sketch = open_sketch(&mut driver);
        let laid = driver
            .harness()
            .read(|read| {
                let held = read.doc().sketch(sketch)?;
                let new = held.points.iter().find(|p| !before.contains(&p.id))?;
                let tied = held.constraints.iter().any(|constraint| constraint.kind.ties_point(new.id));
                Some(Laid { at: new.at, tied })
            })
            .flatten();
        match laid {
            Some(laid) if laid.at.distance(at) <= 1e-3 && !laid.tied => {}
            Some(laid) => faults.push(format!("clicked at {at:?}: laid at {:?}, tied {}", laid.at, laid.tied)),
            None => faults.push(format!("clicked at {at:?}: no point laid")),
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// Where a point was laid and whether anything holds it.
struct Laid {
    at: Point2,
    tied: bool,
}

/// The points of the open sketch.
fn points_of(driver: &mut Driver) -> Vec<Id<SketchPointRec>> {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| read.doc().sketch(sketch).map(|held| held.points.ids().collect()))
        .flatten()
        .unwrap_or_default()
}

/// A line started on the label of a dimension starts there: the label is laid over the sheet, and a drawing tool takes
/// every click of the sheet, as the released one did (its `sketch_tool_click` read no label under the click). The
/// drawing contracts name no wrong click for that reason (`SkipWhy::TakesEveryClick`); this holds what they skip.
#[test]
fn a_line_started_on_the_label_of_a_dimension_starts_where_it_was_clicked() {
    let mut driver = start("tie-on-label");
    Fixture::SizedRectangleInSketch.build(&mut driver).expect("the sized rectangle");
    let before = line_ends(&mut driver).len();
    let label = Point2 { x: 48.0, y: 15.0 };
    chain(&mut driver, &[label, Point2 { x: 70.0, y: 15.0 }]);
    let ends = line_ends(&mut driver);
    driver.quit();
    let started = ends.iter().skip(before).any(|[from, _]| from.distance(label) < 0.5);
    assert!(
        started,
        "a line from the label (48, 15) to (70, 15): the lines drawn are {:?}",
        &ends[before.min(ends.len())..]
    );
}

/// AN EDGE OF THE BODY UNDER A SKETCH IS TAKEN BY A CLICK OF THE PROJECTION: the released sketch laid the edges of its
/// reference body on the sheet, thin and grey, and the projection, the snap and the dimension took them
/// (`sketch_ref_edges_2d_ids`). On the sketch seated on the top of the 40 x 30 x 10 block, the near edge of the top
/// clicked with the projection and Enter lays one line of 40 into the sketch. No edge of a body was laid on the sheet,
/// and the projection refused every click on one.
#[test]
fn an_edge_of_the_body_under_the_sketch_is_taken_by_the_projection() {
    let mut driver = start("projection-takes-an-edge");
    let fixture = Fixture::of(&qymcad_tool::FixtureRef::Builtin(
        qymcad_tool::FixtureCode::new("sketch-on-block-top").expect("a fixture code"),
    ))
    .expect("a known fixture");
    fixture.build(&mut driver).expect("a sketch on the top of the block");
    let before = line_ends(&mut driver).len();
    let tool = driver.tool("sketch", code!("project")).expect("the projection");
    driver.take(&tool).expect("taken");
    let edge = Aim::Edge(qymcad_math::Point3 { x: 20.0, y: 0.0, z: 10.0 });
    driver.click_aim(&edge).expect("the near edge of the top clicked");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let lines = line_ends(&mut driver);
    driver.quit();
    let laid: Vec<f64> = lines.iter().skip(before).map(|[from, to]| from.distance(*to)).collect();
    assert!(
        laid.len() == 1 && laid.iter().all(|length| (length - 40.0).abs() < 1e-6),
        "the projection of the near edge laid lines of {laid:?}, not one of 40"
    );
}

/// The yellow of the mark of a snap to a point and the purple of the mark of an axis, as the scheme shown paints them.
fn snap_colours(driver: &Driver) -> SnapColours {
    SnapColours {
        point: driver.role_colour(qymcad_scheme::Role::SnapMarker).expect("the colours of the scheme"),
        axis: driver.role_colour(qymcad_scheme::Role::SnapAxis).expect("the colours of the scheme"),
    }
}

/// The colours of the marks of a snap.
struct SnapColours {
    point: egui::Color32,
    axis: egui::Color32,
}

/// The outline of the square of a snap to a point about the place (half size 5, 1.5 wide), not the dot of a hover
/// (radius 3 at most).
const SQUARE: super::Band = super::Band { inner: 4.0, outer: 6.0 };
/// Where the cross of an axis stands about the pointer: within its half size of 7 of the place it snapped to, that place
/// within 7 of the pointer.
const CROSS: super::Band = super::Band { inner: 0.0, outer: 14.0 };

/// "NO TIES" LIT ON THE BAR OF A DRAWING TOOL SHOWS NO MARK OF A SNAP: the line tool in hand, the pointer resting 3 px
/// off the end (20, 0) of the line draws the yellow square of the end (58 pixels of its outline); with "no ties" lit it draws nothing there, as
/// the pointer resting far off. Red before: the square drawn with "no ties" lit.
#[test]
fn no_ties_lit_shows_no_mark_of_a_snap() {
    use qymcad_tool::{Lit, SwitchIs, SwitchKey};
    let mut driver = start("no-ties-no-mark");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", code!("line")).expect("the line tool");
    driver.take(&tool).expect("taken");
    let colours = snap_colours(&driver);
    let end = driver.sheet_on_screen(Point2 { x: 20.0, y: 0.0 }).ok().flatten().expect("the end on screen");
    let off = egui::pos2(end.x + 3.0, end.y + 2.0);
    let far = driver.sheet_on_screen(Point2 { x: -10.0, y: 30.0 }).ok().flatten().expect("a place on screen");
    let away = super::resting_at(&mut driver, far);
    let near = super::resting_at(&mut driver, off);
    let held = super::painted_near(&super::Shots { before: &away, after: &near }, end, SQUARE, colours.point);
    let away = super::resting_at(&mut driver, far);
    driver.set_switch(&SwitchIs { key: SwitchKey::of(code!("no-ties")), is: Lit::On }).expect("no ties");
    let near = super::resting_at(&mut driver, off);
    let free = super::painted_near(&super::Shots { before: &away, after: &near }, end, SQUARE, colours.point);
    driver.quit();
    assert!(held > 30, "GUARD: the square of the end with ties held: {held} yellow pixels");
    assert_eq!(free, 0, "yellow pixels about the end with no ties lit");
}

/// AN END OF AN EDGE OF THE BODY UNDER THE SKETCH IS NO SNAP, AN AXIS IS MARKED AS AN AXIS: on the sketch seated on the
/// top of the 40 x 30 x 10 block, the line tool in hand, the pointer resting 3 px off the corner (40, 30, 10) draws no
/// square of a point there - an edge of a body is snapped to once the person projects it, not before; on the sketch of
/// the line, the pointer resting 0.6 mm off the Y axis draws the purple cross of an axis. Reported behaviour: with the
/// bodies shown, the edges of the bodies were snapped to in a sketch.
#[test]
fn the_end_of_a_body_edge_is_no_snap_and_an_axis_shows_its_mark() {
    let mut faults = Vec::new();
    let mut driver = start("snap-mark-edge-end");
    let fixture = Fixture::of(&qymcad_tool::FixtureRef::Builtin(
        qymcad_tool::FixtureCode::new("sketch-on-block-top").expect("a fixture code"),
    ))
    .expect("a known fixture");
    fixture.build(&mut driver).expect("a sketch on the top of the block");
    let tool = driver.tool("sketch", code!("line")).expect("the line tool");
    driver.take(&tool).expect("taken");
    let colours = snap_colours(&driver);
    let corner = driver.on_screen(qymcad_math::Point3 { x: 40.0, y: 30.0, z: 10.0 }).expect("the corner on screen");
    let middle = driver.on_screen(qymcad_math::Point3 { x: 20.0, y: 15.0, z: 10.0 }).expect("the middle on screen");
    let away = super::resting_at(&mut driver, middle);
    let near = super::resting_at(&mut driver, egui::pos2(corner.x + 3.0, corner.y + 2.0));
    let marked = super::painted_near(&super::Shots { before: &away, after: &near }, corner, SQUARE, colours.point);
    driver.quit();
    if marked > 8 {
        faults.push(format!("the corner of the block, no projection: {marked} yellow pixels of a snap"));
    }
    let mut driver = start("snap-mark-axis");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", code!("line")).expect("the line tool");
    driver.take(&tool).expect("taken");
    let colours = snap_colours(&driver);
    let on_axis = driver.sheet_on_screen(Point2 { x: 0.6, y: 13.3 }).ok().flatten().expect("on screen");
    let far = driver.sheet_on_screen(Point2 { x: -10.0, y: 30.0 }).ok().flatten().expect("on screen");
    let away = super::resting_at(&mut driver, far);
    let near = super::resting_at(&mut driver, on_axis);
    let marked = super::painted_near(&super::Shots { before: &away, after: &near }, on_axis, CROSS, colours.axis);
    driver.quit();
    if marked <= 10 {
        faults.push(format!("the Y axis: {marked} purple pixels"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Draws `line` with "no ties" lit: exactly there, tied to nothing.
fn free_line(driver: &mut Driver, line: qymcad_curve2::Segment2) {
    use qymcad_tool::{Lit, SwitchIs, SwitchKey};
    let qymcad_curve2::Segment2 { from, to } = line;
    let line = driver.tool("sketch", code!("line")).expect("the line tool");
    driver.take(&line).expect("taken");
    driver.set_switch(&SwitchIs { key: SwitchKey::of(code!("no-ties")), is: Lit::On }).expect("no ties");
    driver.click_aim(&Aim::Sheet(from)).expect("the start");
    driver.click_aim(&Aim::Sheet(to)).expect("the end");
    driver.put_down().expect("put down");
}

/// A CROSSING OF TWO CURVES IS NO VERTEX: IT YIELDS TO THE MIDDLE OF A LINE. Two lines drawn free across each other at
/// (13, 8), the middle of the level one 6 px of the screen short of the crossing; a point clicked 2 px off the crossing
/// toward that middle lands on the middle, as the released sketch ranked them (the vertices of `snap_world` were the
/// points of the sketch and the joints of different curves on a contour; any other crossing was offered in the
/// inference after the middle of a line: middle 3 > crossing 5). Red before: the point landed on the crossing, every
/// crossing near the pointer standing among the vertices.
#[test]
fn a_crossing_of_two_lines_yields_to_the_middle_of_a_line() {
    use qymcad_curve2::Segment2;
    use qymcad_tool::{Lit, SwitchIs, SwitchKey};
    let mut driver = start("crossing-yields-to-middle");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let zero = driver.sheet_on_screen(Point2 { x: 0.0, y: 0.0 }).ok().flatten().expect("on screen");
    let ten = driver.sheet_on_screen(Point2 { x: 10.0, y: 0.0 }).ok().flatten().expect("on screen");
    let per_mm = f64::from(zero.distance(ten)) / 10.0;
    let gap = 6.0 / per_mm;
    let crossing = Point2 { x: 13.0, y: 8.0 };
    let middle = Point2 { x: crossing.x - gap, y: crossing.y };
    let level = Segment2 { from: Point2 { x: 5.0, y: 8.0 }, to: Point2 { x: 2.0 * middle.x - 5.0, y: 8.0 } };
    free_line(&mut driver, level);
    free_line(&mut driver, Segment2 { from: Point2 { x: 13.0, y: -3.0 }, to: Point2 { x: 13.0, y: 30.0 } });
    let before = points_of(&mut driver);
    let tool = driver.tool("sketch", code!("point")).expect("the point tool");
    driver.take(&tool).expect("taken");
    driver.set_switch(&SwitchIs { key: SwitchKey::of(code!("no-ties")), is: Lit::Off }).expect("ties held");
    driver.click_aim(&Aim::Sheet(Point2 { x: crossing.x - 2.0 / per_mm, y: crossing.y })).expect("the point clicked");
    driver.put_down().expect("put down");
    let sketch = open_sketch(&mut driver);
    let laid = driver
        .harness()
        .read(|read| read.doc().sketch(sketch)?.points.iter().find(|p| !before.contains(&p.id)).map(|p| p.at))
        .flatten();
    driver.quit();
    assert!(
        laid.is_some_and(|at| at.distance(middle) < 1e-6),
        "the point laid at {laid:?}: the middle {middle:?} wanted, the crossing at {crossing:?} ({per_mm:.2} px a mm)"
    );
}

/// A POINT PUT AT THE MIDDLE OF AN ARC IS HELD ON ITS CIRCLE: on the quarter arc of radius 20 about the origin, the line
/// tool's start clicked at the middle of the arc (14.14, 14.14) is held on the arc's circle, not at the middle.
#[test]
fn a_point_put_at_the_middle_of_an_arc_is_held_on_its_circle() {
    let mut driver = start("tie-middle-of-arc");
    Fixture::ArcInSketch.build(&mut driver).expect("an arc");
    let middle = Point2 { x: 200.0_f64.sqrt(), y: 200.0_f64.sqrt() };
    chain(&mut driver, &[middle, Point2 { x: 30.0, y: 45.0 }]);
    let sketch = open_sketch(&mut driver);
    let kinds: Vec<String> = driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch)?;
            let start = held.entities.iter().find_map(|e| match &e.kind {
                EntityKind::Line(line) => Some(line.start),
                EntityKind::Arc(_)
                | EntityKind::Circle { .. }
                | EntityKind::Ellipse { .. }
                | EntityKind::Spline { .. } => None,
            })?;
            Some(
                held.constraints
                    .iter()
                    .filter(|c| {
                        matches!(&c.kind, ConstraintKind::PointOnCircle { point, .. }
                            | ConstraintKind::MidpointOnArc { point, .. } if *point == start)
                    })
                    .map(|c| format!("{:?}", c.kind).split([' ', '{']).next().unwrap_or_default().to_owned())
                    .collect(),
            )
        })
        .flatten()
        .unwrap_or_default();
    driver.quit();
    assert_eq!(kinds, vec!["PointOnCircle".to_owned()], "what holds the start put at the middle of the arc");
}

/// THE MARK OF A SNAP GOES OUT WHEN THE POINTER LEAVES THE VIEW: the line tool in hand, the pointer resting 3 px off the
/// end (20, 0) draws the yellow square of the end; moved off the view, to the left edge of the window, nothing is drawn
/// there (released: the hover is none off the canvas, and the mark is drawn from the hover). Coverage: this program drew
/// the mark from the hover before.
#[test]
fn the_mark_of_a_snap_goes_out_when_the_pointer_leaves_the_view() {
    let mut driver = start("snap-mark-off-view");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", code!("line")).expect("the line tool");
    driver.take(&tool).expect("taken");
    let colours = snap_colours(&driver);
    let end = driver.sheet_on_screen(Point2 { x: 20.0, y: 0.0 }).ok().flatten().expect("the end on screen");
    let far = driver.sheet_on_screen(Point2 { x: -10.0, y: 30.0 }).ok().flatten().expect("a place on screen");
    // the left edge of the window, over the tree: clear of the view
    let outside = egui::pos2(2.0, end.y);
    let away = super::resting_at(&mut driver, far);
    let near = super::resting_at(&mut driver, egui::pos2(end.x + 3.0, end.y + 2.0));
    let held = super::painted_near(&super::Shots { before: &away, after: &near }, end, SQUARE, colours.point);
    let off = super::resting_at(&mut driver, outside);
    let left = super::painted_near(&super::Shots { before: &away, after: &off }, end, SQUARE, colours.point);
    driver.quit();
    assert!(held > 30, "GUARD: the square of the end under the pointer: {held} yellow pixels");
    assert_eq!(left, 0, "yellow pixels about the end with the pointer off the view");
}

/// A CIRCLE DRAWN ABOUT THE CENTRE OF A CIRCLE HAS A CENTRE OF ITS OWN, HELD COINCIDENT: two circles about (10, 20), of
/// radius 5 and 8, stand on two centres and one Coincident ties them.
/// Every other shape started on a point standing there shares that point, as released (a line, the point tool, a
/// rectangle, a spline lay no point of their own there); a circle or an arc about a point another curve stands on has
/// a centre of its own held coincident, as a circle about a corner of a rectangle has.
#[test]
fn a_circle_drawn_about_the_centre_of_a_circle_is_held_coincident_with_it() {
    let mut driver = start("tie-centre-on-centre");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let centre = Point2 { x: 10.0, y: 20.0 };
    for radius in [5.0, 8.0] {
        let tool = driver.tool("sketch", code!("circle")).expect("the circle tool");
        let rim = Point2 { x: centre.x + radius, y: centre.y };
        driver
            .use_tool(&qymcad_harness::ToolUse::drawn(tool, vec![Aim::Sheet(centre), Aim::Sheet(rim)]))
            .expect("a circle");
    }
    let sketch = open_sketch(&mut driver);
    let (centres, ties) = driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch)?;
            let centres: Vec<Id<SketchPointRec>> = held
                .entities
                .iter()
                .filter_map(|e| match e.kind {
                    EntityKind::Circle { centre, .. } => Some(centre),
                    EntityKind::Line(_)
                    | EntityKind::Arc(_)
                    | EntityKind::Ellipse { .. }
                    | EntityKind::Spline { .. } => None,
                })
                .collect();
            let ties: Vec<String> = held
                .constraints
                .iter()
                .filter(|c| {
                    matches!(c.kind, ConstraintKind::Coincident { first, second }
                        | ConstraintKind::Concentric { first_centre: first, second_centre: second }
                        if centres.contains(&first) && centres.contains(&second))
                })
                .map(|c| format!("{:?}", c.kind).split([' ', '{']).next().unwrap_or_default().to_owned())
                .collect();
            Some((centres, ties))
        })
        .flatten()
        .expect("the program runs");
    driver.quit();
    assert_eq!(centres.len(), 2, "the circles drawn");
    assert_ne!(centres[0], centres[1], "each circle on a centre of its own");
    assert_eq!(ties, vec!["Coincident".to_owned()], "what holds the second centre on the first");
}

/// AN AXIS UNDER THE POINTER LIGHTS ALONG ITS LINE: the pointer resting on the Y axis of the sheet at (0.4, 25), clear
/// of the line along X, the axis 20 further at (0, 45) is painted otherwise than with the pointer away, as a curve under the pointer lights.
/// Reported behaviour: the axes did not light on hover.
#[test]
fn an_axis_under_the_pointer_lights_along_its_line() {
    let mut driver = start("axis-lit-on-hover");
    Fixture::LineInSketch.build(&mut driver).expect("a line in a sketch");
    driver.put_down().expect("nothing in hand");
    let far = driver.sheet_on_screen(Point2 { x: 15.0, y: 25.0 }).expect("the sketch open").expect("on screen");
    let on_axis = driver.sheet_on_screen(Point2 { x: 0.4, y: 25.0 }).expect("the sketch open").expect("on screen");
    let along = driver.sheet_on_screen(Point2 { x: 0.0, y: 45.0 }).expect("the sketch open").expect("on screen");
    let away = super::resting_at(&mut driver, far);
    let near = super::resting_at(&mut driver, on_axis);
    let changed = super::changed_near(&super::Shots { before: &away, after: &near }, along, 2.0);
    driver.quit();
    assert!(changed > 0, "the Y axis under the pointer is painted as at rest 20 along it");
}

/// THE EDGES OF THE BODY ARE PICKED, THEN PROJECTED BY APPLY: on the sketch seated on the top of the block, the near
/// edge (40) and the right edge (30) of the top clicked with the projection - nothing is laid yet; Enter lays the two
/// lines and puts the tool down; picked again and let go by Esc, nothing is laid. Reported behaviour: each edge was
/// projected at its click and Apply did not put the tool down; the person picks the edges, then applies.
#[test]
fn the_edges_of_the_body_are_picked_then_projected_by_apply() {
    let edges = [
        Aim::Edge(qymcad_math::Point3 { x: 20.0, y: 0.0, z: 10.0 }),
        Aim::Edge(qymcad_math::Point3 { x: 40.0, y: 15.0, z: 10.0 }),
    ];
    let mut driver = start("projection-by-apply");
    Fixture::SketchOnBlockTop.build(&mut driver).expect("a sketch on the top of the block");
    let before = line_ends(&mut driver).len();
    let tool = driver.tool("sketch", code!("project")).expect("the projection");
    let mut faults = Vec::new();
    driver.take(&tool).expect("taken");
    for edge in &edges {
        driver.click_aim(edge).expect("an edge clicked");
    }
    driver.settle().expect("settled");
    let picked = line_ends(&mut driver).len() - before;
    if picked != 0 {
        faults.push(format!("{picked} lines laid at the clicks, before Apply"));
    }
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let mut laid: Vec<f64> = line_ends(&mut driver).iter().skip(before).map(|[from, to]| from.distance(*to)).collect();
    laid.sort_by(f64::total_cmp);
    let two = laid.len() == 2 && (laid[0] - 30.0).abs() < 1e-6 && (laid[1] - 40.0).abs() < 1e-6;
    if !two || driver.tool_in_hand().is_some() {
        faults.push(format!("Enter laid {laid:?}, not 30 and 40, a tool in hand {}", driver.tool_in_hand().is_some()));
    }
    let after_apply = line_ends(&mut driver).len();
    driver.take(&tool).expect("taken again");
    for edge in &edges {
        driver.click_aim(edge).expect("an edge clicked");
    }
    while driver.tool_in_hand().is_some() {
        driver.escape().expect("Esc");
    }
    driver.settle().expect("settled");
    let left = line_ends(&mut driver).len() - after_apply;
    if left != 0 {
        faults.push(format!("Esc left {left} lines laid"));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The centre of the circle of `sketch` and the points tied to it by a Coincident.
struct CentreTies {
    centre: Option<Id<SketchPointRec>>,
    tied: Vec<Id<SketchPointRec>>,
}

/// The centre of the one circle of the open sketch and what is held coincident with it.
fn circle_centre(driver: &mut Driver) -> CentreTies {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch)?;
            let centre = held.entities.iter().find_map(|e| match e.kind {
                EntityKind::Circle { centre, .. } => Some(centre),
                EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => {
                    None
                }
            });
            let tied = held
                .constraints
                .iter()
                .filter_map(|c| {
                    let ConstraintKind::Coincident { first, second } = c.kind else { return None };
                    if Some(second) == centre {
                        Some(first)
                    } else if Some(first) == centre {
                        Some(second)
                    } else {
                        None
                    }
                })
                .collect();
            Some(CentreTies { centre, tied })
        })
        .flatten()
        .unwrap_or(CentreTies { centre: None, tied: Vec::new() })
}

/// A CIRCLE ABOUT A CORNER OF A RECTANGLE HAS A CENTRE OF ITS OWN, HELD COINCIDENT, AND MOVES: the rectangle 40 x 30
/// from the origin, a circle of 5 drawn about its corner (40, 30): its centre is a point of its own tied to the corner
/// by a Coincident, which is listed and can be let go; the move of the circle by 10 along X lands its centre at
/// (50, 30) and leaves the corner at (40, 30). Reported behaviour: the circle shared the corner, no tie was shown, and
/// it could be neither dragged by its centre nor moved.
#[test]
fn a_circle_about_a_corner_of_a_rectangle_has_its_own_centre_and_moves() {
    let mut driver = start("tie-circle-on-corner");
    Fixture::RectangleInSketch.build(&mut driver).expect("the rectangle");
    let corner = Point2 { x: 40.0, y: 30.0 };
    let tool = driver.tool("sketch", code!("circle")).expect("the circle tool");
    let rim = Point2 { x: 45.0, y: 30.0 };
    driver
        .use_tool(&qymcad_harness::ToolUse::drawn(tool, vec![Aim::Sheet(corner), Aim::Sheet(rim)]))
        .expect("a circle");
    let ties = circle_centre(&mut driver);
    let mover = driver.tool("sketch", code!("move")).expect("the move tool");
    driver.take(&mover).expect("taken");
    driver.click_aim(&Aim::OnCurve(Point2 { x: 40.0, y: 35.0 })).expect("the circle taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 40.0, y: 25.0 })).expect("the base point");
    driver.click_aim(&Aim::Sheet(Point2 { x: 50.0, y: 25.0 })).expect("the target");
    driver.settle().expect("settled");
    let sketch = open_sketch(&mut driver);
    let at = |driver: &Driver, point: Option<Id<SketchPointRec>>| {
        driver.harness().read(|read| point.and_then(|p| read.doc().sketch(sketch)?.point_at(p))).flatten()
    };
    let centre_at = at(&driver, ties.centre);
    let corner_at = at(&driver, ties.tied.first().copied());
    driver.quit();
    assert_eq!(ties.tied.len(), 1, "the centre is tied to one point: {:?}", ties.tied);
    assert!(
        centre_at.is_some_and(|p| p.distance(Point2 { x: 50.0, y: 30.0 }) < 1e-6)
            && corner_at.is_some_and(|p| p.distance(corner) < 1e-6),
        "the centre moved to {centre_at:?}, the corner stands at {corner_at:?}"
    );
}

/// AN ELLIPSE ABOUT A CORNER OF A RECTANGLE HAS A CENTRE OF ITS OWN, HELD COINCIDENT: the rectangle 40 x 30 from the
/// origin, an ellipse drawn about its corner (40, 30) by its centre, its major end and its minor end: its centre is a
/// point of its own tied to the corner by a Coincident, as a circle's is.
#[test]
fn an_ellipse_about_a_corner_of_a_rectangle_has_its_own_centre() {
    let mut driver = start("tie-ellipse-on-corner");
    Fixture::RectangleInSketch.build(&mut driver).expect("the rectangle");
    let corner = Point2 { x: 40.0, y: 30.0 };
    let ellipse = driver.tool("sketch", code!("ellipse")).expect("the ellipse tool");
    driver.take(&ellipse).expect("taken");
    for at in [corner, Point2 { x: 50.0, y: 30.0 }, Point2 { x: 40.0, y: 35.0 }] {
        driver.click_aim(&Aim::Sheet(at)).expect("a click of the ellipse");
    }
    driver.put_down().expect("put down");
    let sketch = open_sketch(&mut driver);
    let held = driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch)?;
            let centre = held.entities.iter().find_map(|e| match e.kind {
                EntityKind::Ellipse { frame, .. } => Some(frame.centre),
                EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Spline { .. } => {
                    None
                }
            })?;
            let corner_point = held.points.iter().find(|p| p.id != centre && p.at.distance(corner) < 1e-6)?.id;
            let tied = held.constraints.iter().any(|c| {
                matches!(c.kind, ConstraintKind::Coincident { first, second }
                    if (first == corner_point && second == centre) || (first == centre && second == corner_point))
            });
            Some(tied)
        })
        .flatten();
    driver.quit();
    assert_eq!(held, Some(true), "the centre of the ellipse is its own, held coincident with the corner");
}

/// The work of one move of the pointer with a circle begun on a line, `far` splines lying away from both.
fn circle_led(far: u32) -> WorkDone {
    let mut driver = start(&format!("ties-far-{far}"));
    Fixture::LineInSketch.build(&mut driver).expect("a line");
    let ends = line_ends(&mut driver).first().copied().expect("the ends of the line");
    for k in 0..far {
        let y = -20.0 - 2.0 * f64::from(k);
        spline(
            &mut driver,
            &[-30.0, -18.0, -6.0].map(|x| Point2 { x, y: if x > -20.0 && x < -10.0 { y - 1.5 } else { y } }),
        );
    }
    let circle = driver.tool("sketch", code!("circle")).expect("the circle tool");
    driver.take(&circle).expect("taken");
    let centre = ends[0].lerp(ends[1], 0.3);
    driver.click_aim(&Aim::Sheet(centre)).expect("the centre on the line");
    let to = driver.aim(&Aim::Sheet(centre + qymcad_math::Vec2 { x: 3.0, y: 7.0 })).expect("on screen");
    let led = counted(|| driver.move_to(to)).work;
    driver.quit();
    led
}

/// THE TIES SHOWN WHILE A CIRCLE IS DRAWN COST WHAT LIES NEAR IT: with eight splines away from it a move of the pointer
/// searches no more curves, poses no more points to the solver and walks no more of the sketch than with one. Reported
/// behaviour: every move of the pointer with a tool of drawing in hand took 80 ms in a drawing of 3 236 curves.
#[test]
fn the_ties_of_a_circle_being_drawn_cost_what_lies_near_it() {
    let few = circle_led(1);
    let many = circle_led(8);
    assert!(few.of(WorkKind::PointPosed) > 0, "GUARD: no tie was judged");
    let kinds = [WorkKind::CurveSearched, WorkKind::PointPosed, WorkKind::RecordWalked];
    let grown: Vec<String> = kinds
        .into_iter()
        .filter(|kind| many.of(*kind) > few.of(*kind))
        .map(|kind| format!("{kind:?}: {} with one spline away, {} with eight", few.of(kind), many.of(kind)))
        .collect();
    assert!(grown.is_empty(), "{grown:#?}");
}
