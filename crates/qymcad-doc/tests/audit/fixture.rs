//! A sound document with one of most kinds of record, built through the history as an operation would build it, and
//! the ids of what it holds.

use super::*;

use qymcad_value::ValueSpec;

/// The settle of a test step: nothing to settle; the steps write finished records.
pub(super) struct Calm;

impl SpecSource for Calm {
    fn spec(&self, view: DocView<'_>, key: &ValueKey) -> ValueSpec {
        Wide.spec(view, key)
    }
}

impl Settle for Calm {
    fn settle(&self, _edit: &mut Edit<'_>) -> Result<(), Refusal> {
        Ok(())
    }
}

/// An id from its number, as a file gives it.
pub(super) fn id<T>(raw: u64) -> Id<T> {
    ron::from_str(&raw.to_string()).expect("an id reads from a number")
}

pub(super) fn lit(number: f64) -> Value {
    Value::literal(number)
}

pub(super) fn step_name() -> OpName {
    OpName::new(Phrase::new(key!("test-step")))
}

/// A history over a document holding the root assembly only.
pub(super) fn bare() -> History {
    let root = ComponentRec {
        id: id(1),
        name: Name::Given("root".to_owned()),
        kind: ComponentKind::Assembly,
        parent: None,
        order: 0,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: Grounding::Grounded,
        context_hidden: HiddenInContext::default(),
    };
    History::new(Document::new(root).expect("a root assembly makes a document"), UndoCap::FACTORY, &Calm)
}

/// The ids of what the sound document holds.
pub(super) struct Ids {
    pub(super) root: Id<ComponentRec>,
    pub(super) part_a: Id<ComponentRec>,
    pub(super) part_b: Id<ComponentRec>,
    pub(super) param: Id<ParamRec>,
    pub(super) sketch: SketchIds,
    pub(super) second: SketchIds,
    pub(super) plane: Id<PlaneRec>,
    pub(super) prism: Id<Node>,
    pub(super) face: NameId,
    pub(super) connector_a: Id<ConnectorRec>,
    pub(super) connector_b: Id<ConnectorRec>,
    pub(super) joint: Id<JointRec>,
    pub(super) relation: Id<RelationRec>,
    pub(super) mate: Id<MateRec>,
    pub(super) pattern: Id<CompPatternRec>,
    pub(super) external: Id<ExternalRefRec>,
}

/// The ids of a sketch of the sound document: a closed polygon of lines, its contour, a horizontal constraint, a
/// distance dimension and a slot figure.
pub(super) struct SketchIds {
    pub(super) sketch: Id<SketchRec>,
    pub(super) points: Vec<Id<SketchPointRec>>,
    pub(super) lines: Vec<Id<EntityRec>>,
    pub(super) contour: Id<ContourRec>,
    pub(super) horizontal: Id<ConstraintRec>,
}

pub(super) fn component(edit: &mut Edit<'_>, parent: Id<ComponentRec>, kind: ComponentKind) -> Id<ComponentRec> {
    let id = edit.new_id();
    edit.components()
        .insert(ComponentRec {
            id,
            name: Name::Given("component".to_owned()),
            kind,
            parent: Some(parent),
            order: 0,
            placement: Placement::IDENTITY,
            visibility: Visibility::Shown,
            grounding: Grounding::Free,
            context_hidden: HiddenInContext::default(),
        })
        .expect("a component goes into an assembly")
}

pub(super) fn node(edit: &mut Edit<'_>, part: Id<ComponentRec>, kind: FeatureKind) -> Id<Node> {
    let id = edit.new_id();
    let made =
        Node { id, name: Name::Given("node".to_owned()), kind, part, state: NodeState::Active, dropped: Vec::new() };
    edit.timeline().insert(made, NodePlace::AtBar).expect("the node reads only what stands before it")
}

/// A sketch of a triangle of lines held by a node of `part`.
pub(super) fn sketch(edit: &mut Edit<'_>, part: Id<ComponentRec>, plane: SketchPlane) -> SketchIds {
    let point = |edit: &mut Edit<'_>, at: Point2| SketchPointRec::drawn(edit.new_id(), at);
    let anchor = point(edit, Point2 { x: 0.0, y: 0.0 });
    let origin = point(edit, Point2 { x: 0.0, y: 0.0 });
    let x_guide = point(edit, Point2 { x: 1.0, y: 0.0 });
    let y_guide = point(edit, Point2 { x: 0.0, y: 1.0 });
    let corner_points = vec![
        point(edit, Point2 { x: 0.0, y: 3.0 }),
        point(edit, Point2 { x: 10.0, y: 3.0 }),
        point(edit, Point2 { x: 5.0, y: 9.0 }),
    ];
    let points: Vec<Id<SketchPointRec>> = corner_points.iter().map(|p| p.id).collect();
    let mut lines = Vec::new();
    for (at, start) in points.iter().enumerate() {
        let end = points[(at + 1) % points.len()];
        let kind = EntityKind::Line(LinePoints { start: *start, end });
        lines.push(EntityRec { id: edit.new_id(), kind, usage: EntityUse::Geometry });
    }
    let line_ids: Vec<Id<EntityRec>> = lines.iter().map(|l| l.id).collect();
    let contour = ContourRec {
        place: None,
        id: edit.new_id(),
        boundary: line_ids.clone(),
        parent: None,
        closure: ContourClosure::Closed,
        glyph: None,
        mark: None,
    };
    let horizontal = ConstraintRec {
        id: edit.new_id(),
        kind: ConstraintKind::Horizontal { first: points[0], second: points[1] },
        dimension: None,
    };
    let distance = ConstraintRec {
        id: edit.new_id(),
        kind: ConstraintKind::Distance { first: points[1], second: points[2], axis: DistanceAxis::Aligned },
        dimension: Some(Dimension {
            value: lit(10.0),
            mode: DimMode::Driving,
            label: DimLabel { stand: LabelStand::Default, along: LabelAlong::Default },
            kept: None,
        }),
    };
    let figure = FigureRec { id: edit.new_id(), shape: FigureShape::Slot, curves: vec![line_ids[0]], own: Vec::new() };
    let ids =
        SketchIds { sketch: edit.new_id(), points, lines: line_ids, contour: contour.id, horizontal: horizontal.id };
    let frame = SketchFrame {
        anchor: anchor.id,
        origin: origin.id,
        x_guide: x_guide.id,
        y_guide: y_guide.id,
        shift: FrameShift::Projected,
        seat: qymcad_math::SeatRule::PositiveAxes,
    };
    let record = SketchRec {
        id: ids.sketch,
        name: Name::Given("sketch".to_owned()),
        plane,
        frame,
        source: None,
        points: [anchor, origin, x_guide, y_guide].into_iter().chain(corner_points).collect(),
        entities: lines.into_iter().collect(),
        constraints: [horizontal, distance].into_iter().collect(),
        figures: [figure].into_iter().collect(),
        patterns: Store::default(),
        texts: Store::default(),
        notes: Store::default(),
        projections: Store::default(),
        offsets: Store::default(),
        contours: [contour].into_iter().collect(),
        remembered: RememberedRegions::default(),
    };
    edit.sketches().insert(record).expect("a fresh sketch id");
    node(edit, part, FeatureKind::Sketch(ids.sketch));
    ids
}

pub(super) fn connector(edit: &mut Edit<'_>, owner: Id<ComponentRec>, life: ConnectorLife) -> Id<ConnectorRec> {
    let id = edit.new_id();
    edit.connectors()
        .insert(ConnectorRec {
            id,
            name: Name::Given("connector".to_owned()),
            life,
            owner,
            anchor: ConnectorAnchor::Origin,
            point: AttachPoint::Middle,
            facing: ConnectorFacing::AsAnchor,
            offset: XyzValues { x: lit(0.0), y: lit(0.0), z: lit(0.0) },
            turn: lit(0.0),
            secondary: SecondaryAxis::Derived,
        })
        .expect("a fresh connector id")
}

pub(super) fn joint(edit: &mut Edit<'_>, ends: JointEnds) -> Id<JointRec> {
    let id = edit.new_id();
    edit.joints()
        .insert(JointRec {
            id,
            name: Name::Given("joint".to_owned()),
            kind: JointKind::Revolute,
            first: ends.first,
            second: ends.second,
            slots: JointSlots { first: SlotRec::free(), second: SlotRec::free(), third: SlotRec::free() },
            side: JointSide::Undecided,
            scope: JointScope::Local,
            hold: JointHold::Align,
            slide: Axis3::Z,
        })
        .expect("a fresh joint id")
}

/// The two connectors a joint joins.
#[derive(Clone, Copy)]
pub(super) struct JointEnds {
    pub(super) first: Id<ConnectorRec>,
    pub(super) second: Id<ConnectorRec>,
}

pub(super) fn picked(name: NameId) -> TopoRef {
    TopoRef::one(Picked { name, seen: None })
}

pub(super) fn x_axis() -> Unit3 {
    Vec3 { x: 1.0, y: 0.0, z: 0.0 }.unit().expect("a unit direction")
}

pub(super) fn row(count: f64) -> CompRow {
    CompRow { direction: x_axis(), step: lit(10.0), count: lit(count), along: None }
}

/// Builds the sound document in one step and answers its ids.
pub(super) fn build(edit: &mut Edit<'_>) -> Ids {
    let root = edit.view().root();
    let part_a = component(edit, root, ComponentKind::Part);
    let part_b = component(edit, root, ComponentKind::Part);
    let copy_a = component(edit, root, ComponentKind::Part);
    let param = edit.new_id();
    let name = Ident::new("w").expect("a name");
    edit.params().insert(ParamRec { id: param, name, value: lit(20.0), comment: String::new() }).expect("an id");
    let sketch_ids = sketch(edit, part_a, SketchPlane::World(BasePlane::Xy));
    let plane = edit.new_id();
    let def = PlaneDef::Offset(Box::new(PlaneOffset {
        from: OffsetBase::World(BasePlane::Xy),
        offset: lit(5.0),
        shift: PlaneShift::default(),
        tilt: PlaneTilt { about_x: lit(0.0), about_y: lit(0.0) },
        body: DatumBody::OfPart,
    }));
    let record = PlaneRec { id: plane, name: Name::Given("plane".to_owned()), def, turn: lit(0.0) };
    edit.planes().insert(record).expect("an id");
    node(edit, part_a, FeatureKind::Plane(plane));
    let second = sketch(edit, part_a, SketchPlane::Datum(plane));
    let prism = node(
        edit,
        part_a,
        FeatureKind::Prism(PrismFeature {
            faces: Vec::new(),
            profiles: vec![sketch_ids.contour],
            extent: Extent::Length { value: lit(10.0) },
            combine: Combine::Add(Target::PartBody),
        }),
    );
    let face = NameId::of_face(&cap_of(prism));
    let body = BodyRef { node: prism, slot: BodySlot::OWN };
    node(edit, part_a, FeatureKind::PushFace(PushFaceFeature { source: body, face: picked(face), distance: lit(1.0) }));
    node(edit, part_b, FeatureKind::Instance(InstanceFeature { source: part_a }));
    let connector_a = connector(edit, part_a, ConnectorLife::Standalone);
    let connector_b = connector(edit, part_b, ConnectorLife::Standalone);
    let joint_id = joint(edit, JointEnds { first: connector_a, second: connector_b });
    let more_a = connector(edit, part_a, ConnectorLife::Standalone);
    let more_b = connector(edit, part_b, ConnectorLife::Standalone);
    let second_joint = joint(edit, JointEnds { first: more_a, second: more_b });
    let relation = edit.new_id();
    edit.relations()
        .insert(RelationRec {
            id: relation,
            name: Name::Given("gear".to_owned()),
            kind: RelationKind::Gear,
            first: RelationSlot { joint: joint_id, slot: JointSlot::First },
            second: RelationSlot { joint: second_joint, slot: JointSlot::First },
            ratio: lit(2.0),
            sense: RelationSense::Same,
            phase: 0.0,
        })
        .expect("an id");
    let mate = edit.new_id();
    let kind = MateKind::Group { members: vec![part_a, part_b] };
    edit.mates().insert(MateRec { id: mate, name: Name::Given("group".to_owned()), kind }).expect("an id");
    let external = edit.new_id();
    let source = ExternalSource::Face { body, face: picked(face) };
    edit.external_refs().insert(ExternalRefRec { id: external, consumer: part_b, source }).expect("an id");
    let pattern = edit.new_id();
    edit.comp_patterns()
        .insert(CompPatternRec {
            id: pattern,
            name: Name::Given("pattern".to_owned()),
            parent: root,
            source: part_a,
            layout: CompPatternLayout::Linear(Box::new(CompRows {
                first: row(2.0),
                second: row(1.0),
                third: row(1.0),
            })),
            copies: vec![copy_a],
            made: CopiesMade::Clones,
        })
        .expect("an id");
    node(edit, root, FeatureKind::CompPattern(pattern));
    edit.colours().parts.insert(part_a, Rgb { r: 200, g: 40, b: 40 });
    Ids {
        root,
        part_a,
        part_b,
        param,
        sketch: sketch_ids,
        second,
        plane,
        prism,
        face,
        connector_a,
        connector_b,
        joint: joint_id,
        relation,
        mate,
        pattern,
        external,
    }
}

/// The name of the end cap of the prism `prism`: the face the sound document pushes.
pub(super) fn cap_of(prism: Id<Node>) -> TopoName {
    TopoName::whole(prism.key(), TopoRole::CapEnd, NameSource::Alone)
}

/// A history over the sound document, the ids of what it holds, and the table of names a rebuild of it derives (the
/// one face its references stand on).
pub(super) struct Sound {
    pub(super) history: History,
    pub(super) ids: Ids,
    pub(super) names: NameTable,
}

/// The sound document.
pub(super) fn sound() -> Sound {
    let mut history = bare();
    let run = history.run(step_name(), &Calm, &mut |edit| Ok(build(edit))).expect("the sound document is accepted");
    let ids = run.applied;
    let mut names = NameTable::default();
    let name = cap_of(ids.prism);
    names.intern(&NewName::Face { id: NameId::of_face(&name), name }).expect("a fresh name");
    Sound { history, ids, names }
}
