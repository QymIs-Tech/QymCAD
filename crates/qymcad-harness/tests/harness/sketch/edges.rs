//! A GREY EDGE OF THE BODY UNDER THE SKETCH: an end of a line, a corner of a rectangle or the centre of a circle clicked
//! on an edge of the body the sketch stands on stands there and takes nothing into the sketch - an edge comes in by the
//! projection alone. No tool but the projection takes a grey edge, the dimension included: an edge is measured once
//! the person projects it, as any curve of the sketch.
//!
//! On the sketch seated on the top of the 40 x 30 x 10 block the sheet's x and y are the world's: the near edge of the
//! top runs from (0, 0) to (40, 0), the far one from (0, 30) to (40, 30). The corner (0, 0) is the sketch's origin, a
//! point of the sketch, so the checks click the other corners.

use std::collections::BTreeSet;

use qymcad_doc::{DimMode, EntityUse, Id, ItemRef, SketchPointRec, ValueInput};
use qymcad_harness::{Driver, DriverError, Fixture};
use qymcad_math::{Point2, Point3};
use qymcad_tool::{Aim, Code, TakenBy, ToolId, code};

use super::open_sketch;
use crate::start;

/// The sketch seated on the top of the block.
fn on_block_top(name: &str) -> Driver {
    let mut driver = start(name);
    let fixture = Fixture::of(&qymcad_tool::FixtureRef::Builtin(
        qymcad_tool::FixtureCode::new("sketch-on-block-top").expect("a fixture code"),
    ))
    .expect("a known fixture");
    fixture.build(&mut driver).expect("a sketch on the top of the block");
    driver
}

/// What the open sketch holds of the edges taken in, and where its points stand.
#[derive(Debug, Default)]
struct Taken {
    /// How many projections it holds.
    projections: usize,
    /// Whether every curve of a projection is construction.
    all_construction: bool,
    /// Where each point of the sketch stands.
    points: Vec<Point2>,
    /// The reference dimensions laid on the points of a projection, by their numbers.
    references: Vec<f64>,
}

fn taken(driver: &mut Driver) -> Taken {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let held = doc.sketch(sketch).expect("the sketch held");
            let projected: BTreeSet<Id<SketchPointRec>> =
                held.projections.iter().flat_map(|p| p.points.iter().copied()).collect();
            let curves: Vec<_> = held.projections.iter().flat_map(|p| p.curves.iter().map(|c| c.entity)).collect();
            let all_construction =
                curves.iter().all(|id| held.entities.get(*id).is_some_and(|e| e.usage == EntityUse::Construction));
            let mut references = Vec::new();
            for constraint in held.constraints.iter() {
                let mut touched = Vec::new();
                constraint.kind.each_point(&mut |point| touched.push(point));
                if !touched.iter().any(|p| projected.contains(p)) {
                    continue;
                }
                if let Some(dimension) = constraint.dimension()
                    && let (DimMode::Driven, ValueInput::Literal(number)) = (dimension.mode, dimension.value.input())
                {
                    references.push(*number);
                }
            }
            let points = held.points.iter().map(|p| p.at).collect();
            Taken { projections: held.projections.len(), all_construction, points, references }
        })
        .expect("the program runs")
}

/// A shape drawn on the block's top by its tool's clicks, and the places of it that land on a grey edge.
struct Drawn {
    name: &'static str,
    tool: Code,
    clicks: Vec<Point2>,
    on_edges: Vec<Point2>,
}

/// A POINT A DRAWING TOOL PUTS ON A GREY EDGE TAKES NOTHING INTO THE SKETCH: the end of a line, the centre of a circle
/// and the corner of a rectangle clicked on an edge of the block under the sketch stand there, and no edge is
/// projected - an edge comes into the sketch by the projection tool alone. Reported behaviour: a line drawn on a face
/// brought a line of construction from the far side of the body with it.
#[test]
fn a_point_put_on_a_grey_edge_takes_nothing_into_the_sketch() {
    let rows = [
        Drawn {
            name: "a line from the corner (40, 0) to the middle of the far edge",
            tool: code!("line"),
            clicks: vec![Point2 { x: 40.0, y: 0.0 }, Point2 { x: 20.0, y: 30.0 }],
            on_edges: vec![Point2 { x: 40.0, y: 0.0 }, Point2 { x: 20.0, y: 30.0 }],
        },
        Drawn {
            name: "a circle centred on the near edge",
            tool: code!("circle"),
            clicks: vec![Point2 { x: 20.0, y: 0.0 }, Point2 { x: 26.0, y: 8.0 }],
            on_edges: vec![Point2 { x: 20.0, y: 0.0 }],
        },
        Drawn {
            name: "a rectangle from the near edge into the face",
            tool: code!("rect"),
            clicks: vec![Point2 { x: 10.0, y: 0.0 }, Point2 { x: 30.0, y: 20.0 }],
            on_edges: vec![Point2 { x: 10.0, y: 0.0 }],
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut driver = on_block_top("edge-taken-in");
        let tool = driver.tool("sketch", row.tool).expect("the drawing tool");
        driver.take(&tool).expect("taken");
        for at in &row.clicks {
            driver.click_aim(&Aim::Sheet(*at)).expect("a click of the shape");
        }
        driver.put_down().expect("put down");
        let found = taken(&mut driver);
        driver.quit();
        if found.projections != 0 {
            faults.push(format!("{}: {} edges taken in by a drawing", row.name, found.projections));
        }
        for at in &row.on_edges {
            if !found.points.iter().any(|p| p.distance(*at) < 1e-6) {
                faults.push(format!("{}: no point stands on the edge at {at:?}", row.name));
            }
        }
    }
    assert!(faults.is_empty(), "points put on a grey edge:\n{}", faults.join("\n"));
}

/// What a tool of the Sketch did with the far edge of the top of the block under the sketch.
#[derive(Debug, Default)]
struct OnTheEdge {
    /// Pixels changed along the far edge, 14 mm from the pointer, when the pointer came to rest on the edge.
    lit: usize,
    /// Whether a slot of the tool took a thing of a body.
    took_body: bool,
    /// The projections the sketch gained by the click and Enter.
    projections: usize,
}

/// The projections the open sketch holds.
fn projections(driver: &mut Driver) -> usize {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| read.doc().sketch(sketch).map_or(0, |held| held.projections.len()))
        .expect("the program runs")
}

/// Whether a slot of the tool in hand holds a thing of a body: a face, an edge, a vertex, an axis of one.
fn holds_body(driver: &Driver) -> bool {
    driver
        .harness()
        .held(|tool| {
            tool.state
                .slots
                .values()
                .flat_map(qymcad_tool::SlotFill::values)
                .any(|value| value.stands_on().is_some_and(|picked| matches!(picked.item, ItemRef::Body(_))))
        })
        .unwrap_or(false)
}

/// The tool `tool` taken on the sketch on the top of the block: the pointer rested on the face, then on the far edge
/// at (20, 30) - the pixels along the edge at (6, 30) compared, clear of the marks of a snap at the pointer - then the
/// edge clicked and Enter pressed; the steps it made undone after. `None` when the tool is not taken with nothing
/// selected.
fn on_the_far_edge(driver: &mut Driver, tool: &ToolId) -> Option<OnTheEdge> {
    let sheet =
        |driver: &mut Driver, at: Point2| driver.sheet_on_screen(at).expect("the sketch open").expect("on screen");
    let face = sheet(driver, Point2 { x: 20.0, y: 15.0 });
    let edge = sheet(driver, Point2 { x: 20.0, y: 30.0 });
    let along = sheet(driver, Point2 { x: 6.0, y: 30.0 });
    let steps = driver.undo_steps().expect("the steps");
    let before = projections(driver);
    match driver.take(tool) {
        Ok(()) => {}
        Err(DriverError::NotTaken { .. }) => return None,
        Err(error) => panic!("{tool:?} not taken: {error}"),
    }
    let away = super::resting_at(driver, face);
    let near = super::resting_at(driver, edge);
    let lit = super::changed_near(&super::Shots { before: &away, after: &near }, along, 2.0);
    driver.click_aim(&Aim::Edge(Point3 { x: 20.0, y: 30.0, z: 10.0 })).expect("the far edge clicked");
    driver.settle().expect("settled");
    let took_body = holds_body(driver);
    // a tool that waits for more than one click refuses Enter: what it did with the edge is read all the same
    let _entered = driver.enter();
    driver.put_down().expect("put down");
    let found = OnTheEdge { lit, took_body, projections: projections(driver).saturating_sub(before) };
    while driver.undo_steps().expect("the steps") > steps {
        driver.undo().expect("undo");
    }
    driver.settle().expect("settled");
    Some(found)
}

/// NO TOOL BUT THE PROJECTION TAKES AN EDGE OF THE BODY UNDER THE SKETCH: on the sketch seated on the top of the block,
/// every tool of the Sketch a command takes - the projection aside - with the pointer resting on the far edge of the
/// top lights nothing along it, a click there takes nothing of the body, and Enter lays no projection; the projection
/// itself lights the edge and takes it (the guard that the light is seen). An edge comes into a sketch by the
/// projection alone. Reported behaviour: the dimension tool lit the edges of the model in a sketch, took one and laid
/// its projection as construction by itself.
#[test]
fn no_tool_but_the_projection_takes_an_edge_of_the_body_under_the_sketch() {
    let mut driver = on_block_top("only-projection-takes-edges");
    let project = driver.tool("sketch", code!("project")).expect("the projection");
    let tools: Vec<ToolId> = driver
        .harness()
        .contracts()
        .into_iter()
        .filter(|contract| contract.taken == TakenBy::Command && contract.tool.bench.to_string() == "sketch")
        .map(|contract| contract.tool)
        .collect();
    let guard = on_the_far_edge(&mut driver, &project).expect("the projection taken");
    let mut faults = Vec::new();
    let mut ran = Vec::new();
    for tool in tools.iter().filter(|tool| **tool != project) {
        let Some(found) = on_the_far_edge(&mut driver, tool) else { continue };
        ran.push(tool.tool.as_str().to_owned());
        if found.lit != 0 || found.took_body || found.projections != 0 {
            faults.push(format!("{}: {found:?}", tool.tool.as_str()));
        }
    }
    driver.quit();
    assert!(guard.lit > 0 && guard.took_body, "GUARD: the projection lights and takes the far edge: {guard:?}");
    assert!(ran.iter().any(|tool| tool == "dim"), "GUARD: the dimension tool ran among {ran:?}");
    assert!(faults.is_empty(), "tools that took an edge of the body:\n{}", faults.join("\n"));
}

/// AN EDGE OF THE BODY IS MEASURED ONCE THE PERSON PROJECTS IT: on the sketch seated on the top of the block, the far
/// edge of the top projected with the projection, then its line clicked with the dimension tool and the label put
/// above it - the sketch holds the one projection the person made and the length 40 laid on its line as a reference
/// (the body holds it), and the line is drawn in the colours of the scheme for a projection that follows its body.
#[test]
fn an_edge_of_the_body_is_measured_once_the_person_projects_it() {
    let mut driver = on_block_top("edge-measured-after-projection");
    let project = driver.tool("sketch", code!("project")).expect("the projection");
    driver.take(&project).expect("taken");
    driver.click_aim(&Aim::Edge(Point3 { x: 20.0, y: 30.0, z: 10.0 })).expect("the far edge");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let scene = driver.view().expect("the program runs").scene;
    let follows = scene
        .sketches()
        .iter()
        .flat_map(|sketch| sketch.curves.iter())
        .filter(|curve| curve.source == qymcad_scene::CurveSource::FollowsBody)
        .count();
    // what the projection laid stays selected, and a tool takes what is selected: cleared, the dimension takes the
    // clicks alone
    driver.clear_selection().expect("the selection cleared");
    let dim = driver.tool("sketch", code!("dim")).expect("the dimension tool");
    driver.take(&dim).expect("taken");
    // the line clicked off its middle: a click on the middle takes the point there
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 30.0 })).expect("the projected line clicked");
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 40.0 })).expect("the label put above");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let found = taken(&mut driver);
    driver.quit();
    assert!(
        found.projections == 1
            && found.all_construction
            && matches!(found.references.as_slice(), [length] if (length - 40.0).abs() < 1e-6),
        "the far edge projected, then dimensioned: {found:?}"
    );
    assert_eq!(follows, 1, "the line the linked projection laid is drawn as one the body holds");
}

/// NOTHING OF THE BODY UNDER THE SKETCH IS PICKED WITH NOTHING IN HAND: on the sketch seated on the top of the block,
/// nothing in hand, a click on the middle of the far edge of the top (20, 30) on the sheet, on the top face and on that
/// edge aimed in the view selects nothing of the body - a thing of a body is not part of the sketch until the person
/// projects it. Reported behaviour: with "In context" or the bodies shown, the Select tool picked the edges and faces
/// of the bodies in a sketch.
#[test]
fn nothing_of_the_body_under_the_sketch_is_picked_with_nothing_in_hand() {
    let mut driver = on_block_top("edge-not-picked");
    let aims = [
        Aim::Sheet(Point2 { x: 20.0, y: 30.0 }),
        Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 }),
        Aim::Edge(Point3 { x: 20.0, y: 30.0, z: 10.0 }),
    ];
    let mut picked: Vec<String> = Vec::new();
    for aim in &aims {
        driver.click_aim(aim).expect("clicked");
        driver.settle().expect("settled");
        picked.extend(
            driver
                .harness()
                .read(|read| {
                    read.selection().items().iter().map(|item| format!("{aim:?}: {item:?}")).collect::<Vec<_>>()
                })
                .unwrap_or_default(),
        );
    }
    driver.quit();
    assert!(
        !picked.iter().any(|item| item.contains("Body")),
        "a thing of the body was picked with nothing in hand: {picked:?}"
    );
}

/// A DIMENSION REOPENED LIGHTS NO EDGE OF THE BODY UNDER THE SKETCH: on the sketch seated on the top of the block, a
/// line from (5, 5) to (15, 5) dimensioned and its label double-clicked - the dimension's box open, a tool in hand
/// with no slot to click into - the pointer resting on the far edge of the top lights nothing along it. Reported
/// behaviour: editing a dimension, the pointer lit the edges of the part behind the sketch.
#[test]
fn a_dimension_reopened_lights_no_edge_of_the_body_under_the_sketch() {
    let mut driver = on_block_top("dim-reopened-lights-no-edge");
    let line = driver.tool("sketch", code!("line")).expect("the line tool");
    let ends = vec![Aim::Sheet(Point2 { x: 5.0, y: 5.0 }), Aim::Sheet(Point2 { x: 15.0, y: 5.0 })];
    driver.use_tool(&qymcad_harness::ToolUse::drawn(line, ends)).expect("the line drawn");
    let dim = driver.tool("sketch", code!("dim")).expect("the dimension tool");
    driver.take(&dim).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 5.0 })).expect("the line clicked");
    for step in 6..=12 {
        let pos = driver.aim(&Aim::Sheet(Point2 { x: 10.0, y: f64::from(step) })).expect("on screen");
        driver.move_to(pos);
    }
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 12.0 })).expect("the place clicked");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let label = super::painted_on_sheet(&mut driver).into_iter().find(|run| run.words == "10").expect("the label 10");
    driver.double_click(egui::pos2(label.left + 4.0, label.bottom - 4.0)).expect("the label double-clicked");
    driver.settle().expect("settled");
    let reopened = driver.tool_in_hand().is_some();
    let sheet =
        |driver: &mut Driver, at: Point2| driver.sheet_on_screen(at).expect("the sketch open").expect("on screen");
    let face = sheet(&mut driver, Point2 { x: 20.0, y: 15.0 });
    let edge = sheet(&mut driver, Point2 { x: 20.0, y: 30.0 });
    let along = sheet(&mut driver, Point2 { x: 6.0, y: 30.0 });
    let away = super::resting_at(&mut driver, face);
    let near = super::resting_at(&mut driver, edge);
    let lit = super::changed_near(&super::Shots { before: &away, after: &near }, along, 2.0);
    driver.quit();
    assert!(reopened, "GUARD: the label double-clicked reopens the dimension");
    assert_eq!(lit, 0, "the edge of the body lit with the dimension reopened");
}
