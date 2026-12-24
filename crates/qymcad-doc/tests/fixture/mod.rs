//! A document holding one record of every kind, and one write per part of a document: the generated input of the
//! edit and key contracts. Shared by `tests/edit.rs` and `tests/key.rs`, where every item is used, and by
//! `tests/names.rs`, which reads only the document.

use qymcad_curve2::{Curve, Segment2};
use qymcad_doc::{
    AttachPoint, AutoName, AxisDef, AxisRec, BasePlane, BodyRef, BodySlot, CompPatternAxis, CompPatternLayout,
    CompPatternRec, ComponentKind, ComponentRec, ConnectorAnchor, ConnectorFacing, ConnectorLife, ConnectorRec,
    DatumNumber, DatumValue, DocView, Document, Edit, ExternalRefRec, ExternalSource, FeatureKind, FrameShift,
    FreeContourRec, Grounding, History, Id, IdAlloc, JointHold, JointKind, JointRec, JointScope, JointSide, JointSlot,
    JointSlots, MateKind, MateRec, Name, NameId, NameKind, Node, NodePlace, NodeState, OpName, ParamRec, Picked,
    PlaneDef, PlaneRec, PointDef, PointRec, Refusal, RelationKind, RelationRec, RelationSense, RelationSlot,
    SecondaryAxis, Settle, SketchFrame, SketchPlane, SketchPointRec, SketchRec, SlotRec, SourceRec, SpecSource, Store,
    StoreEdit, StoreKind, TopoRef, TriangleColours, UndoCap, Value, ValueKey, VertexName, Visibility, XyzValues,
    name_value,
};
use qymcad_math::{Placement, Point2, Point3, Unit3, Vec3};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_value::{Ident, NumberKind, Quantity, Range, ValueSpec, ZeroRule};

/// A settle that does nothing: the contracts here are the history's and the edit's, not the operations'. Every value
/// takes any real number.
pub(crate) struct Plain;

impl SpecSource for Plain {
    fn spec(&self, _view: DocView<'_>, _key: &ValueKey) -> ValueSpec {
        ValueSpec {
            quantity: Quantity::Plain,
            range: Range::new(-1.0e12..=1.0e12).expect("a range"),
            number: NumberKind::Real,
            zero: ZeroRule::Takes,
        }
    }
}

impl Settle for Plain {
    fn settle(&self, _edit: &mut Edit<'_>) -> Result<(), Refusal> {
        Ok(())
    }
}

/// A step name carrying `text`, so names can be compared.
pub(crate) fn step(text: &str) -> OpName {
    OpName::new(Phrase::new(key!("op-test")).with("step", Arg::Text(text.to_owned())))
}

/// One write through one accessor of an edit, and the part of the document it writes.
pub(crate) struct KindWrite {
    /// The part written.
    pub(crate) kind: StoreKind,
    /// The write, on a document made by [`start`].
    pub(crate) write: fn(&mut Edit<'_>),
}

/// The history of a document holding one record of every kind, committed as one step.
pub(crate) fn start() -> History {
    let root_id = IdAlloc::past(1, None).fresh::<ComponentRec>();
    let root = ComponentRec {
        id: root_id,
        name: auto(NameKind::Assembly),
        kind: ComponentKind::Assembly,
        parent: None,
        order: 0,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: Grounding::Grounded,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    };
    let mut history = History::new(Document::new(root).expect("a root assembly"), UndoCap::FACTORY, &Plain);
    let built = history.run::<()>(step("fixture"), &Plain, &mut |edit| {
        build(edit, root_id);
        Ok(())
    });
    built.expect("the fixture commits");
    history
}

/// One write per part of a document, every part once.
pub(crate) fn writes() -> Vec<KindWrite> {
    let mut all = early_writes();
    all.extend(later_writes());
    all.push(KindWrite {
        kind: StoreKind::BodyMarks,
        write: |edit| {
            let node = edit.view().timeline().order()[0];
            let body = BodyRef { node, slot: BodySlot { index: 0 } };
            edit.body_marks().set_name(body, Name::Given(String::from("Housing")));
        },
    });
    all
}

/// The writes of the properties, the settings, the values, the sketches, the timeline and the planes.
fn early_writes() -> Vec<KindWrite> {
    vec![
        KindWrite { kind: StoreKind::Meta, write: |edit| "changed".clone_into(&mut edit.meta().title) },
        KindWrite { kind: StoreKind::Settings, write: |edit| edit.settings().set_units(qymcad_doc::Units::Inch) },
        KindWrite {
            kind: StoreKind::Params,
            write: |edit| {
                let id = edit.view().params().ids().next().expect("a parameter");
                edit.params().get_mut(id).expect("the parameter").value = Value::literal(2.5);
            },
        },
        KindWrite {
            kind: StoreKind::Names,
            write: |edit| {
                let datum = edit.view().planes().ids().next().expect("a plane");
                let key = ValueKey::Datum(DatumValue::Plane { datum, field: DatumNumber::Turn });
                name_value(edit, key, Ident::new("turned").expect("a name")).expect("the turn is named");
            },
        },
        KindWrite {
            kind: StoreKind::Sketches,
            write: |edit| {
                let id = edit.view().sketches().ids().next().expect("a sketch");
                edit.sketches().get_mut(id).expect("the sketch").name = Name::Given("given".to_owned());
            },
        },
        KindWrite {
            kind: StoreKind::Timeline,
            write: |edit| {
                let id = edit.view().timeline().order()[0];
                edit.timeline().set_state(id, NodeState::Suppressed).expect("the node is switched off");
            },
        },
        KindWrite {
            kind: StoreKind::Planes,
            write: |edit| {
                let id = edit.view().planes().ids().next().expect("a plane");
                edit.planes().get_mut(id).expect("the plane").turn = Value::literal(15.0);
            },
        },
    ]
}

/// The writes of the datums, the assembly, the sources, the colours and the names.
fn later_writes() -> Vec<KindWrite> {
    vec![
        KindWrite {
            kind: StoreKind::Points,
            write: |edit| {
                let id = edit.view().points().ids().next().expect("a point");
                edit.points().get_mut(id).expect("the point").name = Name::Given("given".to_owned());
            },
        },
        KindWrite {
            kind: StoreKind::Axes,
            write: |edit| {
                let id = edit.view().axes().ids().next().expect("an axis");
                edit.axes().get_mut(id).expect("the axis").name = Name::Given("given".to_owned());
            },
        },
        KindWrite {
            kind: StoreKind::Components,
            write: |edit| {
                let root = edit.view().root();
                let part = edit.view().components().children(root).next().expect("a part").id;
                edit.components().set_visibility(part, Visibility::Hidden).expect("the part is hidden");
            },
        },
        KindWrite {
            kind: StoreKind::Connectors,
            write: |edit| {
                let id = edit.view().connectors().ids().next().expect("a connector");
                edit.connectors().get_mut(id).expect("the connector").facing = ConnectorFacing::Reversed;
            },
        },
        KindWrite {
            kind: StoreKind::Joints,
            write: |edit| {
                let id = edit.view().joints().ids().next().expect("a joint");
                edit.joints().get_mut(id).expect("the joint").scope = JointScope::Global;
            },
        },
        KindWrite {
            kind: StoreKind::Mates,
            write: |edit| {
                let id = edit.view().mates().ids().next().expect("a mate");
                edit.mates().get_mut(id).expect("the mate").name = Name::Given("given".to_owned());
            },
        },
        KindWrite {
            kind: StoreKind::Relations,
            write: |edit| {
                let id = edit.view().relations().ids().next().expect("a relation");
                edit.relations().get_mut(id).expect("the relation").ratio = Value::literal(3.0);
            },
        },
        KindWrite {
            kind: StoreKind::CompPatterns,
            write: |edit| {
                let id = edit.view().comp_patterns().ids().next().expect("a pattern");
                edit.comp_patterns().get_mut(id).expect("the pattern").name = Name::Given("given".to_owned());
            },
        },
        KindWrite {
            kind: StoreKind::ExternalRefs,
            write: |edit| {
                let id = edit.view().external_refs().ids().next().expect("an external reference");
                edit.external_refs().remove(id).expect("the reference is removed");
            },
        },
        KindWrite {
            kind: StoreKind::Sources,
            write: |edit| {
                let id = edit.view().sources().ids().next().expect("a source");
                "other.dxf".clone_into(&mut edit.sources().get_mut(id).expect("the source").file_name);
            },
        },
        KindWrite {
            kind: StoreKind::FreeContours,
            write: |edit| {
                let id = edit.new_id();
                let line = Curve::Line(Segment2 { from: Point2::ORIGIN, to: Point2 { x: 10.0, y: 0.0 } });
                edit.free_contours().insert(FreeContourRec { id, edges: vec![line] }).expect("a free contour");
            },
        },
        KindWrite {
            kind: StoreKind::Colours,
            write: |edit| {
                let root = edit.view().root();
                let colours = TriangleColours::new(Vec::new(), Vec::new()).expect("empty colours are sound");
                edit.colours().triangles.insert(root, colours);
            },
        },
        KindWrite {
            kind: StoreKind::Sections,
            write: |edit| {
                let code = qymcad_value::code!("test-add-on");
                let main = std::sync::Arc::from(b"()".to_vec());
                edit.sections().change(code, &qymcad_doc::SectionChange { main, put: Vec::new(), drop: Vec::new() });
            },
        },
    ]
}

fn auto(kind: NameKind) -> Name {
    Name::Auto(AutoName { kind, ordinal: 1 })
}

fn xyz(at: Point3) -> XyzValues {
    XyzValues { x: Value::literal(at.x), y: Value::literal(at.y), z: Value::literal(at.z) }
}

fn part(edit: &mut Edit<'_>, parent: Id<ComponentRec>) -> Id<ComponentRec> {
    let id = edit.new_id();
    let made = ComponentRec {
        id,
        name: auto(NameKind::Part),
        kind: ComponentKind::Part,
        parent: Some(parent),
        order: 0,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: Grounding::Free,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    };
    edit.components().insert(made).expect("a part under the root")
}

pub(crate) fn node(edit: &mut Edit<'_>, kind: FeatureKind, owner: Id<ComponentRec>) {
    let id = edit.new_id();
    let made =
        Node { id, name: auto(NameKind::Operation), kind, part: owner, state: NodeState::Active, dropped: Vec::new() };
    edit.timeline().insert(made, NodePlace::AtBar).expect("a node at the bar");
}

pub(crate) fn sketch(edit: &mut Edit<'_>) -> Id<SketchRec> {
    let frame = SketchFrame {
        anchor: edit.new_id(),
        origin: edit.new_id(),
        x_guide: edit.new_id(),
        y_guide: edit.new_id(),
        shift: FrameShift::Projected,
        seat: qymcad_math::SeatRule::PositiveAxes,
    };
    let mut points = Store::default();
    let mut writer = StoreEdit::over(&mut points);
    writer.insert(SketchPointRec::drawn(frame.anchor, Point2 { x: 0.0, y: 0.0 })).expect("the anchor");
    writer.insert(SketchPointRec::drawn(frame.origin, Point2 { x: 0.0, y: 0.0 })).expect("the origin");
    writer.insert(SketchPointRec::drawn(frame.x_guide, Point2 { x: 1.0, y: 0.0 })).expect("the X guide");
    writer.insert(SketchPointRec::drawn(frame.y_guide, Point2 { x: 0.0, y: 1.0 })).expect("the Y guide");
    let id = edit.new_id();
    let made = SketchRec {
        id,
        name: auto(NameKind::Sketch),
        plane: SketchPlane::World(BasePlane::Xy),
        frame,
        source: None,
        points,
        entities: Store::default(),
        constraints: Store::default(),
        figures: Store::default(),
        patterns: Store::default(),
        texts: Store::default(),
        notes: Store::default(),
        projections: Store::default(),
        offsets: Store::default(),
        contours: Store::default(),
        remembered: qymcad_doc::RememberedRegions::default(),
    };
    edit.sketches().insert(made).expect("a sketch")
}

fn connector(edit: &mut Edit<'_>, owner: Id<ComponentRec>) -> Id<ConnectorRec> {
    let made = ConnectorRec {
        id: edit.new_id(),
        name: auto(NameKind::Connector),
        life: ConnectorLife::Standalone,
        owner,
        anchor: ConnectorAnchor::Origin,
        point: AttachPoint::Middle,
        facing: ConnectorFacing::AsAnchor,
        offset: xyz(Point3 { x: 0.0, y: 0.0, z: 0.0 }),
        turn: Value::literal(0.0),
        secondary: SecondaryAxis::Derived,
    };
    edit.connectors().insert(made).expect("a connector")
}

/// The components the fixture's records stand on.
struct Parts {
    root: Id<ComponentRec>,
    first: Id<ComponentRec>,
    second: Id<ComponentRec>,
    copy: Id<ComponentRec>,
}

fn build(edit: &mut Edit<'_>, root: Id<ComponentRec>) {
    let parts = Parts { root, first: part(edit, root), second: part(edit, root), copy: part(edit, root) };
    let first = parts.first;

    let param = ParamRec {
        id: edit.new_id(),
        name: Ident::new("p").expect("a name"),
        value: Value::literal(1.0),
        comment: String::new(),
    };
    edit.params().insert(param).expect("a parameter");

    let drawn = sketch(edit);
    node(edit, FeatureKind::Sketch(drawn), first);

    let plane = PlaneRec {
        id: edit.new_id(),
        name: auto(NameKind::Plane),
        def: PlaneDef::Manual { origin: Point3 { x: 0.0, y: 0.0, z: 0.0 }, normal: Unit3::Z, carried: Vec3::ZERO },
        turn: Value::literal(0.0),
    };
    let plane = edit.planes().insert(plane).expect("a plane");
    node(edit, FeatureKind::Plane(plane), first);

    let point = PointRec {
        id: edit.new_id(),
        name: auto(NameKind::Point),
        def: PointDef::Manual { at: xyz(Point3 { x: 0.0, y: 0.0, z: 0.0 }) },
    };
    let point = edit.points().insert(point).expect("a point");
    node(edit, FeatureKind::Point(point), first);

    let axis = AxisRec {
        id: edit.new_id(),
        name: auto(NameKind::Axis),
        def: AxisDef::Manual {
            origin: Box::new(xyz(Point3 { x: 0.0, y: 0.0, z: 0.0 })),
            direction: Box::new(xyz(Point3 { x: 0.0, y: 0.0, z: 1.0 })),
        },
    };
    let axis = edit.axes().insert(axis).expect("an axis");
    node(edit, FeatureKind::Axis(axis), first);

    build_assembly(edit, &parts);
}

fn build_assembly(edit: &mut Edit<'_>, parts: &Parts) {
    let Parts { root, first, second, copy } = *parts;
    let on_first = connector(edit, first);
    let on_second = connector(edit, second);

    let joint = JointRec {
        id: edit.new_id(),
        name: auto(NameKind::Joint),
        kind: JointKind::Cylindrical,
        first: on_first,
        second: on_second,
        slots: JointSlots { first: SlotRec::free(), second: SlotRec::free(), third: SlotRec::free() },
        side: JointSide::Undecided,
        scope: JointScope::Local,
        hold: JointHold::Align,
        slide: qymcad_doc::Axis3::Z,
    };
    let joint = edit.joints().insert(joint).expect("a joint");

    let mate = MateRec {
        id: edit.new_id(),
        name: auto(NameKind::Mate),
        kind: MateKind::Group { members: vec![first, second] },
    };
    edit.mates().insert(mate).expect("a mate");

    let relation = RelationRec {
        id: edit.new_id(),
        name: auto(NameKind::Relation),
        kind: RelationKind::Screw,
        first: RelationSlot { joint, slot: JointSlot::First },
        second: RelationSlot { joint, slot: JointSlot::Second },
        ratio: Value::literal(1.0),
        sense: RelationSense::Same,
        phase: 0.0,
    };
    edit.relations().insert(relation).expect("a relation");

    let pattern = CompPatternRec {
        id: edit.new_id(),
        name: auto(NameKind::CompPattern),
        parent: root,
        source: first,
        layout: CompPatternLayout::Circular {
            axis: CompPatternAxis::Fixed { origin: Point3 { x: 0.0, y: 0.0, z: 0.0 }, direction: Unit3::Z },
            angle: Value::literal(360.0),
            count: Value::literal(2.0),
        },
        copies: vec![copy],
        made: qymcad_doc::CopiesMade::Clones,
    };
    let pattern = edit.comp_patterns().insert(pattern).expect("a pattern of components");
    node(edit, FeatureKind::CompPattern(pattern), root);

    let name_id = NameId::of_vertex(&VertexName::of(Vec::new()));

    let body = BodyRef { node: edit.view().timeline().order()[0], slot: BodySlot::OWN };
    let external = ExternalRefRec {
        id: edit.new_id(),
        consumer: second,
        source: ExternalSource::Face { body, face: TopoRef::one(Picked { name: name_id, seen: None }) },
    };
    edit.external_refs().insert(external).expect("an external reference");

    let source = SourceRec {
        id: edit.new_id(),
        file_name: "a.dxf".to_owned(),
        extension: "dxf".to_owned(),
        bytes: vec![0, 1].into(),
        side: Vec::new(),
    };
    edit.sources().insert(source).expect("a source");
}
