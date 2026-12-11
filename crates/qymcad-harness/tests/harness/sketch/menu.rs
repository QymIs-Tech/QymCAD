//! THE MENU OF THE VIEW IN AN OPEN SKETCH holds the items of the released sketch over what is selected
//! (`sketch_context_menu`): delete, construction, the curves lying here, the dimensions of what is selected, the nine
//! constraints, select all - opened by the right button in a real frame and chosen by a click.

use qymcad_curve2::Segment2;
use qymcad_doc::{AnyId, EntityKind, EntityUse, ItemRef};
use qymcad_harness::{Button, Driver, Fixture};
use qymcad_math::Point2;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{Aim, code};

use super::open_sketch;
use crate::menus::top_of;
use crate::start;

/// The widgets a right click at `at` brought up.
fn menu_at(driver: &mut Driver, at: Point2) -> Vec<qymcad::harness::SeenNode> {
    let before = driver.harness().seen().nodes.clone();
    let place = driver.aim(&Aim::Sheet(at)).expect("on screen");
    driver.click_with(place, Button::Secondary).expect("the right button");
    driver.harness().seen().nodes.iter().filter(|node| !before.contains(node)).cloned().collect()
}

/// What every curve of the open sketch is laid as, in the order the sketch holds them.
fn usages(driver: &mut Driver) -> Vec<EntityUse> {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| read.doc().sketch(sketch).map(|held| held.entities.iter().map(|e| e.usage).collect()))
        .expect("the program runs")
        .unwrap_or_default()
}

/// A line drawn along `way` tied to nothing, the tool put down.
fn free_line(driver: &mut Driver, way: Segment2) {
    let exact = qymcad_tool::SwitchIs { key: qymcad_tool::SwitchKey::of(code!("no-ties")), is: qymcad_tool::Lit::On };
    let line = driver.tool("sketch", code!("line")).expect("the line tool");
    driver.take(&line).expect("taken");
    driver.set_switch(&exact).expect("no ties");
    driver.click_aim(&Aim::Sheet(way.from)).expect("the start");
    driver.click_aim(&Aim::Sheet(way.to)).expect("the end");
    driver.put_down().expect("put down");
}

/// THE MENU OF A LINE HOLDS THE RELEASED ITEMS IN ORDER, AND CONSTRUCTION TURNS IT: the fixture's line clicked with the
/// right button shows Delete, Construction, the edge distance, the constraints and Select all, top to bottom, and no
/// arc length (no arc is selected) and no Insert; Construction chosen lays the line as construction. Red before: the
/// menu held the arc length, the edge distance and Insert only.
#[test]
fn the_menu_of_a_line_holds_the_released_items_in_order_and_construction_turns_it() {
    let mut driver = start("sketch-menu-of-a-line");
    Fixture::LineInSketch.build(&mut driver).expect("the line in a sketch");
    let opened = menu_at(&mut driver, Point2 { x: 10.0, y: 0.0 });
    let wanted = [
        key!("props-delete"),
        key!("sk-construction-toggle"),
        key!("sk-tangent-dim"),
        key!("sk-constraint"),
        key!("sk-select-all"),
    ];
    let tops: Vec<Option<f32>> = wanted.iter().map(|item| top_of(&driver, &opened, *item)).collect();
    let absent: Vec<String> = [key!("sk-arc-length-dim"), key!("win-insert")]
        .iter()
        .filter(|item| top_of(&driver, &opened, **item).is_some())
        .map(|item| driver.say(*item))
        .collect();
    let mut faults = Vec::new();
    for (item, top) in wanted.iter().zip(&tops) {
        if top.is_none() {
            faults.push(format!("no item {}", driver.say(*item)));
        }
    }
    let placed: Vec<f32> = tops.iter().flatten().copied().collect();
    if placed.windows(2).any(|pair| pair.first() >= pair.get(1)) {
        faults.push(format!("the items stand out of order at {placed:?}"));
    }
    if !absent.is_empty() {
        faults.push(format!("items the released menu did not hold over a line: {absent:?}"));
    }
    if faults.is_empty() {
        driver.press(key!("sk-construction-toggle")).expect("Construction chosen");
        driver.settle().expect("settled");
        let laid = usages(&mut driver);
        if laid != [EntityUse::Construction] {
            faults.push(format!("after Construction the curves are {laid:?}"));
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE CONSTRAINT SUBMENU LAYS ITS CONSTRAINT ON WHAT IS SELECTED: a line from (40, 10) to (70, 30) tied to nothing,
/// clicked with the right button, Constraint > Horizontal chosen - the line lies level (released: the submenu's item
/// runs the constraint's button on the selection, `constraint_button`). Red before: no Constraint item in the menu.
#[test]
fn the_constraint_submenu_lays_horizontal_on_a_sloping_line() {
    let mut driver = start("sketch-menu-constraint");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    free_line(&mut driver, Segment2 { from: Point2 { x: 40.0, y: 10.0 }, to: Point2 { x: 70.0, y: 30.0 } });
    let _opened = menu_at(&mut driver, Point2 { x: 55.0, y: 20.0 });
    // the item among the widgets the submenu brought up: the panel of the sketch lists a Horizontal of its own
    driver.menu(&[key!("sk-constraint"), key!("sk-horizontal")]).expect("Constraint > Horizontal");
    driver.settle().expect("settled");
    let sketch = open_sketch(&mut driver);
    let rise = driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch)?;
            held.entities.iter().find_map(|e| match e.kind {
                EntityKind::Line(line) => {
                    let a = held.points.get(line.start)?.at;
                    let b = held.points.get(line.end)?.at;
                    (a.x > 30.0 || b.x > 30.0).then_some((b.y - a.y).abs())
                }
                EntityKind::Arc(_)
                | EntityKind::Circle { .. }
                | EntityKind::Ellipse { .. }
                | EntityKind::Spline { .. } => None,
            })
        })
        .expect("the program runs");
    driver.quit();
    assert!(rise.is_some_and(|rise| rise < 1e-6), "the sloping line after Constraint > Horizontal rises {rise:?}");
}

/// THE CURVES LYING HERE ARE LISTED BY NAME AND LENGTH, AND THE ONE CHOSEN IS SELECTED: a line of 20 drawn over the
/// middle of the fixture's line of 40, the short one clicked with the right button - "Curves lying here (2)" lists
/// "Line 1, 40.0 mm" and "Line 2, 20.0 mm"; the long one chosen, it is the selection. Red before: no such item.
#[test]
fn the_curves_lying_here_are_listed_and_the_one_chosen_is_selected() {
    let mut driver = start("sketch-menu-lying-here");
    Fixture::LineInSketch.build(&mut driver).expect("the line in a sketch");
    free_line(&mut driver, Segment2 { from: Point2 { x: -10.0, y: 0.0 }, to: Point2 { x: 10.0, y: 0.0 } });
    let _opened = menu_at(&mut driver, Point2 { x: 5.0, y: 0.0 });
    let lying = Phrase::new(key!("sk-overlapping")).with("n", Arg::Count(2));
    let item = |n: i64, length: f64| {
        let name = Phrase::new(key!("ent-named"))
            .with("what", Arg::Phrase(Box::new(Phrase::new(key!("ent-line")))))
            .with("n", Arg::Count(n));
        Phrase::new(key!("sk-overlapping-item"))
            .with("name", Arg::Phrase(Box::new(name)))
            .with("len", Arg::length(length))
    };
    let words =
        [driver.harness().say(&lying), driver.harness().say(&item(1, 40.0)), driver.harness().say(&item(2, 20.0))];
    driver.press_words(&words[0]).expect("the list of the curves lying here");
    let short_listed = driver.widget(&words[2]).is_some();
    driver.press_words(&words[1]).expect("the long line chosen");
    driver.settle().expect("settled");
    let sketch = open_sketch(&mut driver);
    let selected: Vec<f64> = driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch).expect("the sketch held");
            read.selection()
                .items()
                .iter()
                .filter_map(|picked| match picked.item {
                    ItemRef::Record(AnyId::Entity(id)) => held.entities.get(id).and_then(|e| held.curve(e)),
                    ItemRef::Record(_) | ItemRef::Body(_) | ItemRef::Laid(_) => None,
                })
                .map(|curve| curve.length())
                .collect()
        })
        .expect("the program runs");
    driver.quit();
    assert!(short_listed, "the short line is not listed as {:?}", words[2]);
    assert!(
        matches!(selected.as_slice(), [one] if (one - 40.0).abs() < 1e-6),
        "after the long line chosen the selection holds curves of {selected:?}"
    );
}

/// The kinds of the dimensions of the open sketch with their numbers, as typed or measured.
fn dimension_kinds(driver: &mut Driver) -> Vec<String> {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch).expect("the sketch held");
            held.constraints
                .iter()
                .filter_map(|c| {
                    let qymcad_doc::ValueInput::Literal(number) = c.dimension()?.value.input() else { return None };
                    Some(format!("{:?} {number:.3}", c.kind.dimension_kind()?))
                })
                .collect()
        })
        .expect("the program runs")
}

/// THE ARC LENGTH OF WHAT IS SELECTED: the quarter arc of radius 20 clicked with the right button offers the arc
/// length, which chosen, its label put and Enter pressed, lays the length of the arc, 31.416.
/// Red before: no such item over what is selected.
#[test]
fn the_arc_length_and_the_edge_distance_are_offered_for_what_is_selected() {
    let mut driver = start("sketch-menu-arc-length");
    Fixture::ArcInSketch.build(&mut driver).expect("an arc");
    let _opened = menu_at(&mut driver, Point2 { x: 14.142, y: 14.142 });
    driver.press(key!("sk-arc-length-dim")).expect("Arc length chosen");
    driver.click_aim(&Aim::Sheet(Point2 { x: 25.0, y: 25.0 })).expect("the label put");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let laid = dimension_kinds(&mut driver);
    driver.quit();
    assert_eq!(laid, ["ArcLength 31.416"], "the arc length laid");
}

/// THE TANGENT DIMENSION IS LAID AT ONCE FROM THE MENU AND SELECTED: a circle of radius 10 and the end (20, 0) of the
/// line across it selected, "Tangent dimension" chosen from the menu over the circle lays the gap from the edge of the
/// circle to the point, 10, with no tool taken and nothing more to click, and the dimension laid is the selection.
/// Red before: the dimension tool was taken on the two picks and waited for its label, nothing laid.
#[test]
fn the_tangent_dimension_is_laid_at_once_from_the_menu_and_selected() {
    let mut driver = start("sketch-menu-edge-distance");
    Fixture::LineThroughCircle.build(&mut driver).expect("a circle and a line");
    driver
        .select(&[Aim::Sheet(Point2 { x: 0.0, y: 10.0 }), Aim::Sheet(Point2 { x: 20.0, y: 0.0 })])
        .expect("the circle and the end of the line selected");
    let _opened = menu_at(&mut driver, Point2 { x: 0.0, y: 10.0 });
    driver.press(key!("sk-tangent-dim")).expect("the edge distance chosen");
    driver.settle().expect("settled");
    let in_hand = driver.tool_in_hand();
    let laid = dimension_kinds(&mut driver);
    let sketch = open_sketch(&mut driver);
    let selected = driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch).expect("the sketch held");
            let edge = held
                .constraints
                .iter()
                .find(|c| matches!(c.kind.dimension_kind(), Some(qymcad_doc::DimensionKind::EdgeDistance)));
            let items = read.selection().items().to_vec();
            edge.is_some_and(|edge| {
                items == [qymcad_select::Picked::whole(ItemRef::Record(AnyId::Constraint(edge.id)))]
            })
        })
        .expect("the program runs");
    driver.quit();
    let mut faults = Vec::new();
    if in_hand.is_some() {
        faults.push(format!("a tool in hand: {in_hand:?}"));
    }
    if laid != ["EdgeDistance 10.000"] {
        faults.push(format!("laid {laid:?}"));
    }
    if !selected {
        faults.push("the dimension laid is not the selection".to_owned());
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// How many projections and curves the open sketch holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Holds {
    projections: usize,
    curves: usize,
}

/// A PROJECTION MADE ORDINARY FROM THE MENU: the near edge of the top of the block projected into the sketch on it,
/// its line clicked with the right button and "Make ordinary geometry" chosen - the sketch holds no projection, the
/// line stays where it was, and "The projection is ordinary geometry now" is said. Red before: no such item.
#[test]
fn a_projection_is_made_ordinary_from_the_menu() {
    let mut driver = start("sketch-menu-make-ordinary");
    let fixture = Fixture::of(&qymcad_tool::FixtureRef::Builtin(
        qymcad_tool::FixtureCode::new("sketch-on-block-top").expect("a fixture code"),
    ))
    .expect("a known fixture");
    fixture.build(&mut driver).expect("a sketch on the top of the block");
    let project = driver.tool("sketch", code!("project")).expect("the projection tool");
    driver.take(&project).expect("taken");
    driver.click_aim(&Aim::Edge(qymcad_math::Point3 { x: 20.0, y: 0.0, z: 10.0 })).expect("the near edge");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let sketch = open_sketch(&mut driver);
    let held = |driver: &mut Driver| {
        driver
            .harness()
            .read(|read| {
                read.doc().sketch(sketch).map(|s| Holds { projections: s.projections.len(), curves: s.entities.len() })
            })
            .expect("the program runs")
    };
    let before = held(&mut driver);
    let said = driver.harness().told_count();
    let _opened = menu_at(&mut driver, Point2 { x: 20.0, y: 0.0 });
    driver.press(key!("sk-make-ordinary")).expect("Make ordinary chosen");
    driver.settle().expect("settled");
    let after = held(&mut driver);
    let told: Vec<String> = driver.harness().words_since(said);
    let made = driver.say(key!("sk-made-ordinary"));
    driver.quit();
    assert_eq!(before, Some(Holds { projections: 1, curves: 1 }), "GUARD: the edge projected as one line");
    assert_eq!(after, Some(Holds { projections: 0, curves: 1 }), "after Make ordinary");
    assert!(told.contains(&made), "said {told:?}");
}

/// A gap between circles as the sketch holds it: where each end is taken, its number, and where the points of the
/// sketch stand, as debug words.
#[derive(Debug, PartialEq)]
struct GapRead {
    sides: [qymcad_doc::EdgeSide; 2],
    number: Option<f64>,
    points: String,
}

/// The gap of the open sketch `sketch`, with its number and the points of the sketch.
fn gap_of(driver: &Driver, sketch: qymcad_doc::Id<qymcad_doc::SketchRec>) -> Option<GapRead> {
    driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch)?;
            let points = format!("{:?}", held.points);
            held.constraints.iter().find_map(|c| {
                let qymcad_doc::ConstraintKind::EdgeDistance { first, second } = c.kind else { return None };
                let key = qymcad_doc::ValueKey::Dimension(qymcad_doc::DimensionValue { sketch, constraint: c.id });
                let number = read.state().evaluation.number(&key).ok();
                Some(GapRead { sides: [first.side, second.side], number, points: points.clone() })
            })
        })
        .flatten()
}

/// A gap reopened and switched: the sketch it lies in, and the gap as it stood before the switch.
struct Reopened {
    sketch: qymcad_doc::Id<qymcad_doc::SketchRec>,
    laid: GapRead,
}

/// The tangent dimension from the edge of the circle of radius 10 to the end (20, 0) of the line, laid from the menu,
/// reopened by a double click on its label, as a person reopens a dimension, and "edge <->" switched on.
fn gap_reopened(driver: &mut Driver) -> Reopened {
    Fixture::LineThroughCircle.build(driver).expect("a circle and a line");
    driver
        .select(&[Aim::Sheet(Point2 { x: 0.0, y: 10.0 }), Aim::Sheet(Point2 { x: 20.0, y: 0.0 })])
        .expect("the circle and the end of the line selected");
    let _opened = menu_at(driver, Point2 { x: 0.0, y: 10.0 });
    driver.press(key!("sk-tangent-dim")).expect("the edge distance chosen");
    driver.settle().expect("settled");
    let sketch = open_sketch(driver);
    let laid = gap_of(driver, sketch).expect("the gap laid");
    let label = super::painted_on_sheet(driver)
        .into_iter()
        .find(|run| run.words.trim_start_matches(|c: char| !c.is_ascii_digit()).starts_with("10"))
        .expect("the label 10");
    driver.double_click(egui::pos2(label.left + 4.0, label.bottom - 4.0)).expect("the label double-clicked");
    driver.settle().expect("settled");
    let switch =
        qymcad_tool::SwitchIs { key: qymcad_tool::SwitchKey::of(code!("other-edges")), is: qymcad_tool::Lit::On };
    driver.set_switch(&switch).expect("edge <-> switched on");
    driver.settle().expect("settled");
    Reopened { sketch, laid }
}

/// THE EDGES OF A GAP REOPENED ARE TURNED BY ITS SWITCH AND NOTHING MOVES, as the released press "edge <->" took the
/// far edge for the near one and the value from the geometry (`dim_rows`, `sk-edge-toggle`): the gap of 10 at the near
/// edge reopened and switched - the field reads 30, what the other edge measures; Enter - the gap is taken at the other
/// edge, holds 30, and every point stands where it stood. Reported behaviour: a gap reopened had no such switch.
#[test]
fn the_edges_of_a_gap_reopened_are_turned_by_its_switch() {
    let mut driver = start("sketch-gap-edges");
    let Reopened { sketch, laid } = gap_reopened(&mut driver);
    let value = qymcad_tool::FieldKey::of(code!("value"));
    let shown = driver.harness().held(|tool| tool.state.input(&value).cloned()).flatten();
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let turned = gap_of(&driver, sketch);
    driver.quit();
    let far = turned.as_ref().is_some_and(|t| {
        t.sides != laid.sides && t.number.is_some_and(|n| (n - 30.0).abs() < 1e-6) && t.points == laid.points
    });
    let reads = matches!(shown, Some(qymcad_doc::ValueInput::Literal(n)) if (n - 30.0).abs() < 1e-6);
    assert!(far && reads, "laid {laid:?}, the field {shown:?}, after Enter {turned:?}");
}

/// A VALUE TYPED AFTER THE EDGES OF A GAP ARE TURNED IS TAKEN AT THE OTHER EDGES: the gap of 10 at the near edge
/// reopened and switched, 25 typed, Enter - the gap is taken at the other edge and holds 25.
#[test]
fn a_value_typed_after_the_edges_of_a_gap_are_turned_is_taken_at_the_other_edges() {
    let mut driver = start("sketch-gap-edges-typed");
    let Reopened { sketch, laid } = gap_reopened(&mut driver);
    driver.type_field(&qymcad_tool::FieldKey::of(code!("value")), "25").expect("25 typed");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let turned = gap_of(&driver, sketch);
    driver.quit();
    let far =
        turned.as_ref().is_some_and(|t| t.sides != laid.sides && t.number.is_some_and(|n| (n - 25.0).abs() < 1e-6));
    assert!(far, "after Enter {turned:?}");
}

/// A side a typed width moved out of the view is dimensioned as a person does it: the view framed by its menu to
/// reach it, the side clicked, the label laid beside it, its value typed. Reported behaviour: a generated block 166.1
/// wide lost the value field of its depth.
#[test]
fn a_side_moved_out_of_the_view_by_a_typed_width_takes_its_dimension() {
    let mut driver = start("side-out-of-view");
    Fixture::RectangleInSketch.build(&mut driver).expect("the fixture");
    let dimension = driver.tool("sketch", code!("dim")).expect("the dimension tool");
    let value = |v: f64| vec![qymcad_harness::Typed::number(code!("value"), v)];
    let below = vec![Aim::Sheet(Point2 { x: 20.0, y: 0.0 }), Aim::Sheet(Point2 { x: 20.0, y: -8.0 })];
    driver.use_tool(&qymcad_harness::ToolUse::of(dimension.clone(), below, value(166.1))).expect("the width");
    let side = Point2 { x: 166.1, y: 15.0 };
    let right = vec![Aim::Sheet(side), Aim::Sheet(Point2 { x: side.x + 8.0, y: side.y })];
    let deep = driver.use_tool(&qymcad_harness::ToolUse::of(dimension, right, value(60.0)));
    assert!(deep.is_ok(), "the depth: {deep:?}");
    driver.quit();
}
