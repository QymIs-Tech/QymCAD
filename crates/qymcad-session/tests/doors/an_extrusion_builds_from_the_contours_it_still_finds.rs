//! AN OPERATION BUILDS FROM THE CONTOURS IT STILL FINDS: a square and a circle apart in one sketch, extruded, turned
//! about the sketch's Y axis or swept along an upright edge of a block together, then a line of the square deleted or
//! turned into construction. The operation stands built of the circle alone, said in a yellow note of one contour lost
//! of two - in the running program and in the file saved and opened alike; with the circle gone too, nothing is left
//! and it is refused. Reported behaviour: four small tabs deleted from the sketch of a base left the base unbuilt, and
//! everything after it fell.

use qymcad_doc::{
    Axis2, Combine, EdgePath, EntityRec, EntityUse, Id, Node, RevolveAxis, RevolveFeature, SketchRec, SweepFeature,
    SweepPath, TopoRef, Turn, Value, Way,
};
use qymcad_math::{Point2, Vec2, Vec3};
use qymcad_ops::{OpRequest, SetUse, SketchItems, SketchOp};
use qymcad_rebuild::{NodeNote, NodeOutcome};

use crate::bench::{Bench, Circle, CurveKind, Rect, curves_of, delete_items};

/// The operation the two contours are built by.
#[derive(Clone, Copy, Debug)]
enum Operation {
    /// Extruded 6 up into the body of the part.
    Extrude,
    /// Turned a full turn about the sketch's Y axis, a body of its own.
    Revolve,
    /// Swept up along an upright edge of a block 10 x 10 x 30 beside them, a body of its own.
    Sweep,
}

/// How a line of the square is lost.
#[derive(Clone, Copy, Debug)]
enum Lost {
    /// Deleted from the sketch.
    Deleted,
    /// Turned into construction.
    Construction,
}

/// The curves `entities` of `sketch` lost as `how` says.
fn lose(bench: &mut Bench, sketch: Id<SketchRec>, entities: Vec<Id<EntityRec>>, how: Lost) {
    let request = match how {
        Lost::Deleted => delete_items(sketch, SketchItems { entities, ..SketchItems::default() }),
        Lost::Construction => {
            OpRequest::Sketch(SketchOp::SetConstruction(SetUse { sketch, entities, usage: EntityUse::Construction }))
        }
    };
    let _lost = bench.run(&request);
    bench.settle();
}

/// The node of `operation` over every contour of `sketch`.
fn built_by(bench: &mut Bench, sketch: Id<SketchRec>, operation: Operation) -> Id<Node> {
    let profiles: Vec<_> = bench.sketch_held(sketch).contours.ids().collect();
    match operation {
        Operation::Extrude => bench.extrude(sketch, 6.0),
        Operation::Revolve => bench.feature(qymcad_doc::FeatureKind::Revolve(RevolveFeature {
            profiles,
            faces: Vec::new(),
            axis: RevolveAxis::Sketch(Axis2::Y),
            turn: Turn { angle: Value::literal(360.0), way: Way::OneWay },
            combine: Combine::NewBody,
        })),
        Operation::Sweep => {
            let block = bench.block(Vec3 { x: 10.0, y: 10.0, z: 30.0 });
            let edge = bench
                .body(block)
                .built
                .edges()
                .iter()
                .find(|e| (e.start.z - e.end.z).abs() > 1.0)
                .map(|e| e.name)
                .expect("an upright edge of the block");
            let path = EdgePath { body: Bench::body_ref(block), edges: TopoRef::picks(vec![bench.pick(block, edge)]) };
            bench.feature(qymcad_doc::FeatureKind::Sweep(SweepFeature {
                profiles,
                faces: Vec::new(),
                path: SweepPath::Edges(path),
                combine: Combine::NewBody,
            }))
        }
    }
}

/// Whether `node` stands built and says `said`.
fn built_with(bench: &Bench, node: Id<Node>, said: &NodeNote) -> bool {
    let read = bench.session.read();
    read.derived()
        .node(node)
        .is_some_and(|state| matches!(state.outcome, NodeOutcome::Built) && state.notes.contains(said))
}

/// The note of an operation of two contours one of which lost its curves.
const ONE_OF_TWO_LOST: NodeNote = NodeNote::ContoursLost { asked: 2, lost: 1 };

#[test]
fn an_operation_whose_square_lost_a_line_stands_built_of_its_circle_and_says_one_contour_lost() {
    for operation in [Operation::Extrude, Operation::Revolve, Operation::Sweep] {
        for how in [Lost::Deleted, Lost::Construction] {
            let case = format!("{operation:?} {how:?}");
            let mut bench = Bench::new(&format!("what-is-left-{operation:?}-{how:?}"));
            let sketch = bench.sketch();
            bench.rect(sketch, Rect { centre: Point2 { x: 15.0, y: 0.0 }, half: Vec2 { x: 5.0, y: 5.0 } });
            bench.circle(sketch, Circle { centre: Point2 { x: 30.0, y: 0.0 }, radius: 4.0 });
            let node = built_by(&mut bench, sketch, operation);
            let whole = bench.session.read().derived().node(node).map(|s| s.outcome.clone());
            assert!(matches!(whole, Some(NodeOutcome::Built)), "GUARD {case}: it builds whole: {whole:?}");
            let line = curves_of(&bench.sketch_held(sketch), CurveKind::Line).into_iter().next().expect("a line");
            lose(&mut bench, sketch, vec![line], how);
            assert!(built_with(&bench, node, &ONE_OF_TWO_LOST), "{case} running: built of the circle, one of two lost");
            let opened = bench.reopened("what-is-left.qcad");
            assert!(built_with(&opened, node, &ONE_OF_TWO_LOST), "{case} opened: built of the circle, one of two lost");
            let circle = curves_of(&bench.sketch_held(sketch), CurveKind::Circle);
            lose(&mut bench, sketch, circle, how);
            let refused = bench
                .session
                .read()
                .derived()
                .node(node)
                .is_some_and(|s| matches!(s.outcome, NodeOutcome::Failed { .. }));
            assert!(refused, "{case}: with nothing left it is refused");
        }
    }
}
