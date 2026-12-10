//! The requests of the rows of the tree, run through the edit door: sketches dropped on a component; a part dropped
//! after the last of its siblings goes to the end of its own assembly and nowhere else; a drop of nothing, of a part
//! onto itself or of the root asks nothing; a subassembly is moved or cloned into an assembly and never into a part.

use qymcad_doc::{
    AnyId, CompPatternLayout, CompRow, CompRows, ComponentRec, CopiesMade, FeatureKind, Id, ItemRef, Name, Node, Value,
    display_name,
};
use qymcad_math::{Placement, Unit3, Vec3};
use qymcad_ops::{
    AssemblyOp, Cascade, ClipHow, ClipRequest, CompPatternSpec, ContextPath, DropZone, NewComponent, OpRequest,
    RenameRec, TreeDrop, delete_request, drop_request,
};
use qymcad_rebuild::NodeNote;
use qymcad_session::{ClipOutcome, ContextChange, FileOutcome, FileRequest, Navigated, OpOutcome};

use crate::bench::Bench;

/// A sketch dropped onto another part goes into it in one step, its curves with it, and none stays in the part it left;
/// dropped on its own part or between rows, it makes no request.
#[test]
fn a_sketch_dropped_on_another_part_moves_into_it() {
    let mut bench = Bench::new("tree-sketch-move");
    let from = bench.part();
    let root = bench.session.read().doc().root();
    let made = bench
        .run(&OpRequest::Assembly(AssemblyOp::NewPart(NewComponent { parent: root, placement: Placement::IDENTITY })));
    let into = made.iter().find_map(|id| if let AnyId::Component(c) = id { Some(*c) } else { None }).expect("a part");
    let sketch = bench.sketch();
    bench.square(sketch, 10.0);
    let curves = bench.session.read().doc().sketch(sketch).expect("the sketch").entities.len();
    let drop = |zone, target| TreeDrop {
        moving: vec![AnyId::Sketch(sketch)],
        target: AnyId::Component(target),
        zone,
        group_name: Name::Given(String::from("Subassembly")),
    };
    for zone in [DropZone::Before, DropZone::After] {
        assert_eq!(drop_request(bench.session.read().doc(), &drop(zone, into)), None, "{zone:?}");
    }
    assert_eq!(drop_request(bench.session.read().doc(), &drop(DropZone::Onto, from)), None, "its own part");
    let request = drop_request(bench.session.read().doc(), &drop(DropZone::Onto, into)).expect("a request");
    let undo_before = bench.session.read().names().undo.len();
    let _moved = bench.run(&request);
    bench.settle();
    let read = bench.session.read();
    let doc = read.doc();
    let sketches_of = |part| {
        doc.timeline()
            .in_order()
            .filter(|n| n.part == part)
            .filter_map(|n| if let FeatureKind::Sketch(s) = n.kind { doc.sketch(s) } else { None })
            .map(|s| s.entities.len())
            .collect::<Vec<_>>()
    };
    assert_eq!(sketches_of(from), Vec::<usize>::new(), "nothing stays behind");
    assert_eq!(sketches_of(into), vec![curves], "the sketch with its curves");
    assert_eq!(read.names().undo.len(), undo_before + 1, "one step");
}

/// What is picked to delete among a pattern of three: a copy, the source.
#[derive(Clone, Copy, Debug)]
enum Picked {
    Copy,
    Source,
}

/// A copy of a pattern of components deleted from the tree takes the whole pattern with it, the source staying; the
/// source deleted takes its pattern too; either is one step that undo takes back whole.
#[test]
fn a_copy_of_a_component_pattern_is_deleted_with_its_pattern() {
    let mut bench = Bench::new("tree-pattern-delete");
    let _block = bench.block(Vec3 { x: 10.0, y: 10.0, z: 5.0 });
    let source = bench.part();
    assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::root())), Navigated::Moved);
    let row = CompRow { direction: Unit3::X, step: Value::literal(30.0), count: Value::literal(3.0), along: None };
    let unused = CompRow { direction: Unit3::Y, step: Value::literal(30.0), count: Value::literal(1.0), along: None };
    let layout = CompPatternLayout::Linear(Box::new(CompRows { first: row, second: unused.clone(), third: unused }));
    let _laid = bench.run(&OpRequest::Assembly(AssemblyOp::Pattern(CompPatternSpec {
        pattern: None,
        source,
        layout,
        made: CopiesMade::Clones,
    })));
    bench.settle();
    let laid = bench.session.read().head().key;
    let pattern = bench.session.read().doc().comp_patterns().iter().next().expect("a pattern").clone();
    assert_eq!(pattern.copies.len(), 2);
    for picked in [Picked::Copy, Picked::Source] {
        let target = match picked {
            Picked::Copy => pattern.copies[1],
            Picked::Source => source,
        };
        let request =
            delete_request(bench.session.read().doc(), &[ItemRef::Record(AnyId::Component(target))], Cascade::Alone)
                .expect("a request");
        let _deleted = bench.run(&request);
        bench.settle();
        let read = bench.session.read();
        let doc = read.doc();
        assert_eq!(doc.comp_patterns().iter().count(), 0, "{picked:?}: the pattern goes");
        assert!(pattern.copies.iter().all(|c| doc.component(*c).is_none()), "{picked:?}: every copy goes");
        let source_stays = matches!(picked, Picked::Copy);
        assert_eq!(doc.component(source).is_some(), source_stays, "{picked:?}: the source");
        let _undone = bench.session.undo();
        bench.settle();
        assert_eq!(bench.session.read().head().key, laid, "{picked:?}: one step");
    }
}

/// The height of the body of `part` as derived now; zero with none.
fn height_of(bench: &Bench, part: Id<ComponentRec>) -> f64 {
    let read = bench.session.read();
    read.derived()
        .bodies()
        .values()
        .filter(|body| body.owner == part && body.consumed_by.is_none())
        .map(|body| body.built.mesh().bounds().size().z)
        .fold(0.0, f64::max)
}

/// The extrusion of `part`, the one feature that gives it a body.
fn extrusion_of(bench: &Bench, part: Id<ComponentRec>) -> Option<Id<Node>> {
    let read = bench.session.read();
    let doc = read.doc();
    doc.timeline().in_order().find(|n| n.part == part && matches!(n.kind, FeatureKind::Prism(_))).map(|n| n.id)
}

/// A PATTERN OF COMPONENTS MAKES CLONES OR PARTS OF THEIR OWN, by its "Create clones" switch: three blocks 5 high
/// along X; clones follow the source's extrusion set to 20 and have no feature of their own; parts of their own each
/// hold the source's extrusion copied, and the first one set to 12 changes it alone - the source and the other copy
/// stay 5, and the source set to 20 leaves both copies as they were. The pattern switched to the other kind on its
/// reopen makes its copies anew of that kind.
#[test]
fn a_pattern_makes_clones_that_follow_the_source_or_parts_of_their_own_that_do_not() {
    let mut faults = Vec::new();
    for made in [CopiesMade::Clones, CopiesMade::Parts] {
        let mut bench = Bench::new(&format!("tree-pattern-{made:?}"));
        let block = bench.block(Vec3 { x: 10.0, y: 10.0, z: 5.0 });
        let source = bench.part();
        assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::root())), Navigated::Moved);
        let row = CompRow { direction: Unit3::X, step: Value::literal(30.0), count: Value::literal(3.0), along: None };
        let unused =
            CompRow { direction: Unit3::Y, step: Value::literal(30.0), count: Value::literal(1.0), along: None };
        let layout =
            CompPatternLayout::Linear(Box::new(CompRows { first: row, second: unused.clone(), third: unused }));
        let spec = CompPatternSpec { pattern: None, source, layout, made };
        let _laid = bench.run(&OpRequest::Assembly(AssemblyOp::Pattern(spec.clone())));
        bench.settle();
        let pattern = bench.session.read().doc().comp_patterns().iter().next().expect("a pattern").clone();
        let copies = pattern.copies.clone();
        let own: Vec<Option<Id<Node>>> = copies.iter().map(|c| extrusion_of(&bench, *c)).collect();
        let heights = |bench: &Bench| copies.iter().map(|c| height_of(bench, *c)).collect::<Vec<f64>>();
        if pattern.made != made || heights(&bench) != vec![5.0, 5.0] {
            faults.push(format!("{made:?}: laid {:?}, copies {:?} high", pattern.made, heights(&bench)));
        }
        match made {
            CopiesMade::Clones => {
                if own.iter().any(Option::is_some) {
                    faults.push(format!("clones hold features of their own: {own:?}"));
                }
                bench.height(block, 20.0);
                bench.settle();
                if heights(&bench) != vec![20.0, 20.0] {
                    faults.push(format!("clones after the source set to 20: {:?}", heights(&bench)));
                }
            }
            CopiesMade::Parts => {
                let Some(Some(first)) = own.first().copied() else {
                    faults.push(format!("parts of their own hold no extrusion: {own:?}"));
                    continue;
                };
                bench.height(first, 12.0);
                bench.settle();
                let source_high = height_of(&bench, source);
                if heights(&bench) != vec![12.0, 5.0] || (source_high - 5.0).abs() > 1e-9 {
                    faults.push(format!("the first copy set to 12: {:?}, the source {source_high}", heights(&bench)));
                }
                bench.height(block, 20.0);
                bench.settle();
                if heights(&bench) != vec![12.0, 5.0] {
                    faults.push(format!("parts after the source set to 20: {:?}", heights(&bench)));
                }
                // switched back to clones on its reopen: the copies made anew, following the source
                let back = CompPatternSpec { pattern: Some(pattern.id), made: CopiesMade::Clones, ..spec };
                let _changed = bench.run(&OpRequest::Assembly(AssemblyOp::Pattern(back)));
                bench.settle();
                let now = bench.session.read().doc().comp_patterns().iter().next().expect("the pattern").clone();
                let tall: Vec<f64> = now.copies.iter().map(|c| height_of(&bench, *c)).collect();
                if now.made != CopiesMade::Clones || tall != vec![20.0, 20.0] {
                    faults.push(format!("switched to clones: {:?}, copies {tall:?} high", now.made));
                }
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A NODE DELETED TAKES THE NAMES OF ITS BODIES WITH IT: the cooler of the released program keeps the name of every
/// body it made ("Body 9" for its part's last), and deleting the node that made a named body leaves a document whose
/// names of bodies stand only on nodes that stand - one the reader of a file takes back.
#[test]
fn a_node_deleted_takes_the_names_of_its_bodies_with_it() {
    let mut bench = Bench::new("tree-body-names");
    bench.example_opened("cooler.qcad");
    let named = {
        let read = bench.session.read();
        let doc = read.doc();
        let names: Vec<_> = doc.body_marks().bodies().map(|body| body.node).collect();
        assert!(!names.is_empty(), "the cooler keeps the names of its bodies");
        doc.timeline().in_order().map(|n| n.id).filter(|node| names.contains(node)).last().expect("a named node")
    };
    let request = delete_request(bench.session.read().doc(), &[ItemRef::Record(AnyId::Node(named))], Cascade::Alone)
        .expect("a request");
    let _deleted = bench.run(&request);
    bench.settle();
    let read = bench.session.read();
    let doc = read.doc();
    assert!(doc.node(named).is_none(), "the node is deleted");
    let dangling: Vec<_> = doc.body_marks().bodies().filter(|body| doc.node(body.node).is_none()).collect();
    assert!(dangling.is_empty(), "names of bodies of nodes gone: {dangling:?}");
}

/// A FILE OF THE RELEASED PROGRAM OPENS REBUILT AND SAYS WHAT THIS BUILD FINDS: the case kept two warnings from its
/// last rebuild ("built a hair short" beside chamfer 11966, "found by place" beside sketch 32's node 11969). Opened
/// here, every node is built again, and a node says only what this build's rebuild found of it - a note of its
/// landing, a reference found by place, a body made otherwise than the file kept - never the released words.
#[test]
fn a_released_file_opens_rebuilt_and_says_what_this_build_finds_not_what_the_file_kept() {
    let mut bench = Bench::new("tree-kept-warnings");
    let example = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/QymBoxPc-Case.qcad");
    let copy = bench.folder().join("QymBoxPc-Case.qcad");
    let _bytes = std::fs::copy(example, &copy).expect("a copy of the example");
    assert!(matches!(bench.session.file(FileRequest::Open(copy)), FileOutcome::Started(_)));
    bench.settle();
    let read = bench.session.read();
    let kept: Vec<u64> = read
        .doc()
        .timeline()
        .in_order()
        .filter(|node| {
            read.derived()
                .node(node.id)
                .is_some_and(|derived| derived.notes.iter().any(|note| matches!(note, NodeNote::Kept(_))))
        })
        .map(|node| node.id.raw())
        .collect();
    assert!(kept.is_empty(), "nodes saying a warning the file kept: {kept:?}");
    for raw in [11966, 11969] {
        // the node by its own id, or by the sketch it lays: the step from schema two gives a node laying a sketch a
        // fresh id and keeps the sketch's
        let node = read
            .doc()
            .timeline()
            .in_order()
            .find(|node| node.id.raw() == raw || qymcad_doc::held_by(&node.kind).map(qymcad_doc::raw_of) == Some(raw))
            .expect("the node the file warned of");
        let outcome = read.derived().node(node.id).map(|derived| derived.outcome.clone());
        assert!(
            matches!(outcome, Some(qymcad_rebuild::NodeOutcome::Built)),
            "node {raw} the file kept a warning of is built again on opening: {outcome:?}"
        );
    }
    let standing = read
        .doc()
        .timeline()
        .in_order()
        .filter(|node| {
            read.derived().node(node.id).is_some_and(|d| matches!(d.outcome, qymcad_rebuild::NodeOutcome::Built))
        })
        .count();
    assert!(
        usize::try_from(read.derived().report().built).is_ok_and(|built| built >= standing),
        "the opening built {} nodes of the {standing} that stand: the file is rebuilt, not taken as it came",
        read.derived().report().built
    );
}

/// A box of its own in the part of the bench, built: a node that makes a new body.
fn new_box(bench: &mut Bench) -> Id<Node> {
    use qymcad_doc::{Combine, PrimitiveFeature, PrimitiveShape};
    let shape =
        PrimitiveShape::Box { width: Value::literal(4.0), depth: Value::literal(4.0), height: Value::literal(4.0) };
    let spec =
        FeatureKind::Primitive(PrimitiveFeature { shape, placement: Placement::IDENTITY, combine: Combine::NewBody });
    let node = bench.feature(spec);
    bench.settle();
    node
}

/// A BODY KEEPS THE NAME IT WAS FIRST BUILT WITH: the released program named a body once, when a node made it ("Body N",
/// N one past the bodies the document held), and a node deleted above did not move the number. Three boxes are written
/// "Body 1" to "Body 3" once their rebuild lands, without a step of undo, and the derived data stands for the head with
/// the names under its key (the stamp a saved file's cache carries); the second deleted, the third still reads
/// "Body 3", and undo of the delete brings "Body 2" back with its node.
#[test]
fn a_body_keeps_the_name_it_was_first_built_with() {
    use qymcad_doc::{AutoName, BodyRef, BodySlot, Name, NameKind};
    let mut bench = Bench::new("tree-first-names");
    let steps = bench.session.read().names().undo.len();
    let boxes = [new_box(&mut bench), new_box(&mut bench), new_box(&mut bench)];
    let name = |bench: &Bench, node| {
        let body = BodyRef { node, slot: BodySlot { index: 0 } };
        bench.session.read().doc().body_marks().name(body).cloned()
    };
    let body = |ordinal| Some(Name::Auto(AutoName { kind: NameKind::Body, ordinal }));
    let written: Vec<_> = boxes.iter().map(|node| name(&bench, *node)).collect();
    assert_eq!(written, [body(1), body(2), body(3)], "the names the boxes were first built with");
    assert_eq!(bench.session.read().names().undo.len(), steps + 3, "writing the names made a step of undo");
    let stamp = bench.session.read().derived().for_key();
    assert_eq!(
        stamp,
        Some(bench.session.read().state().key),
        "the derived data carried to the head with the names is not stamped with its key"
    );
    let request = delete_request(bench.session.read().doc(), &[ItemRef::Record(AnyId::Node(boxes[1]))], Cascade::Alone)
        .expect("a request");
    let _deleted = bench.run(&request);
    bench.settle();
    assert_eq!(name(&bench, boxes[2]), body(3), "the third box was named again after the second was deleted");
    assert_eq!(name(&bench, boxes[0]), body(1));
    let _undone = bench.session.undo();
    bench.settle();
    assert_eq!(name(&bench, boxes[1]), body(2), "undo of the delete did not bring the second box's name back");
}

/// A name a part is copied under, with what it is.
struct CopyRow {
    what: &'static str,
    name: Option<&'static str>,
}

/// A COPY OF A PART PASTED BESIDE IT IS SHOWN BY ANOTHER NAME, as the released program told a copy from its original
/// (`a_copy_is_told_from_its_original`): the part copied and pasted into the root reads "Part 2" beside "Part 1" when
/// the program named it, "Housing (2)" beside "Housing" when the person did.
#[test]
fn a_copy_of_a_part_pasted_beside_it_is_shown_by_another_name() {
    let rows = [
        CopyRow { what: "a part the program named", name: None },
        CopyRow { what: "a part the person named", name: Some("Housing") },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut bench = Bench::new("tree-copy-name");
        let _block = bench.block(Vec3 { x: 10.0, y: 10.0, z: 5.0 });
        let part = bench.part();
        if let Some(name) = row.name {
            let rename = RenameRec { beside: Vec::new(), id: part, name: Name::Given(name.to_owned()) };
            let _named = bench.run(&OpRequest::Assembly(AssemblyOp::Rename(rename)));
        }
        let copied = bench.session.clip(ClipRequest::Components { components: vec![part], how: ClipHow::Copy });
        assert!(matches!(copied, ClipOutcome::Held), "{}: the copy is taken: {copied:?}", row.what);
        let root = bench.session.read().doc().root();
        let paste = bench.session.read().clipboard().and_then(|clip| clip.paste_components(root));
        let made = bench.run(&paste.expect("a paste of the part"));
        let read = bench.session.read();
        let view = read.doc();
        let copy =
            made.iter().find_map(|id| if let AnyId::Component(c) = id { (*c != part).then_some(*c) } else { None });
        let Some(copy) = copy else {
            faults.push(format!("{}: the paste made no part: {made:?}", row.what));
            continue;
        };
        let original = display_name(&view, AnyId::Component(part));
        let copied = display_name(&view, AnyId::Component(copy));
        if original == copied {
            faults.push(format!("{}: the copy is shown as its original, {copied:?}", row.what));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A subassembly of the root holding three parts, and a second one holding one: their ids.
struct Two {
    first: Id<ComponentRec>,
    parts: [Id<ComponentRec>; 3],
    second: Id<ComponentRec>,
    other: Id<ComponentRec>,
}

fn two_subassemblies(bench: &mut Bench) -> Two {
    let root = bench.session.read().doc().root();
    let new = |parent| NewComponent { parent, placement: Placement::IDENTITY };
    let made = |bench: &mut Bench, request: OpRequest| {
        let ids = bench.run(&request);
        ids.iter().find_map(|id| if let AnyId::Component(c) = id { Some(*c) } else { None }).expect("a component")
    };
    let first = made(bench, OpRequest::Assembly(AssemblyOp::NewAssembly(new(root))));
    let parts = [0, 1, 2].map(|_| made(bench, OpRequest::Assembly(AssemblyOp::NewPart(new(first)))));
    let second = made(bench, OpRequest::Assembly(AssemblyOp::NewAssembly(new(root))));
    let other = made(bench, OpRequest::Assembly(AssemblyOp::NewPart(new(second))));
    let _moved = bench.session.navigate(ContextChange::To(ContextPath::root()));
    Two { first, parts, second, other }
}

/// A drop of `moving` at `zone` of `target`.
fn drop_of(moving: Vec<AnyId>, target: Id<ComponentRec>, zone: DropZone) -> TreeDrop {
    TreeDrop { moving, target: AnyId::Component(target), zone, group_name: Name::Given(String::from("Group")) }
}

#[test]
fn a_part_dropped_after_its_last_sibling_goes_to_the_end_of_its_own_assembly() {
    let mut bench = Bench::new("tree-to-the-end");
    let Two { first, parts: [a, b, c], second, other } = two_subassemblies(&mut bench);
    let drop = drop_of(vec![AnyId::Component(a)], c, DropZone::After);
    let request = drop_request(bench.session.read().doc(), &drop).expect("a request of the drop");
    let _moved = bench.run(&request);
    let children = |bench: &Bench, of| -> Vec<Id<ComponentRec>> {
        bench.session.read().doc().components().children(of).map(|c| c.id).collect()
    };
    assert_eq!(children(&bench, first), [b, c, a], "A did not move to the end of its own assembly");
    assert_eq!(children(&bench, second), [other], "the other assembly was touched");
}

#[test]
fn a_drop_of_nothing_of_a_part_onto_itself_or_of_the_root_asks_nothing() {
    let mut bench = Bench::new("tree-drops-refused");
    let Two { parts: [a, b, _], .. } = two_subassemblies(&mut bench);
    let root = bench.session.read().doc().root();
    let read = bench.session.read();
    let doc = read.doc();
    let mut faults = Vec::new();
    if drop_request(doc, &drop_of(vec![AnyId::Component(a)], a, DropZone::Onto)).is_some() {
        faults.push("a part dropped onto itself asks a step".to_owned());
    }
    if drop_request(doc, &drop_of(Vec::new(), b, DropZone::Onto)).is_some() {
        faults.push("a drop of nothing asks a step".to_owned());
    }
    if drop_request(doc, &drop_of(vec![AnyId::Component(root)], a, DropZone::Onto)).is_some() {
        faults.push("the root dropped onto a part asks a step".to_owned());
    }
    if drop_request(doc, &drop_of(vec![AnyId::Component(a)], b, DropZone::Onto)).is_none() {
        faults.push("a part dropped onto its sibling asks nothing, not a group".to_owned());
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_subassembly_goes_into_an_assembly_and_never_into_a_part() {
    let mut bench = Bench::new("tree-into-a-part");
    let Two { first, parts: [a, ..], second, .. } = two_subassemblies(&mut bench);
    let root = bench.session.read().doc().root();
    let mut faults = Vec::new();
    let reparent =
        |component, into| OpRequest::Assembly(AssemblyOp::Reparent(qymcad_ops::Reparent { component, into }));
    let clone = |source, into| OpRequest::Assembly(AssemblyOp::Clone(qymcad_ops::CloneComponent { source, into }));
    if !matches!(bench.outcome(&reparent(second, a)), OpOutcome::Refused(_)) {
        faults.push("a subassembly moved into a part was not refused".to_owned());
    }
    if !matches!(bench.outcome(&clone(second, a)), OpOutcome::Refused(_)) {
        faults.push("a subassembly cloned into a part was not refused".to_owned());
    }
    if bench.session.read().doc().components().children(a).count() != 0 {
        faults.push("the part holds a component".to_owned());
    }
    if !matches!(bench.outcome(&reparent(second, first)), OpOutcome::Done { .. }) {
        faults.push("a subassembly moved into an assembly was refused".to_owned());
    }
    // only a part is cloned, as in the released program; a subassembly is copied whole by Copy and Paste
    if !matches!(bench.outcome(&clone(second, root)), OpOutcome::Refused(_)) {
        faults.push("a subassembly cloned into the root was not refused".to_owned());
    }
    if !matches!(bench.outcome(&clone(a, root)), OpOutcome::Done { .. }) {
        faults.push("a part cloned into the root was refused".to_owned());
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A CHAMFER THAT BUILDS ONLY A HAIR SHORT IS BUILT SO AND SAID SO AGAIN: chamfer 11966 of the released case, which the
/// released program built stepped back from its size, built again here from nothing, lands stepped back through the
/// door and its node carries the note of the share it stepped back by.
#[test]
fn a_chamfer_that_builds_only_a_hair_short_is_built_so_and_said_so_again() {
    let mut bench = Bench::new("tree-stepped-back-again");
    bench.example_opened("QymBoxPc-Case.qcad");
    bench.built_anew();
    let chamfer = bench.node_numbered(11966);
    let notes = bench.derived().node(chamfer).map(|n| n.notes.clone()).unwrap_or_default();
    let stepped =
        notes.iter().any(|note| matches!(note, NodeNote::Landing(qymcad_kernel_port::LandingNote::SteppedBack { .. })));
    assert!(
        stepped && matches!(bench.state(chamfer), Some(qymcad_rebuild::NodeOutcome::Built)),
        "chamfer 11966 built again stands {:?} with the notes {notes:?}",
        bench.state(chamfer)
    );
}

/// What a drop of a row carries, or lands on, in the probe of the order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Held {
    /// The extrusion, an operation of the history.
    Operation,
    /// The node of the sketch.
    Sketch,
    /// The node of the datum plane.
    Plane,
}

/// A SKETCH OR A DATUM IS NEVER PUT BEFORE OR AFTER A NODE BY A DROP, NOR A NODE BEFORE OR AFTER ONE: on a part of a
/// sketch extruded, a box and a datum plane, every node carried onto every other, at every zone, asks nothing when
/// either is a sketch or a datum - they stand out of the history - and a move of the order only for an operation
/// dropped on an operation before or after it. Asked through the door of the order itself, a sketch or a datum moved
/// is refused in words, nothing changed.
#[test]
fn a_sketch_or_a_datum_is_never_reordered_by_a_drop_and_an_operation_never_put_before_or_after_one() {
    let mut bench = Bench::new("tree-out-of-history-drop");
    let sketch = bench.sketch();
    bench.square(sketch, 5.0);
    let extrusion = bench.extrude(sketch, 3.0);
    let block = bench.block(Vec3 { x: 2.0, y: 2.0, z: 9.0 });
    let plane = crate::bench::plane_made(&bench.run(&crate::bench::datum(
        &bench,
        crate::bench::plane_from(qymcad_doc::OffsetBase::World(qymcad_doc::BasePlane::Xy), 20.0),
    )))
    .expect("the datum plane");
    let node_of = |bench: &Bench, id: AnyId| {
        bench.doc(|doc| qymcad_doc::node_holding(doc, id).map(|node| node.id)).expect("the node of a record")
    };
    let sketch_node = node_of(&bench, AnyId::Sketch(sketch));
    let plane_node = node_of(&bench, AnyId::Plane(plane));
    let id_of = |held: Held| match held {
        Held::Operation => extrusion,
        Held::Sketch => sketch_node,
        Held::Plane => plane_node,
    };
    let all = [Held::Operation, Held::Sketch, Held::Plane];
    let mut faults = Vec::new();
    for carried in all {
        for onto in all {
            for zone in DropZone::ALL {
                let target = if onto == carried && carried == Held::Operation { block } else { id_of(onto) };
                if target == id_of(carried) {
                    continue;
                }
                let drop = TreeDrop {
                    moving: vec![AnyId::Node(id_of(carried))],
                    target: AnyId::Node(target),
                    zone,
                    group_name: Name::Given(String::from("Subassembly")),
                };
                let asked = bench.doc(|doc| drop_request(doc, &drop));
                let in_history = carried == Held::Operation && onto == Held::Operation;
                let wanted = in_history && zone != DropZone::Onto;
                if asked.is_some() != wanted {
                    faults.push(format!("{carried:?} onto {onto:?} at {zone:?}: asked {asked:?}"));
                }
            }
        }
    }
    // the window carries a sketch's row as the sketch: dropped on any node it asks nothing
    for onto in all {
        for zone in DropZone::ALL {
            let drop = TreeDrop {
                moving: vec![AnyId::Sketch(sketch)],
                target: AnyId::Node(id_of(onto)),
                zone,
                group_name: Name::Given(String::from("Subassembly")),
            };
            let asked = bench.doc(|doc| drop_request(doc, &drop));
            if asked.is_some() {
                faults.push(format!("the sketch carried onto {onto:?} at {zone:?}: asked {asked:?}"));
            }
        }
    }
    let before = bench.doc(|doc| doc.timeline().order().to_vec());
    for held in [Held::Sketch, Held::Plane] {
        let reorder = qymcad_ops::Reorder { node: id_of(held), to: qymcad_doc::NodePlace::AtStart };
        let outcome = bench.outcome(&OpRequest::Timeline(qymcad_ops::TimelineOp::Reorder(reorder)));
        let wanted = qymcad_phrase::Phrase::new(qymcad_phrase::key!("timeline-reorder-out-of-history")).key;
        let said =
            matches!(&outcome, OpOutcome::Refused(refusal) if qymcad_phrase::Said::phrase(refusal).key == wanted);
        if !said {
            faults.push(format!("{held:?} reordered: {outcome:?}"));
        }
    }
    if bench.doc(|doc| doc.timeline().order().to_vec()) != before {
        faults.push(String::from("the order changed"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
