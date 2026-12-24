//! The things a bench makes and reads back for the doors: a cube, points and curves of a sketch, datum planes, the
//! samples folder, an import, the row of a feature and a rounding.

use super::*;

/// Whether a box of `size` is a cube of `edge_length`, within a millionth of a millimetre.
pub(crate) fn cube_of(size: Vec3, edge_length: f64) -> bool {
    [size.x, size.y, size.z].iter().all(|edge| (edge - edge_length).abs() < 1e-6)
}

/// The points among records made, in the order made.
pub(crate) fn points(made: &[AnyId]) -> Vec<Id<SketchPointRec>> {
    made.iter().filter_map(|id| if let AnyId::SketchPoint(p) = id { Some(*p) } else { None }).collect()
}

/// The step of the `k`-th doubling of a grid of cells `pitch` apart, all the sketch copied each time: across for an
/// even `k`, up for an odd one.
pub(crate) fn doubling(k: u32, pitch: f64) -> Vec2 {
    let far = pitch * f64::from(1_u32 << (k / 2));
    if k.is_multiple_of(2) { Vec2 { x: far, y: 0.0 } } else { Vec2 { x: 0.0, y: far } }
}

/// The curves among records made, in the order made.
pub(crate) fn curves(made: &[AnyId]) -> Vec<Id<qymcad_doc::EntityRec>> {
    made.iter().filter_map(|id| if let AnyId::Entity(e) = id { Some(*e) } else { None }).collect()
}

/// Where a point of a sketch stands.
pub(crate) fn at(bench: &Bench, sketch: Id<SketchRec>, point: Id<SketchPointRec>) -> Point2 {
    bench.doc(|doc| doc.sketch(sketch).and_then(|s| s.points.get(point)).map(|p| p.at).expect("the point is there"))
}

/// The point of `sketch` standing at `at` within 1e-6 mm, the points of its frame left out: a corner of what was drawn,
/// not the origin standing under it.
pub(crate) fn point_at(sketch: &SketchRec, at: Point2) -> Option<Id<SketchPointRec>> {
    sketch.points.iter().find(|p| !sketch.frame.holds(p.id) && p.at.distance(at) < 1e-6).map(|p| p.id)
}

/// A kind of curve of a sketch, as a probe asks for its curves.
#[derive(Clone, Copy, Debug)]
pub(crate) enum CurveKind {
    /// Lines.
    Line,
    /// Circles.
    Circle,
}

/// The geometry curves of `sketch` of the kind `kind`, construction aids left out, in the order the sketch holds them.
pub(crate) fn curves_of(sketch: &SketchRec, kind: CurveKind) -> Vec<Id<qymcad_doc::EntityRec>> {
    sketch
        .entities
        .iter()
        .filter(|e| e.usage == EntityUse::Geometry)
        .filter(|e| match kind {
            CurveKind::Line => matches!(e.kind, qymcad_doc::EntityKind::Line(_)),
            CurveKind::Circle => matches!(e.kind, qymcad_doc::EntityKind::Circle { .. }),
        })
        .map(|e| e.id)
        .collect()
}

/// A rounding R0.5 of `picks` on the body of `source`, the picked edges alone.
pub(crate) fn rounding_of(source: Id<Node>, picks: Vec<Picked>) -> FeatureKind {
    FeatureKind::Fillet(qymcad_doc::FilletFeature {
        legs: qymcad_doc::FilletLegs::Equal,
        counted_from: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        source: Bench::body_ref(source),
        edges: TopoRef::picks(picks),
        radius: Value::literal(0.5),
        at_vertices: Vec::new(),
        edge_radii: Vec::new(),
        along: Vec::new(),
        transition: qymcad_doc::FilletTransition::Smooth,
        reach: qymcad_doc::EdgeReach::TangentChain,
        corner: qymcad_doc::FilletCorner::Ball,
        by: qymcad_doc::FilletBy::Radius,
        section: qymcad_doc::FilletSection::Circular,
        tangency: Value::literal(1.0),
        overflow: qymcad_doc::BlendOverflow::KeepEdge,
    })
}

/// The request to delete `items` of `sketch`, as the delete of the sketch does it.
pub(crate) fn delete_items(sketch: Id<SketchRec>, items: qymcad_ops::SketchItems) -> OpRequest {
    OpRequest::Sketch(SketchOp::DeleteItems(qymcad_ops::DeleteItems { sketch, items }))
}

/// The ends of `line` of `sketch`; a curve that is no line fails the probe.
pub(crate) fn ends(sketch: &SketchRec, line: Id<qymcad_doc::EntityRec>) -> qymcad_doc::LinePoints {
    match sketch.entities.get(line).map(|e| &e.kind) {
        Some(qymcad_doc::EntityKind::Line(ends)) => *ends,
        other => panic!("{line:?} is no line: {other:?}"),
    }
}

/// The request of a datum of `shape` in the part of `bench`, at the bar.
pub(crate) fn datum(bench: &Bench, shape: DatumShape) -> OpRequest {
    datum_in(bench.part(), shape)
}

/// A request for a datum of `shape` in `part`, worked in or not: an edit made from the root names its part.
pub(crate) fn datum_in(part: Id<ComponentRec>, shape: DatumShape) -> OpRequest {
    OpRequest::Feature(FeatureOp::NewDatum(Box::new(NewDatum { shape, part, place: NodePlace::AtBar })))
}

/// A plane offset `offset` from `from`, square to it.
pub(crate) fn plane_from(from: OffsetBase, offset: f64) -> DatumShape {
    DatumShape::Plane(PlaneShape {
        def: PlaneDef::Offset(Box::new(PlaneOffset {
            from,
            offset: Value::literal(offset),
            shift: qymcad_doc::PlaneShift::default(),
            tilt: PlaneTilt { about_x: Value::literal(0.0), about_y: Value::literal(0.0) },
            body: qymcad_doc::DatumBody::OfPart,
        })),
        turn: Value::literal(0.0),
    })
}

/// The datum plane among the records a step made.
pub(crate) fn plane_made(made: &[AnyId]) -> Option<Id<PlaneRec>> {
    made.iter().find_map(|id| if let AnyId::Plane(p) = id { Some(*p) } else { None })
}

/// The request that brings `from` in, the names of the components here left unsaid: a probe holds no words.
pub(crate) fn import_of(from: qymcad_session::ImportFrom) -> FileRequest {
    FileRequest::Import(qymcad_session::ImportRequest { from, names: qymcad_session::ShownNames::default() })
}

/// A linear pattern repeating `feature` in `copies` 8 apart along X, laid on the body `source`.
pub(crate) fn row_of(feature: Id<Node>, source: BodyRef, copies: f64) -> FeatureKind {
    let along = |count: f64, x: f64| qymcad_doc::ArrayRow {
        count: Value::literal(count),
        step: qymcad_doc::RowStep::Vector(qymcad_doc::XyzValues {
            x: Value::literal(x),
            y: Value::literal(0.0),
            z: Value::literal(0.0),
        }),
    };
    FeatureKind::LinearArray(qymcad_doc::LinearArrayFeature {
        keeps: qymcad_doc::ArrayKeeps::United,
        features: vec![feature],
        source,
        first: along(copies, 8.0),
        second: along(1.0, 0.0),
        third: along(1.0, 0.0),
    })
}

/// The place in the timeline of the node `record` is, or of the node holding it (a sketch, a datum).
pub(crate) fn order_place(bench: &Bench, record: AnyId) -> usize {
    bench.doc(|doc| {
        let node = if let AnyId::Node(node) = record {
            node
        } else {
            qymcad_doc::node_holding(doc, record).expect("its node").id
        };
        doc.timeline().position(node).expect("in the timeline")
    })
}
