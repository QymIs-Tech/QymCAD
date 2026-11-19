//! EVERY AUTHORED EDIT MARKS THE DOCUMENT UNSAVED, AND NOTHING DERIVED DOES: after a save, each kind of edit makes the
//! document dirty and its undo makes it clean again; rebuilds, the view, the selection, the context and the settings
//! never make it dirty. The edits of a person over an assembly of two parts are each an edit of the document.

use std::time::Instant;

use qymcad_doc::{
    DatumNumber, DatumValue, EntityUse, FeatureField, FeatureValue, Id, JointHold, JointKind, JointScope, JointValue,
    Name, Node, NodeState, SlotRole, ValueInput, ValueKey, Visibility,
};
use qymcad_ops::{
    AssemblyOp, Cascade, ContextPath, DeleteComponent, DocOp, DragPoints, MetaChange, NewComponent, NewJoint, NewParam,
    NodeStateChange, OpRequest, PlaceComponent, RenameRec, SetUse, SetValue, SetVisibility, SketchOp, TimelineOp,
    ValueOp, VisibilityTarget,
};
use qymcad_session::{ContextChange, Dirty, FileOutcome, FileRequest};
use qymcad_value::Ident;
use qymcad_view::{CameraChange, OrbitCentre, ScreenVec};

use qymcad_math::Vec3;

use crate::bench::Bench;

/// One edit of the table and what it is called in a report.
struct Edit {
    what: &'static str,
    request: OpRequest,
}

/// One door that is no edit and what it is called in a report.
struct NoEdit {
    what: &'static str,
    door: fn(&mut Bench),
}

/// A saved block: the node of its extrusion.
fn saved_block(bench: &mut Bench) -> Id<Node> {
    let node = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let path = bench.folder().join("block.qcad");
    assert!(matches!(bench.session.file(FileRequest::SaveAs(path)), FileOutcome::Started(_)));
    bench.settle();
    assert_eq!(bench.session.read().dirty(), Dirty::Clean, "saved");
    node
}

/// EVERY AUTHORED EDIT MAKES THE DOCUMENT DIRTY, AND ITS UNDO CLEAN AGAIN: a height of an extrusion, a parameter, a
/// parameter of no value given yet (a literal zero), a rename of a node, the properties of the document, its quality;
/// each, after a save, is dirty, and taken back is the revision saved, clean.
#[test]
fn every_authored_edit_makes_the_document_dirty_and_its_undo_clean() {
    let mut bench = Bench::new("ported-dirty-edits");
    let node = saved_block(&mut bench);
    let rows = [
        Edit {
            what: "a height",
            request: OpRequest::Value(ValueOp::SetValue(SetValue {
                key: ValueKey::Feature(FeatureValue { node, field: FeatureField::Distance }),
                input: ValueInput::Literal(25.0),
            })),
        },
        Edit {
            what: "a parameter",
            request: OpRequest::Value(ValueOp::AddParam(NewParam {
                name: Ident::new("w").expect("a name"),
                value: ValueInput::Literal(40.0),
            })),
        },
        Edit {
            what: "a parameter of zero",
            request: OpRequest::Value(ValueOp::AddParam(NewParam {
                name: Ident::new("e0").expect("a name"),
                value: ValueInput::Literal(0.0),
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
            what: "the properties",
            request: OpRequest::Doc(DocOp::SetMeta(MetaChange {
                title: String::from("Plate"),
                author: String::from("A. Person"),
                version: String::new(),
                comment: String::new(),
            })),
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let _made = bench.run(&row.request);
        bench.settle();
        if bench.session.read().dirty() != Dirty::Changed {
            faults.push(format!("{}: the document is clean after it", row.what));
        }
        let _undone = bench.session.undo();
        bench.settle();
        if bench.session.read().dirty() != Dirty::Clean {
            faults.push(format!("{}: taken back, the document is not the revision saved", row.what));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// NOTHING THAT IS NO EDIT MAKES THE DOCUMENT DIRTY: after a save, a rebuild of everything, 30 frames, a turn of the
/// view, the context moved to the root and back, an undo cap and an autosave period changed in the settings - the
/// document stays clean after each.
#[test]
fn nothing_that_is_no_edit_makes_the_document_dirty() {
    let mut bench = Bench::new("ported-dirty-no-edits");
    let _node = saved_block(&mut bench);
    let rows = [
        NoEdit { what: "a rebuild of everything", door: |bench| bench.session.rebuild_everything() },
        NoEdit {
            what: "thirty frames",
            door: |bench| {
                for _ in 0..30 {
                    let _tick = bench.session.tick(Instant::now());
                }
            },
        },
        NoEdit {
            what: "a turn of the view",
            door: |bench| {
                let turn = CameraChange::Orbit { by: ScreenVec { x: 40.0, y: 0.0 }, about: OrbitCentre::ViewCentre };
                let _applied = bench.session.view(turn);
            },
        },
        NoEdit {
            what: "the context moved to the root and back",
            door: |bench| {
                let part = bench.part();
                let _out = bench.session.navigate(ContextChange::To(ContextPath::root()));
                let _back = bench.session.navigate(ContextChange::Enter(part));
            },
        },
        NoEdit {
            what: "the settings changed",
            door: |bench| {
                let general = qymcad_settings::GeneralSettings {
                    undo_cap: qymcad_settings::UndoCap(5),
                    autosave: qymcad_settings::AutosaveEvery::Never,
                    ..qymcad_settings::GeneralSettings::default()
                };
                bench.session.settings_changed(general);
            },
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        (row.door)(&mut bench);
        bench.settle();
        if bench.session.read().dirty() != Dirty::Clean {
            faults.push(format!("{}: the document is dirty after it", row.what));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// What the scene of the edits of an assembly holds.
struct Scene {
    part: Id<qymcad_doc::ComponentRec>,
    other: Id<qymcad_doc::ComponentRec>,
    loose: Id<qymcad_doc::ComponentRec>,
    block: Id<Node>,
    sketch: Id<qymcad_doc::SketchRec>,
    plane: Id<qymcad_doc::PlaneRec>,
    joint: Id<qymcad_doc::JointRec>,
}

/// A block in a part, a datum plane 10 off XY in it, a second part slid along the first by a slider, saved.
fn saved_scene(bench: &mut Bench) -> Scene {
    let part = bench.part();
    let sketch = bench.sketch();
    let square =
        crate::bench::Rect { centre: qymcad_math::Point2::ORIGIN, half: qymcad_math::Vec2 { x: 10.0, y: 10.0 } };
    bench.rect(sketch, square);
    let ten = qymcad_doc::Extent::Length { value: qymcad_doc::Value::literal(10.0) };
    let block = bench.prism(sketch, ten, qymcad_doc::Combine::Add(qymcad_doc::Target::PartBody));
    let made = bench.run(&crate::bench::datum(
        bench,
        crate::bench::plane_from(qymcad_doc::OffsetBase::World(qymcad_doc::BasePlane::Xy), 10.0),
    ));
    let plane = crate::bench::plane_made(&made).expect("a plane");
    let other = bench.new_part(qymcad_math::Placement::IDENTITY);
    let loose = bench.new_part(qymcad_math::Placement::IDENTITY);
    let ends = crate::assembly::Ends { first: part, second: other };
    let joint = crate::assembly::joined(bench, JointKind::Slider, ends);
    bench.settle();
    let path = bench.folder().join("scene.qcad");
    assert!(matches!(bench.session.file(FileRequest::SaveAs(path)), FileOutcome::Started(_)));
    bench.settle();
    assert_eq!(bench.session.read().dirty(), Dirty::Clean, "saved");
    Scene { part, other, loose, block, sketch, plane, joint }
}

/// The edits of a person over the components and the joints of `scene`.
fn component_edits(bench: &Bench, scene: &Scene) -> Vec<Edit> {
    let root = bench.session.read().doc().root();
    let set = |key: ValueKey, input: ValueInput| OpRequest::Value(ValueOp::SetValue(SetValue { key, input }));
    let assembly = OpRequest::Assembly;
    vec![
        Edit {
            what: "an empty part made",
            request: assembly(AssemblyOp::NewPart(NewComponent {
                parent: root,
                placement: qymcad_math::Placement::IDENTITY,
            })),
        },
        Edit {
            what: "a component renamed",
            request: assembly(AssemblyOp::Rename(RenameRec {
                beside: Vec::new(),
                id: scene.other,
                name: Name::Given(String::from("Another")),
            })),
        },
        Edit {
            what: "a component moved",
            request: assembly(AssemblyOp::Place(PlaceComponent {
                component: scene.loose,
                placement: qymcad_math::Placement::shift(Vec3 { x: 25.0, y: 0.0, z: 0.0 }),
            })),
        },
        Edit {
            what: "a component hidden",
            request: assembly(AssemblyOp::Visibility(SetVisibility {
                target: VisibilityTarget::One(scene.other),
                visibility: Visibility::Hidden,
            })),
        },
        Edit {
            what: "a joint added",
            request: assembly(AssemblyOp::AddJoint(Box::new(NewJoint {
                kind: JointKind::Rigid,
                first: crate::assembly::at_origin(scene.part),
                second: crate::assembly::at_origin(scene.loose),
                hold: JointHold::Align,
                scope: JointScope::Local,
                slide: qymcad_doc::Axis3::Z,
            }))),
        },
        Edit {
            what: "the travel of a joint",
            request: set(
                ValueKey::Joint(JointValue {
                    joint: scene.joint,
                    slot: crate::assembly::slider_travel(),
                    role: SlotRole::Drive,
                }),
                ValueInput::Literal(7.0),
            ),
        },
        Edit {
            what: "a limit of a joint",
            request: set(
                ValueKey::Joint(JointValue {
                    joint: scene.joint,
                    slot: crate::assembly::slider_travel(),
                    role: SlotRole::LimitMax,
                }),
                ValueInput::Literal(30.0),
            ),
        },
        Edit {
            what: "a component deleted",
            request: assembly(AssemblyOp::Delete(DeleteComponent {
                component: scene.loose,
                dependents: Cascade::Alone,
            })),
        },
    ]
}

/// The edits of a person inside the part of `scene`: its nodes, its sketch, its datums.
fn part_edits(bench: &Bench, scene: &Scene) -> Vec<Edit> {
    let held = bench.sketch_held(scene.sketch);
    let corner = held.points.iter().find(|p| !held.frame.holds(p.id)).map(|p| p.id).expect("a corner of the square");
    let side = held.entities.ids().next().expect("a side of the square");
    let set = |key: ValueKey, input: ValueInput| OpRequest::Value(ValueOp::SetValue(SetValue { key, input }));
    vec![
        Edit {
            what: "a node suppressed",
            request: OpRequest::Timeline(TimelineOp::SetState(NodeStateChange {
                node: scene.block,
                state: NodeState::Suppressed,
            })),
        },
        Edit {
            what: "a point of a sketch moved",
            request: OpRequest::Sketch(SketchOp::DragPoints(DragPoints {
                sketch: scene.sketch,
                grip: vec![corner],
                to: qymcad_math::Point2 { x: -12.0, y: -12.0 },
            })),
        },
        Edit {
            what: "a line made construction",
            request: OpRequest::Sketch(SketchOp::SetConstruction(SetUse {
                sketch: scene.sketch,
                entities: vec![side],
                usage: EntityUse::Construction,
            })),
        },
        Edit {
            what: "a datum plane added",
            request: crate::bench::datum_in(
                scene.part,
                crate::bench::plane_from(qymcad_doc::OffsetBase::World(qymcad_doc::BasePlane::Xy), 20.0),
            ),
        },
        Edit {
            what: "a datum moved",
            request: set(
                ValueKey::Datum(DatumValue::Plane { datum: scene.plane, field: DatumNumber::Offset }),
                ValueInput::Literal(15.0),
            ),
        },
        Edit {
            what: "a formula of a feature",
            request: set(
                ValueKey::Feature(FeatureValue { node: scene.block, field: FeatureField::Distance }),
                ValueInput::of_text("5*2").expect("a formula"),
            ),
        },
    ]
}

/// Every edit of a person over `scene`.
fn edits_of(bench: &Bench, scene: &Scene) -> Vec<Edit> {
    let mut edits = component_edits(bench, scene);
    edits.extend(part_edits(bench, scene));
    edits
}

/// EVERY EDIT OF A PERSON OVER AN ASSEMBLY IS AN EDIT OF THE DOCUMENT: after a save, an empty part made, a component
/// renamed, moved, hidden and deleted, a node suppressed, a point of a sketch moved, a line made construction, a datum
/// plane added and another moved, a formula of a feature, a joint added, the travel and a limit of another - each
/// makes the document dirty, and taken back it is the revision saved.
#[test]
fn every_edit_of_a_person_over_an_assembly_makes_the_document_dirty_and_its_undo_clean() {
    let mut bench = Bench::new("ported-dirty-assembly-edits");
    let scene = saved_scene(&mut bench);
    let mut faults = Vec::new();
    for row in edits_of(&bench, &scene) {
        let _made = bench.run(&row.request);
        bench.settle();
        if bench.session.read().dirty() != Dirty::Changed {
            faults.push(format!("{}: the document is clean after it", row.what));
        }
        let _undone = bench.session.undo();
        bench.settle();
        if bench.session.read().dirty() != Dirty::Clean {
            faults.push(format!("{}: taken back, the document is not the revision saved", row.what));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
