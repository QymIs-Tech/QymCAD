//! A LINE MADE HORIZONTAL OR VERTICAL TURNS ABOUT ITS MIDDLE AND KEEPS ITS LENGTH: a line standing at any slope past
//! the auto-constraints' reach, picked and given Horizontal or Vertical, lies along that direction with the length it
//! had - turned, not squashed onto its projection.
//!
//! Reported behaviour: the solve took the least movement of the points, bringing both ends to one height, and shrank a
//! line at 80 deg from 30 to 5 mm; a vertical line given Horizontal was refused as pulled into a point.
//!
//! A constraint pressed with what it ties selected is laid at once; pressed with nothing selected it waits and lays
//! itself on the clicks as soon as it has them.

use qymcad_curve2::Segment2;
use qymcad_harness::Fixture;
use qymcad_math::Point2;
use qymcad_tool::{Aim, Code, Lit, SwitchIs, SwitchKey, code};

use super::line_ends;
use crate::start;

/// The length of the line drawn.
const LENGTH: f64 = 30.0;

/// Where the line starts: clear of the fixture's line along y = 0.
const FROM: Point2 = Point2 { x: 30.0, y: 10.0 };

/// A constraint given a line drawn at a slope, deg from the X axis.
struct Row {
    command: Code,
    slope: f64,
}

#[test]
fn a_sloping_line_given_horizontal_or_vertical_keeps_its_length() {
    let mut faults = Vec::new();
    // every slope from shallow to steep in both quarters, past the reach of the auto-constraints (3.4 deg)
    let rows = [
        Row { command: code!("con-horizontal"), slope: 80.0 },
        Row { command: code!("con-horizontal"), slope: 30.0 },
        Row { command: code!("con-horizontal"), slope: 135.0 },
        Row { command: code!("con-vertical"), slope: 10.0 },
        Row { command: code!("con-vertical"), slope: 60.0 },
        Row { command: code!("con-vertical"), slope: 160.0 },
    ];
    for Row { command, slope } in rows {
        let mut driver = start("level-keeps-length");
        Fixture::LineInSketch.build(&mut driver).expect("a sketch");
        let turn = slope.to_radians();
        let to = Point2 { x: FROM.x + LENGTH * turn.cos(), y: FROM.y + LENGTH * turn.sin() };
        let line = driver.tool("sketch", code!("line")).expect("the line tool");
        driver.take(&line).expect("taken");
        // drawn where it is aimed, as no-ties lays it: with snapping on, the end at 80 deg landed on the node of the
        // grid (35, 40) and the line was drawn 30.414 long, and the end at 160 deg on the node (0, 20) of the Y axis,
        // tied to the axis, so Vertical had to carry the whole line onto the axis (its middle moved 15.9)
        let exact = SwitchIs { key: SwitchKey::of(code!("no-ties")), is: Lit::On };
        driver.set_switch(&exact).expect("no ties");
        driver.click_aim(&Aim::Sheet(FROM)).expect("the start");
        driver.click_aim(&Aim::Sheet(to)).expect("the end");
        driver.put_down().expect("put down");
        // the click lands on a pixel of the screen: the line drawn is measured, and the turn keeps what was drawn
        let Some([a0, b0]) = line_ends(&mut driver).get(1).copied() else {
            panic!("GUARD: the line at {slope} deg is drawn");
        };
        let drawn = a0.distance(b0);
        assert!((drawn - LENGTH).abs() <= 1e-3, "GUARD: the line at {slope} deg is drawn {LENGTH} long, found {drawn}");
        let middle = Point2 { x: f64::midpoint(a0.x, b0.x), y: f64::midpoint(a0.y, b0.y) };
        driver.select(&[Aim::Sheet(middle)]).expect("the line picked");
        driver.run_named("sketch", command.clone()).expect("the constraint");
        if driver.tool_in_hand().is_some() {
            driver.enter().expect("Enter");
            driver.put_down().expect("put down");
        }
        let ends = line_ends(&mut driver);
        // the fixture's line first, the line drawn second
        let Some([a, b]) = ends.get(1).copied() else {
            faults.push(format!("{command} at {slope} deg: the line is gone, lines {ends:?}"));
            driver.quit();
            continue;
        };
        let level = if command == code!("con-horizontal") { (a.y - b.y).abs() } else { (a.x - b.x).abs() };
        let length = a.distance(b);
        let kept_middle = Point2 { x: f64::midpoint(a.x, b.x), y: f64::midpoint(a.y, b.y) }.distance(middle);
        if level > 1e-6 || (length - drawn).abs() > 1e-6 || kept_middle > 1e-6 {
            faults.push(format!(
                "{command} at {slope} deg: the line {a:?}-{b:?} is {length:.3} long, its middle moved {kept_middle:.3}"
            ));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "a line given a direction did not keep its length:\n{}", faults.join("\n"));
}

/// Two points standing alone, at (10, 20) and (30, 20), each laid by the point tool.
fn two_points(name: &str) -> qymcad_harness::Driver {
    let mut driver = start(name);
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", code!("point")).expect("the point tool");
    driver.take(&tool).expect("taken");
    for at in [Point2 { x: 10.0, y: 20.0 }, Point2 { x: 30.0, y: 20.0 }] {
        driver.click_aim(&Aim::Sheet(at)).expect("a point put");
    }
    driver.put_down().expect("put down");
    driver
}

/// How many constraints the open sketch holds, and the steps undo reaches.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Held {
    /// The constraints of the open sketch.
    pub(super) constraints: usize,
    /// The steps undo reaches.
    pub(super) steps: usize,
}

/// The constraints of the open sketch counted, and the steps of undo.
pub(super) fn held(driver: &mut qymcad_harness::Driver) -> Held {
    let sketch = super::open_sketch(driver);
    driver
        .harness()
        .read(|read| read.doc().sketch(sketch).map_or(0, |held| held.constraints.len()))
        .map(|constraints| Held { constraints, steps: crate::undo_steps(driver) })
        .expect("the program runs")
}

/// A CONSTRAINT WITH WHAT IT TIES SELECTED IS LAID AT ONCE, ONE WITHOUT WAITS AND TAKES THE CLICKS: two points standing
/// apart, both selected and Coincident pressed - one constraint, one step, nothing left in hand; Coincident pressed
/// with nothing selected waits, and two plain clicks on the points (no Shift) lay it as soon as it has them.
/// Coverage of outcomes equal to the released ones.
#[test]
fn a_constraint_is_laid_at_once_on_what_is_selected_or_on_the_clicks_it_waits_for() {
    let points = [Aim::Sheet(Point2 { x: 10.0, y: 20.0 }), Aim::Sheet(Point2 { x: 30.0, y: 20.0 })];
    let mut faults = Vec::new();
    for selected in [true, false] {
        let mut driver = two_points("constraint-at-once");
        let before = held(&mut driver);
        if selected {
            driver.select(&points).expect("both points selected");
        }
        driver.run_named("sketch", code!("con-coincident")).expect("Coincident");
        if !selected {
            for aim in &points {
                driver.click_aim(aim).expect("a point clicked");
            }
        }
        driver.settle().expect("settled");
        let after = held(&mut driver);
        let in_hand = driver.tool_in_hand().is_some();
        driver.quit();
        let laid = Held { constraints: before.constraints + 1, steps: before.steps + 1 };
        if after != laid || (selected && in_hand) {
            let how = if selected { "selected" } else { "clicked" };
            faults.push(format!("{how}: {before:?} became {after:?}, the tool in hand: {in_hand}"));
        }
    }
    assert!(faults.is_empty(), "a constraint laid:\n{}", faults.join("\n"));
}

/// Words said on the status line, in their tone.
#[derive(Debug, PartialEq)]
struct Said {
    tone: qymcad_phrase::Tone,
    words: String,
}

/// A CONSTRAINT HELD ALREADY IS SAID IN WORDS OF INFORMATION AND THE SELECTION LET GO: the line of the fixture selected
/// and Horizontal pressed - the constraint laid, the selection let go; selected again and Horizontal pressed again -
/// nothing laid, no step, "The constraint already holds - nothing is added" said in the tone of information, the
/// selection let go and nothing in hand.
#[test]
fn a_constraint_held_already_is_said_in_information_and_the_selection_let_go() {
    let mut driver = start("constraint-held-already");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let line = [Aim::Sheet(Point2 { x: 10.0, y: 0.0 })];
    let selected = |driver: &qymcad_harness::Driver| {
        driver.harness().read(|read| read.selection().items().len()).expect("the program runs")
    };
    driver.select(&line).expect("the line selected");
    driver.run_named("sketch", code!("con-horizontal")).expect("Horizontal");
    driver.settle().expect("settled");
    let after_laid = selected(&driver);
    driver.select(&line).expect("the line selected again");
    let before = held(&mut driver);
    let said_before = driver.harness().told_count();
    driver.run_named("sketch", code!("con-horizontal")).expect("Horizontal again");
    driver.settle().expect("settled");
    let after = held(&mut driver);
    let told: Vec<Said> = driver
        .harness()
        .told_since(said_before)
        .iter()
        .map(|told| Said { tone: told.tone, words: told.words.clone() })
        .collect();
    let after_held = selected(&driver);
    let in_hand = driver.tool_in_hand();
    driver.quit();
    let already = Said {
        tone: qymcad_phrase::Tone::Info,
        words: "The constraint already holds \u{2014} nothing is added".to_owned(),
    };
    let mut faults = Vec::new();
    if after_laid != 0 {
        faults.push(format!("the constraint laid left {after_laid} things selected"));
    }
    if after != before {
        faults.push(format!("pressed again it changed {before:?} to {after:?}"));
    }
    if told != vec![already] {
        faults.push(format!("pressed again it said {told:?}"));
    }
    if after_held != 0 || in_hand.is_some() {
        faults.push(format!("pressed again it left {after_held} selected, {in_hand:?} in hand"));
    }
    assert!(faults.is_empty(), "a constraint held already:\n{}", faults.join("\n"));
}

/// A line drawn exactly from `from` to `to` (no ties), the tool put down.
fn exact_line(driver: &mut qymcad_harness::Driver, line: Segment2) {
    let Segment2 { from, to } = line;
    let line = driver.tool("sketch", code!("line")).expect("the line tool");
    driver.take(&line).expect("taken");
    driver.set_switch(&SwitchIs { key: SwitchKey::of(code!("no-ties")), is: Lit::On }).expect("no ties");
    driver.click_aim(&Aim::Sheet(from)).expect("the start");
    driver.click_aim(&Aim::Sheet(to)).expect("the end");
    driver.put_down().expect("put down");
}

/// VERTICAL GOES ON EVERY LINE SELECTED: three lines leaning 10, 20 and 30 deg off upright, selected together and given
/// Vertical, stand upright each, every one its length kept. Coverage of an equal outcome.
#[test]
fn vertical_goes_on_every_line_selected() {
    let mut driver = start("vertical-on-every-line");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let mut middles = Vec::new();
    for (k, lean) in [10.0_f64, 20.0, 30.0].into_iter().enumerate() {
        let x = 30.0 + 20.0 * f64::from(u32::try_from(k).unwrap_or(0));
        let from = Point2 { x, y: 10.0 };
        let to = Point2 { x: x + LENGTH * lean.to_radians().sin(), y: 10.0 + LENGTH * lean.to_radians().cos() };
        exact_line(&mut driver, Segment2 { from, to });
        middles.push(Aim::Sheet(Point2 { x: f64::midpoint(from.x, to.x), y: f64::midpoint(from.y, to.y) }));
    }
    let drawn: Vec<f64> = line_ends(&mut driver).iter().skip(1).map(|[a, b]| a.distance(*b)).collect();
    driver.select(&middles).expect("the three lines selected");
    driver.run_named("sketch", code!("con-vertical")).expect("Vertical");
    driver.settle().expect("settled");
    let ends = line_ends(&mut driver);
    driver.quit();
    let mut faults = Vec::new();
    for (k, [a, b]) in ends.iter().skip(1).enumerate() {
        let length = a.distance(*b);
        if (a.x - b.x).abs() > 1e-6 || drawn.get(k).is_none_or(|d| (d - length).abs() > 1e-6) {
            faults.push(format!("line {k}: {a:?}-{b:?}, {length:.3} long, drawn {:?}", drawn.get(k)));
        }
    }
    assert_eq!(ends.len(), 4, "the lines of the sketch: {ends:?}");
    assert!(faults.is_empty(), "Vertical on three lines:\n{}", faults.join("\n"));
}

/// The kinds of the constraints of the open sketch, by name.
fn kinds(driver: &mut qymcad_harness::Driver) -> Vec<String> {
    let sketch = super::open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            read.doc().sketch(sketch).map_or_else(Vec::new, |held| {
                held.constraints
                    .iter()
                    .map(|c| format!("{:?}", c.kind).split([' ', '{', '(']).next().unwrap_or("").to_owned())
                    .collect()
            })
        })
        .expect("the program runs")
}

/// When the line and the point are picked: with Coincident in hand, or selected before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Picks {
    /// Coincident taken with nothing selected, then the clicks.
    InHand,
    /// The clicks with nothing in hand (the second with Shift), then Coincident.
    Before,
}

/// A LINE CLICKED AT ITS MIDDLE TIES A POINT TO ITS MIDDLE: a line from (30, 10) to (50, 10) clicked at its middle and
/// a lone point at (40, 30) clicked make a midpoint constraint, the point standing at the middle of the line, with
/// Coincident taken first (coverage of an equal outcome), or the two selected before it.
#[test]
fn a_line_picked_at_its_middle_ties_a_point_to_its_middle() {
    let faults: Vec<String> = [Picks::InHand, Picks::Before].into_iter().filter_map(tied_to_the_middle).collect();
    assert!(faults.is_empty(), "a line picked at its middle and a point, Coincident:\n{}", faults.join("\n"));
}

/// The middle of a line and a point picked `how`, Coincident laid; what went wrong, when anything did.
fn tied_to_the_middle(how: Picks) -> Option<String> {
    let mut driver = start("coincident-to-a-middle");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    exact_line(&mut driver, Segment2 { from: Point2 { x: 30.0, y: 10.0 }, to: Point2 { x: 50.0, y: 10.0 } });
    let tool = driver.tool("sketch", code!("point")).expect("the point tool");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 40.0, y: 30.0 })).expect("a point put");
    driver.put_down().expect("put down");
    let before = kinds(&mut driver);
    let clicks = [Aim::Sheet(Point2 { x: 40.0, y: 10.0 }), Aim::Sheet(Point2 { x: 40.0, y: 30.0 })];
    match how {
        Picks::InHand => {
            driver.run_named("sketch", code!("con-coincident")).expect("Coincident");
            for aim in &clicks {
                driver.click_aim(aim).expect("the middle, then the point clicked");
            }
        }
        Picks::Before => {
            driver.select(&clicks).expect("the middle, then the point selected");
            driver.run_named("sketch", code!("con-coincident")).expect("Coincident");
        }
    }
    driver.settle().expect("settled");
    let after = kinds(&mut driver);
    let sketch = super::open_sketch(&mut driver);
    let lone = driver
        .harness()
        .read(|read| {
            read.doc()
                .sketch(sketch)
                .and_then(|held| held.points.iter().map(|p| p.at).find(|at| (at.x - 40.0).abs() < 1e-6))
        })
        .expect("the program runs");
    let ends = line_ends(&mut driver);
    driver.quit();
    let added: Vec<&String> = after.iter().skip(before.len()).collect();
    let middle = ends.get(1).map(|[a, b]| Point2 { x: f64::midpoint(a.x, b.x), y: f64::midpoint(a.y, b.y) });
    let on_middle = matches!((lone, middle), (Some(at), Some(mid)) if at.distance(mid) < 1e-6);
    let tied = added.iter().any(|kind| kind.as_str() == "Midpoint") && on_middle;
    (!tied).then(|| format!("{how:?}: added {added:?}, the point at {lone:?}, the middle of the line {middle:?}"))
}

/// A SELECTION THAT DOES NOT MAKE THE CONSTRAINT IS LET GO AND SAID, ONCE: the two bottom corners of the rectangle
/// selected and Parallel pressed - "What is picked does not take this constraint - Parallel (lines, or the axis of an
/// ellipse). Pick what it ties" said in the tone of refusal, the tool in hand waiting with nothing picked; a click on a side after it is not
/// said again, and the points are not stuck in the picks. Red before: nothing said.
#[test]
fn a_selection_that_does_not_make_the_constraint_is_let_go_and_said_once() {
    let mut driver = start("constraint-not-for-pick");
    Fixture::RectangleInSketch.build(&mut driver).expect("a rectangle");
    driver
        .select(&[Aim::Sheet(Point2 { x: 0.0, y: 0.0 }), Aim::Sheet(Point2 { x: 40.0, y: 0.0 })])
        .expect("two corners selected");
    let before = driver.harness().told_count();
    driver.run_named("sketch", code!("con-parallel")).expect("Parallel");
    driver.settle().expect("settled");
    let in_hand = driver.tool_in_hand().is_some();
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 0.0 })).expect("the bottom side clicked");
    driver.settle().expect("settled");
    let told: Vec<Said> = driver
        .harness()
        .told_since(before)
        .iter()
        .map(|told| Said { tone: told.tone, words: told.words.clone() })
        .collect();
    driver.quit();
    let refused = Said {
        tone: qymcad_phrase::Tone::Refusal,
        words: "What is picked does not take this constraint \u{2014} Parallel (lines, or the axis of an ellipse). Pick what it ties"
            .to_owned(),
    };
    assert!(in_hand, "Parallel pressed over two points put the tool down");
    assert_eq!(told, vec![refused], "Parallel pressed over two points, then a side clicked");
}

/// The circles of a sketch and the dimensions that hold their sizes.
#[derive(Debug, PartialEq)]
struct Sizes {
    /// The radius of every circle, to the thousandth, in the order drawn.
    radii: Vec<f64>,
    /// Whether each size dimension drives, in the order laid.
    modes: Vec<qymcad_doc::DimMode>,
}

/// A circle about `centre` of the diameter typed in its box, the tool put down.
pub(super) fn sized_circle(driver: &mut qymcad_harness::Driver, centre: Point2, diameter: f64) {
    let tool = driver.tool("sketch", code!("circle")).expect("the circle tool");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(centre)).expect("the centre");
    driver.click_aim(&Aim::Sheet(Point2 { x: centre.x + 5.0, y: centre.y })).expect("the rim");
    driver.type_field(&qymcad_tool::FieldKey::of(code!("diameter")), &format!("{diameter}")).expect("typed");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
}

/// TWO CIRCLES SIZED EACH MADE EQUAL: THE SECOND SIZE FOLLOWS THE FIRST: circles of 20 and 12 typed, both selected and
/// Equal pressed - the size of the second is a reference showing 20, the first still drives 20. Coverage of
/// an equal outcome.
#[test]
fn two_circles_sized_each_made_equal_keep_the_first_size_driving() {
    let mut driver = start("equal-sized-circles");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    sized_circle(&mut driver, Point2 { x: 0.0, y: 30.0 }, 20.0);
    sized_circle(&mut driver, Point2 { x: 40.0, y: 30.0 }, 12.0);
    driver
        .select(&[Aim::Sheet(Point2 { x: 0.0, y: 40.0 }), Aim::Sheet(Point2 { x: 40.0, y: 36.0 })])
        .expect("both rims selected at their tops");
    let picked = driver.harness().read(|read| read.selection().items().len()).expect("the program runs");
    assert_eq!(picked, 2, "GUARD: both circles selected");
    driver.run_named("sketch", code!("con-equal")).expect("Equal");
    driver.settle().expect("settled");
    let sketch = super::open_sketch(&mut driver);
    let sizes = driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch)?;
            let radii = held
                .entities
                .iter()
                .filter_map(|entity| {
                    let qymcad_doc::EntityKind::Circle { radius, .. } = entity.kind else { return None };
                    Some((radius.mm * 1000.0).round() / 1000.0)
                })
                .collect();
            let modes = held
                .constraints
                .iter()
                .filter(|constraint| matches!(constraint.kind, qymcad_doc::ConstraintKind::Diameter { .. }))
                .filter_map(|constraint| constraint.dimension().map(|dimension| dimension.mode))
                .collect();
            Some(Sizes { radii, modes })
        })
        .expect("the program runs");
    driver.quit();
    let want =
        Sizes { radii: vec![10.0, 10.0], modes: vec![qymcad_doc::DimMode::Driving, qymcad_doc::DimMode::Driven] };
    assert_eq!(sizes, Some(want), "the circles of 20 and 12 made equal");
}

/// A POINT MADE LEVEL WITH THE MIDDLE OF A LINE: a line from (40, 10) to (80, 30) tied to nothing and a lone point at
/// (30, 40), the line selected at its middle (60, 20) and the point with Shift, Horizontal pressed - a point is laid at
/// the middle, held there, and the lone point lies level with it; the line keeps its slope.
/// Red before: the line was turned level and the point left where it was.
#[test]
fn a_point_made_level_with_the_middle_of_a_line_picked_at_its_middle() {
    let mut driver = start("level-with-a-middle");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    exact_line(&mut driver, Segment2 { from: Point2 { x: 40.0, y: 10.0 }, to: Point2 { x: 80.0, y: 30.0 } });
    let tool = driver.tool("sketch", code!("point")).expect("the point tool");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 30.0, y: 40.0 })).expect("a point put");
    driver.put_down().expect("put down");
    let before = kinds(&mut driver);
    driver
        .select(&[Aim::Sheet(Point2 { x: 60.0, y: 20.0 }), Aim::Sheet(Point2 { x: 30.0, y: 40.0 })])
        .expect("the middle, then the point selected");
    driver.run_named("sketch", code!("con-horizontal")).expect("Horizontal");
    driver.settle().expect("settled");
    let after = kinds(&mut driver);
    let ends = line_ends(&mut driver);
    let sketch = super::open_sketch(&mut driver);
    let lone = driver
        .harness()
        .read(|read| read.doc().sketch(sketch).and_then(|held| held.lone_points().map(|p| p.at).find(|at| at.x < 35.0)))
        .expect("the program runs");
    driver.quit();
    let added: Vec<&String> = after.iter().skip(before.len()).collect();
    let sloping = ends.iter().find(|[a, b]| a.x > 35.0 || b.x > 35.0).copied();
    let middle = sloping.map(|[a, b]| a.lerp(b, 0.5));
    let rise = sloping.map(|[a, b]| (b.y - a.y).abs());
    let level = matches!((lone, middle), (Some(at), Some(mid)) if (at.y - mid.y).abs() < 1e-6);
    assert!(
        level && rise.is_some_and(|rise| rise > 1.0) && added.iter().any(|k| k.as_str() == "Midpoint"),
        "added {added:?}, the point at {lone:?}, the middle {middle:?}, the line rises {rise:?}"
    );
}

/// A LINE PICKED AT ITS MIDDLE IS CARRIED ONTO THE CIRCLE BY ITS MIDDLE: the circle of radius 10 about the origin and a
/// line from (20, 20) to (40, 20) tied to nothing, the line selected at its middle (30, 20) and the circle with Shift,
/// Tangent pressed - the line touches the circle at its middle: the middle stands on the circle and the line lies a
/// radius from the centre, the circle sized by nothing.
/// Red before: the line was taken whole and an end held on the circle (its middle 23.3 from the
/// centre, the radius 10.04).
#[test]
fn a_line_picked_at_its_middle_is_made_tangent_by_its_middle() {
    let mut driver = start("tangent-by-a-middle");
    Fixture::CircleInSketch.build(&mut driver).expect("a circle");
    exact_line(&mut driver, Segment2 { from: Point2 { x: 20.0, y: 20.0 }, to: Point2 { x: 40.0, y: 20.0 } });
    driver
        .select(&[Aim::Sheet(Point2 { x: 30.0, y: 20.0 }), Aim::Sheet(Point2 { x: 0.0, y: 10.0 })])
        .expect("the middle of the line, then the circle selected");
    driver.run_named("sketch", code!("con-tangent")).expect("Tangent");
    driver.settle().expect("settled");
    let ends = line_ends(&mut driver);
    let sketch = super::open_sketch(&mut driver);
    let radius = driver
        .harness()
        .read(|read| {
            read.doc().sketch(sketch).and_then(|held| {
                held.entities.iter().find_map(|e| match e.kind {
                    qymcad_doc::EntityKind::Circle { radius, .. } => Some(radius.mm),
                    qymcad_doc::EntityKind::Line(_)
                    | qymcad_doc::EntityKind::Arc(_)
                    | qymcad_doc::EntityKind::Ellipse { .. }
                    | qymcad_doc::EntityKind::Spline { .. } => None,
                })
            })
        })
        .expect("the program runs")
        .expect("the circle");
    driver.quit();
    let Some([a, b]) = ends.first().copied() else { panic!("no line after Tangent") };
    let middle = a.lerp(b, 0.5);
    let run = b - a;
    let off = (run.x * a.y - run.y * a.x).abs() / run.length();
    assert!(
        (middle.distance(Point2::ORIGIN) - radius).abs() < 1e-6 && (off - radius).abs() < 1e-6,
        "the line from {a:?} to {b:?}: its middle {:.4} from the centre, the line {off:.4} from it, the radius {radius:.4}",
        middle.distance(Point2::ORIGIN)
    );
}

/// THE MIDDLE OF A LINE PUT ON ANOTHER LINE: a line from (30, 10) to (50, 10) clicked at its middle and the line of
/// the sketch along X clicked off its middle, Coincident laid, make a point held at the middle on the line along X,
/// the middle of the first line standing on y = 0; with Coincident taken first, or the two selected before it.
/// Reported behaviour: the middle of a line could not be picked and put on a line.
#[test]
fn the_middle_of_a_line_is_put_on_another_line() {
    let mut faults = Vec::new();
    for how in [Picks::InHand, Picks::Before] {
        let mut driver = start("middle-on-a-line");
        Fixture::LineInSketch.build(&mut driver).expect("a sketch");
        exact_line(&mut driver, Segment2 { from: Point2 { x: 30.0, y: 10.0 }, to: Point2 { x: 50.0, y: 10.0 } });
        let before = kinds(&mut driver);
        let clicks = [Aim::Sheet(Point2 { x: 40.0, y: 10.0 }), Aim::Sheet(Point2 { x: 12.0, y: 0.0 })];
        match how {
            Picks::InHand => {
                driver.run_named("sketch", code!("con-coincident")).expect("Coincident");
                for aim in &clicks {
                    driver.click_aim(aim).expect("the middle, then the line clicked");
                }
            }
            Picks::Before => {
                driver.select(&clicks).expect("the middle, then the line selected");
                driver.run_named("sketch", code!("con-coincident")).expect("Coincident");
            }
        }
        driver.settle().expect("settled");
        let after = kinds(&mut driver);
        let ends = line_ends(&mut driver);
        driver.quit();
        let added: Vec<&String> = after.iter().skip(before.len()).collect();
        let middle = ends.get(1).map(|[a, b]| f64::midpoint(a.y, b.y));
        let laid = ["Midpoint", "PointOnLine"].iter().all(|kind| added.iter().any(|k| k.as_str() == *kind));
        if !laid || middle.is_none_or(|y| y.abs() > 1e-6) {
            faults.push(format!("{how:?}: added {added:?}, the middle of the line at y = {middle:?}"));
        }
    }
    assert!(faults.is_empty(), "the middle of a line put on a line:\n{}", faults.join("\n"));
}

/// FIX ON THE MIDDLE OF A LINE PINS THE MIDDLE, NOT THE LINE: a line from (30, 10) to (50, 10) clicked at its middle
/// with Fix in hand lays one fixed point held at the middle, and both ends of the line stay free. Reported behaviour:
/// Fix on the middle of a line fixed both its ends.
#[test]
fn fix_on_the_middle_of_a_line_pins_the_middle_not_the_line() {
    let mut driver = start("fix-middle");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    exact_line(&mut driver, Segment2 { from: Point2 { x: 30.0, y: 10.0 }, to: Point2 { x: 50.0, y: 10.0 } });
    let before = kinds(&mut driver);
    driver.run_named("sketch", code!("con-fix")).expect("Fix");
    driver.click_aim(&Aim::Sheet(Point2 { x: 40.0, y: 10.0 })).expect("the middle clicked");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let after = kinds(&mut driver);
    driver.quit();
    let added: Vec<&String> = after.iter().skip(before.len()).collect();
    let fixed = added.iter().filter(|k| k.as_str() == "Fixed").count();
    let middle = added.iter().any(|k| k.as_str() == "Midpoint");
    assert!(fixed == 1 && middle, "Fix on the middle added {added:?}, not one Fixed and a Midpoint");
}

/// A CIRCLE OF THE SKETCH IS DRAWN SMOOTH AT ANY ZOOM: the circle of radius 10 about the origin, the view zoomed by
/// the wheel to more than 150 px/mm at the point of it at 5.625 deg - halfway between two corners of the polygon of 32
/// pieces `tol::SAG_MAX` lays it with, where that polygon passes 0.048 mm (7 px) inside the circle - the
/// window paints the circle there itself: the picture with the circle differs from the picture after Ctrl+Z took it
/// and the size of its radius away, within 2 px of that point. Reported behaviour: a circle of the sketch was a broken line of chords, in the
/// sketch and in the 3D view, plain to see when zoomed.
#[test]
fn a_circle_of_the_sketch_is_drawn_smooth_at_any_zoom() {
    let mut driver = start("circle-drawn-smooth");
    Fixture::CircleInSketch.build(&mut driver).expect("a circle of radius 10");
    driver.put_down().expect("nothing in hand");
    let angle = 5.625_f64.to_radians();
    let on_circle = Point2 { x: 10.0 * angle.cos(), y: 10.0 * angle.sin() };
    let scale = |driver: &mut qymcad_harness::Driver| driver.view().expect("the view").camera.scale.px_per_mm;
    for _ in 0..40 {
        if scale(&mut driver) > 150.0 {
            break;
        }
        let at = driver.aim(&Aim::Sheet(on_circle)).expect("the point on screen");
        driver.wheel(at, 3.0).expect("zoomed in");
        driver.settle().expect("settled");
    }
    let zoomed = scale(&mut driver);
    assert!(zoomed > 150.0, "GUARD: the view zoomed to {zoomed} px/mm");
    let look = crate::look(&mut driver);
    let screen = look.camera.project(qymcad_math::Point3::at(on_circle, 0.0)).screen;
    let at = qymcad_ui::pos_of(screen);
    let drawn = driver.picture(look.size).expect("the view drawn");
    // the circle and the size of its radius are taken back step by step until no curve stands
    let curves = |driver: &mut qymcad_harness::Driver| {
        let sketch = super::open_sketch(driver);
        driver.harness().read(|read| read.doc().sketch(sketch).map_or(0, |s| s.entities.len())).unwrap_or_default()
    };
    for _ in 0..4 {
        if curves(&mut driver) == 0 {
            break;
        }
        driver.undo().expect("Ctrl+Z");
        driver.settle().expect("settled");
    }
    assert_eq!(curves(&mut driver), 0, "GUARD: Ctrl+Z took the circle away");
    let gone = driver.picture(look.size).expect("the view drawn");
    driver.quit();
    let changed = super::changed_near(&super::Shots { before: &gone, after: &drawn }, at, 2.0);
    assert!(changed > 0, "at {zoomed} px/mm nothing of the circle is drawn within 2 px of where it passes");
}

/// A LINE PICKED AT ITS MIDDLE SHOWS A RING THERE, AND ITS MIDDLE UNDER THE POINTER A TRIANGLE, as the released view
/// marked a middle: a line from (30, 10) to (50, 10) - the pointer resting at its middle paints the window around it
/// (the triangle of a middle reaches 5 px across, where the dot of any other place stopped at 4.5); the line clicked
/// at its middle paints the view 6 px above and below the middle (the ring), and clicked at (35, 10) does not.
/// Reported behaviour: the middle of a line under the pointer showed the dot of any place, and a line picked at its
/// middle lit only the line.
#[test]
fn a_line_picked_at_its_middle_shows_a_ring_there_and_its_middle_under_the_pointer_a_triangle() {
    let mut faults = Vec::new();
    let middle = Point2 { x: 40.0, y: 10.0 };
    let ring_near = |driver: &mut qymcad_harness::Driver, clicked: Point2| {
        driver.click_aim(&Aim::Sheet(Point2 { x: 40.0, y: 40.0 })).expect("a click on nothing");
        driver.settle().expect("settled");
        let look = crate::look(driver);
        let bare = driver.picture(look.size).expect("the view drawn");
        driver.click_aim(&Aim::Sheet(clicked)).expect("the line clicked");
        driver.settle().expect("settled");
        let picked = driver.picture(look.size).expect("the view drawn");
        let at = look.camera.project(qymcad_math::Point3::at(middle, 0.0)).screen;
        let shots = super::Shots { before: &bare, after: &picked };
        let off = |dy: f64| qymcad_ui::pos_of(qymcad_view::ScreenPoint { x: at.x, y: at.y + dy });
        let above = super::changed_near(&shots, off(-6.0), 1.0);
        let below = super::changed_near(&shots, off(6.0), 1.0);
        above > 0 && below > 0
    };
    let mut driver = start("middle-picked");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    exact_line(
        &mut driver,
        Segment2 { from: Point2 { x: 30.0, y: 10.0 }, to: middle + qymcad_math::Vec2 { x: 10.0, y: 0.0 } },
    );
    let away = driver.aim(&Aim::Sheet(Point2 { x: 40.0, y: 40.0 })).expect("on screen");
    let far = super::resting_at(&mut driver, away);
    let at = driver.aim(&Aim::Sheet(middle)).expect("on screen");
    let near = super::resting_at(&mut driver, at);
    let shots = super::Shots { before: &far, after: &near };
    let corners = [egui::pos2(at.x - 5.0, at.y + 3.0), egui::pos2(at.x + 5.0, at.y + 3.0)];
    let hovered = corners.iter().all(|corner| super::changed_near(&shots, *corner, 0.6) > 0);
    if !hovered {
        faults.push("the middle under the pointer shows no triangle".to_owned());
    }
    if !ring_near(&mut driver, middle) {
        faults.push("the line picked at its middle shows no ring there".to_owned());
    }
    if ring_near(&mut driver, Point2 { x: 35.0, y: 10.0 }) {
        faults.push("the line picked off its middle shows the ring of a middle".to_owned());
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE MIDDLE OF A LINE LIGHTS UNDER A CENTRE DRAGGED TO IT: a line from (30, 10) to (50, 10) and a circle of 3 about
/// (40, 25); the centre of the circle taken by a press and dragged, held at (40, 18) and then on the middle (40, 10) -
/// held there the triangle of the middle shows under it, as it shows under a tool, so the centre can be put back on
/// the middle.
/// Reported behaviour: dragging a circle, the triangle of the middle of a line did not light.
#[test]
fn the_middle_of_a_line_lights_under_a_centre_dragged_to_it() {
    let mut driver = start("middle-lit-in-a-drag");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    exact_line(&mut driver, Segment2 { from: Point2 { x: 30.0, y: 10.0 }, to: Point2 { x: 50.0, y: 10.0 } });
    let circle = driver.tool("sketch", code!("circle")).expect("the circle tool");
    let centre = Point2 { x: 40.0, y: 25.0 };
    let rim = Point2 { x: 43.0, y: 25.0 };
    driver
        .use_tool(&qymcad_harness::ToolUse::drawn(circle, vec![Aim::Sheet(centre), Aim::Sheet(rim)]))
        .expect("a circle");
    let middle = Point2 { x: 40.0, y: 10.0 };
    let drag = driver.tool("sketch", code!("drag")).expect("the drag");
    driver
        .grab(&drag, qymcad_tool::GrabBy::Drag, &Aim::Sheet(centre), Some(&Aim::Sheet(middle)))
        .expect("the centre taken by a press");
    driver.lead_to(&Aim::Sheet(Point2 { x: 40.0, y: 18.0 })).expect("held above the middle");
    let above = driver.harness().window_picture().expect("a picture of the window").picture;
    driver.lead_to(&Aim::Sheet(middle)).expect("held on the middle");
    let on = driver.harness().window_picture().expect("a picture of the window").picture;
    let at = driver.aim(&Aim::Sheet(middle)).expect("on screen");
    driver.let_go_held().expect("let go");
    driver.quit();
    // the corners of the triangle under the middle, clear of the centre's dot and of the line
    let shots = super::Shots { before: &above, after: &on };
    let corners = [egui::pos2(at.x - 5.0, at.y + 3.0), egui::pos2(at.x + 5.0, at.y + 3.0)];
    let lit = corners.iter().all(|corner| super::changed_near(&shots, *corner, 0.6) > 0);
    assert!(lit, "the triangle of the middle shows under the centre held there");
}

/// What a row of the constraints partly selected starts from.
#[derive(Clone, Copy)]
enum Start {
    /// Two points standing alone ([`two_points`]).
    TwoPoints,
    /// Two lines from the origin ([`Fixture::TwoLinesInSketch`]).
    TwoLines,
}

/// A constraint whose first part is selected before its button, and the rest of what it ties clicked after.
struct Partly {
    start: Start,
    command: Code,
    selected: Aim,
    clicked: Aim,
}

/// A CONSTRAINT TAKES WHAT WAS SELECTED BEFORE ITS BUTTON AND WAITS FOR THE REST: one point of two selected and
/// Coincident pressed, one line of two selected and Parallel pressed - the tool in hand keeps what was selected, and
/// one click on the other lays the constraint: one constraint, one step. Reported behaviour: what was selected first
/// was let go, and the constraint was laid only on the two picked after the button.
#[test]
fn a_constraint_takes_what_was_selected_before_its_button_and_waits_for_the_rest() {
    let rows = [
        Partly {
            start: Start::TwoPoints,
            command: code!("con-coincident"),
            selected: Aim::Sheet(Point2 { x: 10.0, y: 20.0 }),
            clicked: Aim::Sheet(Point2 { x: 30.0, y: 20.0 }),
        },
        Partly {
            start: Start::TwoLines,
            command: code!("con-parallel"),
            selected: Aim::Sheet(Point2 { x: 20.0, y: 0.0 }),
            clicked: Aim::Sheet(Point2 { x: 8.0, y: 8.0 }),
        },
    ];
    let mut faults = Vec::new();
    for Partly { start: from, command, selected, clicked } in rows {
        let mut driver = match from {
            Start::TwoPoints => two_points("constraint-partly-selected"),
            Start::TwoLines => {
                let mut driver = start("constraint-partly-selected");
                Fixture::TwoLinesInSketch.build(&mut driver).expect("two lines");
                driver
            }
        };
        let before = held(&mut driver);
        driver.select(&[selected]).expect("one selected");
        driver.run_named("sketch", command.clone()).expect("the constraint");
        driver.click_aim(&clicked).expect("the other clicked");
        driver.settle().expect("settled");
        let after = held(&mut driver);
        driver.quit();
        let laid = Held { constraints: before.constraints + 1, steps: before.steps + 1 };
        if after != laid {
            faults.push(format!("{command}: {before:?} became {after:?}"));
        }
    }
    assert!(faults.is_empty(), "a constraint on what was selected and a click:\n{}", faults.join("\n"));
}

/// A CONSTRAINT TOOL STAYS IN HAND FOR THE NEXT PAIR WHEN THE SETTINGS SAY SO: two points selected and Coincident
/// pressed lays the constraint at once; with "Keep the constraint tool in hand" off (its factory value) the tool is
/// put down, with it switched on in the Sketch's page of the settings the tool stays in hand, nothing left selected,
/// for the next pair. Reported behaviour: the tool always went back to the select tool, and the settings held no way
/// to keep it.
#[test]
fn a_constraint_tool_stays_in_hand_for_the_next_pair_when_the_settings_say_so() {
    let points = [Aim::Sheet(Point2 { x: 10.0, y: 20.0 }), Aim::Sheet(Point2 { x: 30.0, y: 20.0 })];
    let mut faults = Vec::new();
    for kept in [qymcad_settings::Switched::Off, qymcad_settings::Switched::On] {
        let mut driver = two_points("constraint-kept-in-hand");
        if kept == qymcad_settings::Switched::On {
            driver.settings_page(qymcad_phrase::key!("wb-sketch")).expect("the Sketch's page");
            let row = driver.say(qymcad_phrase::key!("settings-keep-constraint-tool"));
            crate::settings_rows::press_at(&mut driver, &row, crate::settings_rows::Side::Settings)
                .expect("the row pressed");
            driver.close_settings_if_open().expect("the settings closed");
        }
        driver.select(&points).expect("both points selected");
        driver.run_named("sketch", code!("con-coincident")).expect("Coincident");
        driver.settle().expect("settled");
        let in_hand = driver.tool_in_hand().is_some();
        let selected = driver.harness().read(|read| read.selection().items().len()).unwrap_or(0);
        driver.quit();
        if in_hand != (kept == qymcad_settings::Switched::On) || selected != 0 {
            faults.push(format!("kept {kept:?}: in hand {in_hand}, {selected} selected"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
