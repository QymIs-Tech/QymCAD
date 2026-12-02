//! A GREY EDGE OF THE BODY UNDER THE SKETCH: an end of a line, a corner of a rectangle or the centre of a circle clicked
//! on an edge of the body the sketch stands on stands there and takes nothing into the sketch - an edge comes in by the
//! projection alone. A grey edge clicked first with the dimension tool is taken in as construction and the dimension
//! laid on it, a reference of what the body holds.
//!
//! On the sketch seated on the top of the 40 x 30 x 10 block the sheet's x and y are the world's: the near edge of the
//! top runs from (0, 0) to (40, 0), the far one from (0, 30) to (40, 30). The corner (0, 0) is the sketch's origin, a
//! point of the sketch, so the checks click the other corners.

use std::collections::BTreeSet;

use qymcad_doc::{DimMode, EntityUse, Id, SketchPointRec, ValueInput};
use qymcad_harness::{Driver, Fixture};
use qymcad_math::{Point2, Point3};
use qymcad_tool::{Aim, Code, code};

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

/// A GREY EDGE CLICKED FIRST WITH THE DIMENSION TOOL IS TAKEN IN AND THE DIMENSION LAID ON IT: as the released tool did
/// (`dim_click_inner` projected the edge under the first click as construction), the near edge of the top clicked and
/// the label put 10 below it lay one projection of construction and its length, 40, as a reference - the body holds
/// it, so a driving one would hold nothing of its own.
#[test]
fn a_grey_edge_clicked_with_the_dimension_tool_is_taken_in_and_measured_as_a_reference() {
    let mut driver = on_block_top("edge-dimensioned");
    let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Edge(Point3 { x: 20.0, y: 0.0, z: 10.0 })).expect("the near edge clicked");
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: -10.0 })).expect("the label put");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let found = taken(&mut driver);
    driver.quit();
    assert!(
        found.projections == 1
            && found.all_construction
            && matches!(found.references.as_slice(), [length] if (length - 40.0).abs() < 1e-6),
        "the near edge dimensioned: {found:?}"
    );
}

/// AN EDGE OF THE BODY UNDER THE SKETCH IS NOT PICKED WITH NOTHING IN HAND: on the sketch seated on the top of the
/// block, nothing in hand, a click on the middle of the far edge of the top (20, 30) selects nothing of the body - the
/// edge is not part of the sketch until the person projects it. Reported behaviour: with "In context" or the bodies
/// shown, the Select tool picked the edges and faces of the bodies in a sketch.
#[test]
fn an_edge_of_the_body_under_the_sketch_is_not_picked_with_nothing_in_hand() {
    let mut driver = on_block_top("edge-not-picked");
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 30.0 })).expect("the far edge clicked");
    driver.settle().expect("settled");
    let picked: Vec<String> = driver
        .harness()
        .read(|read| read.selection().items().iter().map(|item| format!("{item:?}")).collect())
        .unwrap_or_default();
    driver.quit();
    assert!(
        !picked.iter().any(|item| item.contains("Body")),
        "an edge of the body was picked with nothing in hand: {picked:?}"
    );
}
