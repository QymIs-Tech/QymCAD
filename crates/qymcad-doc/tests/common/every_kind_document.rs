//! A module, not a probe of its own: the sound document of `tests/audit/fixture.rs` grown by one sketch holding a
//! dimension of every kind beside a plain constraint, a node of every primitive shape, and a node of every operation
//! that changes the prism's body by numbers (fillet with a radius at one vertex, chamfer by two distances, shell,
//! draft, face pushed, thickening, circular and linear array) and a prism pushed two ways by a distance each.
//! Every number is
//! a distinct literal from 101 up, so a value read back tells which field it came from. Shared by
//! `values_of_every_kind.rs` and `file_of_every_record.rs`.

use super::*;

/// How many edges the fillet of the grown document picks: past the 52 that once made a file unreadable.
pub(super) const PICKED_EDGES: u64 = 60;

/// One value the grown document added: what it is, its key and the literal it was written with.
pub(super) struct Added {
    pub(super) what: String,
    pub(super) key: ValueKey,
    pub(super) stored: f64,
}

/// What the grown document added beyond the sound one.
pub(super) struct Grown {
    /// Every value added, one row per field.
    pub(super) values: Vec<Added>,
    /// The sketch of every dimension kind.
    pub(super) sketch: Id<SketchRec>,
    /// Its plain constraint: a horizontal, which measures nothing.
    pub(super) plain: Id<ConstraintRec>,
    /// The fillet node, whose edges are [`PICKED_EDGES`] picks.
    pub(super) fillet: Id<Node>,
    /// Every node added.
    pub(super) nodes: Vec<Id<Node>>,
}

/// A literal handed out: the value to store and its number.
struct Literal {
    value: Value,
    number: f64,
}

/// The literals handed out so far and the rows they were kept under.
struct Rows {
    values: Vec<Added>,
    next: f64,
}

impl Rows {
    /// A fresh literal, one past the last.
    fn literal(&mut self) -> Literal {
        self.next += 1.0;
        Literal { value: Value::literal(self.next), number: self.next }
    }

    /// Keeps the row of a literal written under `key`.
    fn keep(&mut self, what: String, key: ValueKey, number: f64) {
        self.values.push(Added { what, key, stored: number });
    }
}

/// The picks of `count` edges of the prism, each its own name.
pub(super) fn edge_picks(count: u64) -> TopoRef {
    let pick = |bits: u64| Picked { name: NameId::from_bits(0x5eed_0000 + bits), seen: None };
    TopoRef::picks((1..=count).map(pick).collect())
}

/// Grows the sound document of `ids` in one edit.
pub(super) fn grow(edit: &mut Edit<'_>, ids: &Ids) -> Grown {
    let mut rows = Rows { values: Vec::new(), next: 100.0 };
    let dims = dimension_sketch(edit, ids.part_a, &mut rows);
    let mut nodes = vec![dims.node];
    nodes.extend(primitives(edit, ids.part_a, &mut rows));
    let body = BodyRef { node: ids.prism, slot: BodySlot::OWN };
    let modifiers = modifiers(edit, Modified { part: ids.part_a, body }, &mut rows);
    nodes.extend(modifiers.nodes.iter().copied());
    Grown { values: rows.values, sketch: dims.sketch, plain: dims.plain, fillet: modifiers.fillet, nodes }
}

/// The sketch of every dimension kind, its plain constraint and the node holding it.
struct DimensionSketch {
    sketch: Id<SketchRec>,
    plain: Id<ConstraintRec>,
    node: Id<Node>,
}

/// A point of the sketch being written.
fn point(edit: &mut Edit<'_>, at: Point2) -> SketchPointRec {
    SketchPointRec::drawn(edit.new_id(), at)
}

/// A driving dimension holding `value`.
fn driving(value: Value) -> Dimension {
    Dimension {
        value,
        mode: DimMode::Driving,
        label: DimLabel { stand: LabelStand::Default, along: LabelAlong::Default },
        kept: None,
    }
}

/// A kind of constraint, with what it is.
struct KindRow {
    what: &'static str,
    kind: ConstraintKind,
}

/// The points of the dimension sketch beyond its frame.
#[derive(Clone, Copy)]
struct Corners {
    p0: Id<SketchPointRec>,
    p1: Id<SketchPointRec>,
    p2: Id<SketchPointRec>,
    p3: Id<SketchPointRec>,
    centre: Id<SketchPointRec>,
    arc_start: Id<SketchPointRec>,
    arc_end: Id<SketchPointRec>,
}

/// One constraint of each of the eight kinds that measure (a diameter twice: as a diameter and as a radius).
fn kind_rows(at: Corners) -> Vec<KindRow> {
    let bottom = LinePoints { start: at.p0, end: at.p1 };
    let right = LinePoints { start: at.p1, end: at.p2 };
    let arc = ArcPoints { centre: at.centre, start: at.arc_start, end: at.arc_end, turning: Turning::CounterClockwise };
    vec![
        KindRow {
            what: "a distance",
            kind: ConstraintKind::Distance { first: at.p0, second: at.p1, axis: DistanceAxis::Aligned },
        },
        KindRow { what: "an angle at a vertex", kind: ConstraintKind::Angle { from: at.p1, vertex: at.p0, to: at.p3 } },
        KindRow { what: "an angle between lines", kind: ConstraintKind::AngleLines { first: bottom, second: right } },
        KindRow { what: "a diameter", kind: ConstraintKind::Diameter { centre: at.centre, size: RoundSize::Diameter } },
        KindRow { what: "a radius", kind: ConstraintKind::Diameter { centre: at.arc_start, size: RoundSize::Radius } },
        KindRow {
            what: "a distance from a point to a line",
            kind: ConstraintKind::DistancePL { point: at.p3, line: bottom, side: CurveSide::Left },
        },
        KindRow {
            what: "an edge distance",
            kind: ConstraintKind::EdgeDistance {
                first: EdgeEnd { centre: at.centre, side: EdgeSide::Centre },
                second: EdgeEnd { centre: at.p0, side: EdgeSide::Far },
            },
        },
        KindRow {
            what: "a distance between curves",
            kind: ConstraintKind::CurveDistance { from: CurveRef::Point { point: at.p2 }, to: CurveRef::Line(bottom) },
        },
        KindRow { what: "an arc length", kind: ConstraintKind::ArcLength { arc } },
    ]
}

/// A sketch on XY holding one dimension of each kind and a horizontal, held by a node of `part`.
fn dimension_sketch(edit: &mut Edit<'_>, part: Id<ComponentRec>, rows: &mut Rows) -> DimensionSketch {
    let frame_points = [
        point(edit, Point2 { x: 0.0, y: 0.0 }),
        point(edit, Point2 { x: 0.0, y: 0.0 }),
        point(edit, Point2 { x: 1.0, y: 0.0 }),
        point(edit, Point2 { x: 0.0, y: 1.0 }),
    ];
    let others = [
        point(edit, Point2 { x: 0.0, y: 0.0 }),
        point(edit, Point2 { x: 10.0, y: 0.0 }),
        point(edit, Point2 { x: 10.0, y: 10.0 }),
        point(edit, Point2 { x: 0.0, y: 10.0 }),
        point(edit, Point2 { x: 5.0, y: 5.0 }),
        point(edit, Point2 { x: 8.0, y: 5.0 }),
        point(edit, Point2 { x: 5.0, y: 8.0 }),
    ];
    let at = Corners {
        p0: others[0].id,
        p1: others[1].id,
        p2: others[2].id,
        p3: others[3].id,
        centre: others[4].id,
        arc_start: others[5].id,
        arc_end: others[6].id,
    };
    let sketch = edit.new_id::<SketchRec>();
    let mut constraints = Vec::new();
    for row in kind_rows(at) {
        let id = edit.new_id::<ConstraintRec>();
        let literal = rows.literal();
        constraints.push(ConstraintRec { id, kind: row.kind, dimension: Some(driving(literal.value)) });
        let key = ValueKey::Dimension(DimensionValue { sketch, constraint: id });
        rows.keep(format!("sketch dimension: {}", row.what), key, literal.number);
    }
    let plain = edit.new_id::<ConstraintRec>();
    let horizontal = ConstraintKind::Horizontal { first: at.p0, second: at.p1 };
    constraints.push(ConstraintRec { id: plain, kind: horizontal, dimension: None });
    let frame = SketchFrame {
        anchor: frame_points[0].id,
        origin: frame_points[1].id,
        x_guide: frame_points[2].id,
        y_guide: frame_points[3].id,
        // moved and turned in its plane, so a file of every record holds the place of a sketch in its plane whole
        shift: FrameShift::Turned { at: Point2 { x: 3.0, y: -2.0 }, turn: qymcad_math::Angle::degrees(30.0) },
        seat: qymcad_math::SeatRule::PositiveAxes,
    };
    let record = SketchRec {
        id: sketch,
        name: Name::Given("Every dimension".to_owned()),
        plane: SketchPlane::World(BasePlane::Xy),
        frame,
        source: None,
        points: frame_points.into_iter().chain(others).collect(),
        entities: Store::default(),
        constraints: constraints.into_iter().collect(),
        figures: Store::default(),
        patterns: Store::default(),
        texts: Store::default(),
        notes: Store::default(),
        projections: Store::default(),
        offsets: Store::default(),
        contours: Store::default(),
        remembered: RememberedRegions::default(),
    };
    edit.sketches().insert(record).expect("a fresh sketch id");
    let node = fixture::node(edit, part, FeatureKind::Sketch(sketch));
    DimensionSketch { sketch, plain, node }
}

/// A primitive shape, the fields it holds in the order it holds them, and how it is made from one value per field.
struct ShapeRow {
    what: &'static str,
    fields: &'static [FeatureField],
    shape: fn(&mut dyn FnMut() -> Value) -> PrimitiveShape,
}

fn shape_rows() -> Vec<ShapeRow> {
    vec![
        ShapeRow {
            what: "box",
            fields: &[FeatureField::Width, FeatureField::Depth, FeatureField::Height],
            shape: |take| PrimitiveShape::Box { width: take(), depth: take(), height: take() },
        },
        ShapeRow {
            what: "cylinder",
            fields: &[FeatureField::Radius, FeatureField::Height],
            shape: |take| PrimitiveShape::Cylinder { radius: take(), height: take() },
        },
        ShapeRow {
            what: "sphere",
            fields: &[FeatureField::Radius],
            shape: |take| PrimitiveShape::Sphere { radius: take() },
        },
        ShapeRow {
            what: "cone",
            fields: &[FeatureField::Radius, FeatureField::SecondRadius, FeatureField::Height],
            shape: |take| PrimitiveShape::Cone { radius: take(), top_radius: take(), height: take() },
        },
        ShapeRow {
            what: "torus",
            fields: &[FeatureField::Radius, FeatureField::SecondRadius],
            shape: |take| PrimitiveShape::Torus { radius: take(), tube_radius: take() },
        },
        ShapeRow {
            what: "prism",
            fields: &[FeatureField::Radius, FeatureField::Sides, FeatureField::Height],
            shape: |take| PrimitiveShape::Prism { radius: take(), sides: take(), height: take() },
        },
    ]
}

/// A node of each primitive shape in `part`; their ids.
fn primitives(edit: &mut Edit<'_>, part: Id<ComponentRec>, rows: &mut Rows) -> Vec<Id<Node>> {
    let mut made = Vec::new();
    for row in shape_rows() {
        let mut numbers = Vec::new();
        let shape = (row.shape)(&mut || {
            let literal = rows.literal();
            numbers.push(literal.number);
            literal.value
        });
        let primitive = PrimitiveFeature { shape, placement: Placement::IDENTITY, combine: Combine::NewBody };
        let node = fixture::node(edit, part, FeatureKind::Primitive(primitive));
        for (field, number) in row.fields.iter().zip(numbers) {
            let key = ValueKey::Feature(FeatureValue { node, field: *field });
            rows.keep(format!("{}: {field:?}", row.what), key, number);
        }
        made.push(node);
    }
    made
}

/// The part and the body the operations of [`modifiers`] change.
#[derive(Clone, Copy)]
struct Modified {
    part: Id<ComponentRec>,
    body: BodyRef,
}

/// The nodes [`modifiers`] put in.
struct Modifiers {
    fillet: Id<Node>,
    nodes: Vec<Id<Node>>,
}

/// The key of a field of a node.
fn feature(node: Id<Node>, field: FeatureField) -> ValueKey {
    ValueKey::Feature(FeatureValue { node, field })
}

/// A fillet along its tangent chain, its corners standing back, a chamfer of the edges picked only, a shell, a circular
/// and a linear array of the prism's body.
fn modifiers(edit: &mut Edit<'_>, on: Modified, rows: &mut Rows) -> Modifiers {
    let radius = rows.literal();
    let at_vertex = rows.literal();
    let setback = rows.literal();
    let own = rows.literal();
    let share = rows.literal();
    let at_point = rows.literal();
    let start = rows.literal();
    let end = rows.literal();
    let own_start = rows.literal();
    let own_end = rows.literal();
    let second_leg = rows.literal();
    // two legs measured from a face chosen by hand, one edge turned: the walk and the round trip carry the face and
    // the edge, the values the second leg
    let legs = FilletLegs::Two {
        second: second_leg.value,
        reference: ChamferReference {
            face: Some(edge_picks(1)),
            otherwise: FaceOfPair::Second,
            order: LegOrder::Axes,
            turned: vec![edge_picks(1)],
        },
    };
    let fillet = FilletFeature {
        legs,
        // the edge counting its shares from a vertex: the walk and the round trip carry both references
        counted_from: vec![CountedFrom { edge: edge_picks(1), vertex: edge_picks(1) }],
        edge_spans: vec![EdgeOwnSpan { edge: edge_picks(1), start: own_start.value, end: own_end.value }],
        partial: FilletPartial::Span { start: start.value, end: end.value },
        source: on.body,
        edges: edge_picks(PICKED_EDGES),
        radius: radius.value,
        at_vertices: vec![VertexRadius { vertex: edge_picks(1), radius: at_vertex.value }],
        edge_radii: vec![EdgeOwnRadius { edge: edge_picks(1), radius: own.value }],
        along: vec![PointRadius { edge: edge_picks(1), share: share.value, radius: at_point.value }],
        transition: FilletTransition::Straight,
        reach: EdgeReach::TangentChain,
        corner: FilletCorner::Setback { distance: setback.value },
        by: FilletBy::Radius,
        section: FilletSection::Circular,
        tangency: Value::literal(1.0),
        overflow: BlendOverflow::KeepSurface,
    };
    let fillet = fixture::node(edit, on.part, FeatureKind::Fillet(fillet));
    rows.keep("fillet start of its span".to_owned(), feature(fillet, FeatureField::PartStart), start.number);
    rows.keep("fillet end of its span".to_owned(), feature(fillet, FeatureField::PartEnd), end.number);
    let span_slot = EdgeSlot { index: 0 };
    let own_start_key = feature(fillet, FeatureField::OwnPartStart(span_slot));
    rows.keep("fillet start of the span of an edge".to_owned(), own_start_key, own_start.number);
    rows.keep(
        "fillet end of the span of an edge".to_owned(),
        feature(fillet, FeatureField::OwnPartEnd(span_slot)),
        own_end.number,
    );
    rows.keep("fillet radius".to_owned(), feature(fillet, FeatureField::Radius), radius.number);
    rows.keep("fillet second leg".to_owned(), feature(fillet, FeatureField::FilletSecond), second_leg.number);
    let vertex = feature(fillet, FeatureField::VertexRadius(VertexSlot { index: 0 }));
    rows.keep("fillet radius at a vertex".to_owned(), vertex, at_vertex.number);
    let edge = feature(fillet, FeatureField::OwnRadius(EdgeSlot { index: 0 }));
    rows.keep("fillet radius of an edge".to_owned(), edge, own.number);
    let point = PointSlot { index: 0 };
    rows.keep(
        "fillet share of a point along an edge".to_owned(),
        feature(fillet, FeatureField::PointShare(point)),
        share.number,
    );
    rows.keep(
        "fillet radius at a point along an edge".to_owned(),
        feature(fillet, FeatureField::PointRadius(point)),
        at_point.number,
    );
    rows.keep("fillet setback of its corners".to_owned(), feature(fillet, FeatureField::Distance), setback.number);

    let chamfer = chamfer_node(edit, on, rows);
    let shell = shell_node(edit, on, rows);

    let count = rows.literal();
    let angle = rows.literal();
    let circular = CircularArrayFeature {
        keeps: ArrayKeeps::United,
        features: Vec::new(),
        source: on.body,
        count: count.value,
        angle: angle.value,
        axis: ArrayAxis::Part(Axis3::Z),
    };
    let circular = fixture::node(edit, on.part, FeatureKind::CircularArray(circular));
    let count_key = feature(circular, FeatureField::Count(ArrayDirection::First));
    rows.keep("circular array count".to_owned(), count_key, count.number);
    rows.keep("circular array angle".to_owned(), feature(circular, FeatureField::Angle), angle.number);

    let linear = linear_array(edit, on, rows);
    let mut nodes = vec![fillet, chamfer, shell, circular, linear];
    nodes.extend(by_faces(edit, on, rows));
    Modifiers { fillet, nodes }
}

/// A chamfer of the edges picked only by two distances, its corners mitred, kept on the surface past an edge, one set
/// given a distance and an angle of its own.
fn chamfer_node(edit: &mut Edit<'_>, on: Modified, rows: &mut Rows) -> Id<Node> {
    let first = rows.literal();
    let second = rows.literal();
    let set_first = rows.literal();
    let set_angle = rows.literal();
    let set = EdgeOwnChamfer {
        edge: edge_picks(1),
        size: ChamferSize::DistanceAngle { distance: set_first.value, angle: set_angle.value },
    };
    let chamfer = ChamferFeature {
        source: on.body,
        edges: edge_picks(3),
        size: ChamferSize::TwoDistances { first: first.value, second: second.value },
        reference: ChamferReference {
            face: None,
            otherwise: FaceOfPair::First,
            order: LegOrder::Walk,
            turned: vec![edge_picks(1)],
        },
        reach: EdgeReach::PickedOnly,
        corner: ChamferCorner::Mitre,
        overflow: BlendOverflow::KeepSurface,
        edge_sizes: vec![set],
        partial: FilletPartial::Whole,
        edge_spans: Vec::new(),
        counted_from: vec![CountedFrom { edge: edge_picks(3), vertex: edge_picks(1) }],
    };
    let chamfer = fixture::node(edit, on.part, FeatureKind::Chamfer(chamfer));
    rows.keep("chamfer first distance".to_owned(), feature(chamfer, FeatureField::ChamferDistance), first.number);
    rows.keep("chamfer second distance".to_owned(), feature(chamfer, FeatureField::ChamferSecond), second.number);
    let set_slot = EdgeSlot { index: 0 };
    rows.keep(
        "chamfer leg of a set".to_owned(),
        feature(chamfer, FeatureField::OwnChamferDistance(set_slot)),
        set_first.number,
    );
    rows.keep(
        "chamfer angle of a set".to_owned(),
        feature(chamfer, FeatureField::OwnChamferSecond(set_slot)),
        set_angle.number,
    );
    chamfer
}

/// A shell of the face picked and its tangent chain.
fn shell_node(edit: &mut Edit<'_>, on: Modified, rows: &mut Rows) -> Id<Node> {
    let thickness = rows.literal();
    let side = ShellSide::Inward;
    let shell = ShellFeature {
        reach: EdgeReach::TangentChain,
        source: on.body,
        open: edge_picks(1),
        thickness: thickness.value,
        side,
    };
    let shell = fixture::node(edit, on.part, FeatureKind::Shell(shell));
    rows.keep("shell thickness".to_owned(), feature(shell, FeatureField::Thickness), thickness.number);
    shell
}

/// A draft, a face pushed and a thickening of the prism's body, and a prism of its profiles pushed two ways.
fn by_faces(edit: &mut Edit<'_>, on: Modified, rows: &mut Rows) -> Vec<Id<Node>> {
    let angle = rows.literal();
    let draft = DraftFeature {
        source: on.body,
        faces: edge_picks(2),
        neutral: edge_picks(1),
        angle: angle.value,
        pull: Pull::AlongNormal,
    };
    let draft = fixture::node(edit, on.part, FeatureKind::Draft(draft));
    rows.keep("draft angle".to_owned(), feature(draft, FeatureField::Angle), angle.number);
    let distance = rows.literal();
    let push = PushFaceFeature { source: on.body, face: edge_picks(1), distance: distance.value };
    let push = fixture::node(edit, on.part, FeatureKind::PushFace(push));
    rows.keep("face pushed distance".to_owned(), feature(push, FeatureField::Distance), distance.number);
    let thickness = rows.literal();
    let thicken =
        ThickenFeature { source: on.body, face: edge_picks(1), thickness: thickness.value, join: ThickenJoin::Alone };
    let thicken = fixture::node(edit, on.part, FeatureKind::Thicken(thicken));
    rows.keep("thickening thickness".to_owned(), feature(thicken, FeatureField::Thickness), thickness.number);
    let profiles = match edit.view().node(on.body.node).map(|n| &n.kind) {
        Some(FeatureKind::Prism(prism)) => prism.profiles.clone(),
        other => panic!("the body of the sound document is a prism's: {other:?}"),
    };
    let up = rows.literal();
    let down = rows.literal();
    let extent = Extent::TwoSides { first: up.value, second: down.value };
    let two_ways = PrismFeature { faces: Vec::new(), profiles, extent, combine: Combine::NewBody };
    let two_ways = fixture::node(edit, on.part, FeatureKind::Prism(two_ways));
    rows.keep("prism distance".to_owned(), feature(two_ways, FeatureField::Distance), up.number);
    rows.keep("prism second distance".to_owned(), feature(two_ways, FeatureField::SecondDistance), down.number);
    vec![draft, push, thicken, two_ways]
}

/// The numbers of one row of a linear array: its count and the three components of its step.
struct RowNumbers {
    count: Literal,
    step: [Literal; 3],
}

/// A linear array of three rows, each a count and a step vector.
fn linear_array(edit: &mut Edit<'_>, on: Modified, rows: &mut Rows) -> Id<Node> {
    let directions = [ArrayDirection::First, ArrayDirection::Second, ArrayDirection::Third];
    let numbers: Vec<RowNumbers> = directions
        .iter()
        .map(|_| RowNumbers { count: rows.literal(), step: [rows.literal(), rows.literal(), rows.literal()] })
        .collect();
    let row = |at: &RowNumbers| ArrayRow {
        count: at.count.value.clone(),
        step: RowStep::Vector(XyzValues {
            x: at.step[0].value.clone(),
            y: at.step[1].value.clone(),
            z: at.step[2].value.clone(),
        }),
    };
    let array = LinearArrayFeature {
        keeps: ArrayKeeps::United,
        features: Vec::new(),
        source: on.body,
        first: row(&numbers[0]),
        second: row(&numbers[1]),
        third: row(&numbers[2]),
    };
    let node = fixture::node(edit, on.part, FeatureKind::LinearArray(array));
    for (direction, at) in directions.into_iter().zip(&numbers) {
        let count = feature(node, FeatureField::Count(direction));
        rows.keep(format!("linear array count {direction:?}"), count, at.count.number);
        for (axis, step) in Axis3::ALL.into_iter().zip(&at.step) {
            let key = feature(node, FeatureField::Step(ArrayStep { direction, axis }));
            rows.keep(format!("linear array step {direction:?} {axis:?}"), key, step.number);
        }
    }
    node
}
