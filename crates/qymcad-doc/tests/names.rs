//! The shown name of a record ([`display_name`]): one row per kind of record of a document holding one of each, and
//! the made name of a joint following the joint's kind as it stands. The name of the part a body belongs to
//! ([`body_part_name`]): the part's, never the name of the operation making the body.

#[expect(dead_code, reason = "the fixture is shared with the edit and key checks; this file reads only its document")]
mod fixture;

use std::collections::BTreeSet;

use fixture::{Plain, start, step};
use qymcad_doc::{AnyId, BodyRef, BodySlot, DocView, IdAlloc, JointKind, Name, body_part_name, display_name};
use qymcad_phrase::{Arg, DisplayName, Key, Phrase, key};

/// A kind of record, by an exhaustive match: a new kind of [`AnyId`] does not compile until it is named here and
/// given a row of [`every_kind_of_record_is_shown_by_its_made_name`].
fn kind(item: AnyId) -> &'static str {
    match item {
        AnyId::Param(_) => "param",
        AnyId::Sketch(_) => "sketch",
        AnyId::SketchPoint(_) => "sketch point",
        AnyId::Entity(_) => "entity",
        AnyId::Constraint(_) => "constraint",
        AnyId::Figure(_) => "figure",
        AnyId::Pattern(_) => "pattern",
        AnyId::Text(_) => "text",
        AnyId::Note(_) => "note",
        AnyId::Projection(_) => "projection",
        AnyId::Offset(_) => "offset",
        AnyId::Contour(_) => "contour",
        AnyId::Node(_) => "node",
        AnyId::Plane(_) => "plane",
        AnyId::Point(_) => "point",
        AnyId::Axis(_) => "axis",
        AnyId::Component(_) => "component",
        AnyId::Connector(_) => "connector",
        AnyId::Joint(_) => "joint",
        AnyId::Mate(_) => "mate",
        AnyId::Relation(_) => "relation",
        AnyId::CompPattern(_) => "comp pattern",
        AnyId::ExternalRef(_) => "external ref",
        AnyId::Source(_) => "source",
        AnyId::FreeContour(_) => "free contour",
    }
}

/// Every kind [`kind`] names.
const EVERY_KIND: [&str; 25] = [
    "param",
    "sketch",
    "sketch point",
    "entity",
    "constraint",
    "figure",
    "pattern",
    "text",
    "note",
    "projection",
    "offset",
    "contour",
    "node",
    "plane",
    "point",
    "axis",
    "component",
    "connector",
    "joint",
    "mate",
    "relation",
    "comp pattern",
    "external ref",
    "source",
    "free contour",
];

/// A made name by the words of a record kind: `{ $ordinal }` under `key`.
fn numbered(key: Key, ordinal: i64) -> DisplayName {
    DisplayName::Made(Phrase::new(key).with("ordinal", Arg::Count(ordinal)))
}

/// A made name by the kind of the record as it stands: `{ $kind } { $ordinal }`.
fn by_kind(kind: Key, ordinal: i64) -> DisplayName {
    DisplayName::Made(
        Phrase::new(key!("name-auto-kind"))
            .with("kind", Arg::Phrase(Box::new(Phrase::new(kind))))
            .with("ordinal", Arg::Count(ordinal)),
    )
}

/// The words of a kind of record that has no name of its own.
fn word(key: Key) -> DisplayName {
    DisplayName::Made(Phrase::new(key))
}

/// One row: a record and the name it must be shown by.
struct Row {
    item: AnyId,
    shown: DisplayName,
}

/// The rows of the fixture's document: every record it holds; the nameless kinds a sketch holds, by ids no sketch of
/// the fixture holds (the word of a kind needs nothing of the record); and a named node and joint that are gone.
fn rows(view: DocView<'_>) -> Vec<Row> {
    let first = |ids: &mut dyn Iterator<Item = AnyId>| ids.next().expect("the fixture holds one");
    let order = view.timeline().order();
    let sketch = view.sketches().ids().next().expect("a sketch");
    let anchor = view.sketch(sketch).expect("the sketch").frame.anchor;
    let part = view.components().children(view.root()).next().expect("a part").id;
    let mut ids = IdAlloc::past(1_000_000, None);
    vec![
        Row { item: first(&mut view.params().ids().map(AnyId::Param)), shown: DisplayName::Given("p".to_owned()) },
        Row {
            item: first(&mut view.sources().ids().map(AnyId::Source)),
            shown: DisplayName::Given("a.dxf".to_owned()),
        },
        Row { item: AnyId::Sketch(sketch), shown: numbered(key!("name-auto-sketch"), 1) },
        Row { item: AnyId::Node(order[0]), shown: by_kind(key!("feature-sketch"), 1) },
        Row { item: AnyId::Node(order[1]), shown: by_kind(key!("feature-plane"), 1) },
        Row { item: AnyId::Node(order[2]), shown: by_kind(key!("feature-point"), 1) },
        Row { item: AnyId::Node(order[3]), shown: by_kind(key!("feature-axis"), 1) },
        Row { item: AnyId::Node(order[4]), shown: by_kind(key!("feature-comp-pattern"), 1) },
        Row { item: first(&mut view.planes().ids().map(AnyId::Plane)), shown: numbered(key!("name-auto-plane"), 1) },
        Row { item: first(&mut view.points().ids().map(AnyId::Point)), shown: numbered(key!("name-auto-point"), 1) },
        Row { item: first(&mut view.axes().ids().map(AnyId::Axis)), shown: numbered(key!("name-auto-axis"), 1) },
        // the root is the document itself: unnamed, it reads the word of an assembly with no ordinal
        Row { item: AnyId::Component(view.root()), shown: word(key!("name-assembly")) },
        Row { item: AnyId::Component(part), shown: numbered(key!("name-auto-part"), 1) },
        Row {
            item: first(&mut view.connectors().ids().map(AnyId::Connector)),
            shown: numbered(key!("name-auto-connector"), 1),
        },
        Row {
            item: first(&mut view.joints().ids().map(AnyId::Joint)),
            shown: by_kind(key!("joint-kind-cylindrical"), 1),
        },
        // a mate and a relation are called by their kind, as the released program called them ("Group 1", "Screw 1")
        Row { item: first(&mut view.mates().ids().map(AnyId::Mate)), shown: by_kind(key!("constraint-kind-group"), 1) },
        Row {
            item: first(&mut view.relations().ids().map(AnyId::Relation)),
            shown: by_kind(key!("relation-kind-screw"), 1),
        },
        Row {
            item: first(&mut view.comp_patterns().ids().map(AnyId::CompPattern)),
            shown: numbered(key!("name-auto-comp-pattern"), 1),
        },
        Row {
            item: first(&mut view.external_refs().ids().map(AnyId::ExternalRef)),
            shown: word(key!("record-external-ref")),
        },
        Row { item: AnyId::SketchPoint(anchor), shown: word(key!("record-sketch-point")) },
        Row { item: AnyId::Entity(ids.fresh()), shown: word(key!("record-sketch-curve")) },
        Row { item: AnyId::Constraint(ids.fresh()), shown: word(key!("record-constraint")) },
        Row { item: AnyId::Figure(ids.fresh()), shown: word(key!("record-figure")) },
        Row { item: AnyId::Pattern(ids.fresh()), shown: word(key!("record-sketch-pattern")) },
        Row { item: AnyId::Text(ids.fresh()), shown: word(key!("record-text")) },
        Row { item: AnyId::Note(ids.fresh()), shown: word(key!("record-note")) },
        Row { item: AnyId::Projection(ids.fresh()), shown: word(key!("record-projection")) },
        Row { item: AnyId::Offset(ids.fresh()), shown: word(key!("record-offset")) },
        Row { item: AnyId::Contour(ids.fresh()), shown: word(key!("record-contour")) },
        Row { item: AnyId::FreeContour(ids.fresh()), shown: word(key!("record-contour")) },
        Row { item: AnyId::Node(ids.fresh()), shown: DisplayName::Given(String::new()) },
        Row { item: AnyId::Joint(ids.fresh()), shown: DisplayName::Given(String::new()) },
    ]
}

#[test]
fn every_kind_of_record_is_shown_by_its_made_name() {
    let history = start();
    let head = history.head();
    let view = head.view();
    let rows = rows(view);
    let covered: BTreeSet<&str> = rows.iter().map(|row| kind(row.item)).collect();
    assert_eq!(covered, EVERY_KIND.into_iter().collect(), "the table names every kind of record");

    let mut faults = Vec::new();
    for row in &rows {
        let shown = display_name(&view, row.item);
        if shown != row.shown {
            faults.push(format!("{}: shown {shown:?}, wanted {:?}", kind(row.item), row.shown));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_joint_switched_from_rigid_to_revolute_is_named_revolute() {
    let mut history = start();
    let joint = history.head().view().joints().ids().next().expect("a joint");
    let mut shown = Vec::new();
    for kind in [JointKind::Rigid, JointKind::Revolute] {
        history
            .run::<()>(step("switch the joint"), &Plain, &mut |edit| {
                edit.joints().get_mut(joint).expect("the joint").kind = kind;
                Ok(())
            })
            .expect("the switch commits");
        shown.push(display_name(&history.head().view(), AnyId::Joint(joint)));
    }
    assert_eq!(shown, vec![by_kind(key!("joint-kind-rigid"), 1), by_kind(key!("joint-kind-revolute"), 1)]);
}

/// A BODY IS SAID BY ITS PART: the body of an operation reads the name of the part holding the operation, not the
/// operation's; the part renamed "Housing" reads "Housing"; the body of an operation that is gone has no part to name.
/// Reported behaviour: a sketch on a face said it stood on "face of body #37" - a number nobody sees anywhere else.
#[test]
fn a_body_is_said_by_the_name_of_its_part() {
    let mut history = start();
    let view = history.head().view();
    let node = view.timeline().order()[0];
    let part = view.components().children(view.root()).next().expect("a part").id;
    let body = BodyRef { node, slot: BodySlot { index: 0 } };
    let mut faults = Vec::new();
    let made = body_part_name(&view, body);
    if made != Some(numbered(key!("name-auto-part"), 1)) {
        faults.push(format!("the body of an operation of Part 1 reads {made:?}"));
    }
    if made == Some(display_name(&view, AnyId::Node(node))) {
        faults.push("the body reads the name of the operation making it".to_owned());
    }
    history
        .run::<()>(step("rename the part"), &Plain, &mut |edit| {
            edit.components().set_name(part, Name::Given("Housing".to_owned()))
        })
        .expect("the rename commits");
    let view = history.head().view();
    let renamed = body_part_name(&view, body);
    if renamed != Some(DisplayName::Given("Housing".to_owned())) {
        faults.push(format!("the body of the part renamed Housing reads {renamed:?}"));
    }
    let gone = BodyRef { node: IdAlloc::past(1_000_000, None).fresh(), slot: BodySlot { index: 0 } };
    if let Some(name) = body_part_name(&view, gone) {
        faults.push(format!("the body of an operation that is gone reads {name:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
