//! A SKETCH AND A DATUM STAND WHERE THEY STOOD WHILE WHAT THEY STAND ON IS NOT BUILT: a block 20 x 20 x 10, a post
//! 10 x 10 x 20 added to it, a datum plane on the top of the post and a sketch on that top. The post rolled back past
//! the bar, or switched off: the plane and the sketch are built, at the height of the top they last stood on (20),
//! marked as standing aside, never as a support lost; the post brought back, they stand on it again, unmarked.
//! Reported behaviour: a datum on a face of an operation switched off vanished as unbuilt.

use qymcad_doc::{AnyId, BarAt, Id, Node, NodeState, OffsetBase, TopoRef};
use qymcad_math::Vec3;
use qymcad_ops::{NodeStateChange, OpRequest, SketchSeat, TimelineOp};
use qymcad_rebuild::{BodyKey, DatumPlace, NodeNote, NodeOutcome};

use crate::bench::{Bench, datum, plane_from, plane_made};

/// How the post is taken away.
#[derive(Clone, Copy, Debug)]
enum Away {
    /// The bar rolled back to the block.
    PastBar,
    /// The post switched off.
    Suppressed,
}

/// A holder looked at: what it is, and its node.
struct Holder {
    what: &'static str,
    node: Id<Node>,
}

/// The height of the top of the post.
const TOP: f64 = 20.0;

#[test]
fn a_sketch_and_a_datum_on_a_support_not_built_stand_where_they_stood_marked_aside() {
    let mut faults = Vec::new();
    for away in [Away::PastBar, Away::Suppressed] {
        let mut bench = Bench::new(&format!("seat-aside-{away:?}"));
        let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
        let post = bench.block(Vec3 { x: 10.0, y: 10.0, z: TOP });
        let top = bench.top_face(BodyKey::own(post));
        let picked = TopoRef::picks(vec![bench.pick(post, top)]);
        let plane = plane_made(&bench.run(&datum(&bench, plane_from(OffsetBase::Face(picked), 0.0))))
            .expect("the plane on the post");
        let face = bench.face_ref(post, top);
        let sketch = bench.sketch_on(SketchSeat::Face(face));
        bench.settle();
        let node_of = |bench: &Bench, id: AnyId| {
            bench.doc(|doc| qymcad_doc::node_holding(doc, id).map(|node| node.id)).expect("its node")
        };
        let plane_node = node_of(&bench, AnyId::Plane(plane));
        let sketch_node = node_of(&bench, AnyId::Sketch(sketch));
        let away_request = match away {
            Away::PastBar => OpRequest::Timeline(TimelineOp::SetBar(BarAt::After(block))),
            Away::Suppressed => {
                OpRequest::Timeline(TimelineOp::SetState(NodeStateChange { node: post, state: NodeState::Suppressed }))
            }
        };
        let _away = bench.run(&away_request);
        bench.settle();
        let height = |bench: &Bench| {
            let read = bench.derived();
            let plane_at = match read.datums().get(&AnyId::Plane(plane)) {
                Some(DatumPlace::Plane(qymcad_ops::PlacedPlane { frame, .. })) => Some(frame.origin.z),
                Some(DatumPlace::Axis(_) | DatumPlace::Point(_)) | None => None,
            };
            let sketch_at = read.sketch(sketch).map(|s| s.seat.origin.z);
            [plane_at, sketch_at]
        };
        let holders = [Holder { what: "plane", node: plane_node }, Holder { what: "sketch", node: sketch_node }];
        for holder in &holders {
            let state = bench.derived().node(holder.node);
            let marked = state.is_some_and(|n| {
                n.outcome == NodeOutcome::Built
                    && n.notes.contains(&NodeNote::SeatAside)
                    && !n.notes.contains(&NodeNote::SeatLost)
            });
            if !marked {
                let what = holder.what;
                faults.push(format!("{away:?}: the {what} stands {:?}", state.map(|n| &n.outcome)));
            }
        }
        if height(&bench).iter().any(|at| at.is_none_or(|z| (z - TOP).abs() > 1e-6)) {
            faults.push(format!("{away:?}: away, they stand at {:?}", height(&bench)));
        }
        let back = match away {
            Away::PastBar => OpRequest::Timeline(TimelineOp::SetBar(BarAt::EndOf(bench.part()))),
            Away::Suppressed => {
                OpRequest::Timeline(TimelineOp::SetState(NodeStateChange { node: post, state: NodeState::Active }))
            }
        };
        let _back = bench.run(&back);
        bench.settle();
        for holder in &holders {
            let notes = bench.derived().node(holder.node).map(|n| n.notes.clone()).unwrap_or_default();
            if notes.contains(&NodeNote::SeatAside) {
                faults.push(format!("{away:?}: brought back, still marked aside"));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A SUPPORT DELETED IS LOST, WHATEVER ELSE STANDS ASIDE: the same block, post, plane and sketch, and a second post
/// beside them switched off; the post under the plane and the sketch deleted alone - the sketch and the plane stand
/// where they stood, marked as a support lost (the question of a lost support is asked), never as standing aside and
/// never refused: what they stood on is gone, not rolled back, and neither is a step of the history. Reported
/// behaviour: with any node of the part switched off, a support deleted was taken for one standing aside and the
/// question was never asked; the plane went red where the sketch stood.
#[test]
fn a_support_deleted_is_lost_not_aside_while_another_node_is_switched_off() {
    let mut bench = Bench::new("seat-deleted-beside-switched-off");
    let _block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let post = bench.block(Vec3 { x: 10.0, y: 10.0, z: TOP });
    let top = bench.top_face(BodyKey::own(post));
    let picked = TopoRef::picks(vec![bench.pick(post, top)]);
    let plane = plane_made(&bench.run(&datum(&bench, plane_from(OffsetBase::Face(picked), 0.0))))
        .expect("the plane on the post");
    let face = bench.face_ref(post, top);
    let sketch = bench.sketch_on(SketchSeat::Face(face));
    let other = bench.block(Vec3 { x: 2.0, y: 2.0, z: 30.0 });
    let _off = bench
        .run(&OpRequest::Timeline(TimelineOp::SetState(NodeStateChange { node: other, state: NodeState::Suppressed })));
    bench.settle();
    let deleted = bench
        .doc(|doc| {
            qymcad_ops::delete_request(
                doc,
                &[qymcad_doc::ItemRef::Record(AnyId::Node(post))],
                qymcad_ops::Cascade::Alone,
            )
        })
        .expect("a delete of the post");
    let _gone = bench.run(&deleted);
    bench.settle();
    let node_of = |id: AnyId| bench.doc(|doc| qymcad_doc::node_holding(doc, id).map(|node| node.id));
    let plane_state = node_of(AnyId::Plane(plane)).and_then(|node| bench.derived().node(node));
    let sketch_state = node_of(AnyId::Sketch(sketch)).and_then(|node| bench.derived().node(node));
    let lost =
        sketch_state.is_some_and(|n| n.notes.contains(&NodeNote::SeatLost) && !n.notes.contains(&NodeNote::SeatAside));
    let plane_lost = plane_state.is_some_and(|n| {
        n.outcome == NodeOutcome::Built
            && n.notes.contains(&NodeNote::SeatLost)
            && !n.notes.contains(&NodeNote::SeatAside)
    });
    assert!(
        lost && plane_lost,
        "the sketch {:?}, the plane {:?}",
        sketch_state.map(|n| &n.notes),
        plane_state.map(|n| &n.outcome)
    );
}
