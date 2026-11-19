//! AN EDIT OF A CONNECTED GRID LEAVES THE CONTOURS OF ITS CURVES DRAWN AFRESH: a grid of 12 level and 12 upright lines,
//! every line crossing the lines across it; one edit after another - a middle row moved up 7, moved on 25 across the
//! next row, the last column moved 40 off the grid, a column deleted, a line drawn across the cells, a row made
//! construction and made geometry again - and after each the contours of the sketch are those of a new sketch holding
//! its geometry lines, compared by how each closes and where its curves stand.

use qymcad_doc::{EntityKind, EntityRec, EntityUse, Id, SketchRec};
use qymcad_math::{Point2, Vec2};
use qymcad_ops::{
    DeleteItems, DrawShape, ItemTransform, LineBy, OpRequest, SetUse, Shape, SketchItems, SketchOp, Spot, Ties,
};

use crate::bench::Bench;
use crate::by_steps::{Compared, Seen, same, seen};
use crate::kit::{Leg, lines, transformed};

/// The contours of a new sketch holding the geometry lines of `sketch` where they stand.
fn afresh(bench: &mut Bench, sketch: Id<SketchRec>) -> Vec<Seen> {
    let held = bench.sketch_held(sketch);
    let at = |id| held.point_at(id).expect("an end");
    let legs: Vec<Leg> = held
        .entities
        .iter()
        .filter(|e| e.usage == EntityUse::Geometry)
        .filter_map(|e| {
            if let EntityKind::Line(ends) = e.kind {
                Some(Leg { from: at(ends.start), to: at(ends.end) })
            } else {
                None
            }
        })
        .collect();
    let fresh = bench.sketch();
    let _drawn = lines(bench, fresh, &legs);
    seen(bench, fresh)
}

/// A line drawn across the cells of `sketch`, from (5, 5) to (115, 115).
fn across(sketch: Id<SketchRec>) -> OpRequest {
    let line = LineBy { from: Spot::At(Point2 { x: 5.0, y: 5.0 }), to: Spot::At(Point2 { x: 115.0, y: 115.0 }) };
    OpRequest::Sketch(SketchOp::Draw(DrawShape {
        sketch,
        shape: Shape::Line(line),
        usage: EntityUse::Geometry,
        ties: Ties::None,
        under: Vec::new(),
    }))
}

/// The curve `line` of `sketch` made `usage`.
fn used(sketch: Id<SketchRec>, line: Id<EntityRec>, usage: EntityUse) -> OpRequest {
    OpRequest::Sketch(SketchOp::SetConstruction(SetUse { sketch, entities: vec![line], usage }))
}

#[test]
fn an_edit_of_a_grid_leaves_the_contours_of_its_curves_drawn_afresh() {
    let mut bench = Bench::new("ported-grid-edits");
    let sketch = bench.sketch();
    let grid = bench.grid(sketch, 12);
    let middle = grid.rows[5];
    let up = |y: f64| Vec2 { x: 0.0, y };
    let edits = [
        Edit {
            what: "a middle row moved up",
            request: transformed(sketch, vec![middle], ItemTransform::Move { by: up(7.0) }),
        },
        Edit {
            what: "the row moved across the next",
            request: transformed(sketch, vec![middle], ItemTransform::Move { by: up(25.0) }),
        },
        Edit {
            what: "the last column moved off the grid",
            request: transformed(sketch, vec![grid.columns[11]], ItemTransform::Move { by: Vec2 { x: 40.0, y: 0.0 } }),
        },
        Edit {
            what: "a column deleted",
            request: OpRequest::Sketch(SketchOp::DeleteItems(DeleteItems {
                sketch,
                items: SketchItems { entities: vec![grid.columns[4]], ..SketchItems::default() },
            })),
        },
        Edit { what: "a line drawn across the cells", request: across(sketch) },
        Edit { what: "a row made construction", request: used(sketch, grid.rows[2], EntityUse::Construction) },
        Edit { what: "the row made geometry again", request: used(sketch, grid.rows[2], EntityUse::Geometry) },
    ];
    let mut faults = Vec::new();
    let mut compare = |bench: &mut Bench, what: &str| {
        let made = seen(bench, sketch);
        let fresh = afresh(bench, sketch);
        if !same(&Compared { made: &made, fresh: &fresh }) {
            faults.push(format!("{what}: {} contours against {} drawn afresh", made.len(), fresh.len()));
        }
    };
    compare(&mut bench, "the grid drawn");
    for edit in &edits {
        let _done = bench.run(&edit.request);
        compare(&mut bench, edit.what);
    }
    assert!(faults.is_empty(), "the contours of an edit of a grid:\n{}", faults.join("\n"));
}

/// An edit of the grid and what it is.
struct Edit {
    what: &'static str,
    request: OpRequest,
}
