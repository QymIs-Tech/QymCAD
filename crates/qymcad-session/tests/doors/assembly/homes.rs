//! Where a joint lives, what goes with a delete among joints, and a clone that follows its original; the joints, the
//! mates and the relations of an assembly stand in one list.

use qymcad_doc::{AssemblyRule, joint_acts_in, joint_home, rules_in};
use qymcad_math::Vec3;
use qymcad_ops::{MateSpec, NewMate};

use super::*;

/// THE HOME OF A JOINT IS THE LOWEST ASSEMBLY HOLDING BOTH ITS PARTS: two parts of a subassembly joined live in the
/// subassembly, which shows the joint while the root does not; a part of the root joined to a part inside the
/// subassembly lives in the root.
#[test]
fn a_joint_lives_in_the_lowest_assembly_holding_both_its_parts() {
    let mut bench = Bench::new("joint-home");
    let root = bench.root();
    let outer = bench.part();
    let sub = component_in(&mut bench, root, AssemblyOp::NewAssembly);
    let first = component_in(&mut bench, sub, AssemblyOp::NewPart);
    let second = component_in(&mut bench, sub, AssemblyOp::NewPart);
    bench.enter(sub);
    let inside = joined(&mut bench, JointKind::Revolute, Ends { first, second });
    bench.in_root();
    let across = joined(&mut bench, JointKind::Revolute, Ends { first: outer, second: first });
    let read = bench.session.read();
    let view = read.doc();
    let mut failures = Vec::new();
    let inside_rec = view.joint(inside).expect("the joint inside");
    let across_rec = view.joint(across).expect("the joint across");
    if joint_home(view, inside_rec) != Some(sub) {
        failures.push(format!("the joint inside lives in {:?}, not the subassembly", joint_home(view, inside_rec)));
    }
    if !joint_acts_in(view, inside_rec, sub) || joint_acts_in(view, inside_rec, root) {
        failures.push("the joint inside is not shown in the subassembly alone".to_owned());
    }
    if joint_home(view, across_rec) != Some(root) {
        failures.push(format!("the joint across lives in {:?}, not the root", joint_home(view, across_rec)));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A GLOBAL JOINT IS SEEN FROM THE ROOT TOO AND STILL LIVES IN ITS HOME: a hinge between two parts of a subassembly,
/// made local, acts in the subassembly and not at the root; turned global by the switch of its bar, it acts in both,
/// and its home is still the subassembly.
#[test]
fn a_global_joint_is_seen_from_the_root_too_and_still_lives_in_its_home() {
    let mut bench = Bench::new("joint-global");
    let root = bench.root();
    let sub = component_in(&mut bench, root, AssemblyOp::NewAssembly);
    let first = component_in(&mut bench, sub, AssemblyOp::NewPart);
    let second = component_in(&mut bench, sub, AssemblyOp::NewPart);
    bench.enter(sub);
    let hinge = joined(&mut bench, JointKind::Revolute, Ends { first, second });
    bench.in_root();
    let acts = |bench: &Bench| {
        let read = bench.session.read();
        let view = read.doc();
        let record = view.joint(hinge).expect("the hinge");
        Seen {
            acts_in: [sub, root].into_iter().filter(|at| joint_acts_in(view, record, *at)).collect(),
            home: joint_home(view, record),
        }
    };
    let mut failures = Vec::new();
    let local = acts(&bench);
    if local.acts_in != [sub] {
        failures.push(format!("the local hinge: {local:?}"));
    }
    let global = ChangeJoint { joint: hinge, change: JointChange::Scope(JointScope::Global) };
    let _global = bench.run(&OpRequest::Assembly(AssemblyOp::ChangeJoint(global)));
    let global = acts(&bench);
    if global.acts_in != [sub, root] || global.home != Some(sub) {
        failures.push(format!("the global hinge, home {sub:?}, root {root:?}: {global:?}"));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// The contexts of the subassembly and the root a joint acts in, and where it lives.
#[derive(Debug)]
struct Seen {
    acts_in: Vec<Id<ComponentRec>>,
    home: Option<Id<ComponentRec>>,
}

/// A DELETE AMONG JOINTS TAKES ONLY ITS OWN: three parts, a joint between the first two and one between the last two.
/// A connector a joint stands on is refused deletion; one joint deleted leaves the other with its connectors; the
/// middle part deleted takes the joint left with it.
#[test]
fn a_delete_among_joints_takes_only_what_stands_on_what_goes() {
    let mut bench = Bench::new("joint-deletes");
    let root = bench.root();
    let a = bench.part();
    let b = component_in(&mut bench, root, AssemblyOp::NewPart);
    let c = component_in(&mut bench, root, AssemblyOp::NewPart);
    bench.in_root();
    let first = joined(&mut bench, JointKind::Revolute, Ends { first: a, second: b });
    let second = joined(&mut bench, JointKind::Revolute, Ends { first: b, second: c });
    let kept = bench.session.read().doc().joint(second).map(|j| j.first).expect("the joint between the last two");
    let held = OpRequest::Assembly(AssemblyOp::DeleteConnector(kept));
    match bench.session.run(&held) {
        OpOutcome::Refused(refusal) => {
            let said = format!("{:?}", refusal.phrase());
            assert!(said.contains("j-conn-in-use"), "a connector a joint stands on refused for another reason: {said}");
        }
        other @ (OpOutcome::Done { .. } | OpOutcome::Unchanged | OpOutcome::Pending | OpOutcome::Busy) => {
            panic!("a connector a joint stands on was not refused deletion: {other:?}")
        }
    }
    assert!(bench.session.read().doc().connector(kept).is_some(), "the connector refused deletion went");
    let _gone = bench.run(&OpRequest::Assembly(AssemblyOp::DeleteJoint(first)));
    {
        let read = bench.session.read();
        let view = read.doc();
        assert!(view.joint(first).is_none(), "the joint deleted stayed");
        assert!(view.joint(second).is_some(), "the other joint went with the one deleted");
        let other = view.joint(second).expect("the other joint");
        let stand = view.connector(other.first).is_some() && view.connector(other.second).is_some();
        assert!(stand, "a connector of the other joint went");
    }
    let delete = DeleteComponent { component: b, dependents: Cascade::WithDependents };
    let _deleted = bench.run(&OpRequest::Assembly(AssemblyOp::Delete(delete)));
    let read = bench.session.read();
    let components = read.doc().components();
    assert!(read.doc().joint(second).is_none(), "the joint of a part deleted stayed");
    assert!(components.get(a).is_some() && components.get(c).is_some(), "a part beside the one deleted went");
}

/// A CLONE FOLLOWS ITS ORIGINAL: a block 10 x 10 x 5 cloned into the root, then the original made 20 high; the clone
/// holds the new volume, 2000 mm^3, as the original does.
#[test]
fn a_clone_follows_an_edit_of_its_original() {
    let mut bench = Bench::new("clone-follows");
    let original = bench.part();
    let block = bench.block(Vec3 { x: 10.0, y: 10.0, z: 5.0 });
    let root = bench.root();
    let clone = made(
        &mut bench,
        &OpRequest::Assembly(AssemblyOp::Clone(qymcad_ops::CloneComponent { source: original, into: root })),
    );
    bench.settle();
    assert!((bench.part_volume(clone) - 500.0).abs() < 1e-6, "the clone holds {}", bench.part_volume(clone));
    bench.enter(original);
    bench.height(block, 20.0);
    bench.settle();
    let mut failures = Vec::new();
    for Named { name, part } in
        [Named { name: "the original", part: original }, Named { name: "the clone", part: clone }]
    {
        let volume = bench.part_volume(part);
        if (volume - 2000.0).abs() > 1e-6 {
            failures.push(format!("{name} holds {volume}, not 2000"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A part and what it is called in a fault.
struct Named {
    name: &'static str,
    part: Id<ComponentRec>,
}

/// JOINTS, MATES AND RELATIONS ALL STAND IN ONE LIST: four parts of the root, a slider between the first two and one
/// between the second and the third, a group of the third and the fourth, and a relation tying the two sliders' travels.
/// The rules of the root are the two joints, the group and the relation, in the order they were made.
#[test]
fn joints_mates_and_relations_all_stand_in_one_list() {
    let mut bench = Bench::new("rules-one-list");
    let root = bench.root();
    let parts: Vec<_> =
        std::iter::once(bench.part()).chain((0..3).map(|_| bench.new_part(Placement::IDENTITY))).collect();
    let first = joined(&mut bench, JointKind::Slider, Ends { first: parts[0], second: parts[1] });
    let second = joined(&mut bench, JointKind::Slider, Ends { first: parts[1], second: parts[2] });
    let group = bench.run(&OpRequest::Assembly(AssemblyOp::AddMate(NewMate {
        kind: MateSpec::Group { members: vec![parts[2], parts[3]] },
    })));
    let group = group.iter().find_map(|id| if let AnyId::Mate(m) = id { Some(*m) } else { None }).expect("a group");
    let travel = slider_travel();
    let relation = bench.run(&OpRequest::Assembly(AssemblyOp::AddRelation(NewRelation {
        kind: RelationKind::Linear,
        first: RelationSlot { joint: first, slot: travel },
        second: RelationSlot { joint: second, slot: travel },
        ratio: ValueInput::Literal(1.0),
        sense: RelationSense::Same,
    })));
    let relation =
        relation.iter().find_map(|id| if let AnyId::Relation(r) = id { Some(*r) } else { None }).expect("a relation");
    let listed = rules_in(bench.session.read().doc(), root);
    let want = vec![
        AssemblyRule::Joint(first),
        AssemblyRule::Joint(second),
        AssemblyRule::Mate(group),
        AssemblyRule::Relation(relation),
    ];
    assert_eq!(listed, want, "the rules of the root");
}
