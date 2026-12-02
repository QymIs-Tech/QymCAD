//! The edit contract: every accessor writes only its own part of the document; a refused run leaves no trace; a run
//! that changes nothing makes no step; the guards refuse what would break their store.

mod fixture;

use std::collections::BTreeSet;
use std::sync::Arc;

use fixture::{KindWrite, Plain, start, step, writes};
use qymcad_doc::{
    AutoName, BodyRef, BodySlot, Combine, Committed, ComponentKind, ComponentMove, ComponentRec, Edit, FeatureKind,
    Grounding, Id, IdAlloc, IdTaken, MirrorPartFeature, Name, NameId, NameKind, Node, NodePlace, NodeState, ParamRec,
    Picked, PlaneDef, PlaneRec, PrimitiveFeature, PrimitiveShape, PushFaceFeature, Refusal, RefusalCode, RefusalPlace,
    RollbackBar, StoreKind, StructureRefusal, TopoRef, Value, Visibility,
};
use qymcad_math::{Placement, Point3, Unit3};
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
            attempt: |edit| edit.timeline().set_bar(RollbackBar::After(IdAlloc::past(1_000_000, None).fresh())),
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

#[test]
fn a_node_put_in_at_the_bar_is_built_and_its_removal_gives_the_bar_back() {
    let mut history = start();
    let ran = history.run::<()>(step("between"), &Plain, &mut |edit| {
        let first = edit.view().timeline().order()[0];
        edit.timeline().set_bar(RollbackBar::After(first))?;
        // a datum plane of its own: a second node holding the fixture's plane would be a second holder of one record
        let plane = PlaneRec {
            id: edit.new_id(),
            name: Name::Given("between".to_owned()),
            def: PlaneDef::Manual { origin: Point3 { x: 0.0, y: 0.0, z: 5.0 }, normal: Unit3::Z },
            turn: Value::literal(0.0),
        };
        let plane = edit.planes().insert(plane)?;
        let part = first_part(edit);
        let id = edit.new_id();
        let made = Node {
            id,
            name: Name::Given("between".to_owned()),
            kind: FeatureKind::Plane(plane),
            part,
            state: NodeState::Active,
        };
        let put = edit.timeline().insert(made, NodePlace::AtBar)?;
        let timeline = edit.view().timeline();
        assert_eq!(timeline.position(put), Some(1), "right below the node the bar stood after");
        assert_eq!(timeline.bar(), RollbackBar::After(put), "the bar moved past it");
        edit.timeline().remove(put).expect("the node comes out");
        assert_eq!(edit.view().timeline().bar(), RollbackBar::After(first), "the bar went back up");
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

/// A push of a face of the body `source`, made by the node `id` in `part`.
fn push(id: Id<Node>, part: Id<ComponentRec>, source: Id<Node>) -> Node {
    let face = TopoRef::one(Picked { name: NameId::from_bits(1), seen: None });
    let source = BodyRef { node: source, slot: BodySlot::OWN };
    let kind = FeatureKind::PushFace(PushFaceFeature { source, face, distance: Value::literal(1.0) });
    Node { id, name: Name::Given("push".to_owned()), kind, part, state: NodeState::Active }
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
        edit.timeline().reorder(b, NodePlace::After(base))?;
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
        let bar = edit.view().timeline().bar();
        let was_first = edit.view().timeline().order()[0];
        let id = edit.new_id();
        edit.timeline().insert(box_node(id, part), NodePlace::AtStart)?;
        assert_eq!(edit.view().timeline().order()[..2], [id, was_first], "the new node stands first");
        assert_eq!(edit.view().timeline().bar(), bar, "the bar stays where it stood");
        edit.timeline().reorder(was_first, NodePlace::AtStart)?;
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
    Node { id, name: Name::Given("box".to_owned()), kind, part, state: NodeState::Active }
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
        let kind = FeatureKind::MirrorPart(MirrorPartFeature { source: part, normal: Unit3::X, of: None });
        let node =
            Node { id: mirror, name: Name::Given("mirror".to_owned()), kind, part: image, state: NodeState::Active };
        edit.timeline().insert(node, NodePlace::AtBar)?;
        let bar = edit.view().timeline().bar();
        let fresh = edit.new_id();
        let grown = edit.timeline().insert(box_node(fresh, part), NodePlace::AtBar)?;
        let timeline = edit.view().timeline();
        assert!(
            timeline.position(grown) < timeline.position(mirror),
            "the box stands at {:?}, the mirror of its part at {:?}",
            timeline.position(grown),
            timeline.position(mirror)
        );
        assert_eq!(timeline.bar(), bar, "the bar stays where it stood");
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
