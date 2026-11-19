//! The side a joint stands on, as the rebuild laid it: a side not decided is the nearest one, kept with the derived
//! data and its cache.

use qymcad_doc::{JointSide, SideChoice, SideFacing, SideRoll};
use qymcad_math::{Angle, Rotation3, Unit3, Vec3};

use super::*;

/// A SIDE NOT DECIDED IS THE ONE THE REBUILD LAID, KEPT WITH THE DERIVED DATA AND ITS CACHE: a rigid joint between the
/// origins of two parts, the second turned half a turn about X, its side set undecided (a joint of a released document
/// whose side was never flipped opens so). The rebuild takes the nearest side, turned face to face, and the facts give
/// it; `side_in_effect` reads it; the cache written and read again holds it. Reported behaviour: the rebuild threw the
/// side away, and the joint's side was read as kept while the body stood turned.
#[test]
fn a_side_not_decided_is_the_one_the_rebuild_laid() {
    let mut bench = Bench::new("side-undecided");
    let first = bench.part();
    let root = bench.session.read().doc().root();
    let turned = Placement { rotation: Rotation3::about(Unit3::X, Angle::degrees(180.0)), shift: Vec3::ZERO };
    let second =
        made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(NewComponent { parent: root, placement: turned })));
    assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::root())), Navigated::Moved);
    bench.ground(first);
    let joint = NewJoint {
        kind: JointKind::Rigid,
        first: at_origin(first),
        second: at_origin(second),
        hold: JointHold::Align,
        scope: JointScope::Local,
        slide: qymcad_doc::Axis3::Z,
    };
    let made_joint = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
    let joint =
        made_joint.iter().find_map(|id| if let AnyId::Joint(j) = id { Some(*j) } else { None }).expect("a joint");
    let undecided = ChangeJoint { joint, change: JointChange::Side(JointSide::Undecided) };
    let _undecided = bench.run(&OpRequest::Assembly(AssemblyOp::ChangeJoint(undecided)));
    bench.settle();
    let face_to_face = SideChoice { facing: SideFacing::Turned, roll: SideRoll::Kept };
    let read = bench.session.read();
    let record = read.doc().joint(joint).expect("the joint").clone();
    let mut failures = Vec::new();
    if record.side != JointSide::Undecided {
        failures.push(format!("the side stands {:?}, not undecided", record.side));
    }
    let laid = read.facts().joint_side(joint);
    if laid != Some(face_to_face) {
        failures.push(format!("the facts give {laid:?}"));
    }
    let in_effect = qymcad_ops::side_in_effect(&record, &read.facts());
    if in_effect != face_to_face {
        failures.push(format!("in effect {in_effect:?}"));
    }
    let bytes = read.derived().to_cache().expect("the cache written");
    let again = qymcad_rebuild::Derived::from_cache(&bytes, &read.state().key).expect("the cache read");
    if again.assembly().sides.get(&joint) != Some(&face_to_face) {
        failures.push(format!("the cache read gives {:?}", again.assembly().sides.get(&joint)));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
