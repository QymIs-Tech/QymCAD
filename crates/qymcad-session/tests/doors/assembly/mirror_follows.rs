//! The mirror of a sub-assembly follows its source: what is added to the source, taken from it or changed in it after
//! the mirror reaches the image, reflected; the insides of the image are edited in the source.

use qymcad_doc::{CompPatternLayout, CompRows, CopiesMade, JointRec};
use qymcad_math::{Plane, Point3, Unit3, Vec3, tol};
use qymcad_ops::{CompPatternSpec, MirrorPartSpec, PlaceComponent};

use super::patterns::{Joining, joined, joint_homes, row_of};
use super::*;

/// The plane the probe mirrors through: x = 50, so an origin at x stands at 100 - x in the image.
const MIRROR_X: f64 = 50.0;

/// What is changed in a sub-assembly after it is mirrored.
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
    /// A pattern of its first part, 2 along Y, made inside it.
    PatternAdded,
    /// Its second part moved 7 along Y.
    PartMoved,
    /// A joint asked inside the image, between two of its parts: refused - the insides of the image are its source's.
    JointInsideTheImage,
    /// The source sub-assembly itself moved 6 along X and 5 along Y.
    SourceMoved,
}

/// The sub-assembly mirrored and what stands in it: the source, its two parts and the image.
struct Built {
    sub: Id<ComponentRec>,
    first: Id<ComponentRec>,
    second: Id<ComponentRec>,
    image: Id<ComponentRec>,
}

/// What an assembly holds, the image read as its source is: its parts with a body, the joints between them, the
/// patterns in it.
fn counted(bench: &Bench, assembly: Id<ComponentRec>) -> String {
    let homes = joint_homes(bench);
    bench.doc(|doc| {
        let parts = doc.components().children(assembly).filter(|c| doc.timeline().builds_body(c.id)).count();

        let joints = homes.iter().filter(|home| **home == Some(assembly)).count();
        let patterns = doc.comp_patterns().iter().filter(|p| p.parent == assembly).count();
        format!("{parts} parts, {joints} joints, {patterns} patterns")
    })
}

/// The origin of `component` in the world, as the assembly solved it: its pose in its parent carried up to the root.
fn world_origin(bench: &Bench, component: Id<ComponentRec>) -> Option<Point3> {
    let read = bench.session.read();
    let poses = &read.derived().assembly().poses;
    let doc = read.doc();
    let mut at = *poses.get(&component)?;
    let mut parent = doc.components().get(component).and_then(|c| c.parent);
    while let Some(up) = parent {
        at = at.then(poses.get(&up).copied().unwrap_or(Placement::IDENTITY));
        parent = doc.components().get(up).and_then(|c| c.parent);
    }
    Some(at.point(Point3::ORIGIN))
}

/// The sources of the image parts of `image`, each with its image part.
struct Pair {
    source: Id<ComponentRec>,
    image: Id<ComponentRec>,
}

/// Every image part of `image` with the part it mirrors.
fn pairs(bench: &Bench, image: Id<ComponentRec>) -> Vec<Pair> {
    bench.doc(|doc| {
        doc.timeline()
            .in_order()
            .filter_map(|node| {
                let qymcad_doc::FeatureKind::MirrorPart(mirror) = &node.kind else { return None };
                let held = doc.components().get(node.part).and_then(|part| part.parent) == Some(image);
                held.then_some(Pair { source: mirror.source, image: node.part })
            })
            .collect()
    })
}

/// What is wrong with the image of `at` against its source, said `when`; `None` while the image holds what the source
/// holds and every image part stands at the reflection of its source's origin through x = 50.
fn unmatched(bench: &Bench, at: &Built, when: &str) -> Option<String> {
    let source = counted(bench, at.sub);
    let image = counted(bench, at.image);
    if source != image {
        return Some(format!("{when}: the source holds {source}, the image {image}"));
    }
    // a component of the image with no body of its own, no copy a pattern lays, would be a part its mirror no longer
    // makes
    let bare = bench.doc(|doc| {
        let laid: Vec<Id<ComponentRec>> = doc.comp_patterns().iter().flat_map(|p| p.copies.iter().copied()).collect();
        doc.components()
            .children(at.image)
            .filter(|c| !laid.contains(&c.id) && !doc.timeline().builds_body(c.id))
            .count()
    });
    if bare > 0 {
        return Some(format!("{when}: {bare} components of the image hold no body"));
    }
    let reflected = |from: Point3| Point3 { x: 2.0 * MIRROR_X - from.x, y: from.y, z: from.z };
    let source_at = world_origin(bench, at.sub);
    let image_at = world_origin(bench, at.image);
    let image_off =
        source_at.map(reflected).is_none_or(|wanted| image_at.is_none_or(|at| at.distance(wanted) > tol::WELD.mm));
    if image_off {
        return Some(format!("{when}: the image at {image_at:?}, the source at {source_at:?}"));
    }
    for pair in pairs(bench, at.image) {
        let nowhere = || Some(format!("{when}: {:?} or its image stands nowhere", pair.source));
        let Some(from) = world_origin(bench, pair.source) else { return nowhere() };
        let Some(to) = world_origin(bench, pair.image) else { return nowhere() };
        let wanted = Point3 { x: 2.0 * MIRROR_X - from.x, y: from.y, z: from.z };
        if to.distance(wanted) > tol::WELD.mm {
            return Some(format!("{when}: the image of {:?} at {to:?}, not {wanted:?}", pair.source));
        }
    }
    None
}

/// The change `changed` made to the source of `at` after it was mirrored; a fault of the row itself into `faults`.
fn changed_in_source(bench: &mut Bench, at: &Built, changed: Changed, faults: &mut Vec<String>) {
    let Built { sub, first, second, image } = *at;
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
            bench.in_root();
        }
        Changed::PartDeleted => {
            let delete = DeleteComponent { component: second, dependents: Cascade::Alone };
            let _gone = bench.run(&OpRequest::Assembly(AssemblyOp::Delete(delete)));
            bench.settle();
        }
        Changed::PatternAdded => {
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
        Changed::PartMoved => {
            let moved = PlaceComponent {
                component: second,
                placement: Placement { shift: Vec3 { x: 0.0, y: 7.0, z: 0.0 }, ..Placement::IDENTITY },
            };
            let _moved = bench.run(&OpRequest::Assembly(AssemblyOp::Place(moved)));
            bench.settle();
        }
        Changed::SourceMoved => {
            let moved = PlaceComponent {
                component: sub,
                placement: Placement { shift: Vec3 { x: 6.0, y: 5.0, z: 0.0 }, ..Placement::IDENTITY },
            };
            let _moved = bench.run(&OpRequest::Assembly(AssemblyOp::Place(moved)));
            bench.settle();
        }
        Changed::JointInsideTheImage => {
            let parts: Vec<Id<ComponentRec>> = pairs(bench, image).iter().map(|pair| pair.image).collect();
            let a = *parts.first().expect("GUARD: a first image part");
            let b = *parts.get(1).expect("GUARD: a second image part");
            let inside = ContextPath::to_component(bench.session.read().head().view(), image);
            assert_eq!(bench.session.navigate(ContextChange::To(inside)), Navigated::Moved, "GUARD: into the image");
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
                faults.push(format!("{changed:?}: the joint inside the image answered {answer:?}, not refused"));
            }
            bench.settle();
            bench.in_root();
        }
    }
}

/// THE MIRROR OF A SUB-ASSEMBLY FOLLOWS ITS SOURCE, for every change made to the source after it was mirrored: a
/// sub-assembly of a block 10 x 10 x 5 and a block 4 x 4 x 4 (joined rigidly where a row says so) mirrored through
/// x = 50 into the root, its parts linked; then a joint added between its parts, its joint deleted, a part added, a
/// part deleted, a pattern made inside it, a part moved, or a joint asked inside the image - the image holds what the
/// source holds, parts, joints and patterns, every image part at the reflection of its source, and still does undone,
/// redone, saved and opened again; a run elsewhere afterwards (a part added to the root) writes no joint and no part of
/// the image again. Reported behaviour: a joint added to a sub-assembly after it was mirrored never reached the image.
#[test]
fn the_mirror_of_a_sub_assembly_follows_its_source_for_every_change_made_after_it() {
    let mut faults = Vec::new();
    for changed in [
        Changed::JointAdded,
        Changed::JointRemoved,
        Changed::PartAdded,
        Changed::PartDeleted,
        Changed::PatternAdded,
        Changed::PartMoved,
        Changed::JointInsideTheImage,
        Changed::SourceMoved,
    ] {
        let mut bench = Bench::new(&format!("mirror-follows-{changed:?}"));
        let root = bench.root();
        let new = |parent| NewComponent { parent, placement: Placement::IDENTITY };
        let sub = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewAssembly(new(root))));
        let first = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(sub))));
        let _first_block = bench.block_in(first, Vec3 { x: 10.0, y: 10.0, z: 5.0 });
        let second = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(sub))));
        let _second_block = bench.block_in(second, Vec3 { x: 4.0, y: 4.0, z: 4.0 });
        bench.in_root();
        if let Changed::JointRemoved | Changed::JointInsideTheImage = changed {
            joined(&mut bench, Joining { home: sub, first, second });
        }
        let plane = Plane { origin: Point3 { x: MIRROR_X, y: 0.0, z: 0.0 }, normal: Unit3::X };
        let mirror = MirrorPartSpec { source: sub, plane, into: root, made: CopiesMade::Clones };
        let _mirrored = bench.run(&OpRequest::Assembly(AssemblyOp::MirrorPart(mirror)));
        bench.settle();
        let image = bench.doc(|doc| {
            doc.components()
                .children(root)
                .filter(|c| c.kind == qymcad_doc::ComponentKind::Assembly)
                .map(|c| c.id)
                .last()
        });
        let Some(image) = image.filter(|image| *image != sub) else {
            faults.push(format!("{changed:?}: GUARD no image made"));
            continue;
        };
        let at = Built { sub, first, second, image };
        faults.extend(unmatched(&bench, &at, &format!("{changed:?} GUARD as made")));
        changed_in_source(&mut bench, &at, changed, &mut faults);
        faults.extend(unmatched(&bench, &at, &format!("{changed:?}")));
        // a refused edit makes no step to undo
        if !matches!(changed, Changed::JointInsideTheImage) {
            bench.undo_steps(1);
            bench.settle();
            faults.extend(unmatched(&bench, &at, &format!("{changed:?} undone")));
            bench.redo_steps(1);
            bench.settle();
            faults.extend(unmatched(&bench, &at, &format!("{changed:?} redone")));
        }
        let opened = bench.reopened(&format!("mirror-follows-{changed:?}.qcad"));
        faults.extend(unmatched(&opened, &at, &format!("{changed:?} saved and opened")));
        // a run elsewhere writes no joint and no part of the image again
        let ids = |bench: &Bench| -> Vec<String> {
            bench.doc(|doc| {
                let joints = doc.joints().ids().map(|id: Id<JointRec>| format!("{id:?}"));
                joints.chain(doc.components().children(image).map(|c| format!("{:?}", c.id))).collect()
            })
        };
        let before = ids(&bench);
        let _elsewhere = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(root))));
        bench.settle();
        let after = ids(&bench);
        if before != after {
            faults.push(format!("{changed:?}: a run elsewhere wrote the image again: {before:?} -> {after:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// An edit of the insides of the image of a mirror, asked from the root.
#[derive(Clone, Copy, Debug)]
enum Inside {
    /// A part made in the image.
    NewPart,
    /// A part of the image deleted.
    Delete,
    /// A part of the image moved.
    Place,
    /// The image itself moved: it stands where the plane of the mirror puts it.
    MoveImage,
    /// The source mirrored again into itself: refused before anything is laid.
    IntoItsSource,
}

/// THE INSIDES OF THE IMAGE OF A SUB-ASSEMBLY MIRRORED ARE EDITED IN THE SOURCE, every edit asked of them refused in
/// words: a sub-assembly of two blocks mirrored through x = 50, its parts linked; a part made in the image, a part of it
/// deleted or moved - each refused with the words that send the person to the source; the image itself moved - refused
/// in the words of the plane; the source mirrored into itself - refused; and the image as it was.
/// Reported behaviour: an edit inside a copy was taken and silently undone by the next run.
#[test]
fn every_edit_of_the_insides_of_the_image_of_a_sub_assembly_mirrored_is_refused_in_words() {
    let mut faults = Vec::new();
    for inside in [Inside::NewPart, Inside::Delete, Inside::Place, Inside::MoveImage, Inside::IntoItsSource] {
        let mut bench = Bench::new(&format!("image-insides-{inside:?}"));
        let root = bench.root();
        let new = |parent| NewComponent { parent, placement: Placement::IDENTITY };
        let sub = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewAssembly(new(root))));
        let first = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(sub))));
        let _first_block = bench.block_in(first, Vec3 { x: 10.0, y: 10.0, z: 5.0 });
        let second = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(sub))));
        let _second_block = bench.block_in(second, Vec3 { x: 4.0, y: 4.0, z: 4.0 });
        bench.in_root();
        let plane = Plane { origin: Point3 { x: MIRROR_X, y: 0.0, z: 0.0 }, normal: Unit3::X };
        let mirror = MirrorPartSpec { source: sub, plane, into: root, made: CopiesMade::Clones };
        let _mirrored = bench.run(&OpRequest::Assembly(AssemblyOp::MirrorPart(mirror)));
        bench.settle();
        let image = bench.doc(|doc| {
            doc.components()
                .children(root)
                .filter(|c| c.id != sub && c.kind == qymcad_doc::ComponentKind::Assembly)
                .map(|c| c.id)
                .last()
        });
        let image = image.expect("GUARD: the image");
        let part = pairs(&bench, image).first().map(|pair| pair.image).expect("GUARD: an image part");
        let words = match inside {
            Inside::NewPart | Inside::Delete | Inside::Place => qymcad_phrase::key!("copy-insides-in-source"),
            Inside::MoveImage => qymcad_phrase::key!("mirror-image-placed-by-plane"),
            Inside::IntoItsSource => qymcad_phrase::key!("mirror-into-its-source"),
        };
        let request = match inside {
            Inside::NewPart => OpRequest::Assembly(AssemblyOp::NewPart(new(image))),
            Inside::Delete => {
                OpRequest::Assembly(AssemblyOp::Delete(DeleteComponent { component: part, dependents: Cascade::Alone }))
            }
            Inside::Place => {
                let moved = PlaceComponent {
                    component: part,
                    placement: Placement { shift: Vec3 { x: 0.0, y: 9.0, z: 0.0 }, ..Placement::IDENTITY },
                };
                OpRequest::Assembly(AssemblyOp::Place(moved))
            }
            Inside::MoveImage => {
                let moved = PlaceComponent {
                    component: image,
                    placement: Placement { shift: Vec3 { x: 0.0, y: 9.0, z: 0.0 }, ..Placement::IDENTITY },
                };
                OpRequest::Assembly(AssemblyOp::Place(moved))
            }
            Inside::IntoItsSource => {
                let mirror = MirrorPartSpec { source: sub, plane, into: sub, made: CopiesMade::Clones };
                OpRequest::Assembly(AssemblyOp::MirrorPart(mirror))
            }
        };
        let before = counted(&bench, image);
        let answer = bench.session.run(&request);
        bench.settle();
        let wanted = qymcad_phrase::Phrase::new(words);
        if !matches!(&answer, OpOutcome::Refused(refusal) if refusal.phrase() == wanted) {
            faults.push(format!("{inside:?}: answered {answer:?}, not refused in words"));
        }
        if counted(&bench, image) != before {
            faults.push(format!("{inside:?}: the image changed"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
