//! A JOINT WHOSE ANCHOR CAME TO STAND ON A MOVING PART IS NAMED AS A FAULT: the click of such an end is refused
//! (`an_anchor_on_a_part_moving_inside_the_sub_assembly_is_refused`), and a joint already standing on a part that a
//! slider laid later moves is left out of the solve and named, while a joint on the still part holds.

use qymcad_ops::RuleState;

use super::*;

/// The phrase of a fault of `rule`, if it stands in fault.
fn fault_of(bench: &Bench, rule: AnyId) -> Option<String> {
    match bench.session.read().facts().rule_state(rule) {
        RuleState::Fault(refusal) => Some(format!("{:?}", refusal.phrase().key)),
        RuleState::Holds | RuleState::Conflict | RuleState::NotDerived => None,
    }
}

/// A JOINT ON A PART A SLIDER LAID LATER MOVES IS NAMED, ONE ON THE STILL PART HOLDS: a part of the root joined rigidly
/// to a face of the block of each part of a subassembly, both parts standing still; then a slider laid inside the
/// subassembly moves its second part. The joint on the moving block stands in fault, named as an anchor on a moving
/// part; the joint on the still block is no fault.
#[test]
fn a_joint_on_a_part_a_slider_laid_later_moves_is_named_one_on_the_still_part_holds() {
    let mut bench = Bench::new("anchor-made-moving");
    let parts = two_in_sub(&mut bench);
    let joint = |bench: &mut Bench, anchor| {
        let new = NewJoint {
            kind: JointKind::Rigid,
            first: at_origin(parts.outside),
            second: connector_on(parts.sub, anchor),
            hold: JointHold::Align,
            scope: JointScope::Local,
            slide: qymcad_doc::Axis3::Z,
        };
        let made = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(new))));
        made.iter().find_map(|id| if let AnyId::Joint(j) = id { Some(*j) } else { None }).expect("a joint")
    };
    let on_moving = {
        let anchor = face_of(&bench, parts.moving_block);
        joint(&mut bench, anchor)
    };
    let on_still = {
        let anchor = face_of(&bench, parts.still_block);
        joint(&mut bench, anchor)
    };
    bench.settle();
    slide(&mut bench, &parts);
    let mut faults = Vec::new();
    match fault_of(&bench, AnyId::Joint(on_moving)) {
        Some(said) if said.contains("j-anchor-on-moving-part-refused") => {}
        other => faults.push(format!("the joint on the moving part stands {other:?}, not named")),
    }
    if let Some(said) = fault_of(&bench, AnyId::Joint(on_still)) {
        faults.push(format!("the joint on the still part stands in fault: {said}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
