//! THE COPIES OF A SUB-ASSEMBLY PATTERNED AS CLONES FOLLOW THEIR SOURCE, every change made to it after the pattern,
//! and the insides of a copy are edited in the source alone.

use qymcad_doc::{CompPatternLayout, CompRows, CopiesMade};
use qymcad_math::{Unit3, Vec3};
use qymcad_ops::{CompPatternSpec, MateSpec, NewMate, PlaceComponent};

use super::patterns::{Joining, along_x, joined, joint_homes, pattern_of, row_of};
use super::*;

/// What is changed in a sub-assembly after it is patterned as clones.
#[derive(Clone, Copy, Debug)]
enum Changed {
    /// A rigid joint made between its two parts.
    JointAdded,
    /// The joint it held between its two parts deleted.
    JointRemoved,
    /// A third part with a block added to it.
    PartAdded,
    /// Its second part deleted.
    PartDeleted,
    /// A joint asked inside the first copy, between its two clones: refused - the insides of a copy are its source's.
    JointInsideACopy,
    /// A pattern of its first part, 2 along Y, made inside it.
    PatternAdded,
    /// Its second part moved 7 along Y.
    PartMoved,
    /// A part of the first copy joined to a part outside the copies, then a joint added between the source's parts:
    /// the joint to outside stays.
    OutsideJointStays,
    /// An assembly holding a part with a block made inside it.
    AssemblyAdded,
    /// A group of its two parts made inside it.
    GroupAdded,
}

/// What each assembly of `assemblies` holds: its parts with a body and its assemblies, the parts with a body of those
/// assemblies, the joints and the groups between them and the patterns in it.
fn holds(bench: &Bench, assemblies: &[Id<ComponentRec>]) -> Vec<String> {
    let homes = joint_homes(bench);
    bench.doc(|doc| {
        assemblies
            .iter()
            .map(|assembly| {
                // a part with no body of its own is no part of a copy: it is not cloned
                let parts = doc
                    .components()
                    .children(*assembly)
                    .filter(|c| c.kind == qymcad_doc::ComponentKind::Assembly || doc.timeline().builds_body(c.id))
                    .count();
                let joints = homes.iter().filter(|home| **home == Some(*assembly)).count();
                let child = |part: &Id<ComponentRec>| doc.component(*part).is_some_and(|c| c.parent == Some(*assembly));
                let groups = doc
                    .mates()
                    .iter()
                    .filter(|m| matches!(&m.kind, qymcad_doc::MateKind::Group { members } if members.iter().all(child)))
                    .count();
                let inner = doc
                    .components()
                    .children(*assembly)
                    .filter(|c| c.kind == qymcad_doc::ComponentKind::Assembly)
                    .flat_map(|c| doc.components().children(c.id))
                    .filter(|c| doc.timeline().builds_body(c.id))
                    .count();
                let patterns = doc.comp_patterns().iter().filter(|p| p.parent == *assembly).count();
                // where each child stands in its assembly, by the order: a copy's children stand as the source's do
                let shifts: Vec<String> = doc
                    .components()
                    .children(*assembly)
                    .filter(|c| c.kind == qymcad_doc::ComponentKind::Assembly || doc.timeline().builds_body(c.id))
                    .map(|c| {
                        format!("{:.3},{:.3},{:.3}", c.placement.shift.x, c.placement.shift.y, c.placement.shift.z)
                    })
                    .collect();
                format!("{parts} parts ({inner} inner), {joints} joints, {groups} groups, {patterns} patterns, at {shifts:?}")
            })
            .collect()
    })
}

/// What is wrong with the copies of the pattern of `sub` against `sub` itself, said `when`; `None` while every copy
/// holds what the source holds, or no pattern of it stands.
fn unmatched(bench: &Bench, sub: Id<ComponentRec>, when: &str) -> Option<String> {
    let copies = bench.doc(|doc| doc.comp_patterns().iter().find(|p| p.source == sub).map(|p| p.copies.clone()));
    let copies = copies.unwrap_or_default();
    let source = holds(bench, &[sub]);
    let each = holds(bench, &copies);
    each.iter()
        .any(|held| Some(held) != source.first())
        .then(|| format!("{when}: the source holds {source:?}, the copies {each:?}"))
}

/// The sub-assembly patterned and what stands in it: the root, the source, its two parts and the copies.
struct Built {
    root: Id<ComponentRec>,
    sub: Id<ComponentRec>,
    first: Id<ComponentRec>,
    second: Id<ComponentRec>,
    copies: Vec<Id<ComponentRec>>,
}

/// The change `changed` made to the source of `at` after it was patterned; a fault of the row itself into `faults`.
fn changed_in_source(bench: &mut Bench, at: &Built, changed: Changed, faults: &mut Vec<String>) {
    let Built { root, sub, first, second, copies } = at;
    let root = *root;
    let sub = *sub;
    let first = *first;
    let second = *second;
    let new = |parent| NewComponent { parent, placement: Placement::IDENTITY };
    match changed {
        Changed::JointAdded => joined(bench, Joining { home: sub, first, second }),
        Changed::JointRemoved => {
            let joint = bench.doc(|doc| {
                doc.joints().iter().find(|j| doc.connector(j.first).is_some_and(|c| c.owner == first)).map(|j| j.id)
            });
            let joint = joint.expect("GUARD: the joint of the source");
            let _gone = bench.run(&OpRequest::Assembly(AssemblyOp::DeleteJoint(joint)));
            bench.settle();
        }
        Changed::PartAdded => {
            let third = made(bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(sub))));
            let _third_block = bench.block_in(third, Vec3 { x: 3.0, y: 3.0, z: 3.0 });
        }
        Changed::PartDeleted => {
            let delete = DeleteComponent { component: second, dependents: Cascade::Alone };
            let _gone = bench.run(&OpRequest::Assembly(AssemblyOp::Delete(delete)));
            bench.settle();
        }
        // made after the match, below
        Changed::PatternAdded | Changed::GroupAdded => {}
        Changed::AssemblyAdded => {
            let inner = made(bench, &OpRequest::Assembly(AssemblyOp::NewAssembly(new(sub))));
            let held = made(bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(inner))));
            let _held_block = bench.block_in(held, Vec3 { x: 2.0, y: 3.0, z: 4.0 });
        }
        Changed::PartMoved => {
            let moved = PlaceComponent {
                component: second,
                placement: Placement { shift: Vec3 { x: 0.0, y: 7.0, z: 0.0 }, ..Placement::IDENTITY },
            };
            let _moved = bench.run(&OpRequest::Assembly(AssemblyOp::Place(moved)));
            bench.settle();
        }
        Changed::OutsideJointStays => {
            let outside = made(bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(root))));
            let _outside_block = bench.block_in(outside, Vec3 { x: 2.0, y: 2.0, z: 2.0 });
            let copy = *copies.first().expect("GUARD: a copy");
            let clone = bench.doc(|doc| doc.components().children(copy).map(|c| c.id).next());
            let clone = clone.expect("GUARD: a clone in the copy");
            joined(bench, Joining { home: root, first: clone, second: outside });
            let to_outside = joint_homes(bench).iter().filter(|home| home.is_none()).count();
            joined(bench, Joining { home: sub, first, second });
            let still = joint_homes(bench).iter().filter(|home| home.is_none()).count();
            if to_outside == 0 || still != to_outside {
                faults.push(format!("{changed:?}: the joints to outside the copy {to_outside} -> {still}"));
            }
        }
        Changed::JointInsideACopy => {
            let copy = *copies.first().expect("GUARD: a copy");
            let clones: Vec<Id<ComponentRec>> =
                bench.doc(|doc| doc.components().children(copy).map(|c| c.id).collect());
            let a = *clones.first().expect("GUARD: a first clone");
            let b = *clones.get(1).expect("GUARD: a second clone");
            // a joint between two parts of one copy is refused in words: the insides of a copy are its source's
            let inside = ContextPath::to_component(bench.session.read().head().view(), copy);
            assert_eq!(bench.session.navigate(ContextChange::To(inside)), Navigated::Moved, "GUARD: into the copy");
            let joint = NewJoint {
                kind: JointKind::Rigid,
                first: at_origin(a),
                second: at_origin(b),
                hold: JointHold::Align,
                scope: JointScope::Local,
                slide: qymcad_doc::Axis3::Z,
            };
            let answer = bench.session.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
            let words = qymcad_phrase::Phrase::new(qymcad_phrase::key!("joint-in-a-copy"));
            if !matches!(&answer, OpOutcome::Refused(refusal) if refusal.phrase() == words) {
                faults.push(format!("{changed:?}: the joint inside a copy answered {answer:?}, not refused in words"));
            }
            bench.settle();
            bench.in_root();
        }
    }
    if let Changed::GroupAdded = changed {
        let inside = ContextPath::to_component(bench.session.read().head().view(), sub);
        assert_eq!(bench.session.navigate(ContextChange::To(inside)), Navigated::Moved, "GUARD: into the source");
        let group = NewMate { kind: MateSpec::Group { members: vec![first, second] } };
        let _group = bench.run(&OpRequest::Assembly(AssemblyOp::AddMate(group)));
        bench.settle();
        bench.in_root();
    }
    if let Changed::PatternAdded = changed {
        let inside = ContextPath::to_component(bench.session.read().head().view(), sub);
        assert_eq!(bench.session.navigate(ContextChange::To(inside)), Navigated::Moved, "GUARD: into the source");
        let rows =
            CompRows { first: row_of(Unit3::Y, 2.0), second: row_of(Unit3::X, 1.0), third: row_of(Unit3::Z, 1.0) };
        let layout = CompPatternLayout::Linear(Box::new(rows));
        let inner = CompPatternSpec { pattern: None, source: first, layout, made: CopiesMade::Clones };
        let _inner = bench.run(&OpRequest::Assembly(AssemblyOp::Pattern(inner)));
        bench.settle();
        bench.in_root();
    }
}

/// THE COPIES OF A SUB-ASSEMBLY FOLLOW THEIR SOURCE, for every change made to the source after it was patterned: a
/// sub-assembly of two blocks (joined rigidly where a row says so) copied 3 along X as clones; then a joint added
/// between its parts, its joint deleted, a part added, a part deleted, an assembly with a part added, a group of its
/// parts made, or a joint made by hand inside a copy - every copy holds what the source holds, parts, the parts of its
/// assemblies, joints, groups and patterns, no more and no less, and still does undone, redone,
/// saved and opened again; and a run elsewhere afterwards (a part added to the root) writes no joint of a copy again,
/// their ids kept. Reported behaviour: a joint or a pattern added to a sub-assembly after it was patterned never
/// reached the copies made.
#[test]
fn the_copies_of_a_sub_assembly_follow_their_source_for_every_change_made_after_them() {
    let mut faults = Vec::new();
    for changed in [
        Changed::JointAdded,
        Changed::JointRemoved,
        Changed::PartAdded,
        Changed::PartDeleted,
        Changed::JointInsideACopy,
        Changed::PatternAdded,
        Changed::PartMoved,
        Changed::OutsideJointStays,
        Changed::AssemblyAdded,
        Changed::GroupAdded,
    ] {
        let mut bench = Bench::new(&format!("clones-follow-{changed:?}"));
        let root = bench.root();
        let new = |parent| NewComponent { parent, placement: Placement::IDENTITY };
        let sub = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewAssembly(new(root))));
        let first = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(sub))));
        let _first_block = bench.block_in(first, Vec3 { x: 10.0, y: 10.0, z: 5.0 });
        let second = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(sub))));
        let _second_block = bench.block_in(second, Vec3 { x: 4.0, y: 4.0, z: 4.0 });
        if let Changed::JointRemoved | Changed::JointInsideACopy = changed {
            joined(&mut bench, Joining { home: sub, first, second });
        }
        let _made = bench.run(&along_x(sub, 3.0));
        bench.settle();
        let copies = pattern_of(&bench).copies;
        let at = Built { root, sub, first, second, copies: copies.clone() };
        changed_in_source(&mut bench, &at, changed, &mut faults);
        faults.extend(unmatched(&bench, sub, &format!("{changed:?}")));
        // undone and redone, and saved and opened again, the copies still hold what the source holds
        bench.undo_steps(1);
        faults.extend(unmatched(&bench, sub, &format!("{changed:?} undone")));
        bench.redo_steps(1);
        faults.extend(unmatched(&bench, sub, &format!("{changed:?} redone")));
        let opened = bench.reopened(&format!("clones-follow-{changed:?}.qcad"));
        faults.extend(unmatched(&opened, sub, &format!("{changed:?} saved and opened")));
        // a run elsewhere writes no joint of a copy again
        let joint_ids = |bench: &Bench| -> Vec<Id<JointRec>> { bench.doc(|doc| doc.joints().ids().collect()) };
        let before = joint_ids(&bench);
        let _elsewhere = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(root))));
        bench.settle();
        let after = joint_ids(&bench);
        if before != after {
            faults.push(format!("{changed:?}: a run elsewhere wrote the joints again: {before:?} -> {after:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// An edit of the insides of a copy of a sub-assembly, asked from the root.
#[derive(Clone, Copy, Debug)]
enum Inside {
    /// A part made in the copy.
    NewPart,
    /// A clone of the copy deleted.
    Delete,
    /// A clone of the copy moved.
    Place,
    /// A joint between the two clones of the copy.
    Joint,
    /// The joint the copy holds between its clones deleted.
    DeleteJoint,
}

/// A request asked inside a copy and the key of the words it is refused in.
struct AskedInside {
    request: OpRequest,
    words: &'static str,
}

/// THE INSIDES OF A COPY OF A SUB-ASSEMBLY ARE EDITED IN THE SOURCE, every edit asked of them refused in words: a
/// sub-assembly of two blocks joined rigidly, copied 3 along X as clones; a part made in a copy, a clone deleted or
/// moved, a joint made between two clones of one copy or its joint deleted - each refused with the words that send the
/// person to the source, and the document as it was. Reported behaviour: an edit inside a copy was taken and silently
/// undone by the next run.
#[test]
fn every_edit_of_the_insides_of_a_copy_of_a_sub_assembly_is_refused_in_words() {
    let mut faults = Vec::new();
    for inside in [Inside::NewPart, Inside::Delete, Inside::Place, Inside::Joint, Inside::DeleteJoint] {
        let mut bench = Bench::new(&format!("copy-insides-{inside:?}"));
        let root = bench.root();
        let new = |parent| NewComponent { parent, placement: Placement::IDENTITY };
        let sub = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewAssembly(new(root))));
        let first = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(sub))));
        let _first_block = bench.block_in(first, Vec3 { x: 10.0, y: 10.0, z: 5.0 });
        let second = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(sub))));
        let _second_block = bench.block_in(second, Vec3 { x: 4.0, y: 4.0, z: 4.0 });
        joined(&mut bench, Joining { home: sub, first, second });
        let _made = bench.run(&along_x(sub, 3.0));
        bench.settle();
        let copy = *pattern_of(&bench).copies.first().expect("GUARD: a copy");
        let clones: Vec<Id<ComponentRec>> = bench.doc(|doc| doc.components().children(copy).map(|c| c.id).collect());
        let a = *clones.first().expect("GUARD: a first clone");
        let b = *clones.get(1).expect("GUARD: a second clone");
        let copy_joint = bench.doc(|doc| {
            doc.joints()
                .iter()
                .find(|j| doc.connector(j.first).is_some_and(|c| c.owner == a || c.owner == b))
                .map(|j| j.id)
        });
        let refused_inside = |request: OpRequest| AskedInside { request, words: "copy-insides-in-source" };
        let refused_joint = |request: OpRequest| AskedInside { request, words: "joint-in-a-copy" };
        let asked = match inside {
            Inside::NewPart => refused_inside(OpRequest::Assembly(AssemblyOp::NewPart(new(copy)))),
            Inside::Delete => {
                let delete = DeleteComponent { component: a, dependents: Cascade::Alone };
                refused_inside(OpRequest::Assembly(AssemblyOp::Delete(delete)))
            }
            Inside::Place => {
                let place = PlaceComponent { component: a, placement: Placement::IDENTITY };
                refused_inside(OpRequest::Assembly(AssemblyOp::Place(place)))
            }
            Inside::Joint => {
                let joint = NewJoint {
                    kind: JointKind::Rigid,
                    first: at_origin(a),
                    second: at_origin(b),
                    hold: JointHold::Align,
                    scope: JointScope::Local,
                    slide: qymcad_doc::Axis3::Z,
                };
                refused_joint(OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))))
            }
            Inside::DeleteJoint => {
                let joint = copy_joint.expect("GUARD: the joint of the copy");
                refused_joint(OpRequest::Assembly(AssemblyOp::DeleteJoint(joint)))
            }
        };
        let before = holds(&bench, &[copy]);
        let answer = bench.session.run(&asked.request);
        bench.settle();
        let wanted = qymcad_phrase::Phrase::new(qymcad_phrase::Key::new(asked.words));
        if !matches!(&answer, OpOutcome::Refused(refusal) if refusal.phrase() == wanted) {
            faults.push(format!("{inside:?}: answered {answer:?}, not refused with {}", asked.words));
        }
        if holds(&bench, &[copy]) != before {
            faults.push(format!("{inside:?}: the copy changed"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
