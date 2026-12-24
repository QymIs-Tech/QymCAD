//! One way of breaking a sound document per fault code. A row breaks it through an edit where an edit can, and
//! through the file otherwise: the component tree and the timeline order are kept by the edit itself, so a document
//! breaking them can only be read from a file.

use super::*;
use qymcad_math::Vec3;

use super::fixture::{cap_of, lit, node, picked};

/// How a row breaks the document.
#[derive(Clone, Copy)]
pub(super) enum Act {
    /// A step on the sound document.
    Edit(fn(&mut Edit<'_>, &Ids)),
    /// A change of the sound document's file before it is read.
    File(fn(&mut DocumentFile, &Ids)),
    /// A change of the file of a document holding only its root.
    BareFile(fn(&mut DocumentFile)),
}

/// One way of breaking a document and the fault it must give.
pub(super) struct Row {
    pub(super) code: FaultCode,
    pub(super) act: Act,
}

pub(super) const ROWS: [Row; 37] = [
    Row { code: FaultCode::IdMismatch, act: Act::Edit(id_mismatch) },
    Row { code: FaultCode::IdTwice, act: Act::Edit(id_twice) },
    Row { code: FaultCode::Dangling, act: Act::Edit(dangling) },
    Row { code: FaultCode::ElsewhereInSketch, act: Act::Edit(elsewhere_in_sketch) },
    Row { code: FaultCode::DimensionMismatch, act: Act::Edit(dimension_mismatch) },
    Row { code: FaultCode::FigureFrame, act: Act::Edit(figure_frame) },
    Row { code: FaultCode::SplineTooShort, act: Act::Edit(spline_too_short) },
    Row { code: FaultCode::OffsetDimension, act: Act::Edit(offset_dimension) },
    Row { code: FaultCode::ContourLoop, act: Act::Edit(contour_loop) },
    Row { code: FaultCode::FreeContourBroken, act: Act::Edit(free_contour_broken) },
    Row { code: FaultCode::HolderNodes, act: Act::Edit(holder_nodes) },
    Row { code: FaultCode::TimelineOrder, act: Act::File(timeline_order) },
    Row { code: FaultCode::ReadsLater, act: Act::File(reads_later) },
    Row { code: FaultCode::ReadsLater, act: Act::File(reads_later_through_a_sketch) },
    Row { code: FaultCode::ReadsLater, act: Act::File(reads_round) },
    Row { code: FaultCode::BodyInAssembly, act: Act::Edit(body_in_assembly) },
    Row { code: FaultCode::QueryTooDeep, act: Act::Edit(query_too_deep) },
    Row { code: FaultCode::NotFinite, act: Act::Edit(not_finite) },
    Row { code: FaultCode::ParamNameTwice, act: Act::Edit(param_name_twice) },
    Row { code: FaultCode::LimitsCrossed, act: Act::Edit(limits_crossed) },
    Row { code: FaultCode::PaletteUnsound, act: Act::Edit(palette_unsound) },
    Row { code: FaultCode::RootCount, act: Act::File(root_count) },
    Row { code: FaultCode::RootNotAssembly, act: Act::BareFile(root_not_assembly) },
    Row { code: FaultCode::ParentLoop, act: Act::File(parent_loop) },
    Row { code: FaultCode::TreeTooDeep, act: Act::File(tree_too_deep) },
    Row { code: FaultCode::ParentNotAssembly, act: Act::File(parent_not_assembly) },
    Row { code: FaultCode::OfJointUse, act: Act::Edit(of_joint_use) },
    Row { code: FaultCode::JointSameConnector, act: Act::Edit(joint_same_connector) },
    Row { code: FaultCode::GroupTooFew, act: Act::Edit(group_too_few) },
    Row { code: FaultCode::WidthNotDistinct, act: Act::Edit(width_not_distinct) },
    Row { code: FaultCode::RelationSlotsSame, act: Act::Edit(relation_slots_same) },
    Row { code: FaultCode::RelationJoints, act: Act::Edit(relation_joints) },
    Row { code: FaultCode::PatternParent, act: Act::Edit(pattern_parent) },
    Row { code: FaultCode::PatternSource, act: Act::Edit(pattern_source) },
    Row { code: FaultCode::PatternCopies, act: Act::Edit(pattern_copies) },
    Row { code: FaultCode::PatternCount, act: Act::Edit(pattern_count) },
    Row { code: FaultCode::ExternalOwnSource, act: Act::Edit(external_own_source) },
];

/// Changes one sketch of the draft.
fn in_sketch(edit: &mut Edit<'_>, sketch: Id<SketchRec>, change: impl FnOnce(&mut SketchRec)) {
    change(edit.sketches().get_mut(sketch).expect("the sketch exists"));
}

fn param(name: &str) -> ParamRec {
    ParamRec { id: id(0), name: Ident::new(name).expect("a name"), value: lit(1.0), comment: String::new() }
}

fn id_mismatch(edit: &mut Edit<'_>, ids: &Ids) {
    let fresh = edit.new_id();
    edit.params().get_mut(ids.param).expect("the parameter exists").id = fresh;
}

fn id_twice(edit: &mut Edit<'_>, ids: &Ids) {
    let twin = ParamRec { id: id(ids.part_b.raw()), ..param("twin") };
    edit.params().insert(twin).expect("no parameter holds the id");
}

fn dangling(edit: &mut Edit<'_>, ids: &Ids) {
    let fresh = edit.new_id();
    edit.joints().get_mut(ids.joint).expect("the joint exists").first = fresh;
}

fn elsewhere_in_sketch(edit: &mut Edit<'_>, ids: &Ids) {
    let foreign = ids.second.lines[0];
    in_sketch(edit, ids.sketch.sketch, |s| {
        s.contours = s
            .contours
            .iter()
            .cloned()
            .map(|mut c| {
                c.boundary.push(foreign);
                c
            })
            .collect();
    });
}

fn dimension_mismatch(edit: &mut Edit<'_>, ids: &Ids) {
    let horizontal = ids.sketch.horizontal;
    in_sketch(edit, ids.sketch.sketch, |s| {
        s.constraints = s
            .constraints
            .iter()
            .cloned()
            .map(|mut c| {
                if c.id == horizontal {
                    c.dimension = Some(Dimension {
                        value: lit(3.0),
                        mode: DimMode::Driving,
                        label: DimLabel { stand: LabelStand::Default, along: LabelAlong::Default },
                        kept: None,
                    });
                }
                c
            })
            .collect();
    });
}

fn figure_frame(edit: &mut Edit<'_>, ids: &Ids) {
    let circle = ids.sketch.lines[1];
    in_sketch(edit, ids.sketch.sketch, |s| {
        s.figures = s
            .figures
            .iter()
            .cloned()
            .map(|mut f| {
                f.shape = FigureShape::Polygon(PolygonFrame {
                    circle,
                    on_circle: OnCircle::Corners,
                    sides: lit(3.0),
                    turn: None,
                });
                f
            })
            .collect();
    });
}

fn spline_too_short(edit: &mut Edit<'_>, ids: &Ids) {
    let node_point =
        SplineNode { point: ids.sketch.points[0], arrive: ArriveTangent::Automatic, leave: LeaveTangent::AsArrived };
    let spline = EntityRec {
        id: edit.new_id(),
        kind: EntityKind::Spline { nodes: vec![node_point], ends: SplineEnds::Open },
        usage: EntityUse::Construction,
    };
    in_sketch(edit, ids.sketch.sketch, |s| s.entities = s.entities.iter().cloned().chain([spline]).collect());
}

fn offset_dimension(edit: &mut Edit<'_>, ids: &Ids) {
    let offset = OffsetRec {
        id: edit.new_id(),
        source: ids.sketch.lines[0],
        dimension: Some(ids.sketch.horizontal),
        side: CurveSide::Left,
        copies: Vec::new(),
        cuts: Vec::new(),
    };
    in_sketch(edit, ids.sketch.sketch, |s| s.offsets = [offset].into_iter().collect());
}

fn contour_loop(edit: &mut Edit<'_>, ids: &Ids) {
    in_sketch(edit, ids.sketch.sketch, |s| {
        s.contours = s
            .contours
            .iter()
            .cloned()
            .map(|mut c| {
                c.parent = Some(c.id);
                c
            })
            .collect();
    });
}

/// Two lines of a free contour whose second starts 1 mm from where the first ends.
fn free_contour_broken(edit: &mut Edit<'_>, _ids: &Ids) {
    let line = |from: Point2, to: Point2| qymcad_curve2::Curve::Line(qymcad_curve2::Segment2 { from, to });
    let edges = vec![
        line(Point2 { x: 0.0, y: 0.0 }, Point2 { x: 10.0, y: 0.0 }),
        line(Point2 { x: 11.0, y: 0.0 }, Point2 { x: 11.0, y: 10.0 }),
    ];
    let id = edit.new_id();
    edit.free_contours().insert(FreeContourRec { id, edges }).expect("a fresh free contour id");
}

fn holder_nodes(edit: &mut Edit<'_>, _ids: &Ids) {
    let def = PlaneDef::Manual { origin: Point3::default(), normal: fixture::x_axis(), carried: Vec3::ZERO };
    let unheld = PlaneRec { id: edit.new_id(), name: Name::Given("unheld".to_owned()), def, turn: lit(0.0) };
    edit.planes().insert(unheld).expect("a fresh plane id");
}

fn timeline_order(file: &mut DocumentFile, ids: &Ids) {
    file.timeline.order.push(ids.prism);
}

/// An operation that reads the body of an operation standing after it, written so in the file: the order of building
/// broken. A sketch or a datum reading what stands after it is no fault - they stand out of the history.
fn reads_later(file: &mut DocumentFile, ids: &Ids) {
    let block = |combine| {
        FeatureKind::Primitive(PrimitiveFeature {
            shape: PrimitiveShape::Sphere { radius: lit(2.0) },
            placement: Placement::IDENTITY,
            combine,
        })
    };
    let mut ids_of_file = IdAlloc::past(file.next_id, None);
    let earlier: Id<Node> = ids_of_file.fresh();
    let later: Id<Node> = ids_of_file.fresh();
    file.next_id = ids_of_file.stored_next();
    let piece = BodyRef { node: later, slot: BodySlot::OWN };
    let made = |id, kind| Node {
        id,
        name: Name::Given("node".to_owned()),
        kind,
        part: ids.part_a,
        state: NodeState::Active,
        dropped: Vec::new(),
    };
    file.timeline.nodes.insert(earlier, made(earlier, block(Combine::Add(Target::Piece(piece)))));
    file.timeline.nodes.insert(later, made(later, block(Combine::NewBody)));
    file.timeline.order.extend([earlier, later]);
}

/// An operation that reads, through the sketch it extrudes, an operation standing after it, written so in the file: the
/// sketch of the prism seated on a face of a sphere put after the prism. The sketch stands out of the history, the
/// prism does not: it would read what is not built yet - the fault the judge of an edit refuses as well.
fn reads_later_through_a_sketch(file: &mut DocumentFile, ids: &Ids) {
    let mut ids_of_file = IdAlloc::past(file.next_id, None);
    let later: Id<Node> = ids_of_file.fresh();
    file.next_id = ids_of_file.stored_next();
    let sphere = FeatureKind::Primitive(PrimitiveFeature {
        shape: PrimitiveShape::Sphere { radius: lit(2.0) },
        placement: Placement::IDENTITY,
        combine: Combine::NewBody,
    });
    let node = Node {
        id: later,
        name: Name::Given("sphere".to_owned()),
        kind: sphere,
        part: ids.part_a,
        state: NodeState::Active,
        dropped: Vec::new(),
    };
    file.timeline.nodes.insert(later, node);
    file.timeline.order.push(later);
    let body = BodyRef { node: later, slot: BodySlot::OWN };
    let sketch = file.sketches.get_mut(&ids.sketch.sketch).expect("GUARD: the sketch of the prism");
    sketch.plane = SketchPlane::Face { body, face: picked(NameId::of_face(&cap_of(later))) };
}

/// A round, written so in the file: the sketch of the prism seated on the cap of the prism itself - the prism reads
/// the sketch, the sketch reads the prism, and no order builds either.
fn reads_round(file: &mut DocumentFile, ids: &Ids) {
    let body = BodyRef { node: ids.prism, slot: BodySlot::OWN };
    let sketch = file.sketches.get_mut(&ids.sketch.sketch).expect("GUARD: the sketch of the prism");
    sketch.plane = SketchPlane::Face { body, face: picked(NameId::of_face(&cap_of(ids.prism))) };
}

fn body_in_assembly(edit: &mut Edit<'_>, ids: &Ids) {
    let shape = PrimitiveShape::Sphere { radius: lit(2.0) };
    let kind = FeatureKind::Primitive(PrimitiveFeature {
        shape,
        placement: Placement::IDENTITY,
        combine: Combine::Add(Target::PartBody),
    });
    node(edit, ids.root, kind);
}

fn push_on(edit: &mut Edit<'_>, ids: &Ids, face: TopoRef) {
    let source = BodyRef { node: ids.prism, slot: BodySlot::OWN };
    node(edit, ids.part_a, FeatureKind::PushFace(PushFaceFeature { source, face, distance: lit(1.0) }));
}

/// A push of a face no landing named: found by the check of the name table, not by the document's.
pub(super) fn name_unknown(edit: &mut Edit<'_>, ids: &Ids) {
    push_on(edit, ids, picked(NameId::from_bits(42)));
}

fn query_too_deep(edit: &mut Edit<'_>, ids: &Ids) {
    let mut query = TopoQuery::Pick(Picked { name: ids.face, seen: None });
    for _ in 0..=MAX_QUERY_DEPTH {
        query = TopoQuery::Adjacent { faces: Box::new(query) };
    }
    push_on(edit, ids, TopoRef { query, expect: Cardinality::Any });
}

fn not_finite(edit: &mut Edit<'_>, ids: &Ids) {
    edit.params().get_mut(ids.param).expect("the parameter exists").value = lit(f64::NAN);
}

fn param_name_twice(edit: &mut Edit<'_>, _ids: &Ids) {
    let twin = ParamRec { id: edit.new_id(), ..param("w") };
    edit.params().insert(twin).expect("a fresh parameter id");
}

fn limits_crossed(edit: &mut Edit<'_>, ids: &Ids) {
    let mut joints = edit.joints();
    let joint = joints.get_mut(ids.joint).expect("the joint exists");
    joint.slots.first.limits = SlotLimits { min: Some(lit(10.0)), max: Some(lit(5.0)) };
}

fn palette_unsound(edit: &mut Edit<'_>, ids: &Ids) {
    let unsound: TriangleColours = ron::from_str("(palette:[],places:[3])").expect("colours as a file holds them");
    edit.colours().triangles.insert(ids.part_a, unsound);
}

fn component_record(id_raw: u64, kind: ComponentKind, parent: Option<Id<ComponentRec>>) -> ComponentRec {
    ComponentRec {
        id: id(id_raw),
        name: Name::Given("component".to_owned()),
        kind,
        parent,
        order: 0,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: Grounding::Free,
        context_hidden: HiddenInContext::default(),
    }
}

/// A number no record of the sound document holds.
const FREE: u64 = 900_000;

fn root_count(file: &mut DocumentFile, _ids: &Ids) {
    let second_root = component_record(FREE, ComponentKind::Assembly, None);
    file.components.items.insert(second_root.id, second_root);
}

fn root_not_assembly(file: &mut DocumentFile) {
    for component in file.components.items.values_mut() {
        component.kind = ComponentKind::Part;
    }
}

fn parent_loop(file: &mut DocumentFile, _ids: &Ids) {
    let first = component_record(FREE, ComponentKind::Assembly, Some(id(FREE + 1)));
    let second = component_record(FREE + 1, ComponentKind::Assembly, Some(id(FREE)));
    file.components.items.insert(first.id, first);
    file.components.items.insert(second.id, second);
}

/// A chain of assemblies one level deeper than a document holds, each inside the one before, under the root.
fn tree_too_deep(file: &mut DocumentFile, _ids: &Ids) {
    let root = file.components.root;
    let mut parent = root;
    for level in 0..qymcad_value::Limits::MAX_COMPONENT_DEPTH {
        let raw = FREE + u64::try_from(level).expect("a level");
        let link = component_record(raw, ComponentKind::Assembly, Some(parent));
        parent = link.id;
        file.components.items.insert(link.id, link);
    }
}

fn parent_not_assembly(file: &mut DocumentFile, ids: &Ids) {
    let inside_a_part = component_record(FREE, ComponentKind::Part, Some(ids.part_a));
    file.components.items.insert(inside_a_part.id, inside_a_part);
}

fn of_joint_use(edit: &mut Edit<'_>, ids: &Ids) {
    fixture::connector(edit, ids.part_a, ConnectorLife::OfJoint);
}

fn joint_same_connector(edit: &mut Edit<'_>, ids: &Ids) {
    let mut joints = edit.joints();
    let joint = joints.get_mut(ids.joint).expect("the joint exists");
    joint.second = joint.first;
}

fn group_too_few(edit: &mut Edit<'_>, ids: &Ids) {
    let mut mates = edit.mates();
    let mate = mates.get_mut(ids.mate).expect("the mate exists");
    mate.kind = MateKind::Group { members: vec![ids.part_a, ids.part_a] };
}

fn width_not_distinct(edit: &mut Edit<'_>, ids: &Ids) {
    let width = WidthMate { first_wall: ids.connector_a, second_wall: ids.connector_a, tab: ids.connector_b };
    let mate = MateRec { id: edit.new_id(), name: Name::Given("width".to_owned()), kind: MateKind::Width(width) };
    edit.mates().insert(mate).expect("a fresh mate id");
}

fn relation_slots_same(edit: &mut Edit<'_>, ids: &Ids) {
    let mut relations = edit.relations();
    let relation = relations.get_mut(ids.relation).expect("the relation exists");
    relation.second = relation.first;
}

fn relation_joints(edit: &mut Edit<'_>, ids: &Ids) {
    let mut relations = edit.relations();
    let relation = relations.get_mut(ids.relation).expect("the relation exists");
    relation.second = RelationSlot { joint: relation.first.joint, slot: JointSlot::Second };
}

fn pattern_parent(edit: &mut Edit<'_>, ids: &Ids) {
    edit.comp_patterns().get_mut(ids.pattern).expect("the pattern exists").parent = ids.part_b;
}

fn pattern_source(edit: &mut Edit<'_>, ids: &Ids) {
    edit.comp_patterns().get_mut(ids.pattern).expect("the pattern exists").source = ids.root;
}

fn pattern_copies(edit: &mut Edit<'_>, ids: &Ids) {
    edit.comp_patterns().get_mut(ids.pattern).expect("the pattern exists").copies = vec![ids.part_a];
}

fn pattern_count(edit: &mut Edit<'_>, ids: &Ids) {
    let mut comp_patterns = edit.comp_patterns();
    let pattern = comp_patterns.get_mut(ids.pattern).expect("the pattern exists");
    if let CompPatternLayout::Linear(rows) = &mut pattern.layout {
        rows.first.count = lit(3.0);
    }
}

fn external_own_source(edit: &mut Edit<'_>, ids: &Ids) {
    edit.external_refs().get_mut(ids.external).expect("the reference exists").consumer = ids.part_a;
}
