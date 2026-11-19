//! EVERY OPERATION IS EXACTLY ONE NAMED UNDO STEP, AND A REFUSED ONE LEAVES NO TRACE: the edit door
//! (`Session::run`) and the gesture door (`Session::gesture`) on the real kernel.

use qymcad_doc::{AnyId, ComponentRec, FeatureField, FeatureValue, Id, Name, Node, ValueInput, ValueKey};
use qymcad_math::{Placement, Vec3};
use qymcad_ops::{
    AssemblyOp, Cascade, DeleteNode, NewComponent, OpRequest, PlaceComponent, RenameRec, SetValue, TimelineOp, ValueOp,
};
use qymcad_phrase::MessageKey;
use qymcad_session::{GestureStep, OpOutcome};

use crate::bench::Bench;

/// One edit of the table: what it is called in a report, and the request it runs.
struct Edit {
    what: &'static str,
    request: OpRequest,
}

/// The block every row stands on: a square of 20 extruded 10.
const BLOCK: Vec3 = Vec3 { x: 20.0, y: 20.0, z: 10.0 };

/// The first component `made` holds.
fn component_of(made: &[AnyId]) -> Option<Id<ComponentRec>> {
    made.iter().find_map(|id| if let AnyId::Component(c) = id { Some(*c) } else { None })
}

/// The height of the extrusion `node` set to `height`.
pub(crate) fn height(node: Id<Node>, height: f64) -> OpRequest {
    let key = ValueKey::Feature(FeatureValue { node, field: FeatureField::Distance });
    OpRequest::Value(ValueOp::SetValue(SetValue { key, input: ValueInput::Literal(height) }))
}

/// Runs `edit` and notes in `faults` when it laid other than one step named as the door answered; the records it made.
fn one_step(bench: &mut Bench, edit: &Edit, faults: &mut Vec<String>) -> Vec<AnyId> {
    let before = bench.session.read().names().undo.len();
    let outcome = bench.session.run(&edit.request);
    bench.settle();
    let OpOutcome::Done { name, made } = outcome else {
        faults.push(format!("{}: no step: {outcome:?}", edit.what));
        return Vec::new();
    };
    let names = bench.session.read().names();
    if names.undo.len() != before + 1 {
        faults.push(format!("{}: {} steps laid", edit.what, names.undo.len().saturating_sub(before)));
    }
    if names.undo.first() != Some(&name) {
        faults.push(format!("{}: the step on top is {:?}, the door said {name:?}", edit.what, names.undo.first()));
    }
    if !matches!(name.phrase.key, MessageKey::Builtin(_)) {
        faults.push(format!("{}: the step is named {name:?}, not by the catalogue", edit.what));
    }
    made
}

/// EVERY KIND OF EDIT IS ONE STEP NAMED AFTER WHAT IT DID: a height, a rename of a node, a new part, its
/// placement, its rename, a deletion of a node; each lays exactly one step, its name is the name the edit door
/// answered with, a builtin key of the catalogue. An extrusion is named "f-extrusion" as the released step was.
#[test]
fn every_kind_of_edit_is_one_step_named_after_it() {
    let mut bench = Bench::new("ported-one-named-step");
    let steps = bench.session.read().names().undo.len();
    let sketch = bench.sketch();
    bench.square(sketch, BLOCK.x / 2.0);
    let node = bench.extrude(sketch, BLOCK.z);
    bench.settle();
    let top = bench.session.read().names().undo.first().cloned().expect("the extrusion is a step");
    assert_eq!(top.phrase.key, MessageKey::Builtin(qymcad_phrase::key!("f-extrusion")), "the extrusion's step");
    assert_eq!(bench.session.read().names().undo.len(), steps + 3, "a sketch, a square, an extrusion: three steps");

    let root = bench.session.read().doc().root();
    let new_part =
        OpRequest::Assembly(AssemblyOp::NewPart(NewComponent { parent: root, placement: Placement::IDENTITY }));
    let mut faults = Vec::new();
    let first = [
        Edit { what: "a height", request: height(node, 25.0) },
        Edit {
            what: "a rename of a node",
            request: OpRequest::Timeline(TimelineOp::Rename(RenameRec {
                beside: Vec::new(),
                id: node,
                name: Name::Given(String::from("Base")),
            })),
        },
        Edit { what: "a new part", request: new_part },
    ];
    let mut made = Vec::new();
    for row in first {
        made.extend(one_step(&mut bench, &row, &mut faults));
    }
    let component = component_of(&made).expect("the new part made");
    let second = [
        Edit {
            what: "a placement of the new part",
            request: OpRequest::Assembly(AssemblyOp::Place(PlaceComponent {
                component,
                placement: Placement::shift(Vec3 { x: 40.0, y: 0.0, z: 0.0 }),
            })),
        },
        Edit {
            what: "a rename of the new part",
            request: OpRequest::Assembly(AssemblyOp::Rename(RenameRec {
                beside: Vec::new(),
                id: component,
                name: Name::Given(String::from("Lid")),
            })),
        },
        Edit {
            what: "a deletion of a node",
            request: OpRequest::Timeline(TimelineOp::Delete(DeleteNode { node, dependents: Cascade::Alone })),
        },
    ];
    for row in second {
        let _made = one_step(&mut bench, &row, &mut faults);
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A REFUSED OPERATION LEAVES NO TRACE: a cut in a part with no body, an extrusion of height zero; each is refused,
/// and the head (its authored key), the steps undo and redo reach and the bodies are what they were.
#[test]
fn a_refused_operation_leaves_the_document_and_the_history_as_they_were() {
    use qymcad_doc::{Combine, Extent, FeatureKind, NodePlace, PrismFeature, Target, Value};
    use qymcad_ops::{FeatureOp, NewFeature};

    let mut bench = Bench::new("ported-refused-no-trace");
    let sketch = bench.sketch();
    bench.square(sketch, BLOCK.x / 2.0);
    bench.settle();
    let part = bench.part();
    let profiles: Vec<Id<qymcad_doc::ContourRec>> =
        bench.session.read().doc().sketch(sketch).map(|s| s.contours.ids().collect()).expect("the sketch");
    let prism = |combine: Combine, height: f64| {
        let prism = PrismFeature {
            faces: Vec::new(),
            profiles: profiles.clone(),
            extent: Extent::Length { value: Value::literal(height) },
            combine,
        };
        OpRequest::Feature(FeatureOp::Create(Box::new(NewFeature {
            spec: FeatureKind::Prism(prism),
            part,
            place: NodePlace::AtBar,
        })))
    };
    let rows = [
        Edit { what: "a cut in a part with no body", request: prism(Combine::Cut(Target::PartBody), 5.0) },
        Edit { what: "an extrusion of height zero", request: prism(Combine::Add(Target::PartBody), 0.0) },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let key = bench.session.read().head().key;
        let names = bench.session.read().names();
        let bodies = bench.session.read().derived().bodies().len();
        let outcome = bench.session.run(&row.request);
        bench.settle();
        if !matches!(outcome, OpOutcome::Refused(_)) {
            faults.push(format!("{}: not refused: {outcome:?}", row.what));
        }
        let read = bench.session.read();
        if read.head().key != key {
            faults.push(format!("{}: the document changed", row.what));
        }
        if read.names() != names {
            faults.push(format!("{}: the history moved: {:?} -> {:?}", row.what, names, read.names()));
        }
        if read.derived().bodies().len() != bodies {
            faults.push(format!("{}: the bodies changed", row.what));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A GESTURE OF MANY FRAMES IS ONE STEP: a height tried 20 times while typed, then finished, lays one step; the same
/// gesture cancelled lays none and leaves the head as it began.
#[test]
fn a_gesture_of_many_frames_is_one_step_and_a_cancel_is_none() {
    let mut bench = Bench::new("ported-gesture-one-step");
    let node = bench.block(BLOCK);
    let mut faults = Vec::new();
    for finish in [GestureStep::Finish, GestureStep::Cancel] {
        let steps = bench.session.read().names().undo.len();
        let began = bench.session.read().head().key;
        for frame in 0..20 {
            let tried = height(node, 11.0 + f64::from(frame));
            let step = if frame == 0 { GestureStep::Begin(tried) } else { GestureStep::Update(tried) };
            let shown = bench.session.gesture(step);
            if shown != OpOutcome::Pending {
                faults.push(format!("frame {frame}: {shown:?}"));
            }
        }
        let ended = bench.session.gesture(finish.clone());
        bench.settle();
        let read = bench.session.read();
        match finish {
            GestureStep::Finish => {
                if !matches!(ended, OpOutcome::Done { .. }) || read.names().undo.len() != steps + 1 {
                    faults.push(format!("finished: {ended:?}, {} steps laid", read.names().undo.len() - steps));
                }
            }
            GestureStep::Cancel | GestureStep::Begin(_) | GestureStep::Update(_) => {
                if read.names().undo.len() != steps || read.head().key != began {
                    faults.push(format!("cancelled: {ended:?}, the head moved or a step was laid"));
                }
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
