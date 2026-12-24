//! The generated document of the value matrix: one record of each kind that carries values, and one representative
//! key of each [`ValueKey`] variant.

use super::*;

/// The records into a store of a record being built.
fn fill<T: Stored>(store: &mut Store<T>, records: Vec<T>) -> Result<(), Refusal> {
    let mut guard = StoreEdit::over(store);
    for record in records {
        let _id = guard.insert(record)?;
    }
    Ok(())
}

/// The generated document and its keys.
pub(super) struct Generated {
    pub(super) history: History,
    pub(super) made: Made,
}

/// What the generated document holds that the checks address.
pub(super) struct Made {
    /// The parameter `p` the matrix's formulas read.
    pub(super) p: Id<ParamRec>,
    /// One key of each variant, with what it is.
    pub(super) representatives: Vec<Representative>,
}

/// A key of the matrix.
pub(super) struct Representative {
    pub(super) what: &'static str,
    pub(super) key: ValueKey,
}

/// The parts of the generated document.
#[derive(Clone, Copy)]
struct Parts {
    root: Id<ComponentRec>,
    body: Id<ComponentRec>,
    other: Id<ComponentRec>,
    copy: Id<ComponentRec>,
}

/// A document holding one record of each kind that carries values, and the keys the matrix runs over.
pub(super) fn generated() -> Generated {
    let mut history = empty_history();
    let made = change(&mut history, build).expect("the generated document");
    Generated { history, made }
}

fn build(edit: &mut Edit<'_>) -> Result<Made, Refusal> {
    let p = add_param(edit, ident("p"), ValueInput::Literal(4.0), &Wide)?;
    let w = add_param(edit, ident("w"), ValueInput::Literal(2.0), &Wide)?;
    let parts = build_parts(edit)?;
    let mut representatives = vec![Representative { what: "a parameter", key: ValueKey::Param(w) }];
    representatives.extend(build_sketch(edit, parts.body)?);
    representatives.extend(build_timeline(edit, parts.body)?);
    representatives.extend(build_assembly(edit, parts)?);
    Ok(Made { p, representatives })
}

fn build_parts(edit: &mut Edit<'_>) -> Result<Parts, Refusal> {
    let root = edit.view().root();
    Ok(Parts {
        root,
        body: add_part(edit, root, "Body")?,
        other: add_part(edit, root, "Other")?,
        copy: add_part(edit, root, "Copy")?,
    })
}

fn add_part(edit: &mut Edit<'_>, root: Id<ComponentRec>, name: &str) -> Result<Id<ComponentRec>, Refusal> {
    let id = edit.new_id::<ComponentRec>();
    edit.components().insert(ComponentRec {
        id,
        name: Name::Given(name.to_owned()),
        kind: ComponentKind::Part,
        parent: Some(root),
        order: 0,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: Grounding::Free,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    })
}

/// A sketch in `part`: its frame, two points, an aligned, a horizontal and a vertical distance of the one pair, a text.
fn build_sketch(edit: &mut Edit<'_>, part: Id<ComponentRec>) -> Result<Vec<Representative>, Refusal> {
    let places = [
        Point2::ORIGIN,
        Point2::ORIGIN,
        Point2 { x: 1.0, y: 0.0 },
        Point2 { x: 0.0, y: 1.0 },
        Point2::ORIGIN,
        Point2 { x: 10.0, y: 0.0 },
    ];
    let points: Vec<SketchPointRec> = places.into_iter().map(|at| SketchPointRec::drawn(edit.new_id(), at)).collect();
    let mut distance = |axis, value| ConstraintRec {
        id: edit.new_id(),
        kind: ConstraintKind::Distance { first: points[4].id, second: points[5].id, axis },
        dimension: Some(Dimension {
            value: literal(value),
            mode: DimMode::Driving,
            label: DimLabel { stand: LabelStand::Default, along: LabelAlong::Default },
            kept: None,
        }),
    };
    let aligned = distance(DistanceAxis::Aligned, 10.0);
    let across = distance(DistanceAxis::Horizontal, 10.0);
    let up = distance(DistanceAxis::Vertical, 0.0);
    let text = TextRec {
        id: edit.new_id(),
        at: Point2::ORIGIN,
        height: literal(5.0),
        turn: Angle::ZERO,
        text: "A".to_owned(),
        usage: EntityUse::Geometry,
        outlines: Vec::new(),
        font: None,
    };
    let sketch = edit.new_id::<SketchRec>();
    let representatives = vec![
        Representative {
            what: "a sketch dimension",
            key: ValueKey::Dimension(DimensionValue { sketch, constraint: aligned.id }),
        },
        Representative {
            what: "a sketch item",
            key: ValueKey::SketchItem(SketchItemValue { sketch, item: SketchItem::TextHeight(text.id) }),
        },
    ];
    let mut record = SketchRec {
        id: sketch,
        name: Name::Given("Profile".to_owned()),
        plane: SketchPlane::World(BasePlane::Xy),
        frame: SketchFrame {
            anchor: points[0].id,
            origin: points[1].id,
            x_guide: points[2].id,
            y_guide: points[3].id,
            shift: FrameShift::Projected,
            seat: qymcad_math::SeatRule::PositiveAxes,
        },
        source: None,
        points: Store::default(),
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
    fill(&mut record.points, points)?;
    fill(&mut record.constraints, vec![aligned, across, up])?;
    fill(&mut record.texts, vec![text])?;
    let sketch = edit.sketches().insert(record)?;
    let _placed = place(edit, FeatureKind::Sketch(sketch), part)?;
    Ok(representatives)
}

/// Puts a node of `kind` in `part` at the rollback bar.
fn place(edit: &mut Edit<'_>, kind: FeatureKind, part: Id<ComponentRec>) -> Result<Id<Node>, Refusal> {
    let id = edit.new_id::<Node>();
    let node =
        Node { id, name: Name::Given("Step".to_owned()), kind, part, state: NodeState::Active, dropped: Vec::new() };
    edit.timeline().insert(node, NodePlace::AtBar)
}

/// A box and a datum plane, point and axis in `part`.
fn build_timeline(edit: &mut Edit<'_>, part: Id<ComponentRec>) -> Result<Vec<Representative>, Refusal> {
    let shape = PrimitiveShape::Box { width: literal(20.0), depth: literal(10.0), height: literal(5.0) };
    let primitive = PrimitiveFeature { shape, placement: Placement::IDENTITY, combine: Combine::NewBody };
    let block = place(edit, FeatureKind::Primitive(primitive), part)?;
    let plane = PlaneRec {
        id: edit.new_id(),
        name: Name::Given("Mid".to_owned()),
        def: PlaneDef::Offset(Box::new(PlaneOffset {
            from: OffsetBase::World(BasePlane::Xy),
            offset: literal(5.0),
            shift: qymcad_doc::PlaneShift::default(),
            tilt: PlaneTilt { about_x: literal(0.0), about_y: literal(0.0) },
            body: qymcad_doc::DatumBody::OfPart,
        })),
        turn: literal(0.0),
    };
    let plane = edit.planes().insert(plane)?;
    let point = PointRec {
        id: edit.new_id(),
        name: Name::Given("Spot".to_owned()),
        def: PointDef::Manual { at: xyz(Vec3 { x: 1.0, y: 2.0, z: 3.0 }) },
    };
    let point = edit.points().insert(point)?;
    let axis = AxisRec {
        id: edit.new_id(),
        name: Name::Given("Spin".to_owned()),
        def: AxisDef::Manual {
            origin: Box::new(xyz(Vec3::ZERO)),
            direction: Box::new(xyz(Vec3 { x: 0.0, y: 0.0, z: 1.0 })),
        },
    };
    let axis = edit.axes().insert(axis)?;
    for kind in [FeatureKind::Plane(plane), FeatureKind::Point(point), FeatureKind::Axis(axis)] {
        let _placed = place(edit, kind, part)?;
    }
    Ok(vec![
        Representative {
            what: "a feature number",
            key: ValueKey::Feature(FeatureValue { node: block, field: FeatureField::Width }),
        },
        Representative {
            what: "a datum number",
            key: ValueKey::Datum(DatumValue::Plane { datum: plane, field: DatumNumber::Offset }),
        },
    ])
}

/// A connector on each of two parts, a joint between them, a relation in it, and a pattern of a part.
fn build_assembly(edit: &mut Edit<'_>, parts: Parts) -> Result<Vec<Representative>, Refusal> {
    let mut connector = |owner| {
        let id = edit.new_id::<ConnectorRec>();
        edit.connectors().insert(ConnectorRec {
            id,
            name: Name::Given("Pin".to_owned()),
            life: ConnectorLife::Standalone,
            owner,
            anchor: ConnectorAnchor::Origin,
            point: AttachPoint::Middle,
            facing: ConnectorFacing::AsAnchor,
            offset: xyz(Vec3::ZERO),
            turn: literal(0.0),
            secondary: SecondaryAxis::Derived,
        })
    };
    let first = connector(parts.body)?;
    let second = connector(parts.other)?;
    let joint = JointRec {
        id: edit.new_id(),
        name: Name::Given("Hinge".to_owned()),
        kind: JointKind::Cylindrical,
        first,
        second,
        slots: JointSlots {
            first: SlotRec { drive: Some(literal(0.0)), limits: SlotLimits { min: None, max: None } },
            second: SlotRec::free(),
            third: SlotRec::free(),
        },
        side: JointSide::Undecided,
        scope: JointScope::Local,
        hold: JointHold::Align,
        slide: qymcad_doc::Axis3::Z,
    };
    let joint = edit.joints().insert(joint)?;
    let relation = RelationRec {
        id: edit.new_id(),
        name: Name::Given("Lead".to_owned()),
        kind: RelationKind::Screw,
        first: RelationSlot { joint, slot: JointSlot::First },
        second: RelationSlot { joint, slot: JointSlot::Second },
        ratio: literal(2.0),
        sense: RelationSense::Same,
        phase: 0.0,
    };
    let relation = edit.relations().insert(relation)?;
    let row = |direction, count| CompRow { direction, step: literal(30.0), count: literal(count), along: None };
    let pattern = CompPatternRec {
        id: edit.new_id(),
        name: Name::Given("Row".to_owned()),
        parent: parts.root,
        source: parts.body,
        layout: CompPatternLayout::Linear(Box::new(CompRows {
            first: row(Unit3::X, 2.0),
            second: row(Unit3::Y, 1.0),
            third: row(Unit3::Z, 1.0),
        })),
        copies: vec![parts.copy],
        made: qymcad_doc::CopiesMade::Clones,
    };
    let pattern = edit.comp_patterns().insert(pattern)?;
    let _placed = place(edit, FeatureKind::CompPattern(pattern), parts.root)?;
    Ok(vec![
        Representative {
            what: "a joint drive",
            key: ValueKey::Joint(JointValue { joint, slot: JointSlot::First, role: SlotRole::Drive }),
        },
        Representative {
            what: "a connector number",
            key: ValueKey::Connector(ConnectorValue { connector: first, field: ConnectorField::Turn }),
        },
        Representative { what: "a relation ratio", key: ValueKey::Relation(relation) },
        Representative {
            what: "a pattern of components",
            key: ValueKey::CompPattern(CompPatternValue {
                pattern,
                field: CompPatternField::Step(ArrayDirection::First),
            }),
        },
    ])
}
