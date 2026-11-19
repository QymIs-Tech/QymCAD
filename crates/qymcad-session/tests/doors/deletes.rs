//! A delete leaves nothing that outlives what it stood on: a block deleted alone from under a sketch seated on its top
//! and a connector of a joint on its face keeps the joint and its connectors, said at fault; its part then deleted with
//! what depends on it leaves no connector, joint or sketch of it; each a step the document's audit takes. A sketch, a
//! datum plane, a part and a body deleted with what stands on them leave no body that no node makes.
//! The same delete of a sketch
//! or a body of an example saves the same document, byte for byte, on the filter and the case.

use qymcad_doc::{AnyId, Combine, Id, JointHold, JointKind, JointScope, Node};
use qymcad_math::{Placement, Vec3};
use qymcad_ops::{AssemblyOp, Cascade, DeleteComponent, DeleteNode, NewJoint, OpRequest, SketchSeat, TimelineOp};
use qymcad_rebuild::BodyKey;
use qymcad_session::OpOutcome;

use crate::bench::{Bench, Block, UP, connector_on};

/// Whether `request` is a step the session takes, and the document audits clean after it.
fn taken_clean(bench: &mut Bench, request: &OpRequest) -> Result<(), String> {
    let outcome = bench.session.run(request);
    bench.settle();
    if !matches!(outcome, OpOutcome::Done { .. }) {
        return Err(format!("not taken: {outcome:?}"));
    }
    let faults = bench.session.read().head().doc.audit();
    if faults.is_empty() { Ok(()) } else { Err(format!("the audit finds {faults:?}")) }
}

#[test]
fn a_delete_leaves_nothing_that_outlives_what_it_stood_on() {
    let mut bench = Bench::new("deletes-outlive");
    let part = bench.part();
    let block: Id<Node> = bench.box_primitive(Block {
        size: Vec3 { x: 20.0, y: 20.0, z: 10.0 },
        at: Vec3::ZERO,
        combine: Combine::NewBody,
    });
    let top = bench.face_towards(block, UP);
    let face = bench.face_ref(block, top);
    let sketch = bench.sketch_on(SketchSeat::Face(face));
    bench.square(sketch, 3.0);
    let other = bench.new_part(Placement::shift(Vec3 { x: 60.0, y: 0.0, z: 0.0 }));
    let joint = NewJoint {
        kind: JointKind::Revolute,
        first: connector_on(part, bench.face_anchor(BodyKey::own(block), top)),
        second: connector_on(other, qymcad_doc::ConnectorAnchor::Origin),
        hold: JointHold::Align,
        scope: JointScope::Local,
        slide: qymcad_doc::Axis3::Z,
    };
    let _joined = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
    let mut failures = Vec::new();
    bench.enter(part);
    let body_gone = OpRequest::Timeline(TimelineOp::Delete(DeleteNode { node: block, dependents: Cascade::Alone }));
    if let Err(fault) = taken_clean(&mut bench, &body_gone) {
        failures.push(format!("the block deleted alone: {fault}"));
    }
    // deleted alone, the block takes nothing with it: the joint and its connectors stay, said at fault
    {
        let read = bench.session.read();
        let doc = read.doc();
        let joints: Vec<_> = doc.joints().iter().collect();
        let stand = joints.len() == 1
            && joints.iter().all(|j| doc.connector(j.first).is_some() && doc.connector(j.second).is_some());
        if !stand {
            failures.push(format!("the block deleted alone took the joint or its connectors: {} joints", joints.len()));
        }
    }
    let said = bench.session.faults();
    if !said.iter().any(|row| matches!(row.source, qymcad_notice::FaultSource::Assembly { .. })) {
        failures.push(format!("the connector on the block deleted is not said at fault: {said:?}"));
    }
    bench.in_root();
    let part_gone = OpRequest::Assembly(AssemblyOp::Delete(DeleteComponent {
        component: part,
        dependents: Cascade::WithDependents,
    }));
    if let Err(fault) = taken_clean(&mut bench, &part_gone) {
        failures.push(format!("the part deleted with its dependents: {fault}"));
    }
    let read = bench.session.read();
    let doc = read.doc();
    let left: Vec<AnyId> = doc
        .connectors()
        .iter()
        .filter(|c| c.owner == part)
        .map(|c| AnyId::Connector(c.id))
        .chain(doc.joints().iter().map(|j| AnyId::Joint(j.id)))
        .chain(doc.sketches().iter().filter(|s| s.id == sketch).map(|s| AnyId::Sketch(s.id)))
        .collect();
    if !left.is_empty() {
        failures.push(format!("left behind the part deleted: {left:?}"));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A SUBASSEMBLY DELETED TAKES ALL IT HOLDS AND LEAVES ITS NEIGHBOUR: a subassembly holding a part with a sketch and
/// the block pushed from it, and a part beside it with a block of its own; the subassembly deleted, it, the part in
/// it, the sketch and the block go, and the neighbour keeps its block.
#[test]
fn a_subassembly_deleted_takes_all_it_holds_and_leaves_its_neighbour() {
    use qymcad_ops::{ContextPath, NewComponent};
    use qymcad_session::{ContextChange, Navigated};

    let mut bench = Bench::new("deletes-subtree");
    let root = bench.session.read().doc().root();
    let new = |parent| NewComponent { parent, placement: Placement::IDENTITY };
    let made = bench.run(&OpRequest::Assembly(AssemblyOp::NewAssembly(new(root))));
    let sub = made.iter().find_map(|id| if let AnyId::Component(c) = id { Some(*c) } else { None }).expect("the sub");
    let made = bench.run(&OpRequest::Assembly(AssemblyOp::NewPart(new(sub))));
    let part = made.iter().find_map(|id| if let AnyId::Component(c) = id { Some(*c) } else { None }).expect("the part");
    assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::through(vec![sub, part]))), Navigated::Moved);
    let held = bench.block(Vec3 { x: 10.0, y: 10.0, z: 5.0 });
    let sketches: Vec<_> = bench.session.read().doc().sketches().ids().collect();
    let neighbour = bench.new_part(Placement::IDENTITY);
    let beside = bench.block_in(neighbour, Vec3 { x: 10.0, y: 10.0, z: 3.0 });
    bench.in_root();
    let request =
        OpRequest::Assembly(AssemblyOp::Delete(DeleteComponent { component: sub, dependents: Cascade::Alone }));
    taken_clean(&mut bench, &request).expect("the subassembly deleted");
    let read = bench.session.read();
    let doc = read.doc();
    let mut faults = Vec::new();
    if doc.component(sub).is_some() || doc.component(part).is_some() {
        faults.push(String::from("the subassembly or the part in it stays"));
    }
    if doc.node(held).is_some() || sketches.iter().any(|s| doc.sketch(*s).is_some()) {
        faults.push(String::from("the block or the sketch of the part in it stays"));
    }
    if doc.node(beside).is_none() || read.derived().body(BodyKey::own(beside)).is_none() {
        faults.push(String::from("the neighbour lost its block"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// What a row of [`no_body_outlives_its_node`] deletes, as the tree deletes it with what stands on it.
#[derive(Clone, Copy, Debug)]
enum Deleted {
    /// The sketch a block is pushed up from.
    Sketch,
    /// The datum plane the sketch of a block lies on.
    Plane,
    /// The part holding a block.
    Part,
    /// The body of a block.
    Body,
}

/// The bodies the derived data holds whose node is not in the timeline: a body nothing builds.
fn ghosts(bench: &Bench) -> Vec<BodyKey> {
    let read = bench.session.read();
    let doc = read.doc();
    read.derived()
        .bodies()
        .keys()
        .filter(|key| doc.node(qymcad_doc::BodyRef::from(**key).node).is_none())
        .copied()
        .collect()
}

#[test]
fn no_body_outlives_its_node() {
    use qymcad_doc::{ItemRef, OffsetBase};
    use qymcad_ops::delete_request;

    use crate::bench::{datum, plane_from, plane_made};

    let mut faults = Vec::new();
    for row in [Deleted::Sketch, Deleted::Plane, Deleted::Part, Deleted::Body] {
        let mut bench = Bench::new(&format!("deletes-ghost-{row:?}"));
        let part = bench.new_part(Placement::IDENTITY);
        bench.enter(part);
        let plane =
            plane_made(&bench.run(&datum(&bench, plane_from(OffsetBase::World(qymcad_doc::BasePlane::Xy), 5.0))));
        let seat = match row {
            Deleted::Plane => SketchSeat::Datum(plane.expect("a datum plane")),
            Deleted::Sketch | Deleted::Part | Deleted::Body => SketchSeat::World(qymcad_doc::BasePlane::Xy),
        };
        let sketch = bench.sketch_on(seat);
        bench.square(sketch, 6.0);
        let block = bench.extrude(sketch, 5.0);
        bench.settle();
        if bench.session.read().derived().body(BodyKey::own(block)).is_none() {
            faults.push(format!("{row:?}: setup: the block was not built"));
            continue;
        }
        if !ghosts(&bench).is_empty() {
            faults.push(format!("{row:?}: ghosts before the delete: {:?}", ghosts(&bench)));
        }
        let item = match row {
            Deleted::Sketch => ItemRef::Record(AnyId::Sketch(sketch)),
            Deleted::Plane => ItemRef::Record(AnyId::Plane(plane.expect("a datum plane"))),
            Deleted::Part => ItemRef::Record(AnyId::Component(part)),
            // the own body of a block goes by the node that made it, as the tree's delete names it
            Deleted::Body => ItemRef::Record(AnyId::Node(block)),
        };
        if let Deleted::Part = row {
            bench.in_root();
        }
        let request = delete_request(bench.session.read().doc(), &[item], Cascade::WithDependents);
        let Some(request) = request else {
            faults.push(format!("{row:?}: the tree makes no request of the delete"));
            continue;
        };
        if let Err(fault) = taken_clean(&mut bench, &request) {
            faults.push(format!("{row:?}: the delete: {fault}"));
        }
        if bench.session.read().doc().node(block).is_some() {
            faults.push(format!("{row:?}: the block stays"));
        }
        if !ghosts(&bench).is_empty() {
            faults.push(format!("{row:?}: bodies no node makes: {:?}", ghosts(&bench)));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// What one run of the deletes of an example saved: the document after each delete, by its turn, and how many of the
/// deletes took three operations or more.
struct Saved {
    documents: Vec<Vec<u8>>,
    wide: usize,
}

/// One run of [`every_item_deleted`]: the example opened and the label of the bench it runs in.
struct Run {
    example: &'static str,
    label: &'static str,
}

/// The example of `run` opened in a bench of its own; every sketch of it, then every body standing in it, deleted in
/// turn with what stands on it through the tree's delete, the document saved after each and the delete undone.
fn every_item_deleted(run: &Run) -> Saved {
    use qymcad_doc::ItemRef;
    use qymcad_ops::delete_request;
    use qymcad_session::{FileOutcome, FileRequest};

    let Run { example: name, label } = *run;
    let mut bench = Bench::new(&format!("deletes-same-file-{label}"));
    bench.example_opened(name);
    let mut items: Vec<ItemRef> =
        bench.session.read().doc().sketches().ids().map(|sketch| ItemRef::Record(AnyId::Sketch(sketch))).collect();
    items.extend(
        bench
            .derived()
            .bodies()
            .iter()
            .filter(|(_, body)| body.consumed_by.is_none())
            .map(|(key, _)| qymcad_doc::BodyRef::from(*key))
            // an own body goes by its node, as the tree's delete names it; a piece of a split goes alone
            .map(|body| {
                if body.slot == qymcad_doc::BodySlot::OWN {
                    ItemRef::Record(AnyId::Node(body.node))
                } else {
                    ItemRef::Body(body)
                }
            }),
    );
    let mut saved = Saved { documents: Vec::new(), wide: 0 };
    for (turn, item) in items.into_iter().enumerate() {
        let nodes = |bench: &Bench| bench.session.read().doc().timeline().in_order().count();
        let before = nodes(&bench);
        let request = delete_request(bench.session.read().doc(), &[item], Cascade::WithDependents).expect("a delete");
        bench.run(&request);
        bench.settle();
        if before - nodes(&bench) >= 3 {
            saved.wide += 1;
        }
        let path = bench.folder().join(format!("after-{turn}.qcad"));
        assert!(matches!(bench.session.file(FileRequest::SaveAs(path.clone())), FileOutcome::Started(_)), "saved");
        bench.settle();
        saved.documents.push(crate::opened::document_bytes(&path));
        bench.undo_steps(1);
        bench.settle();
    }
    saved
}

/// A DELETE IS SAVED THE SAME WAY EVERY TIME: every sketch and every body of the filter and of the case deleted with
/// what stands on it, in two runs of their own, saves the same document byte for byte. Reported behaviour: deleting a
/// sketch of the filter remembered its four bodies as [13, 26, 25, 14] in one run and [25, 14, 13, 26] in the next, and
/// the same edit saved twice gave two different files.
#[test]
fn the_same_delete_saves_the_same_document() {
    let mut faults = Vec::new();
    for example in ["Filter-v2.qcad", "QymBoxPc-Case.qcad"] {
        let first = every_item_deleted(&Run { example, label: "first" });
        let second = every_item_deleted(&Run { example, label: "second" });
        if first.wide == 0 {
            faults.push(format!("{example}: GUARD: no delete takes three operations or more"));
        }
        if first.documents.len() != second.documents.len() {
            faults.push(format!("{example}: {} deletes, then {}", first.documents.len(), second.documents.len()));
        }
        let differ: Vec<usize> =
            (0..first.documents.len()).filter(|k| first.documents.get(*k) != second.documents.get(*k)).collect();
        if !differ.is_empty() {
            faults.push(format!("{example}: the deletes by turn {differ:?} saved two documents"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A PART DELETED CHANGES NO COLOUR OF ANOTHER: three parts with a block each, the third's colour read; the second
/// deleted - the third keeps its colour. Reported behaviour: a body or a part deleted, every body of the document took
/// another colour.
#[test]
fn a_part_deleted_changes_no_colour_of_another() {
    let mut bench = Bench::new("colours-kept");
    let parts: Vec<_> = (0..3)
        .map(|k| {
            let part = bench.new_part(Placement::IDENTITY);
            let _block = bench.block_in(part, Vec3 { x: 10.0 + f64::from(k), y: 10.0, z: 10.0 });
            bench.in_root();
            part
        })
        .collect();
    let colour = |bench: &Bench, part| bench.doc(|doc| doc.colours().of_part(part, doc.components()));
    let [_, second, third] = parts[..] else { panic!("three parts") };
    let before = colour(&bench, third);
    let request =
        OpRequest::Assembly(AssemblyOp::Delete(DeleteComponent { component: second, dependents: Cascade::Alone }));
    let _deleted = bench.run(&request);
    let after = colour(&bench, third);
    assert_eq!(after, before, "the third part's colour after the second was deleted");
}
