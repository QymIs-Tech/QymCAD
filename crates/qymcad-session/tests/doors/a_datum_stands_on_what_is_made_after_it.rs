//! A DATUM STANDS ON WHAT IS MADE AFTER IT: a datum plane 10 above the XY plane made first, a square sketched on it
//! and extruded, then a post and a second datum plane made after them. The first plane is placed again on the top of
//! the post or on the second plane, or a new plane on the top of the post or a new axis along its edge is made at a
//! place before it - each is done,
//! the plane and what is built on it moving past what it reads now, and the part builds whole; undone, the order is as
//! it was, and redone as the move left it. Placed on the top of the extrusion built on it, on a plane made from it, or
//! on a plane that reads the extrusion by the name of its face alone, it is refused in
//! words, nothing changed. Placed on the second plane standing past the rollback bar, it is done: the second plane,
//! no step of the history, is lifted above it, the bar and the operations stay.
//! Reported behaviour: a datum placed on a face made after it was refused by the order of building, as a step of the
//! history it is not, and a datum on a face made after it left the part unbuilt.

use qymcad_doc::{AnyId, AxisDef, BarAt, BasePlane, DatumBody, Id, Node, NodePlace, OffsetBase, PlaneRec, TopoRef};
use qymcad_math::{Point2, Vec2, Vec3};
use qymcad_ops::{ChangeDatum, DatumShape, FeatureOp, NewDatum, OpRequest, SketchSeat, TimelineOp};
use qymcad_rebuild::{BodyKey, NodeOutcome};
use qymcad_session::OpOutcome;

use crate::bench::{Bench, Rect, datum, order_place, plane_from, plane_made};

/// What is asked of the datums.
#[derive(Clone, Copy, Debug)]
enum Asked {
    /// The first plane placed 0 from the top face of the post.
    FirstOnTheTopOfThePost,
    /// The first plane placed 5 from the second plane.
    FirstOnTheSecondPlane,
    /// A new plane on the top face of the post, asked to stand right past the extrusion, before the post.
    NewOnTheTopOfThePostBeforeIt,
    /// A new axis along an upright edge of the post, asked to stand right past the extrusion, before the post.
    NewAxisOnAnEdgeOfThePostBeforeIt,
    /// The first plane placed 0 from the top face of the extrusion built on it.
    FirstOnItsOwnExtrusion,
    /// A third plane made 5 from the first, then the first placed 5 from it.
    FirstOnAPlaneMadeFromIt,
    /// A plane on the top of the extrusion made right past it, then the first plane placed 5 from it: that plane reads
    /// the extrusion by the name of its face alone.
    FirstOnAPlaneOnItsExtrusionByName,
    /// The first plane placed 5 from the second plane with the rollback bar rolled back to the extrusion.
    FirstOnTheSecondPlanePastTheBar,
}

/// What the request is answered with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    /// Done, the part built whole.
    Done,
    /// Refused in the words that the datum's base is built on it, nothing changed.
    RefusedAsBuiltOnIt,
    /// Refused in the words of the rollback bar, nothing changed.
    RefusedPastTheBar,
}

/// A row of the table: what is asked and the answer wanted.
struct Row {
    asked: Asked,
    wanted: Answer,
}

/// The part as the probe builds it.
struct Part {
    first: Id<PlaneRec>,
    extrusion: Id<Node>,
    post: Id<Node>,
    second: Id<PlaneRec>,
}

/// A datum plane 10 above XY, a square 6 wide at (20, 0) sketched on it and extruded 5, a post 4 x 4 x 20 about the
/// origin and a datum plane 30 above XY, made in that order.
fn part(bench: &mut Bench) -> Part {
    let first = plane_made(&bench.run(&datum(bench, plane_from(OffsetBase::World(BasePlane::Xy), 10.0))))
        .expect("the first plane");
    let sketch = bench.sketch_on(SketchSeat::Datum(first));
    bench.rect(sketch, Rect { centre: Point2 { x: 20.0, y: 0.0 }, half: Vec2 { x: 3.0, y: 3.0 } });
    let extrusion = bench.extrude(sketch, 5.0);
    let post = bench.block(Vec3 { x: 4.0, y: 4.0, z: 20.0 });
    let second = plane_made(&bench.run(&datum(bench, plane_from(OffsetBase::World(BasePlane::Xy), 30.0))))
        .expect("the second plane");
    Part { first, extrusion, post, second }
}

/// A plane `offset` from the top face of the body `node` made, read on that body as the datum tool reads it.
fn on_top_of(bench: &Bench, node: Id<Node>, offset: f64) -> DatumShape {
    let face = OffsetBase::Face(TopoRef::picks(vec![bench.pick(node, bench.top_face(BodyKey::own(node)))]));
    plane_from(face, offset)
}

/// A request of the probe: what it asks, the datum that moves (`None`: the datum it makes) and the record whose node
/// it reads then.
struct Asking {
    request: OpRequest,
    moves: Option<AnyId>,
    reads: AnyId,
}

/// The node holding the first plane of `part`.
fn first_node(bench: &Bench, part: &Part) -> Id<Node> {
    bench.doc(|doc| qymcad_doc::node_holding(doc, AnyId::Plane(part.first)).expect("its node").id)
}

/// The request of `asked` on `part`, what it stands on made first.
fn request(bench: &mut Bench, part: &Part, asked: Asked) -> Asking {
    let node = first_node(bench, part);
    let change = |shape: DatumShape| OpRequest::Feature(FeatureOp::ChangeDatum(Box::new(ChangeDatum { node, shape })));
    let first = Some(AnyId::Plane(part.first));
    match asked {
        Asked::FirstOnAPlaneMadeFromIt => {
            let third = plane_made(&bench.run(&datum(bench, plane_from(OffsetBase::Plane(part.first), 5.0))))
                .expect("the third plane");
            let reads = AnyId::Plane(third);
            Asking { request: change(plane_from(OffsetBase::Plane(third), 5.0)), moves: first, reads }
        }
        Asked::FirstOnAPlaneOnItsExtrusionByName => {
            let shape = on_top_of(bench, part.extrusion, 0.0);
            let new = NewDatum { shape, part: bench.part(), place: NodePlace::After(part.extrusion) };
            let on = plane_made(&bench.run(&OpRequest::Feature(FeatureOp::NewDatum(Box::new(new)))))
                .expect("the plane on the extrusion");
            bench.settle();
            assert!(bench.faults().is_empty(), "GUARD: the plane on the extrusion stands: {:?}", bench.faults());
            let reads = AnyId::Plane(on);
            Asking { request: change(plane_from(OffsetBase::Plane(on), 5.0)), moves: first, reads }
        }
        Asked::FirstOnTheSecondPlanePastTheBar => {
            let _rolled = bench.run(&OpRequest::Timeline(TimelineOp::SetBar(BarAt::After(part.extrusion))));
            let request = change(plane_from(OffsetBase::Plane(part.second), 5.0));
            Asking { request, moves: first, reads: AnyId::Plane(part.second) }
        }
        Asked::FirstOnTheTopOfThePost => {
            Asking { request: change(on_top_of(bench, part.post, 0.0)), moves: first, reads: AnyId::Node(part.post) }
        }
        Asked::FirstOnTheSecondPlane => Asking {
            request: change(plane_from(OffsetBase::Plane(part.second), 5.0)),
            moves: first,
            reads: AnyId::Plane(part.second),
        },
        Asked::FirstOnItsOwnExtrusion => Asking {
            request: change(on_top_of(bench, part.extrusion, 0.0)),
            moves: first,
            reads: AnyId::Node(part.extrusion),
        },
        Asked::NewAxisOnAnEdgeOfThePostBeforeIt => {
            // the post's own edges stand about the origin; the body it carries holds the extrusion's at x = 17..23 too
            let edge = bench
                .body(part.post)
                .built
                .edges()
                .iter()
                .find(|e| (e.start.z - e.end.z).abs() > 1.0 && e.start.x.abs() < 5.0)
                .map(|e| bench.pick(part.post, e.name))
                .expect("an upright edge of the post");
            let shape =
                DatumShape::Axis(AxisDef::FromEdge { edge: TopoRef::picks(vec![edge]), body: DatumBody::OfPart });
            let new = NewDatum { shape, part: bench.part(), place: NodePlace::After(part.extrusion) };
            Asking {
                request: OpRequest::Feature(FeatureOp::NewDatum(Box::new(new))),
                moves: None,
                reads: AnyId::Node(part.post),
            }
        }
        Asked::NewOnTheTopOfThePostBeforeIt => {
            let shape = on_top_of(bench, part.post, 0.0);
            let new = NewDatum { shape, part: bench.part(), place: NodePlace::After(part.extrusion) };
            Asking {
                request: OpRequest::Feature(FeatureOp::NewDatum(Box::new(new))),
                moves: None,
                reads: AnyId::Node(part.post),
            }
        }
    }
}

#[test]
fn a_datum_is_placed_on_what_is_made_after_it_and_the_part_builds_whole() {
    let table = [
        Row { asked: Asked::FirstOnTheTopOfThePost, wanted: Answer::Done },
        Row { asked: Asked::FirstOnTheSecondPlane, wanted: Answer::Done },
        Row { asked: Asked::NewOnTheTopOfThePostBeforeIt, wanted: Answer::Done },
        Row { asked: Asked::NewAxisOnAnEdgeOfThePostBeforeIt, wanted: Answer::Done },
        Row { asked: Asked::FirstOnItsOwnExtrusion, wanted: Answer::RefusedAsBuiltOnIt },
        Row { asked: Asked::FirstOnAPlaneMadeFromIt, wanted: Answer::RefusedAsBuiltOnIt },
        Row { asked: Asked::FirstOnAPlaneOnItsExtrusionByName, wanted: Answer::RefusedAsBuiltOnIt },
        Row { asked: Asked::FirstOnTheSecondPlanePastTheBar, wanted: Answer::Done },
    ];
    for Row { asked, wanted } in table {
        let mut bench = Bench::new(&format!("datum-on-what-is-after-{asked:?}"));
        let part = part(&mut bench);
        assert!(bench.faults().is_empty(), "GUARD {asked:?}: the part builds whole: {:?}", bench.faults());
        let asking = request(&mut bench, &part, asked);
        let before = bench.doc(|doc| doc.timeline().order().to_vec());
        let outcome = bench.outcome(&asking.request);
        let answer = if matches!(outcome, OpOutcome::Done { .. }) {
            Answer::Done
        } else if matches!(&outcome, OpOutcome::Refused(refusal) if format!("{refusal:?}").contains("datum-base-built-on-it"))
        {
            Answer::RefusedAsBuiltOnIt
        } else if matches!(&outcome, OpOutcome::Refused(refusal) if format!("{refusal:?}").contains("PastTheBar")) {
            Answer::RefusedPastTheBar
        } else {
            panic!("{asked:?}: answered {outcome:?}")
        };
        assert_eq!(answer, wanted, "{asked:?}: {outcome:?}");
        match answer {
            Answer::Done => {
                // no node fails; an axis on an edge of the joined body is found by its place, said yellow, as it is
                // made at the bar too
                assert!(bench.failed_nodes().is_empty(), "{asked:?}: the part builds whole: {:?}", bench.faults());
                let state = bench.session.read().derived().node(part.extrusion).map(|s| s.outcome.clone());
                assert!(matches!(state, Some(NodeOutcome::Built)), "{asked:?}: the extrusion stays built: {state:?}");
                // the datum stands where it stood or was asked; an operation built on it read through it stands
                // past the operation the datum reads, and nothing moves for a datum read
                let extrusion = order_place(&bench, AnyId::Node(part.extrusion));
                if asking.moves.is_some()
                    && let AnyId::Node(_) = asking.reads
                {
                    let reads = order_place(&bench, asking.reads);
                    assert!(
                        reads < extrusion,
                        "{asked:?}: the extrusion {extrusion} stands past what it reads {reads}"
                    );
                }
                let order = bench.doc(|doc| doc.timeline().order().to_vec());
                bench.undo_steps(1);
                assert_eq!(before, bench.doc(|doc| doc.timeline().order().to_vec()), "{asked:?}: undone");
                bench.redo_steps(1);
                assert_eq!(order, bench.doc(|doc| doc.timeline().order().to_vec()), "{asked:?}: redone");
                assert!(bench.failed_nodes().is_empty(), "{asked:?}: redone, it builds whole: {:?}", bench.faults());
            }
            Answer::RefusedAsBuiltOnIt | Answer::RefusedPastTheBar => {
                let after = bench.doc(|doc| doc.timeline().order().to_vec());
                assert_eq!(before, after, "{asked:?}: nothing moved");
            }
        }
    }
}

/// A DATUM ON A DATUM MOVES NO OPERATION BY ITS PLACE IN THE LIST: a square on XY extruded 5, then a datum plane 30
/// above XY and a second 5 above the first, both made after the extrusion; the sketch of the square put on the second
/// plane, then the second plane set 10 above the first - done, and the extrusion stands where it stood: neither plane
/// reads an operation, so nothing built on them is moved past either. Reported behaviour: the edit of
/// the second plane carried the extrusion past the first plane, by the first plane's place in the list.
#[test]
fn a_datum_on_a_datum_moves_no_operation_by_its_place_in_the_list() {
    let mut bench = Bench::new("datum-on-datum-moves-nothing");
    let sketch = bench.sketch();
    bench.rect(sketch, Rect { centre: Point2 { x: 0.0, y: 0.0 }, half: Vec2 { x: 3.0, y: 3.0 } });
    let extrusion = bench.extrude(sketch, 5.0);
    let first = plane_made(&bench.run(&datum(&bench, plane_from(OffsetBase::World(BasePlane::Xy), 30.0))))
        .expect("GUARD: the first plane");
    let second = plane_made(&bench.run(&datum(&bench, plane_from(OffsetBase::Plane(first), 5.0))))
        .expect("GUARD: the second plane");
    let seat = qymcad_ops::ReplaceSeat { sketch, seat: SketchSeat::Datum(second) };
    let seated = bench.outcome(&OpRequest::Sketch(qymcad_ops::SketchOp::ReplaceSeat(seat)));
    bench.settle();
    assert!(matches!(seated, OpOutcome::Done { .. }), "GUARD: the sketch put on the second plane: {seated:?}");
    let before = order_place(&bench, AnyId::Node(extrusion));
    let node = bench.doc(|doc| qymcad_doc::node_holding(doc, AnyId::Plane(second)).expect("its node").id);
    let shape = plane_from(OffsetBase::Plane(first), 10.0);
    let changed = bench.outcome(&OpRequest::Feature(FeatureOp::ChangeDatum(Box::new(ChangeDatum { node, shape }))));
    bench.settle();
    let after = order_place(&bench, AnyId::Node(extrusion));
    assert!(
        matches!(changed, OpOutcome::Done { .. })
            && after == before
            && bench.state(extrusion) == Some(NodeOutcome::Built)
            && bench.faults().is_empty(),
        "the change {changed:?}; the extrusion at {before} -> {after}, {:?}; said {:?}",
        bench.state(extrusion),
        bench.faults()
    );
}

/// What an operation is moved past, as a row of [`an_operation_moved_round_a_datum_on_it_leaves_the_datum_standing`].
#[derive(Clone, Copy, Debug)]
enum Moved {
    /// The post moved past the extrusion made after the datum on its top.
    PostPastTheExtrusion,
    /// The extrusion moved to the start, above the post and the datum on its top.
    ExtrusionToTheStart,
    /// Both in one step, as a drop of two rows of the tree: the extrusion to the start, then the post past it.
    BothInOneStep,
}

/// AN OPERATION MOVED ROUND A DATUM ON IT LEAVES THE DATUM STANDING: a post 4 x 4 x 20, a datum plane on its top face
/// made after it, then a square on XY extruded 5. The post moved past the extrusion, the extrusion moved to the start,
/// or both in one step - done, and the plane still stands on the top of the post, 20 up, built, nothing said against
/// it: a datum is no step of the history, so no move of an operation is judged or refused by its place, and it stands
/// on what it reads wherever that goes. Undone and redone, the same. Reported behaviour: the place of a datum read by
/// the name of a face was judged after a move, as a step of the history.
#[test]
fn an_operation_moved_round_a_datum_on_it_leaves_the_datum_standing() {
    let mut faults = Vec::new();
    for moved in [Moved::PostPastTheExtrusion, Moved::ExtrusionToTheStart, Moved::BothInOneStep] {
        let mut bench = Bench::new(&format!("operation-moved-round-a-datum-{moved:?}"));
        let post = bench.block(Vec3 { x: 4.0, y: 4.0, z: 20.0 });
        let top = on_top_of(&bench, post, 0.0);
        let plane = plane_made(&bench.run(&datum(&bench, top))).expect("GUARD: the plane on the post");
        let sketch = bench.sketch();
        bench.rect(sketch, Rect { centre: Point2 { x: 20.0, y: 0.0 }, half: Vec2 { x: 3.0, y: 3.0 } });
        let extrusion = bench.extrude(sketch, 5.0);
        bench.settle();
        assert!(bench.faults().is_empty(), "GUARD {moved:?}: the part builds whole: {:?}", bench.faults());
        let step =
            |node: Id<Node>, to: NodePlace| OpRequest::Timeline(TimelineOp::Reorder(qymcad_ops::Reorder { node, to }));
        let request = match moved {
            Moved::PostPastTheExtrusion => step(post, NodePlace::After(extrusion)),
            Moved::ExtrusionToTheStart => step(extrusion, NodePlace::AtStart),
            Moved::BothInOneStep => {
                let steps = [step(extrusion, NodePlace::AtStart), step(post, NodePlace::After(extrusion))]
                    .into_iter()
                    .map(|request| qymcad_ops::BatchStep { at: None, does: qymcad_ops::StepDoes::Request(request) })
                    .collect();
                OpRequest::Batch(qymcad_ops::Batch { steps })
            }
        };
        let outcome = bench.outcome(&request);
        bench.settle();
        let standing = |bench: &Bench| -> Option<f64> {
            let node = bench.doc(|doc| qymcad_doc::node_holding(doc, AnyId::Plane(plane)).map(|n| n.id))?;
            (bench.state(node) == Some(NodeOutcome::Built)).then_some(())?;
            match bench.session.read().derived().datums().get(&AnyId::Plane(plane)) {
                Some(qymcad_rebuild::DatumPlace::Plane(qymcad_ops::PlacedPlane { frame, .. })) => Some(frame.origin.z),
                Some(_) | None => None,
            }
        };
        let mut check = |when: &str, bench: &Bench| {
            let at = standing(bench);
            if at.is_none_or(|z| (z - 20.0).abs() > qymcad_math::tol::WELD.mm) || !bench.faults().is_empty() {
                faults.push(format!("{moved:?} {when}: the plane at {at:?}, said {:?}", bench.faults()));
            }
        };
        if !matches!(outcome, OpOutcome::Done { .. }) {
            faults.push(format!("{moved:?}: the move answered {outcome:?}"));
            continue;
        }
        check("moved", &bench);
        bench.undo_steps(1);
        bench.settle();
        check("undone", &bench);
        bench.redo_steps(1);
        bench.settle();
        check("redone", &bench);
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
