//! WHAT STANDS ON A RECORD IS KNOWN FROM THE RECORDS' OWN REFERENCES, AND AN ORDER THAT PUTS A NODE BEFORE WHAT IT
//! READS IS REFUSED.
//!
//! In the sound document of `tests/audit/fixture.rs`, grown by a box and a chamfer of the box that picks one face of
//! the prism by its name: the dependents of a datum plane, a node, a part, a connector and a joint are the records
//! reading them; a record holding only a topological name a node made is a dependent of that node when the index is
//! built with the table of names and not otherwise; no record is its own dependent. A node moved above what it reads is
//! refused before Enter with the refusal the move itself gives, a move past nothing it reads is taken, and a rename of
//! a record that is gone says so.

use qymcad_doc::*;
use qymcad_kernel_port::{NameSource, NewName};
use qymcad_math::{Placement, Point2, Rgb, Unit3, Vec3};
use qymcad_phrase::{Phrase, key};
use qymcad_value::Ident;

#[path = "common/wide.rs"]
mod wide;

use wide::Wide;

#[expect(dead_code, reason = "the fixture is shared with the document check; these probes read part of its ids")]
#[path = "audit/fixture.rs"]
mod fixture;

use fixture::{Calm, Ids, Sound, id, lit, picked, sound, step_name};

/// The sound document grown by a box and a chamfer of it that picks a face of the prism by name only.
struct Grown {
    sound: Sound,
    chamfer: Id<Node>,
}

fn built() -> Grown {
    let mut sound = sound();
    let ids: &Ids = &sound.ids;
    let run = sound.history.run(step_name(), &Calm, &mut |edit| {
        let shape = PrimitiveShape::Box { width: lit(5.0), depth: lit(5.0), height: lit(5.0) };
        let primitive = PrimitiveFeature { shape, placement: Placement::IDENTITY, combine: Combine::NewBody };
        let block = fixture::node(edit, ids.part_a, FeatureKind::Primitive(primitive));
        let chamfer = ChamferFeature {
            source: BodyRef { node: block, slot: BodySlot::OWN },
            edges: picked(ids.face),
            size: ChamferSize::Symmetric { distance: lit(1.0) },
            reference: ChamferReference {
                face: None,
                otherwise: FaceOfPair::First,
                order: LegOrder::Axes,
                turned: Vec::new(),
            },
            reach: EdgeReach::TangentChain,
            corner: ChamferCorner::Flat,
            overflow: BlendOverflow::KeepEdge,
            edge_sizes: Vec::new(),
            partial: FilletPartial::Whole,
            edge_spans: Vec::new(),
            counted_from: Vec::new(),
        };
        Ok(fixture::node(edit, ids.part_a, FeatureKind::Chamfer(chamfer)))
    });
    let chamfer = run.expect("the chamfer is sound").applied;
    Grown { sound, chamfer }
}

/// A record and what its dependents must hold and must not hold.
struct DependentRow {
    what: &'static str,
    of: AnyId,
    holds: Vec<AnyId>,
    lacks: Vec<AnyId>,
}

fn dependent_rows(ids: &Ids, chamfer: Id<Node>) -> Vec<DependentRow> {
    vec![
        DependentRow {
            what: "a datum plane: the sketch standing on it",
            of: AnyId::Plane(ids.plane),
            holds: vec![AnyId::Sketch(ids.second.sketch)],
            lacks: vec![AnyId::Sketch(ids.sketch.sketch)],
        },
        DependentRow {
            what: "the prism: the reference into its face and, through the name it made, the chamfer",
            of: AnyId::Node(ids.prism),
            holds: vec![AnyId::ExternalRef(ids.external), AnyId::Node(chamfer)],
            lacks: Vec::new(),
        },
        DependentRow {
            what: "a part: its connectors, its nodes, the copy of it and the pattern of it",
            of: AnyId::Component(ids.part_a),
            holds: vec![AnyId::Connector(ids.connector_a), AnyId::Node(ids.prism), AnyId::CompPattern(ids.pattern)],
            lacks: vec![AnyId::Connector(ids.connector_b)],
        },
        DependentRow {
            what: "a connector: the joint standing on it",
            of: AnyId::Connector(ids.connector_a),
            holds: vec![AnyId::Joint(ids.joint)],
            lacks: Vec::new(),
        },
        DependentRow {
            what: "a joint: the relation reading one of its slots",
            of: AnyId::Joint(ids.joint),
            holds: vec![AnyId::Relation(ids.relation)],
            lacks: Vec::new(),
        },
        DependentRow {
            what: "a sketch: the node reading its contour, not the items inside it",
            of: AnyId::Sketch(ids.sketch.sketch),
            holds: vec![AnyId::Node(ids.prism)],
            lacks: vec![AnyId::Contour(ids.sketch.contour), AnyId::Constraint(ids.sketch.horizontal)],
        },
    ]
}

#[test]
fn the_dependents_of_each_kind_of_record_are_the_records_reading_it() {
    let grown = built();
    let ids = &grown.sound.ids;
    let view = grown.sound.history.head().view();
    let index = DependencyIndex::of(view, NameLinks::Table(&grown.sound.names));
    let mut faults = Vec::new();
    for row in dependent_rows(ids, grown.chamfer) {
        let found = index.dependents_of(row.of);
        for held in &row.holds {
            if !found.contains(held) {
                faults.push(format!("{}: {held:?} is not a dependent; found {found:?}", row.what));
            }
        }
        for lacked in row.lacks.iter().chain([&row.of]) {
            if found.contains(lacked) {
                faults.push(format!("{}: {lacked:?} is a dependent", row.what));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_record_holding_only_a_name_a_node_made_depends_on_it_only_through_the_table_of_names() {
    let grown = built();
    let view = grown.sound.history.head().view();
    let prism = AnyId::Node(grown.sound.ids.prism);
    let chamfer = AnyId::Node(grown.chamfer);
    let by_names = DependencyIndex::of(view, NameLinks::Table(&grown.sound.names));
    assert!(by_names.dependents_of(prism).contains(&chamfer), "the chamfer picks a face the prism made");
    let by_ids = DependencyIndex::of(view, NameLinks::IdsOnly);
    assert!(!by_ids.dependents_of(prism).contains(&chamfer), "the chamfer holds no id of the prism");
}

/// A move of a node and what checking it must answer.
struct MoveRow {
    what: &'static str,
    node: Id<Node>,
    to: NodePlace,
    want: Moved,
}

/// What a move must come to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Moved {
    /// Refused: the node would stand before what it reads.
    Refused,
    /// Taken.
    Taken,
}

#[test]
fn a_move_putting_a_node_before_what_it_reads_is_refused_before_enter_and_by_the_move() {
    let grown = built();
    let ids = &grown.sound.ids;
    let view = grown.sound.history.head().view();
    let holder = node_holding(view, AnyId::Sketch(ids.sketch.sketch)).map(|node| node.id).expect("the sketch's node");
    let refused = |what, node, to| MoveRow { what, node, to, want: Moved::Refused };
    let rows = [
        // the sketch is no step of the history: it comes up with the prism that reads it
        MoveRow { what: "the prism above its sketch", node: ids.prism, to: NodePlace::AtStart, want: Moved::Taken },
        // a sketch stands out of the history: wherever it stands, the prism reads it built (the door of the
        // operations refuses the move asked of it in its own words)
        MoveRow {
            what: "the sketch below the prism",
            node: holder,
            to: NodePlace::After(ids.prism),
            want: Moved::Taken,
        },
        refused("the chamfer above its box", grown.chamfer, NodePlace::AtStart),
        MoveRow {
            what: "the prism right after its sketch",
            node: ids.prism,
            to: NodePlace::After(holder),
            want: Moved::Taken,
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let checked = check_reorder(&view, row.node, row.to, &[]);
        let mut history = built().sound.history;
        let before = history.head().key;
        let moved = history.run(step_name(), &Calm, &mut |edit| edit.timeline().reorder(row.node, row.to, &[]));
        let order_refused =
            |refusal: &Refusal| matches!(refusal.cause, RefusalCode::Structure(StructureRefusal::OrderBreaksInputs));
        let agreed = match (&checked, &moved) {
            (Err(check), Err(refusal)) => row.want == Moved::Refused && order_refused(check) && check == refusal,
            (Ok(()), Ok(_)) => row.want == Moved::Taken,
            (Ok(()) | Err(_), Ok(_) | Err(_)) => false,
        };
        if !agreed {
            faults.push(format!("{}: checked {checked:?}, moved {:?}", row.what, moved.map(|ran| ran.committed)));
        }
        if row.want == Moved::Refused && history.head().key != before {
            faults.push(format!("{}: a refused move changed the document", row.what));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_rename_of_a_record_that_is_gone_says_so_and_changes_nothing() {
    let mut history = sound().history;
    let before = history.head().key;
    let gone: Id<Node> = id(999_999);
    let node =
        history.run(step_name(), &Calm, &mut |edit| edit.timeline().set_name(gone, Name::Given("Renamed".to_owned())));
    assert_eq!(node.map(|ran| ran.committed).err(), Some(Refusal::gone(AnyId::Node(gone))), "a node that is gone");
    let part: Id<ComponentRec> = id(999_998);
    let component = history
        .run(step_name(), &Calm, &mut |edit| edit.components().set_name(part, Name::Given("Renamed".to_owned())));
    let said = component.map(|ran| ran.committed).err();
    assert!(
        matches!(&said, Some(Refusal { cause: RefusalCode::Structure(StructureRefusal::Gone), .. })),
        "a component that is gone: {said:?}"
    );
    assert_eq!(history.head().key, before, "a refused rename changed the document");
}
