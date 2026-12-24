//! The edit contract: every accessor writes only its own part of the document; a refused run leaves no trace; a run
//! that changes nothing makes no step; the guards refuse what would break their store.

mod fixture;
#[path = "common/wide.rs"]
mod wide;

use std::collections::BTreeSet;
use std::sync::Arc;

use fixture::{KindWrite, Plain, start, step, writes};
use qymcad_doc::{
    AutoName, BarAt, BarsAt, BodyRef, BodySlot, Combine, Committed, ComponentKind, ComponentMove, ComponentRec, Edit,
    FeatureKind, Grounding, Id, IdAlloc, IdTaken, MirrorPartFeature, Name, NameId, NameKind, Node, NodePlace,
    NodeState, ParamRec, PartBar, Picked, PlaneDef, PlaneRec, PrimitiveFeature, PrimitiveShape, Producer,
    PushFaceFeature, Refusal, RefusalCode, RefusalPlace, RollbackBar, StoreKind, StructureRefusal, TopoRef, Value,
    Visibility, from_file, to_file, to_ron,
};
use qymcad_math::{Placement, Point3, Unit3, Vec3};
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};
use qymcad_value::Ident;

#[test]
fn every_accessor_touches_only_its_store_and_moves_the_key() {
    let rows = writes();
    let covered: BTreeSet<StoreKind> = rows.iter().map(|row| row.kind).collect();
    let every: BTreeSet<StoreKind> = StoreKind::ALL.into_iter().collect();
    assert_eq!(covered, every, "the table writes every part of a document");

    let mut faults = Vec::new();
    for KindWrite { kind, write } in rows {
        let mut history = start();
        let before = history.head().clone();
        let mut seen = Vec::new();
        let ran = history.run::<()>(step("write"), &Plain, &mut |edit| {
            write(edit);
            seen = edit.touched().kinds().collect();
            Ok(())
        });
        let ran = match ran {
            Ok(ran) => ran,
            Err(refused) => {
                faults.push(format!("{kind:?}: the write was refused: {refused:?}"));
                continue;
            }
        };
        if seen != vec![kind] {
            faults.push(format!("{kind:?}: touched {seen:?}"));
        }
        if !matches!(ran.committed, Committed::Step { .. }) {
            faults.push(format!("{kind:?}: no step"));
        }
        let head = history.head();
        if head.key == before.key {
            faults.push(format!("{kind:?}: the key did not move"));
        }
        if head.key != head.doc.authored_key() {
            faults.push(format!("{kind:?}: the committed key differs from the key computed from scratch"));
        }
        let shares_params = head.view().params().shares(before.view().params());
        if (kind == StoreKind::Params) == shares_params {
            faults.push(format!("{kind:?}: the parameters store shared = {shares_params}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_refused_run_leaves_head_and_history_identical() {
    let mut history = start();
    let ran = history.run::<()>(step("first"), &Plain, &mut |edit| {
        edit.meta().title = "kept".to_owned();
        Ok(())
    });
    assert!(ran.is_ok());
    let head = history.head().clone();
    let names = history.names();
    let ids_before = history.ids().stored_next();

    let refusal = Refusal { cause: RefusalCode::Structure(StructureRefusal::Gone), at: RefusalPlace::Whole };
    let expected = refusal.clone();
    let ran = history.run::<()>(step("refused"), &Plain, &mut |edit| {
        let id = edit.new_id::<ParamRec>();
        let param = ParamRec {
            id,
            name: Ident::new("gone").expect("a name"),
            value: Value::literal(1.0),
            comment: String::new(),
        };
        edit.params().insert(param).expect("inserted into the draft");
        Err(refusal.clone())
    });

    assert_eq!(ran.err(), Some(expected));
    assert!(Arc::ptr_eq(&history.head().doc, &head.doc), "the head is the same revision");
    assert_eq!(history.head().rev, head.rev);
    assert_eq!(history.head().key, head.key);
    assert_eq!(history.names(), names);
    assert!(history.ids().stored_next() > ids_before, "an id handed to a dropped draft stays used");
}

#[test]
fn a_run_that_changes_nothing_makes_no_step() {
    let mut history = start();
    let names = history.names();
    let head = history.head().clone();

    let untouched = history.run::<()>(step("nothing"), &Plain, &mut |_edit| Ok(())).expect("runs");
    let same_value = history
        .run::<()>(step("same value"), &Plain, &mut |edit| {
            let id = edit.view().params().ids().next().expect("a parameter");
            let value = edit.view().param(id).expect("the parameter").value.clone();
            edit.params().get_mut(id).expect("the parameter").value = value;
            Ok(())
        })
        .expect("runs");

    assert!(matches!(untouched.committed, Committed::Unchanged));
    assert!(matches!(same_value.committed, Committed::Unchanged));
    assert_eq!(history.names(), names);
    assert!(Arc::ptr_eq(&history.head().doc, &head.doc));
}

/// What a guard is expected to answer.
#[derive(Debug)]
enum Expected {
    Taken,
    Structure(StructureRefusal),
}

/// One attempt the guards must refuse.
struct GuardRow {
    why: &'static str,
    attempt: fn(&mut Edit<'_>) -> Result<(), Refusal>,
    expected: Expected,
}

fn first_part(edit: &Edit<'_>) -> Id<ComponentRec> {
    let root = edit.view().root();
    edit.view().components().children(root).next().expect("a part").id
}

fn component(id: Id<ComponentRec>, parent: Option<Id<ComponentRec>>) -> ComponentRec {
    ComponentRec {
        id,
        name: Name::Auto(AutoName { kind: NameKind::Part, ordinal: 9 }),
        kind: ComponentKind::Part,
        parent,
        order: 0,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: Grounding::Free,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    }
}

/// The attempts the guards must refuse.
fn guard_rows() -> Vec<GuardRow> {
    vec![
        GuardRow {
            why: "a record under an id the store holds",
            attempt: |edit| {
                let id = edit.view().params().ids().next().expect("a parameter");
                let copy = edit.view().param(id).expect("the parameter").clone();
                edit.params().insert(copy)?;
                Ok(())
            },
            expected: Expected::Taken,
        },
        GuardRow {
            why: "the root moved into a part",
            attempt: |edit| {
                let root = edit.view().root();
                let part = first_part(edit);
                edit.components().reparent(ComponentMove { component: root, into: part })
            },
            expected: Expected::Structure(StructureRefusal::Root),
        },
        GuardRow {
            why: "a component put under a part",
            attempt: |edit| {
                let part = first_part(edit);
                let id = edit.new_id();
                edit.components().insert(component(id, Some(part)))?;
                Ok(())
            },
            expected: Expected::Structure(StructureRefusal::PartTarget),
        },
        GuardRow {
            why: "a second root",
            attempt: |edit| {
                let id = edit.new_id();
                edit.components().insert(component(id, None))?;
                Ok(())
            },
            expected: Expected::Structure(StructureRefusal::Root),
        },
        GuardRow {
            why: "an assembly moved into its own child",
            attempt: |edit| {
                let root = edit.view().root();
                let outer = edit.new_id();
                let inner = edit.new_id();
                let mut made = component(outer, Some(root));
                made.kind = ComponentKind::Assembly;
                edit.components().insert(made)?;
                let mut nested = component(inner, Some(outer));
                nested.kind = ComponentKind::Assembly;
                edit.components().insert(nested)?;
                edit.components().reparent(ComponentMove { component: outer, into: inner })
            },
            expected: Expected::Structure(StructureRefusal::Cycle),
        },
        GuardRow {
            why: "the root made a part",
            attempt: |edit| {
                let root = edit.view().root();
                edit.components().set_kind(root, ComponentKind::Part)
            },
            expected: Expected::Structure(StructureRefusal::Root),
        },
        GuardRow {
            why: "the bar after a node that does not exist",
            attempt: |edit| edit.timeline().set_bar(BarAt::After(IdAlloc::past(1_000_000, None).fresh())),
            expected: Expected::Structure(StructureRefusal::Gone),
        },
        GuardRow {
            why: "a node put after a node that does not exist",
            attempt: |edit| {
                let id = edit.new_id();
                let part = first_part(edit);
                let plane = edit.view().planes().ids().next().expect("a plane");
                let made = Node {
                    id,
                    name: Name::Given("late".to_owned()),
                    kind: FeatureKind::Plane(plane),
                    part,
                    state: NodeState::Active,
                    dropped: Vec::new(),
                };
                edit.timeline().insert(made, NodePlace::After(IdAlloc::past(1_000_000, None).fresh()))?;
                Ok(())
            },
            expected: Expected::Structure(StructureRefusal::Gone),
        },
    ]
}

#[test]
fn guards_refuse_what_would_break_their_store() {
    let rows = guard_rows();

    let mut faults = Vec::new();
    for row in rows {
        let mut history = start();
        let head = history.head().clone();
        let mut attempt = row.attempt;
        let ran = history.run::<()>(step(row.why), &Plain, &mut attempt);
        let cause = ran.err().map(|refusal| refusal.cause);
        let fits = match &row.expected {
            Expected::Taken => {
                matches!(&cause, Some(RefusalCode::Structure(StructureRefusal::IdTaken { .. })))
            }
            Expected::Structure(reason) => matches!(&cause, Some(RefusalCode::Structure(got)) if got == reason),
        };
        if !fits {
            faults.push(format!("{}: expected {:?}, got {cause:?}", row.why, row.expected));
        }
        if history.head().key != head.key {
            faults.push(format!("{}: the head moved", row.why));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn an_id_taken_refusal_says_the_id() {
    let refusal = Refusal::from(IdTaken { raw: 7 });
    assert_eq!(refusal.cause, RefusalCode::Structure(StructureRefusal::IdTaken { raw: 7 }));
    assert_eq!(refusal.phrase(), Phrase::new(key!("edit-id-taken")).with("id", Arg::Count(7)));
    assert_eq!(refusal.tone(), Tone::Error);
    assert_eq!(refusal.at, RefusalPlace::Whole);
}

/// A DATUM PUT IN AT THE BAR STANDS BUILT AND THE BAR NEVER STANDS ON IT: in a part of a sketch and datums alone, the
/// bar asked after the sketch stands at the start of the part - a sketch and a datum are no step of the history, the
/// bar puts nothing aside of them; a datum plane put in at the bar stands first and built, the bar still at the start;
/// the bar asked after the datum stands there too; the datum taken out, the bar is where it was.
#[test]
fn a_datum_put_in_at_the_bar_stands_built_and_the_bar_never_stands_on_it() {
    let mut history = start();
    let ran = history.run::<()>(step("between"), &Plain, &mut |edit| {
        let first = edit.view().timeline().order()[0];
        let part = first_part(edit);
        edit.timeline().set_bar(BarAt::After(first))?;
        assert_eq!(edit.view().timeline().bar(part), RollbackBar::AtStart, "the bar asked on the sketch");
        // a datum plane of its own: a second node holding the fixture's plane would be a second holder of one record
        let plane = PlaneRec {
            id: edit.new_id(),
            name: Name::Given("between".to_owned()),
            def: PlaneDef::Manual { origin: Point3 { x: 0.0, y: 0.0, z: 5.0 }, normal: Unit3::Z, carried: Vec3::ZERO },
            turn: Value::literal(0.0),
        };
        let plane = edit.planes().insert(plane)?;
        let id = edit.new_id();
        let made = Node {
            id,
            name: Name::Given("between".to_owned()),
            kind: FeatureKind::Plane(plane),
            part,
            state: NodeState::Active,
            dropped: Vec::new(),
        };
        let put = edit.timeline().insert(made, NodePlace::AtBar)?;
        let timeline = edit.view().timeline();
        assert_eq!(timeline.position(put), Some(0), "at the bar, the start of the part");
        assert_eq!(timeline.bar(part), RollbackBar::AtStart, "the bar stays among the operations");
        assert!(!timeline.put_aside(put), "the datum stands built");
        edit.timeline().set_bar(BarAt::After(put))?;
        assert_eq!(edit.view().timeline().bar(part), RollbackBar::AtStart, "the bar asked on the datum");
        edit.timeline().remove(put).expect("the node comes out");
        assert_eq!(edit.view().timeline().bar(part), RollbackBar::AtStart, "the bar where it was");
        edit.planes().remove(plane).expect("the plane goes with its node");
        Ok(())
    });
    assert!(ran.is_ok(), "{ran:?}");
}

#[test]
fn the_draft_view_reads_what_the_edit_wrote_and_the_base_does_not() {
    let mut history = start();
    let ran = history.run::<()>(step("draft"), &Plain, &mut |edit| {
        let id = edit.new_id::<ParamRec>();
        let param = ParamRec {
            id,
            name: Ident::new("fresh").expect("a name"),
            value: Value::literal(4.0),
            comment: String::new(),
        };
        edit.params().insert(param)?;
        assert!(edit.view().params().contains(id));
        assert!(!edit.base().view().params().contains(id));
        assert!(edit.view().as_view().param(id).is_some());
        Ok(())
    });
    assert!(ran.is_ok(), "{ran:?}");
}

/// WHILE NOTHING IS WRITTEN THE EDIT SHOWS THE VERY DOCUMENT IT STARTED FROM, so what was worked out of it is read and
/// not worked out again; after a write of any part of the document it shows its own draft.
#[test]
fn an_edit_shows_the_document_it_started_from_till_any_part_is_written() {
    let mut faults = Vec::new();
    for KindWrite { kind, write } in writes() {
        let mut history = start();
        let ran = history.run::<()>(step("view"), &Plain, &mut |edit| {
            let of_base = |edit: &Edit<'_>| std::ptr::eq(edit.view().doc(), edit.base().doc.as_ref());
            if !of_base(edit) {
                faults.push(format!("{kind:?}: another document shown before the write"));
            }
            write(edit);
            if of_base(edit) {
                faults.push(format!("{kind:?}: the document of the base shown after the write"));
            }
            Ok(())
        });
        if let Err(refused) = ran {
            faults.push(format!("{kind:?}: the write was refused: {refused:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A push of a face of the body `source`, made by the node `id` in `part`.
fn push(id: Id<Node>, part: Id<ComponentRec>, source: Id<Node>) -> Node {
    let face = TopoRef::one(Picked { name: NameId::from_bits(1), seen: None });
    let source = BodyRef { node: source, slot: BodySlot::OWN };
    let kind = FeatureKind::PushFace(PushFaceFeature { source, face, distance: Value::literal(1.0) });
    Node { id, name: Name::Given("push".to_owned()), kind, part, state: NodeState::Active, dropped: Vec::new() }
}

/// The node whose body `node` reads, when it is a push.
fn read_by(edit: &Edit<'_>, node: Id<Node>) -> Option<Id<Node>> {
    match edit.view().node(node).map(|n| &n.kind) {
        Some(FeatureKind::PushFace(push)) => Some(push.source.node),
        _ => None,
    }
}

#[test]
fn a_node_put_in_a_chain_takes_the_body_over_and_a_reorder_swaps_the_chain() {
    let mut history = start();
    let ran = history.run::<()>(step("chain"), &Plain, &mut |edit| {
        let base = edit.view().timeline().order()[0];
        let part = first_part(edit);
        let a = edit.new_id();
        edit.timeline().insert(push(a, part, base), NodePlace::After(base))?;
        let b = edit.new_id();
        edit.timeline().insert(push(b, part, a), NodePlace::After(a))?;
        let c = edit.new_id();
        edit.timeline().insert(push(c, part, base), NodePlace::After(base))?;
        assert_eq!(read_by(edit, c), Some(base), "the new node reads the body it was given");
        assert_eq!(read_by(edit, a), Some(c), "the next node of the chain reads the new node's body");
        assert_eq!(read_by(edit, b), Some(a), "a node further down keeps what it read");
        edit.timeline().reorder(b, NodePlace::After(base), &[])?;
        assert_eq!(edit.view().timeline().order()[..4], [base, b, c, a]);
        assert_eq!(read_by(edit, b), Some(base), "the moved node reads the body above its new place");
        assert_eq!(read_by(edit, c), Some(b), "the node below its new place reads the moved node's body");
        assert_eq!(read_by(edit, a), Some(c), "the rest of the chain stays");
        Ok(())
    });
    assert!(ran.is_ok(), "{ran:?}");
}

#[test]
fn a_node_put_in_at_the_start_stands_first_and_a_reorder_to_the_start_moves_a_node_there() {
    let mut history = start();
    let ran = history.run::<()>(step("start"), &Plain, &mut |edit| {
        let part = first_part(edit);
        let bar = edit.view().timeline().bar(part);
        let was_first = edit.view().timeline().order()[0];
        let id = edit.new_id();
        edit.timeline().insert(box_node(id, part), NodePlace::AtStart)?;
        assert_eq!(edit.view().timeline().order()[..2], [id, was_first], "the new node stands first");
        assert_eq!(edit.view().timeline().bar(part), bar, "the bar stays where it stood");
        edit.timeline().reorder(was_first, NodePlace::AtStart, &[])?;
        assert_eq!(edit.view().timeline().order()[..2], [was_first, id], "the node moved to the start stands first");
        Ok(())
    });
    assert!(ran.is_ok(), "{ran:?}");
}

/// A box of 1 mm made by a node of `part`.
fn box_node(id: Id<Node>, part: Id<ComponentRec>) -> Node {
    let kind = FeatureKind::Primitive(PrimitiveFeature {
        shape: PrimitiveShape::Box {
            width: Value::literal(1.0),
            depth: Value::literal(1.0),
            height: Value::literal(1.0),
        },
        placement: Placement::IDENTITY,
        combine: Combine::NewBody,
    });
    Node { id, name: Name::Given("box".to_owned()), kind, part, state: NodeState::Active, dropped: Vec::new() }
}

/// A NODE OF A PART PUT IN AT THE BAR STANDS BEFORE THE MIRROR OF THE PART: a part mirrored into a part of its own,
/// then grown by a box put in at the bar, which stands at the end - the box stands before the node of the mirror, which
/// reads the part as all its nodes leave it, and the bar stays at the end. Reported behaviour: the mirror stayed the
/// part as it was before the box.
#[test]
fn a_node_of_a_part_put_in_at_the_bar_stands_before_the_mirror_of_the_part() {
    let mut history = start();
    let ran = history.run::<()>(step("mirror"), &Plain, &mut |edit| {
        let part = first_part(edit);
        let root = edit.view().root();
        let fresh = edit.new_id();
        let image = edit.components().insert(component(fresh, Some(root)))?;
        let mirror = edit.new_id();
        let kind = FeatureKind::MirrorPart(MirrorPartFeature { source: part, normal: Unit3::X, of: None, plane: None });
        let node = Node {
            id: mirror,
            name: Name::Given("mirror".to_owned()),
            kind,
            part: image,
            state: NodeState::Active,
            dropped: Vec::new(),
        };
        edit.timeline().insert(node, NodePlace::AtBar)?;
        let bar = edit.view().timeline().bar(part);
        let fresh = edit.new_id();
        let grown = edit.timeline().insert(box_node(fresh, part), NodePlace::AtBar)?;
        let timeline = edit.view().timeline();
        assert!(
            timeline.position(grown) < timeline.position(mirror),
            "the box stands at {:?}, the mirror of its part at {:?}",
            timeline.position(grown),
            timeline.position(mirror)
        );
        assert_eq!(timeline.bar(part), bar, "the bar stays where it stood");
        Ok(())
    });
    assert!(ran.is_ok(), "{ran:?}");
}

/// THE LOG OF WRITES OF A STORE: a store copied by a write knows the ids written since the store it was copied from;
/// a store never written since is that store; a store built afresh, or asked of another store than the one it was
/// copied from, does not know what changed.
#[test]
fn a_store_knows_what_was_written_since_the_store_it_was_copied_from() {
    use qymcad_doc::{SketchPointRec, Store, StoreEdit, Written};
    let mut ids = IdAlloc::past(1_000, None);
    let points: Vec<SketchPointRec> =
        (0..4).map(|k| SketchPointRec::drawn(ids.fresh(), qymcad_math::Point2 { x: f64::from(k), y: 0.0 })).collect();
    let moved = points[2].id;
    let built: Store<SketchPointRec> = points.into_iter().collect();
    let mut written = built.clone();
    assert_eq!(written.written_since(&built), Written::Nothing, "a store not written since is the store it was");
    if let Some(point) = StoreEdit::over(&mut written).get_mut(moved) {
        point.at.y = 1.0;
    }
    assert_eq!(written.written_since(&built), Written::Ids(BTreeSet::from([moved])), "the point moved");
    let mut again = written.clone();
    let added = ids.fresh();
    let _added = StoreEdit::over(&mut again).insert(SketchPointRec::drawn(added, qymcad_math::Point2::ORIGIN));
    assert_eq!(again.written_since(&built), Written::Ids(BTreeSet::from([moved, added])), "both copies reach back");
    assert_eq!(again.written_since(&written), Written::Ids(BTreeSet::from([added])), "the last copy alone");
    let afresh: Store<SketchPointRec> = again.iter().copied().collect();
    assert_eq!(afresh.written_since(&built), Written::Unknown, "a store built afresh");
}

/// A write a chain of copies of a store takes: a point moved, moved back to where it stood, made, or taken out.
#[derive(Clone, Copy, Debug)]
enum StoreWrite {
    Moved { at: usize, y: i8 },
    Made,
    TakenOut { at: usize },
}

fn store_write() -> impl proptest::strategy::Strategy<Value = StoreWrite> {
    use proptest::prelude::*;
    prop_oneof![
        (0..16_usize, -2..3_i8).prop_map(|(at, y)| StoreWrite::Moved { at, y }),
        Just(StoreWrite::Made),
        (0..16_usize).prop_map(|at| StoreWrite::TakenOut { at }),
    ]
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(200))]

    /// TWO STORES ARE EQUAL AS THEIR RECORDS ARE, read through the log or not: a tree of copies of a store of points,
    /// each copied from one made before it - its parent, or a sibling's - and written by a few writes: a point moved,
    /// moved back where it stood, made, taken out. Every two copies, the store built afresh from one of them besides,
    /// are compared by `==` and record by record. The logs name what each copy wrote since a store both were copied
    /// from, so `==` reads those records alone; a point moved back is named and equal.
    #[test]
    fn two_copies_of_a_store_are_equal_as_their_records_are_whether_read_through_the_logs_or_whole(
        tree in proptest::collection::vec((0..8_usize, proptest::collection::vec(store_write(), 0..4)), 1..8),
    ) {
        use qymcad_doc::{SketchPointRec, Store, StoreEdit};
        let mut ids = IdAlloc::past(1_000, None);
        let first: Store<SketchPointRec> = (0..8)
            .map(|k| SketchPointRec::drawn(ids.fresh(), qymcad_math::Point2 { x: f64::from(k), y: 0.0 }))
            .collect();
        let mut copies = vec![first];
        for (from, writes) in tree {
            let mut next = copies.get(from % copies.len()).cloned().unwrap_or_default();
            for write in writes {
                let held: Vec<_> = next.ids().collect();
                let mut edit = StoreEdit::over(&mut next);
                match write {
                    StoreWrite::Moved { at, y } => {
                        if let Some(point) = held.get(at % held.len().max(1)).and_then(|id| edit.get_mut(*id)) {
                            point.at.y = f64::from(y);
                        }
                    }
                    StoreWrite::Made => {
                        let _made = edit.insert(SketchPointRec::drawn(ids.fresh(), qymcad_math::Point2::ORIGIN));
                    }
                    StoreWrite::TakenOut { at } => {
                        if let Some(id) = held.get(at % held.len().max(1)) {
                            let _gone = edit.remove(*id);
                        }
                    }
                }
            }
            copies.push(next);
        }
        let afresh: Store<SketchPointRec> = copies.last().map(|s| s.iter().copied().collect()).unwrap_or_default();
        copies.push(afresh);
        for one in &copies {
            for other in &copies {
                let records = one.iter().eq(other.iter());
                proptest::prop_assert_eq!(one == other, records);
            }
        }
    }
}

/// The four boxes of two parts, in their order: A, B, A, B.
struct TwoParts {
    a: Id<ComponentRec>,
    b: Id<ComponentRec>,
    a_first: Id<Node>,
    b_first: Id<Node>,
}

/// A FILE WRITTEN WITH ONE BAR OPENS AS IT WAS BUILT, each part with a bar of its own: two parts, boxes standing A, B,
/// A, B at the end of the order. The one bar after the first box of A put aside every node below it - the second box of
/// A and both of B - so A opens rolled back after its first box and B at its start; the one bar at the start rolls back
/// every part that holds a node; a bar of the file at the end is not kept, one after a node is. Saved again, the file
/// writes no one bar.
#[test]
fn a_file_written_with_one_bar_opens_as_it_was_built_each_part_with_a_bar_of_its_own() {
    let mut history = start();
    let mut made = None;
    let ran = history.run::<()>(step("two parts"), &Plain, &mut |edit| {
        let a = first_part(edit);
        let root = edit.view().root();
        let fresh = edit.new_id();
        let b = edit.components().insert(component(fresh, Some(root)))?;
        let mut boxes = Vec::new();
        for part in [a, b, a, b] {
            let id = edit.new_id();
            boxes.push(edit.timeline().insert(box_node(id, part), NodePlace::AtBar)?);
        }
        if let [a_first, b_first, ..] = boxes.as_slice() {
            made = Some(TwoParts { a, b, a_first: *a_first, b_first: *b_first });
        }
        Ok(())
    });
    assert!(ran.is_ok(), "{ran:?}");
    let made = made.expect("the boxes made");
    let producer = Producer { build: "QymCAD 9.9.9 (deadbeef1, 2026-08-25)".to_owned() };
    let file = to_file(&history.head().doc, &producer, history.ids());
    let cases = [
        OldBar {
            what: "one bar after the first box of A",
            bar: RollbackBar::After(made.a_first),
            bars: Vec::new(),
            a: RollbackBar::After(made.a_first),
            b: RollbackBar::AtStart,
        },
        OldBar {
            what: "one bar at the start",
            bar: RollbackBar::AtStart,
            bars: Vec::new(),
            a: RollbackBar::AtStart,
            b: RollbackBar::AtStart,
        },
        OldBar {
            what: "bars of the parts, A at its end",
            bar: RollbackBar::AtEnd,
            bars: vec![
                PartBar { part: made.a, bar: RollbackBar::AtEnd },
                PartBar { part: made.b, bar: RollbackBar::After(made.b_first) },
            ],
            a: RollbackBar::AtEnd,
            b: RollbackBar::After(made.b_first),
        },
    ];
    let mut faults = Vec::new();
    for case in cases {
        let mut old = file.clone();
        old.timeline.bar = case.bar;
        old.timeline.bars = case.bars;
        let loaded = from_file(old, &wide::Wide).expect("the file opens");
        let view = loaded.document.view();
        let a = view.timeline().bar(made.a);
        let b = view.timeline().bar(made.b);
        if a != case.a || b != case.b {
            faults.push(format!("{}: A {a:?}, B {b:?}; wanted {:?}, {:?}", case.what, case.a, case.b));
        }
        if view.timeline().bars().any(|part| part.bar == RollbackBar::AtEnd) {
            faults.push(format!("{}: a bar at the end is kept", case.what));
        }
        let again = to_file(&loaded.document, &producer, &IdAlloc::past(loaded.next_id, None));
        let text = to_ron(&again).expect("the file written");
        // each bar of a part writes its own `bar:`; the one bar of the file would be one more
        if text.matches("bar:").count() != again.timeline.bars.len() {
            faults.push(format!("{}: the file saved again writes the one bar", case.what));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A file of one bar or of bars of the parts, and where each part's bar stands once it opens.
struct OldBar {
    what: &'static str,
    bar: RollbackBar,
    bars: Vec<PartBar>,
    a: RollbackBar,
    b: RollbackBar,
}

/// THE NODES THE BARS PUT ASIDE IN ONE WALK ARE THOSE THE BAR PUTS ASIDE ONE NODE AT A TIME, for the bar after every
/// node of the fixture and at the end: [`Timeline::put_aside_by`] with the bars as set is [`Timeline::put_aside`] over
/// every node - one rule, walked for the rebuild and asked node by node for the tree; with every bar at the end nothing
/// is put aside.
#[test]
fn the_nodes_the_bars_put_aside_in_one_walk_are_those_put_aside_one_at_a_time_wherever_the_bar_stands() {
    let mut history = start();
    let ran = history.run::<()>(step("bars"), &Plain, &mut |edit| {
        let order: Vec<Id<Node>> = edit.view().timeline().order().to_vec();
        let mut faults = Vec::new();
        let asks = order.iter().map(|node| BarAt::After(*node)).chain([BarAt::StartOfEvery, BarAt::EndOfEvery]);
        for ask in asks {
            edit.timeline().set_bar(ask)?;
            let timeline = edit.view().timeline();
            let walked = timeline.put_aside_by(BarsAt::AsSet);
            let one_by_one: BTreeSet<Id<Node>> = order.iter().copied().filter(|id| timeline.put_aside(*id)).collect();
            if walked != one_by_one {
                faults.push(format!("{ask:?}: walked {walked:?}, one by one {one_by_one:?}"));
            }
            if !timeline.put_aside_by(BarsAt::AtEnd).is_empty() {
                faults.push(format!("{ask:?}: bars at the end put something aside"));
            }
        }
        assert!(faults.is_empty(), "{faults:#?}");
        Ok(())
    });
    assert!(ran.is_ok(), "{ran:?}");
}
