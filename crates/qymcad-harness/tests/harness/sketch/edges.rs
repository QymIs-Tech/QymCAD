//! A GREY EDGE OF THE BODY UNDER THE SKETCH TAKES WHAT IS PUT ON IT: an end of a line, a corner of a rectangle or the
//! centre of a circle clicked on an edge of the body the sketch stands on takes the edge into the sketch first, as
//! construction that follows the body, and the point put there is held to it - coincident with its end, on it along
//! it - so what is drawn moves with the body. A grey edge clicked first with the dimension tool is taken in the same
//! way and the dimension laid on it, a reference of what the body holds.
//!
//! Reported behaviour: "even without projecting, tie to the edges of the face (the thin grey ones) - at a rebuild
//! everything falls apart": a point put on a grey edge was held by nothing, and the body moved away from under it.
//!
//! On the sketch seated on the top of the 40 x 30 x 10 block the sheet's x and y are the world's: the near edge of the
//! top runs from (0, 0) to (40, 0), the far one from (0, 30) to (40, 30). The corner (0, 0) is the sketch's origin, a
//! point of the sketch, so the checks click the other corners.

use std::collections::BTreeSet;

use qymcad_doc::{ConstraintKind, DimMode, EntityUse, Id, SketchPointRec, ValueInput};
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

/// What the open sketch holds of the edges taken in and of the points held to them.
#[derive(Debug, Default)]
struct Taken {
    /// How many projections it holds.
    projections: usize,
    /// Whether every curve of a projection is construction.
    all_construction: bool,
    /// Where each point stands that is no point of a projection and is held to one by a constraint.
    held: Vec<Point2>,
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
            let mut points = BTreeSet::new();
            let mut references = Vec::new();
            for constraint in held.constraints.iter() {
                let mut touched = Vec::new();
                constraint.kind.each_point(&mut |point| touched.push(point));
                if !touched.iter().any(|p| projected.contains(p)) {
                    continue;
                }
                if let Some(dimension) = constraint.dimension() {
                    if let (DimMode::Driven, ValueInput::Literal(number)) = (dimension.mode, dimension.value.input()) {
                        references.push(*number);
                    }
                    continue;
                }
                if matches!(constraint.kind, ConstraintKind::Fixed { .. }) {
                    continue;
                }
                points.extend(touched.into_iter().filter(|p| !projected.contains(p)));
            }
            let held_at = points.iter().filter_map(|id| held.point_at(*id)).collect();
            Taken { projections: held.projections.len(), all_construction, held: held_at, references }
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

/// THE POINTS A DRAWING TOOL PUTS ON A GREY EDGE ARE HELD TO THE EDGE TAKEN IN: as the released drawing tools did
/// (`auto_project_under` from the line's ends, the corners of a rectangle by two corners or by the centre, the centre
/// of a circle by its centre), each edge clicked is projected into the sketch as construction and the point put there
/// is held to it. A point put inside the face takes nothing in.
#[test]
fn a_point_put_on_a_grey_edge_takes_the_edge_in_and_is_held_to_it() {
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
        if found.projections != row.on_edges.len() || !found.all_construction {
            faults.push(format!(
                "{}: {} projections (construction: {}), wanted {} of construction",
                row.name,
                found.projections,
                found.all_construction,
                row.on_edges.len()
            ));
        }
        for at in &row.on_edges {
            if !found.held.iter().any(|h| h.distance(*at) < 1e-6) {
                faults
                    .push(format!("{}: the point at {at:?} is held to no edge taken in ({:?})", row.name, found.held));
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
