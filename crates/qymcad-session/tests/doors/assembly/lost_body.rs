//! A BODY DELETED UNDER A JOINT IS NOT A BODY NOT BUILT YET: a rigid joint from a face of the block of the first part to
//! the origin of the second. The block's node deleted alone leaves the joint in the document and names it among the
//! faults of the assembly; the document saved and opened in a later run, its bodies the ones the file kept and not
//! built again in the kernel, names nothing.

use qymcad_doc::ItemRef;
use qymcad_math::Vec3;
use qymcad_ops::delete_request;

use super::*;

/// The block of the first part joined by a face to the origin of the second, the root worked in: the block's node and
/// the joint.
struct Joined {
    block: Id<qymcad_doc::Node>,
    joint: Id<JointRec>,
}

/// The block and the joint laid in `bench`.
fn joined_by_a_face(bench: &mut Bench) -> Joined {
    let first = bench.part();
    let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let root = bench.session.read().doc().root();
    let stands = Placement::shift(Vec3 { x: 60.0, y: 0.0, z: 0.0 });
    let second =
        made(bench, &OpRequest::Assembly(AssemblyOp::NewPart(NewComponent { parent: root, placement: stands })));
    assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::root())), Navigated::Moved);
    bench.ground(first);
    let joint = NewJoint {
        kind: JointKind::Rigid,
        first: connector_on(first, face_of(bench, block)),
        second: at_origin(second),
        hold: JointHold::Align,
        scope: JointScope::Local,
        slide: qymcad_doc::Axis3::Z,
    };
    let made = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
    let joint = made.iter().find_map(|id| if let AnyId::Joint(j) = id { Some(*j) } else { None }).expect("a joint");
    bench.settle();
    Joined { block, joint }
}

/// The faults of the assembly that name `joint` or a connector of it.
fn named(bench: &Bench, joint: Id<JointRec>) -> Vec<String> {
    let Some(record) = bench.session.read().doc().joint(joint).cloned() else { return Vec::new() };
    let ours = [AnyId::Joint(joint), AnyId::Connector(record.first), AnyId::Connector(record.second)];
    bench
        .session
        .faults()
        .iter()
        .filter(|row| matches!(row.source, FaultSource::Assembly { at } if ours.contains(&at)))
        .map(|row| format!("{:?}", row.notice.phrase.key))
        .collect()
}

#[test]
fn a_body_deleted_under_a_joint_leaves_the_joint_named_among_the_faults() {
    let mut bench = Bench::new("ported-joint-body-deleted");
    let Joined { block, joint } = joined_by_a_face(&mut bench);
    assert_eq!(named(&bench, joint), Vec::<String>::new(), "GUARD: the joint on the face of the block is sound");
    let request = delete_request(bench.session.read().doc(), &[ItemRef::Record(AnyId::Node(block))], Cascade::Alone)
        .expect("a delete");
    let _deleted = bench.run(&request);
    bench.settle();
    let kept = bench.session.read().doc().joint(joint).is_some();
    let said = named(&bench, joint);
    assert!(kept, "the joint went with the body, the work of the assembly lost silently");
    assert!(!said.is_empty(), "the joint on the body deleted stays and says nothing");
}

#[test]
fn a_body_not_built_again_after_opening_is_not_a_deleted_one() {
    let mut first = Bench::new("ported-joint-body-opened");
    let Joined { block, joint } = joined_by_a_face(&mut first);
    let bench = first.reopened("joined.qcad");
    let held = bench.body(block).shape;
    assert_eq!(held, qymcad_rebuild::ShapeHeld::BlobOnly, "GUARD: the block opened is the one the file kept");
    let kept = bench.session.read().doc().joint(joint).is_some();
    let said = named(&bench, joint);
    assert!(kept, "the joint on a body not built again was deleted");
    assert_eq!(said, Vec::<String>::new(), "a body not built again was taken for a deleted one");
}
