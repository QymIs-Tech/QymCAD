//! A step that takes away the support of a sketch asks the person what to do with it, once: the block a sketch stands
//! on deleted alone raises the question naming that sketch; answered, it is gone; a further step that loses no other
//! support, an undo and a redo raise none; the plane laid where the sketch stands holds it there, unmarked.

use qymcad_doc::{Combine, Id, Node, SketchRec};
use qymcad_math::Vec3;
use qymcad_ops::{Cascade, DeleteNode, OpRequest, SketchOp, SketchSeat, TimelineOp};
use qymcad_session::SeatLostQuestion;

use crate::bench::{Bench, Block, UP};

/// The question about sketches without their support the session holds, if any.
fn asked(bench: &Bench) -> Option<SeatLostQuestion> {
    bench.session.seat_lost()
}

/// A block 20 x 20 x 10 and a sketch of a square on its top: the block's node and the sketch.
struct OnTop {
    block: Id<Node>,
    sketch: Id<SketchRec>,
}

/// The block and the sketch on its top.
fn on_top(bench: &mut Bench) -> OnTop {
    let block = bench.box_primitive(Block {
        size: Vec3 { x: 20.0, y: 20.0, z: 10.0 },
        at: Vec3::ZERO,
        combine: Combine::NewBody,
    });
    let top = bench.face_towards(block, UP);
    let face = bench.face_ref(block, top);
    let sketch = bench.sketch_on(SketchSeat::Face(face));
    bench.square(sketch, 3.0);
    OnTop { block, sketch }
}

/// The notes the rebuild left on the node of `sketch`.
fn marked(bench: &Bench, sketch: Id<SketchRec>) -> Option<Vec<qymcad_rebuild::NodeNote>> {
    let read = bench.session.read();
    let node = qymcad_doc::node_holding(read.doc(), qymcad_doc::AnyId::Sketch(sketch)).map(|node| node.id)?;
    read.derived().node(node).map(|built| built.notes.clone())
}

#[test]
fn a_step_that_takes_away_the_support_of_a_sketch_asks_about_it_once() {
    let mut bench = Bench::new("seat-lost-asked");
    let made = on_top(&mut bench);
    let mut faults = Vec::new();
    if asked(&bench).is_some() {
        faults.push("asked before anything was lost".to_owned());
    }
    let stood = qymcad_ops::DerivedFacts::sketch_plane(&bench.session.read().facts(), made.sketch);
    let gone = OpRequest::Timeline(TimelineOp::Delete(DeleteNode { node: made.block, dependents: Cascade::Alone }));
    let _done = bench.run(&gone);
    bench.settle();
    let first = asked(&bench);
    if first.as_ref().map(|q| q.sketches.clone()) != Some(vec![made.sketch]) {
        let notes = marked(&bench, made.sketch);
        let plane = bench.sketch_held(made.sketch).plane;
        faults.push(format!(
            "the block deleted: asked {first:?}, not about {:?}; its notes {notes:?}, on {plane:?}",
            made.sketch
        ));
    }
    bench.session.seats_answered();
    if asked(&bench).is_some() {
        faults.push("the question stays after its answer".to_owned());
    }
    // a step that loses no other support: the sketch still stands without its own, already asked about
    let other = bench.sketch();
    bench.square(other, 2.0);
    bench.settle();
    if let Some(again) = asked(&bench) {
        faults.push(format!("a step that lost nothing asked {again:?}"));
    }
    bench.undo_steps(3);
    bench.redo_steps(3);
    bench.settle();
    if let Some(again) = asked(&bench) {
        faults.push(format!("an undo and a redo asked {again:?}"));
    }
    let placed = qymcad_ops::DerivedFacts::sketch_plane(&bench.session.read().facts(), made.sketch);
    let answer = bench.session.run(&OpRequest::Sketch(SketchOp::PlaneWhereItStands(made.sketch)));
    bench.settle();
    if !matches!(answer, qymcad_session::OpOutcome::Done { .. }) {
        faults.push(format!("a plane where it stands: {answer:?}; the sketch placed at {placed:?}"));
    }
    let marked = marked(&bench, made.sketch).map(|notes| notes.contains(&qymcad_rebuild::NodeNote::SeatLost));
    if marked != Some(false) {
        faults.push(format!("on its own plane the sketch is marked {marked:?}"));
    }
    if let Some(again) = asked(&bench) {
        faults.push(format!("the plane laid asked {again:?}"));
    }
    let stands = qymcad_ops::DerivedFacts::sketch_plane(&bench.session.read().facts(), made.sketch);
    let same = stood.is_some_and(|was| {
        stands.is_some_and(|now| was.origin.distance(now.origin) < 1e-6 && (was.x.get() - now.x.get()).length() < 1e-9)
    });
    if !same {
        faults.push(format!("on its own plane the sketch stands at {stands:?}, it stood at {stood:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
