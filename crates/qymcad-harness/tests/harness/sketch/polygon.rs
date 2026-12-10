//! A POLYGON DRAWN CIRCUMSCRIBED STANDS ABOUT ITS CIRCLE THROUGH THE WINDOW: its sides touch the circle, the radius
//! typed in its box is the apothem, a corner dragged turns or moves it and leaves it so, a double click reopens it
//! circumscribed with that radius, the other way chosen on the bar of the polygon reopened lays it on the same circle
//! the other way, and the file saved and opened keeps it. Inscribed, the same steps keep its corners on the circle.
//!
//! Reported behaviour: the choice "inscribed / circumscribed" did nothing - the polygon was always built inscribed.

use qymcad_doc::{EntityKind, FigureShape, OnCircle};
use qymcad_harness::{Button, DragPath, Driver, Fixture};
use qymcad_math::Point2;
use qymcad_tool::{Aim, ChoiceKey, FieldKey, ModeIs, ModeKey, code};

use super::open_sketch;
use crate::start;

/// How near a measure must come to what it should be, mm.
const NEAR: f64 = 1e-6;

/// The radius typed into the box.
const TYPED: f64 = 20.0;

/// The least a corner of the polygon must go when one is dragged 5 mm, mm: the drag moves it.
const DRAGGED: f64 = 1.0;

/// The polygon of the open sketch as it stands: what stands on its circle, the circle's radius, and how far each
/// corner and each side stands from the centre.
#[derive(Debug)]
struct Stands {
    /// What stands on the circle.
    on_circle: OnCircle,
    /// The radius of the circle.
    radius: f64,
    /// The distance of each corner from the centre.
    corners: Vec<f64>,
    /// The distance of each side from the centre.
    sides: Vec<f64>,
    /// Where each corner stands.
    corners_at: Vec<Point2>,
}

/// The one polygon of the sketch `driver` shows open, or of the first sketch of the document.
fn stands(driver: &Driver) -> Option<Stands> {
    driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let sketch =
                doc.sketches().iter().find(|s| s.figures.iter().any(|f| matches!(f.shape, FigureShape::Polygon(_))))?;
            let figure = sketch.figures.iter().find(|f| matches!(f.shape, FigureShape::Polygon(_)))?;
            let FigureShape::Polygon(frame) = &figure.shape else { return None };
            let EntityKind::Circle { centre, radius } = sketch.entities.get(frame.circle)?.kind else { return None };
            let middle = sketch.points.get(centre)?.at;
            let mut corners = Vec::new();
            let mut sides = Vec::new();
            let mut corners_at = Vec::new();
            for curve in &figure.curves {
                let Some(EntityKind::Line(line)) = sketch.entities.get(*curve).map(|e| &e.kind) else { continue };
                let from = sketch.points.get(line.start)?.at;
                let to = sketch.points.get(line.end)?.at;
                let way = to - from;
                let cross = way.x * (middle.y - from.y) - way.y * (middle.x - from.x);
                corners.push(from.distance(middle));
                corners_at.push(from);
                sides.push(cross.abs() / way.length());
            }
            Some(Stands { on_circle: frame.on_circle, radius: radius.mm, corners, sides, corners_at })
        })
        .flatten()
}

/// What is wrong with the polygon against one standing `on_circle` on a circle of [`TYPED`], with six sides.
fn faults(driver: &Driver, step: &str, on_circle: OnCircle) -> Vec<String> {
    let Some(now) = stands(driver) else { return vec![format!("{step}: no polygon")] };
    let half = core::f64::consts::PI / 6.0;
    let corner = match on_circle {
        OnCircle::Corners => TYPED,
        OnCircle::Sides => TYPED / half.cos(),
    };
    let side = corner * half.cos();
    let off = |all: &[f64], want: f64| all.iter().any(|at| (at - want).abs() > NEAR) || all.len() != 6;
    if now.on_circle != on_circle
        || (now.radius - TYPED).abs() > NEAR
        || off(&now.corners, corner)
        || off(&now.sides, side)
    {
        vec![format!(
            "{step}: {now:?}, wanted {on_circle:?} on a circle of {TYPED}, corners {corner:.4}, sides {side:.4}"
        )]
    } else {
        Vec::new()
    }
}

/// Double-clicks the middle of the first side of the polygon of the open sketch, nothing in hand.
fn reopen(driver: &mut Driver) {
    let sketch = open_sketch(driver);
    let side = driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch)?;
            let figure = held.figures.iter().find(|f| matches!(f.shape, FigureShape::Polygon(_)))?;
            figure.curves.iter().find_map(|curve| match &held.entities.get(*curve)?.kind {
                EntityKind::Line(line) => {
                    Some(held.points.get(line.start)?.at.lerp(held.points.get(line.end)?.at, 0.5))
                }
                EntityKind::Arc(_)
                | EntityKind::Circle { .. }
                | EntityKind::Ellipse { .. }
                | EntityKind::Spline { .. } => None,
            })
        })
        .flatten()
        .expect("a side");
    let place = driver.aim(&Aim::Sheet(side)).expect("the side on screen");
    driver.double_click(place).expect("the double click");
    driver.settle().expect("settled");
}

/// The way on the bar and the radius in the box of the tool in hand.
fn shown(driver: &Driver, fit: &ModeIs) -> Option<String> {
    driver.harness().held(|held| {
        let choice = held.state.choice(&fit.group).map(|c| c.as_str().to_owned());
        let radius = held.state.input(&FieldKey::of(code!("radius"))).map(|input| format!("{input:?}"));
        format!("{choice:?} {radius:?}")
    })
}

/// A way of drawing and what it puts on the circle.
struct Way {
    /// The choice of the bar.
    choice: &'static str,
    /// What stands on the circle.
    on_circle: OnCircle,
}

#[test]
fn a_polygon_drawn_circumscribed_touches_its_circle_typed_dragged_reopened_switched_and_saved() {
    let ways = [
        Way { choice: "circumscribed", on_circle: OnCircle::Sides },
        Way { choice: "inscribed", on_circle: OnCircle::Corners },
    ];
    let mut wrong = Vec::new();
    for way in &ways {
        let mut driver = start(&format!("polygon-{}", way.choice));
        Fixture::LineInSketch.build(&mut driver).expect("a sketch");
        let fit = ModeIs { group: ModeKey::of(code!("fit")), choice: ChoiceKey::new(way.choice).expect("a choice") };
        let tool = driver.tool("sketch", code!("polygon")).expect("the polygon tool");
        driver.take(&tool).expect("taken");
        driver.set_mode(&fit).expect("the way chosen");
        driver.click_aim(&Aim::Sheet(Point2 { x: 0.0, y: 40.0 })).expect("the centre");
        driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 40.0 })).expect("the second click");
        driver.type_field(&FieldKey::of(code!("radius")), "20").expect("the radius typed");
        driver.enter().expect("Enter");
        driver.put_down().expect("put down");
        wrong.extend(faults(&driver, &format!("{} typed", way.choice), way.on_circle));
        // the first corner stands right of the centre turned back half a side circumscribed; dragged, the radius
        // held, the polygon only turns or moves
        let corner = match way.on_circle {
            OnCircle::Corners => Point2 { x: TYPED, y: 40.0 },
            OnCircle::Sides => Point2 { x: TYPED, y: 40.0 - TYPED * (core::f64::consts::PI / 6.0).tan() },
        };
        let before = stands(&driver).map(|now| now.corners_at).unwrap_or_default();
        let from = driver.aim(&Aim::Sheet(corner)).expect("the corner on screen");
        let to = driver.aim(&Aim::Sheet(Point2 { x: corner.x + 3.0, y: corner.y - 4.0 })).expect("on screen");
        driver.drag(&DragPath { from, to, button: Button::Primary, steps: Some(12) }).expect("the drag");
        driver.settle().expect("settled");
        wrong.extend(faults(&driver, &format!("{} dragged", way.choice), way.on_circle));
        let after = stands(&driver).map(|now| now.corners_at).unwrap_or_default();
        let went = before.iter().zip(&after).map(|(was, now)| was.distance(*now)).fold(0.0, f64::max);
        if went < DRAGGED {
            wrong.push(format!("{} dragged: the corners went {went:.6} mm, {before:?} -> {after:?}", way.choice));
        }
        reopen(&mut driver);
        let reopened = shown(&driver, &fit);
        let wanted_choice = format!("{:?}", Some(way.choice));
        if !reopened.as_ref().is_some_and(|r| r.starts_with(&wanted_choice) && r.contains("20")) {
            wrong.push(format!("{} reopened: {reopened:?}, wanted {wanted_choice} with the radius 20", way.choice));
        }
        // the other way chosen on the bar of the polygon reopened lays it on its circle the other way, the radius
        // kept; chosen back, it stands as drawn again
        let other = ways.iter().find(|o| o.choice != way.choice).expect("the other way");
        let other_mode = ModeIs { group: fit.group.clone(), choice: ChoiceKey::new(other.choice).expect("a choice") };
        driver.set_mode(&other_mode).expect("the other way chosen");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        driver.put_down().expect("put down");
        wrong.extend(faults(&driver, &format!("{} switched to {}", way.choice, other.choice), other.on_circle));
        reopen(&mut driver);
        let switched = shown(&driver, &fit);
        if !switched.as_ref().is_some_and(|r| r.starts_with(&format!("{:?}", Some(other.choice))) && r.contains("20")) {
            wrong.push(format!("{} switched and reopened: {switched:?}, wanted {}", way.choice, other.choice));
        }
        driver.set_mode(&fit).expect("the way chosen back");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        driver.put_down().expect("put down");
        wrong.extend(faults(&driver, &format!("{} switched back", way.choice), way.on_circle));
        let saved = driver.home().file(&format!("polygon-{}.qcad", way.choice));
        if let Some(folder) = saved.parent() {
            std::fs::create_dir_all(folder).expect("a folder");
        }
        driver.save_as(&saved).expect("saved");
        driver.new_document(qymcad_harness::NewDoc::Part).expect("a new part");
        driver.open(&saved).expect("opened");
        wrong.extend(faults(&driver, &format!("{} saved and opened", way.choice), way.on_circle));
        driver.quit();
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Where the widget showing `words` stands from the top, when one does.
fn top_of(driver: &Driver, words: &str) -> Option<f32> {
    driver.widget(words).and_then(|node| node.bounds).map(|rect| rect.center().y)
}

/// THE SIZE OF A POLYGON IS LED BY ITS SIGN AND STANDS FIRST, as the released box laid it (`shape_now`: the radius led
/// by "R", then the angle, then the sides; `dim_rows`: the sign a button that switches the size): a polygon drawn
/// shows "R" above "Angle" above "Sides"; "R" pressed reads the diameter's sign and shows the diameter, and 50 typed
/// lays the circle's dimension as a diameter of 50 - the circle 25 in radius. Red before: the size had no sign before
/// it and no diameter to show.
#[test]
fn the_size_of_a_polygon_is_led_by_its_sign_first_and_the_sign_switches_it_to_a_diameter() {
    let mut wrong = Vec::new();
    let mut driver = start("polygon-sign");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", code!("polygon")).expect("the polygon tool");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 0.0, y: 40.0 })).expect("the centre");
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 40.0 })).expect("the corner");
    driver.settle().expect("settled");
    let angle = driver.say(qymcad_phrase::key!("sk-angle"));
    let sides = driver.say(qymcad_phrase::key!("opt-sides"));
    let tops = [top_of(&driver, "R"), top_of(&driver, &angle), top_of(&driver, &sides)];
    let ordered = matches!(tops, [Some(r), Some(a), Some(n)] if r < a && a < n);
    if !ordered {
        wrong.push(format!("the rows R, {angle}, {sides} stand at {tops:?}, wanted top to bottom"));
    }
    if driver.widget("R").is_some_and(|node| node.role == "Button") {
        driver.press_words("R").expect("R pressed");
        driver.settle().expect("settled");
        if driver.widget("\u{d8}").is_none_or(|node| node.role != "Button") {
            wrong.push("R pressed: the sign does not read the diameter's".to_owned());
        }
        driver.type_field(&FieldKey::of(code!("diameter")), "50").expect("the diameter typed");
        driver.enter().expect("Enter");
        driver.put_down().expect("put down");
    } else {
        wrong.push("no button R before the size".to_owned());
    }
    let now = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let sketch =
                doc.sketches().iter().find(|s| s.figures.iter().any(|f| matches!(f.shape, FigureShape::Polygon(_))))?;
            let figure = sketch.figures.iter().find(|f| matches!(f.shape, FigureShape::Polygon(_)))?;
            let FigureShape::Polygon(frame) = &figure.shape else { return None };
            let EntityKind::Circle { centre, radius } = sketch.entities.get(frame.circle)?.kind else { return None };
            let held: Vec<String> = sketch
                .constraints
                .iter()
                .filter_map(|c| {
                    let qymcad_doc::ConstraintKind::Diameter { centre: at, size } = c.kind else { return None };
                    (at == centre).then(|| c.dimension().map(|d| format!("{size:?} {:?}", d.value.input()))).flatten()
                })
                .collect();
            Some(format!("radius {:.4} held {held:?}", radius.mm))
        })
        .flatten();
    let wanted = "radius 25.0000 held [\"Diameter Literal(50.0)\"]";
    if now.as_deref() != Some(wanted) {
        wrong.push(format!("after 50 typed as a diameter: {now:?}, wanted {wanted}"));
    }
    driver.quit();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A POLYGON DRAWN BY ITS SIDE TAKES THE LENGTH OF ITS SIDE TYPED AT THE GEOMETRY: "by edge" chosen, the two ends of a
/// side clicked at (0, 40) and (10, 40), the box at the geometry offers the length of the side; 30 typed and Enter,
/// every side of the hexagon is 30 long. The released box opened with the length first and the shape followed it
/// (`set_polygon_side`). Reported behaviour: in "by edge" there was no place to type the length of the side, and what
/// was typed in the box did not change the shape.
#[test]
fn a_polygon_drawn_by_its_side_takes_the_length_typed_at_the_geometry() {
    let mut driver = start("polygon-by-edge");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let fit = ModeIs { group: ModeKey::of(code!("fit")), choice: ChoiceKey::new("edge").expect("a choice") };
    let tool = driver.tool("sketch", code!("polygon")).expect("the polygon tool");
    driver.take(&tool).expect("taken");
    driver.set_mode(&fit).expect("the way chosen");
    driver.click_aim(&Aim::Sheet(Point2 { x: 0.0, y: 40.0 })).expect("the first end");
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 40.0 })).expect("the second end");
    driver.settle().expect("settled");
    let side = FieldKey::of(code!("side"));
    let offered = driver
        .harness()
        .held(|held| held.shown_fields().iter().map(|field| field.key.clone()).collect::<Vec<_>>())
        .unwrap_or_default();
    if !offered.contains(&side) {
        driver.quit();
        panic!("the box at the polygon offers {offered:?}, not the length of its side");
    }
    driver.type_field(&side, "30").expect("the side typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.put_down().expect("put down");
    let sketch = open_sketch(&mut driver);
    let lengths: Vec<f64> = driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch)?;
            let lines = held.entities.iter().filter_map(|e| match &e.kind {
                EntityKind::Line(line) => Some(held.points.get(line.start)?.at.distance(held.points.get(line.end)?.at)),
                EntityKind::Arc(_)
                | EntityKind::Circle { .. }
                | EntityKind::Ellipse { .. }
                | EntityKind::Spline { .. } => None,
            });
            Some(lines.collect())
        })
        .flatten()
        .unwrap_or_default();
    driver.quit();
    // the line of the fixture stays beside the hexagon: six sides at 30 among the lines
    let at_typed = lengths.iter().filter(|length| (**length - 30.0).abs() <= NEAR).count();
    assert_eq!(at_typed, 6, "the sides of the polygon after 30 typed: {lengths:?}");
}

/// THE WAY CHOSEN ON THE BAR OF A POLYGON IN ITS BOX CHANGES ITS SIZE FIELD: a hexagon drawn inscribed, its box open
/// with the radius; "by edge" chosen on the bar, the box offers the length of a side and no radius; inscribed again,
/// the radius and no side. Reported behaviour: the way switched on the bar, the field in the box stayed as it was.
#[test]
fn the_way_chosen_on_the_bar_of_a_polygon_changes_the_field_of_its_box() {
    let mut driver = start("polygon-way-switched");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let way =
        |choice: &str| ModeIs { group: ModeKey::of(code!("fit")), choice: ChoiceKey::new(choice).expect("a way") };
    let tool = driver.tool("sketch", code!("polygon")).expect("the polygon tool");
    driver.take(&tool).expect("taken");
    driver.set_mode(&way("inscribed")).expect("inscribed");
    driver.click_aim(&Aim::Sheet(Point2 { x: 0.0, y: 40.0 })).expect("the centre");
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 40.0 })).expect("a corner");
    driver.settle().expect("settled");
    let offered = |driver: &Driver| {
        driver
            .harness()
            .held(|held| held.shown_fields().iter().map(|field| field.key.clone()).collect::<Vec<FieldKey>>())
            .unwrap_or_default()
    };
    let radius = FieldKey::of(code!("radius"));
    let side = FieldKey::of(code!("side"));
    let mut wrong = Vec::new();
    let first = offered(&driver);
    if !first.contains(&radius) || first.contains(&side) {
        wrong.push(format!("inscribed: {first:?}"));
    }
    driver.set_mode(&way("edge")).expect("by edge");
    let by_edge = offered(&driver);
    if by_edge.contains(&radius) || !by_edge.contains(&side) {
        wrong.push(format!("by edge: {by_edge:?}"));
    }
    driver.set_mode(&way("inscribed")).expect("inscribed again");
    let back = offered(&driver);
    if !back.contains(&radius) || back.contains(&side) {
        wrong.push(format!("inscribed again: {back:?}"));
    }
    driver.quit();
    assert!(wrong.is_empty(), "the fields of the box by the way chosen: {wrong:?}");
}

/// The dimensions of the open sketch that hold a polygon: its sides held by a length, its circle by a radius or a
/// diameter.
#[derive(Debug, PartialEq)]
struct HeldBy {
    sides: usize,
    rounds: usize,
}

fn held_by(driver: &mut Driver) -> HeldBy {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch).expect("the sketch");
            let dims = || held.constraints.iter().filter(|c| c.dimension().is_some());
            HeldBy {
                sides: dims().filter(|c| matches!(c.kind, qymcad_doc::ConstraintKind::Distance { .. })).count(),
                rounds: dims().filter(|c| matches!(c.kind, qymcad_doc::ConstraintKind::Diameter { .. })).count(),
            }
        })
        .expect("the program runs")
}

/// "BY EDGE" CHOSEN IN THE BOX OF A POLYGON AND APPLIED HOLDS IT BY ITS SIDE: a hexagon drawn inscribed with its radius
/// typed, "by edge" chosen on the bar of its box and Enter - its side is held by a length and its circle by none;
/// reopened, inscribed chosen and Enter - its circle by a radius again and its side by none. Reported behaviour: "by
/// edge" chosen in the box and Apply changed nothing.
#[test]
fn by_edge_chosen_in_the_box_of_a_polygon_and_applied_holds_it_by_its_side() {
    let mut driver = start("polygon-by-edge-applied");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let way =
        |choice: &str| ModeIs { group: ModeKey::of(code!("fit")), choice: ChoiceKey::new(choice).expect("a way") };
    let tool = driver.tool("sketch", code!("polygon")).expect("the polygon tool");
    driver.take(&tool).expect("taken");
    driver.set_mode(&way("inscribed")).expect("inscribed");
    driver.click_aim(&Aim::Sheet(Point2 { x: 0.0, y: 40.0 })).expect("the centre");
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 40.0 })).expect("a corner");
    driver.type_field(&FieldKey::of(code!("radius")), "20").expect("the radius typed");
    driver.set_mode(&way("edge")).expect("by edge");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.put_down().expect("put down");
    let by_edge = held_by(&mut driver);
    reopen(&mut driver);
    driver.set_mode(&way("inscribed")).expect("inscribed again");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.put_down().expect("put down");
    let inscribed = held_by(&mut driver);
    driver.quit();
    assert_eq!(by_edge, HeldBy { sides: 1, rounds: 0 }, "by edge applied");
    assert_eq!(inscribed, HeldBy { sides: 0, rounds: 1 }, "inscribed again applied");
}

/// A POLYGON BUILT BY ITS SIDE REOPENS BY ITS SIDE: drawn "by edge" with 30 typed for its side and put down, the
/// polygon tool taken inscribed once more and put down, the polygon double-clicked - its bar shows "by edge".
/// Reported behaviour: a polygon built by its side reopened showing "inscribed".
#[test]
fn a_polygon_built_by_its_side_reopens_by_its_side() {
    let mut driver = start("polygon-reopens-by-side");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let way =
        |choice: &str| ModeIs { group: ModeKey::of(code!("fit")), choice: ChoiceKey::new(choice).expect("a way") };
    let tool = driver.tool("sketch", code!("polygon")).expect("the polygon tool");
    driver.take(&tool).expect("taken");
    driver.set_mode(&way("edge")).expect("by edge");
    driver.click_aim(&Aim::Sheet(Point2 { x: 0.0, y: 40.0 })).expect("the first end");
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 40.0 })).expect("the second end");
    driver.type_field(&FieldKey::of(code!("side")), "30").expect("the side typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.set_mode(&way("inscribed")).expect("inscribed for the next");
    driver.put_down().expect("put down");
    reopen(&mut driver);
    let fit = driver.harness().held(|held| held.state.choice(&ModeKey::of(code!("fit"))).cloned()).flatten();
    driver.quit();
    assert_eq!(fit, Some(ChoiceKey::new("edge").expect("a way")), "the way the polygon reopens with");
}

/// A POLYGON DRAGGED BY A CORNER THROUGH ITS CENTRE STAYS REGULAR: a hexagon drawn about the origin by two clicks, its
/// radius dimension deleted by its button in the list, a corner dragged from (15, 0) through the centre to (-15, 2) in
/// ten frames - every frame shows six corners equally far from the centre with six equal sides, and let go it stands
/// 15 round on the other side. Reported behaviour: a polygon dragged by a corner through its centre fell apart, its
/// corners folded on one another.
#[test]
fn a_polygon_dragged_by_a_corner_through_its_centre_stays_regular_frame_after_frame() {
    let mut driver = start("polygon-corner-through-centre");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", code!("polygon")).expect("the polygon tool");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 0.0, y: 0.0 })).expect("the centre");
    driver.click_aim(&Aim::Sheet(Point2 { x: 15.0, y: 0.0 })).expect("the second click");
    driver.put_down().expect("put down");
    driver.settle().expect("settled");
    // the button of the radius in the list of constraints and dimensions, its fourth row
    driver.click(egui::pos2(1110.0, 546.0)).expect("the radius deleted");
    driver.settle().expect("settled");
    let regular = |now: &Stands| -> bool {
        let n = now.corners_at.len();
        let sides: Vec<f64> =
            (0..n).filter_map(|k| Some(now.corners_at.get(k)?.distance(*now.corners_at.get((k + 1) % n)?))).collect();
        let spread =
            |v: &[f64]| v.iter().copied().fold(f64::MIN, f64::max) - v.iter().copied().fold(f64::MAX, f64::min);
        n == 6 && sides.len() == 6 && spread(&sides) < 1e-6 && spread(&now.corners) < 1e-6
    };
    let from = driver.aim(&Aim::Sheet(Point2 { x: 15.0, y: 0.0 })).expect("on screen");
    let to = driver.aim(&Aim::Sheet(Point2 { x: -15.0, y: 2.0 })).expect("on screen");
    let mut wrong = Vec::new();
    let mut frame = 0;
    driver
        .drag_seen(&DragPath { from, to, button: Button::Primary, steps: Some(10) }, egui::Modifiers::NONE, |driver| {
            frame += 1;
            match stands(driver) {
                Some(now) if regular(&now) => {}
                now => wrong.push(format!("frame {frame}: {:?}", now.map(|now| now.corners_at))),
            }
        })
        .expect("the drag");
    driver.settle().expect("settled");
    let after = stands(&driver);
    driver.quit();
    if !after.as_ref().is_some_and(|now| regular(now) && (now.radius - 15.0).abs() < 0.5) {
        wrong.push(format!("let go: {:?}", after.map(|now| (now.radius, now.corners_at))));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
