//! DO -> UNDO -> REDO EQUALS DO, the derived data included: after each kind of edit, an undo gives back the document
//! and the bodies before it, a redo the document and the bodies after it, and a second pair does the same again.

use qymcad_doc::{DocKey, FeatureField, FeatureValue, Id, ItemRef, Name, UndoOutcome, ValueInput, ValueKey};
use qymcad_math::{Placement, Vec3};
use qymcad_ops::{
    AssemblyOp, Cascade, GiveName, NewComponent, NewParam, OpRequest, PlaceComponent, RenameRec, TimelineOp, ValueOp,
    delete_request,
};
use qymcad_value::Ident;

use crate::bench::Bench;

/// What a round trip compares: the authored key of the head, and every body derived now by its key, with the size of
/// its box and the count of its triangles, faces and edges.
#[derive(Clone, Debug, PartialEq)]
struct Shape {
    key: DocKey,
    bodies: Vec<String>,
}

/// The shape of the document the bench shows, once its jobs have landed.
fn shape(bench: &mut Bench) -> Shape {
    bench.settle();
    let read = bench.session.read();
    let bodies = read
        .derived()
        .bodies()
        .iter()
        .map(|(key, body)| {
            let mesh = body.built.mesh();
            format!("{key:?} {:?} {} {:?}", mesh.bounds().size(), mesh.triangles().len(), body.lines.len())
        })
        .collect();
    Shape { key: read.head().key, bodies }
}

/// One edit of the table: what it is called in a report, and the request it runs.
struct Edit {
    what: &'static str,
    request: OpRequest,
}

/// Runs `edit`, then undo, redo, undo, redo; each state is compared with the one it must be, a fault noted in
/// `faults` by the edit's name.
fn round_trip(bench: &mut Bench, edit: &Edit, faults: &mut Vec<String>) {
    let before = shape(bench);
    let outcome = bench.session.run(&edit.request);
    if !matches!(outcome, qymcad_session::OpOutcome::Done { .. }) {
        faults.push(format!("{}: no step: {outcome:?}", edit.what));
        return;
    }
    let after = shape(bench);
    for pass in 1..=2 {
        let undone = bench.session.undo();
        if !matches!(undone, UndoOutcome::Undone { .. }) {
            faults.push(format!("{} pass {pass}: undo answered {undone:?}", edit.what));
        }
        if shape(bench) != before {
            faults.push(format!("{} pass {pass}: undone, the document or its bodies differ from before", edit.what));
        }
        let redone = bench.session.redo();
        if !matches!(redone, UndoOutcome::Redone { .. }) {
            faults.push(format!("{} pass {pass}: redo answered {redone:?}", edit.what));
        }
        if shape(bench) != after {
            faults.push(format!("{} pass {pass}: redone, the document or its bodies differ from after", edit.what));
        }
    }
}

/// EVERY KIND OF EDIT CAN BE TAKEN BACK AND PUT AGAIN, EXACTLY, BODIES INCLUDED: a body (an extrusion), a height
/// that builds the body again, a parameter, a name given to the height, a rename of a node, a new part, its
/// placement, a deletion of the part. Failures are gathered and reported together.
#[test]
fn every_kind_of_edit_is_taken_back_and_put_again_with_its_bodies() {
    let mut bench = Bench::new("ported-undo-redo-round-trip");
    let mut faults = Vec::new();
    let sketch = bench.sketch();
    bench.square(sketch, 10.0);
    let part = bench.part();
    let profiles: Vec<Id<qymcad_doc::ContourRec>> =
        bench.session.read().doc().sketch(sketch).map(|s| s.contours.ids().collect()).expect("the sketch");
    let prism = qymcad_doc::PrismFeature {
        faces: Vec::new(),
        profiles,
        extent: qymcad_doc::Extent::Length { value: qymcad_doc::Value::literal(10.0) },
        combine: qymcad_doc::Combine::Add(qymcad_doc::Target::PartBody),
    };
    let body = Edit {
        what: "a body",
        request: OpRequest::Feature(qymcad_ops::FeatureOp::Create(Box::new(qymcad_ops::NewFeature {
            spec: qymcad_doc::FeatureKind::Prism(prism),
            part,
            place: qymcad_doc::NodePlace::AtBar,
        }))),
    };
    round_trip(&mut bench, &body, &mut faults);
    let node = bench
        .session
        .read()
        .doc()
        .timeline()
        .in_order()
        .find(|n| matches!(n.kind, qymcad_doc::FeatureKind::Prism(_)))
        .map(|n| n.id)
        .expect("the extrusion");
    let width = Ident::new("w").expect("a name");
    let root = bench.session.read().doc().root();
    let rows = [
        Edit { what: "a height", request: crate::one_named_step::height(node, 25.0) },
        Edit {
            what: "a parameter",
            request: OpRequest::Value(ValueOp::AddParam(NewParam { name: width, value: ValueInput::Literal(40.0) })),
        },
        Edit {
            what: "a name given to the height",
            request: OpRequest::Value(ValueOp::NameValue(GiveName {
                key: ValueKey::Feature(FeatureValue { node, field: FeatureField::Distance }),
                name: Ident::new("depth").expect("a name"),
            })),
        },
        Edit {
            what: "a rename of a node",
            request: OpRequest::Timeline(TimelineOp::Rename(RenameRec {
                beside: Vec::new(),
                id: node,
                name: Name::Given(String::from("Base")),
            })),
        },
        Edit {
            what: "a new part",
            request: OpRequest::Assembly(AssemblyOp::NewPart(NewComponent {
                parent: root,
                placement: Placement::IDENTITY,
            })),
        },
    ];
    for row in &rows {
        round_trip(&mut bench, row, &mut faults);
    }
    let made = bench.session.read().doc().components().children(root).map(|c| c.id).last().expect("the new part");
    let placed = Edit {
        what: "a placement of the new part",
        request: OpRequest::Assembly(AssemblyOp::Place(PlaceComponent {
            component: made,
            placement: Placement::shift(Vec3 { x: 40.0, y: 0.0, z: 0.0 }),
        })),
    };
    round_trip(&mut bench, &placed, &mut faults);
    let items = [ItemRef::Record(qymcad_doc::AnyId::Component(made))];
    let delete = delete_request(bench.session.read().doc(), &items, Cascade::Alone).expect("a delete request");
    round_trip(&mut bench, &Edit { what: "a deletion of the new part", request: delete }, &mut faults);
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// UNDO AND REDO WITH NOTHING TO MOVE DO NOTHING: a document just made answers both with nothing, and is the same.
#[test]
fn undo_and_redo_with_nothing_to_move_leave_the_document() {
    let mut bench = Bench::new("ported-undo-nothing");
    let before = shape(&mut bench);
    assert_eq!(bench.session.undo(), UndoOutcome::Nothing);
    assert_eq!(bench.session.redo(), UndoOutcome::Nothing);
    assert_eq!(shape(&mut bench), before);
}

/// A NEW PART TAKEN BACK AND PUT AGAIN IS STOOD IN AGAIN: made at the root and stepped into, as the tool does, then
/// taken back and put again - the context worked in after the redo is the new part, so
/// the next sketch goes into it, and the document holds one part of that name, not two.
#[test]
fn a_new_part_put_again_is_stood_in_again() {
    let mut bench = Bench::new("ported-new-part-stood-in");
    let root = bench.session.read().doc().root();
    assert_eq!(
        bench.session.navigate(qymcad_session::ContextChange::To(qymcad_ops::ContextPath::root())),
        qymcad_session::Navigated::Moved
    );
    let made = bench
        .run(&OpRequest::Assembly(AssemblyOp::NewPart(NewComponent { parent: root, placement: Placement::IDENTITY })));
    let part = made
        .iter()
        .find_map(|id| if let qymcad_doc::AnyId::Component(c) = id { Some(*c) } else { None })
        .expect("a part made");
    assert_eq!(bench.session.navigate(qymcad_session::ContextChange::Enter(part)), qymcad_session::Navigated::Moved);
    let stood = bench.session.read().context().clone();
    assert!(matches!(bench.session.undo(), UndoOutcome::Undone { .. }));
    assert!(matches!(bench.session.redo(), UndoOutcome::Redone { .. }));
    assert_eq!(bench.session.read().context(), &stood, "the context the new part was made in");
    let parts = bench.session.read().doc().components().children(root).count();
    let sketch = bench.sketch();
    let read = bench.session.read();
    let in_part = read
        .doc()
        .timeline()
        .in_order()
        .any(|n| n.part == part && matches!(n.kind, qymcad_doc::FeatureKind::Sketch(s) if s == sketch));
    assert!(in_part, "the sketch after the redo goes into the part put again");
    assert_eq!(read.doc().components().children(root).count(), parts, "no second part was made");
}
