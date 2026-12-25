//! What the ported checks share besides the bench: lines drawn joined where their ends meet, a sketch and its freedom
//! read back, a node made and what the part holds after it, a face of a body found by where it faces.

use qymcad_doc::{
    AnyId, Combine, EntityKind, EntityRec, FeatureKind, Id, Node, Picked, SketchRec, TopoRef, ValueInput,
};
use qymcad_math::{Best, Point2, Vec2, Vec3};
use qymcad_ops::{
    CircleBy, CornerCut, CornerSet, CornerTool, FreedomAnswer, ItemTransform, LineBy, OpRequest, Shape, SketchFreedom,
    SketchOp, Spot, TransformItems, TrimAt, sketch_freedom,
};
use qymcad_rebuild::{BodyKey, Sheetness};
use qymcad_session::OpOutcome;

use crate::bench::{Bench, Block, Tolerance, Want, curves};

/// How near two places of a sketch stand to be one place: the released checks read a corner within 1e-6 mm.
pub(crate) const SAME: f64 = 1e-6;

/// How far a volume may stand off the exact one: 1 %, as the released matrix allowed. The volume read is the
/// mesh's, and the mesh of a cylinder r10 h20 holds 6261.9 of the exact 6283.2 mm^3, 0.34 % under it.
pub(crate) const WITHIN: Tolerance = Tolerance { share: 1e-2 };

/// One line of a drawing, from one end to the other.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Leg {
    pub(crate) from: Point2,
    pub(crate) to: Point2,
}

pub(crate) use crate::bench::point_at;

/// The line `leg`, its ends points of its own.
pub(crate) fn line(leg: Leg) -> Shape {
    Shape::Line(LineBy { from: Spot::At(leg.from), to: Spot::At(leg.to) })
}

/// The circle about `centre` of `radius`.
pub(crate) fn circle(centre: Point2, radius: f64) -> Shape {
    Shape::Circle(CircleBy::Centre { centre: Spot::At(centre), rim: Point2 { x: centre.x + radius, y: centre.y } })
}

/// Draws every leg as a line of `sketch`, an end standing where an end drawn before stands taking that point, as the
/// released drawing welded the ends that met into one; answers the lines in the order drawn.
pub(crate) fn lines(bench: &mut Bench, sketch: Id<SketchRec>, legs: &[Leg]) -> Vec<Id<EntityRec>> {
    let mut drawn = Vec::new();
    for leg in legs {
        let now = bench.sketch_held(sketch);
        let spot = |at: Point2| point_at(&now, at).map_or(Spot::At(at), Spot::On);
        let made = bench.draw(sketch, Shape::Line(LineBy { from: spot(leg.from), to: spot(leg.to) }));
        drawn.extend(curves(&made));
    }
    drawn
}

pub(crate) use crate::bench::ends;

/// How many lines and arcs a sketch holds.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Kinds {
    pub(crate) lines: usize,
    pub(crate) arcs: usize,
}

/// The lines and the arcs of `sketch` counted.
pub(crate) fn kinds(sketch: &SketchRec) -> Kinds {
    let mut out = Kinds::default();
    for entity in sketch.entities.iter() {
        match entity.kind {
            EntityKind::Line(_) => out.lines += 1,
            EntityKind::Arc(_) => out.arcs += 1,
            EntityKind::Circle { .. } | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => {}
        }
    }
    out
}

/// The freedom `sketch` leaves, as the line of the degrees of freedom reads it.
pub(crate) fn freedom(bench: &Bench, sketch: Id<SketchRec>) -> SketchFreedom {
    let read = bench.session.read();
    let rec = read.doc().sketch(sketch).cloned().expect("the sketch");
    match sketch_freedom(&rec, &read.head().evaluation, &read.trials()) {
        FreedomAnswer::Counted(counted) => counted,
        FreedomAnswer::Uncounted => panic!("the freedom of {sketch:?} was not counted"),
    }
}

/// What the live solid bodies of the part hold: their number, their volume together, their faces together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Held {
    pub(crate) bodies: usize,
    pub(crate) volume: f64,
    pub(crate) faces: usize,
}

/// The keys of the live solid bodies of the bench's part: none a later node used up.
fn live_solids(bench: &Bench) -> Vec<BodyKey> {
    let read = bench.session.read();
    read.derived()
        .bodies()
        .iter()
        .filter(|(_, body)| body.owner == bench.part() && body.consumed_by.is_none() && body.sheet == Sheetness::Solid)
        .map(|(key, _)| *key)
        .collect()
}

/// What the live solid bodies of the bench's part hold now, their volume read off their meshes.
pub(crate) fn part_holds(bench: &Bench) -> Held {
    let read = bench.session.read();
    let mut out = Held { bodies: 0, volume: 0.0, faces: 0 };
    for key in live_solids(bench) {
        if let Some(body) = read.derived().body(key) {
            out.bodies += 1;
            out.volume += body.built.mesh().volume();
            out.faces += body.built.faces().len();
        }
    }
    out
}

/// The exact volume the live solid bodies of the bench's part hold together, asked of the kernel: what a chamfer of a
/// rim takes is a share of a cylinder the size of its mesh's shortfall (67 mm^3 against 21), so it is read off the
/// exact solids, not the meshes.
pub(crate) fn part_exact_volume(bench: &mut Bench) -> f64 {
    live_solids(bench).into_iter().map(|key| bench.exact_volume(key)).sum()
}

/// What a node asked came to.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Came {
    /// It was built; the part holds this after it.
    Built(Held),
    /// The door refused it, or the rebuild left it red: the refusal as written.
    Refused(String),
}

/// Makes a node of `spec` and answers what it came to: refused at the door, red after the rebuild, or built. The check
/// is asked first and its kernel trial let run, so a refusal the trial finds is the door's, as a person's Enter after
/// the preview meets it.
pub(crate) fn make(bench: &mut Bench, spec: FeatureKind) -> Came {
    let request = bench.create(spec);
    bench.tried(&request);
    let node = match bench.session.run(&request) {
        OpOutcome::Done { made, .. } => qymcad_doc::first_node(&made),
        OpOutcome::Refused(refusal) => return Came::Refused(format!("{refusal:?}")),
        other @ (OpOutcome::Unchanged | OpOutcome::Pending | OpOutcome::Busy) => {
            panic!("{request:?} made no step: {other:?}")
        }
    };
    bench.settle();
    let failed = {
        let read = bench.session.read();
        read.derived().report().failed.iter().find(|f| Some(f.node) == node).map(|f| format!("{:?}", f.refusal))
    };
    match failed {
        Some(refusal) => Came::Refused(refusal),
        None => Came::Built(part_holds(bench)),
    }
}

/// The node a made step holds; panics when the step made none.
pub(crate) fn made_node(bench: &mut Bench, spec: FeatureKind) -> Id<Node> {
    let request = bench.create(spec);
    qymcad_doc::first_node(&bench.run(&request)).expect("a node made")
}

/// The face of a live body of the bench's part facing `way` farthest along it (the top of a block for +Z), as a pick.
pub(crate) fn face_facing(bench: &Bench, way: Vec3) -> TopoRef {
    TopoRef::one(face_picked(bench, way))
}

/// The face [`face_facing`] takes, as one pick of a set.
pub(crate) fn face_picked(bench: &Bench, way: Vec3) -> Picked {
    let read = bench.session.read();
    let mut best = Best::most();
    for body in read.derived().bodies().values() {
        if body.owner != bench.part() || body.consumed_by.is_some() {
            continue;
        }
        for face in body.built.faces() {
            let Some(normal) = face.face.normal() else { continue };
            if normal.get().dot(way) < 1.0 - 1e-9 {
                continue;
            }
            best.offer(face.face.centroid().to_vec().dot(way), Picked { name: face.name, seen: None });
        }
    }
    best.found().expect("a face facing that way")
}

/// A block 20 x 20 x 20 standing on the table, its node.
pub(crate) fn cube(bench: &mut Bench) -> Id<Node> {
    bench.box_primitive(Block { size: Vec3 { x: 20.0, y: 20.0, z: 20.0 }, at: Vec3::ZERO, combine: Combine::NewBody })
}

/// Whether `came` is what a row wants: built holding `want` within the share, or refused when it wants none.
pub(crate) fn as_wanted(came: &Came, want: Option<f64>) -> bool {
    match want {
        Some(mm3) => matches!(came, Came::Built(held) if (Want { mm3, within: WITHIN }).met_by(held.volume)),
        None => matches!(came, Came::Refused(_)),
    }
}

/// The literal values of a place.
pub(crate) fn xyz(at: qymcad_math::Point3) -> qymcad_doc::XyzValues {
    use qymcad_doc::Value;
    qymcad_doc::XyzValues { x: Value::literal(at.x), y: Value::literal(at.y), z: Value::literal(at.z) }
}

/// The formula `text`, as a person types it into a field.
pub(crate) fn formula(text: &str) -> ValueInput {
    ValueInput::Formula(qymcad_value::Formula::parse(text).expect("a formula"))
}

/// How far the display mesh of a round body falls short of the round across it, mm: a size or a corner read off the
/// mesh, whose corners need not stand at 90 deg (9.972 measured across a cylinder R5, 54.986 for a grid reaching 55).
pub(crate) const ROUND_ON_MESH: f64 = 0.05;

pub(crate) use crate::bench::delete_items as delete;

/// A value written as the formula `text`.
pub(crate) fn written(text: &str) -> qymcad_doc::Value {
    qymcad_doc::Value::typed(formula(text))
}

/// `item` deleted as `cascade` says, and the rebuild settled.
pub(crate) fn deleted(bench: &mut Bench, item: AnyId, cascade: qymcad_ops::Cascade) {
    let request = bench
        .doc(|doc| qymcad_ops::delete_request(doc, &[qymcad_doc::ItemRef::Record(item)], cascade))
        .expect("a delete request");
    let _deleted = bench.run(&request);
    bench.settle();
}

/// Why the last rebuild refused `node`; `None` for a node it did not refuse.
pub(crate) fn refusal_of(bench: &Bench, node: Id<Node>) -> Option<qymcad_doc::Refusal> {
    bench.derived().report().failed.iter().find(|f| f.node == node).map(|f| f.refusal.clone())
}

/// Whether the rebuild left `node` red, as the timeline shows it: refused, or not built for what it reads. The report
/// names only the nodes of the last run, and a run with nothing to build names none.
pub(crate) fn red(bench: &Bench, node: Id<Node>) -> bool {
    matches!(
        bench.state(node),
        Some(qymcad_rebuild::NodeOutcome::Failed { .. } | qymcad_rebuild::NodeOutcome::Unbuilt { .. })
    )
}

/// A literal value.
pub(crate) fn lit(value: f64) -> ValueInput {
    ValueInput::Literal(value)
}

/// A row of `count` copies laid `step` apart: its spacing the length of the step, its angle the heading of the step
/// from the sketch's X axis.
pub(crate) fn row_by_step(count: f64, step: Vec2) -> qymcad_ops::PatternRowBy {
    qymcad_ops::PatternRowBy {
        count: lit(count),
        spacing: lit(step.length()),
        direction: qymcad_ops::RowDirectionBy {
            from: qymcad_doc::RowFrom::AxisX,
            angle: lit(step.heading().to_degrees()),
            way: qymcad_doc::RowWay::Along,
        },
    }
}

/// The areas of the closed contours of `sketch`, mm^2.
pub(crate) fn closed_areas(sketch: &SketchRec) -> Vec<f64> {
    sketch
        .contours
        .iter()
        .filter(|c| c.closure == qymcad_doc::ContourClosure::Closed)
        .filter_map(|c| sketch.contour_outline(c, qymcad_doc::LaidCurves::Nothing))
        .map(|outline| outline.signed_area().abs())
        .collect()
}

/// The prism of `profiles` by `extent`, meeting the part's body by `combine`.
pub(crate) fn prism(
    profiles: Vec<Id<qymcad_doc::ContourRec>>,
    extent: qymcad_doc::Extent,
    combine: Combine,
) -> FeatureKind {
    FeatureKind::Prism(qymcad_doc::PrismFeature { faces: Vec::new(), profiles, extent, combine })
}

/// The contours of `sketch`.
pub(crate) fn contours_of(bench: &Bench, sketch: Id<SketchRec>) -> Vec<Id<qymcad_doc::ContourRec>> {
    bench.sketch_held(sketch).contours.ids().collect()
}

/// The request moving, copying, turning or scaling the curves `entities` of `sketch` as `how` says.
pub(crate) fn transformed(sketch: Id<SketchRec>, entities: Vec<Id<EntityRec>>, how: ItemTransform) -> OpRequest {
    OpRequest::Sketch(SketchOp::Transform(TransformItems {
        sketch,
        entities,
        texts: Vec::new(),
        points: Vec::new(),
        how,
    }))
}

/// The frame of the first rectangle of `sketch`.
pub(crate) fn rect(sketch: &SketchRec) -> Option<qymcad_doc::RectFrame> {
    sketch.figures.iter().find_map(|f| match &f.shape {
        qymcad_doc::FigureShape::Rectangle(frame) => Some(*frame),
        qymcad_doc::FigureShape::Polygon(_) | qymcad_doc::FigureShape::Slot => None,
    })
}

/// The request to offset `entities` of `sketch` by `distance` to their left, tied to them.
pub(crate) fn offset_left(
    sketch: Id<SketchRec>,
    entities: Vec<Id<EntityRec>>,
    distance: f64,
) -> qymcad_ops::OffsetItems {
    qymcad_ops::OffsetItems {
        sketch,
        entities,
        distance: ValueInput::Literal(distance),
        side: qymcad_doc::CurveSide::Left,
        tie: qymcad_ops::OffsetTie::Tied,
    }
}

/// The request cutting `corners` of `sketch` with `tool`.
pub(crate) fn corner_cut(sketch: Id<SketchRec>, corners: CornerSet, tool: CornerTool) -> OpRequest {
    OpRequest::Sketch(SketchOp::Corner(CornerCut { sketch, corners, tool }))
}

/// The points of a ghost line, its curves laid as coarsely as any curve is.
pub(crate) fn points_of(line: &qymcad_ops::SheetLine) -> Vec<Point2> {
    match line {
        qymcad_ops::SheetLine::Through(points) => points.clone(),
        qymcad_ops::SheetLine::Along(curves) => {
            curves.iter().flat_map(|curve| curve.polyline(qymcad_math::tol::SAG_MAX)).collect()
        }
    }
}

/// The request trimming `entity` of `sketch` at the click `near`.
pub(crate) fn trim(sketch: Id<SketchRec>, entity: Id<EntityRec>, near: Point2) -> OpRequest {
    OpRequest::Sketch(SketchOp::Trim(TrimAt { sketch, entity, near }))
}

/// What is wrong with the ghost of a rounding of 5 and 3 at the corner (20, 0): the quarter of an ellipse of semi-axes
/// 5 and 3 about (15, 3), never a bevel. `None` for any other tool.
pub(crate) fn off_the_oval(tool: &CornerTool, ghost: Option<&qymcad_ops::SheetLine>) -> Option<String> {
    if !matches!(tool, CornerTool::FilletTwo { .. }) {
        return None;
    }
    let points = ghost.map(points_of).unwrap_or_default();
    let level = |p: &Point2| ((p.x - 15.0) / 5.0).hypot((p.y - 3.0) / 3.0) - 1.0;
    let off = points.iter().map(|p| level(p).abs()).fold(0.0, f64::max);
    (points.len() < 3 || off > 1e-3).then(|| format!("{} points up to {off:.4} off the ellipse", points.len()))
}

/// The constraint among the records `made`.
pub(crate) fn constraint_made(made: &[AnyId]) -> Id<qymcad_doc::ConstraintRec> {
    made.iter().find_map(|id| if let AnyId::Constraint(c) = id { Some(*c) } else { None }).expect("a constraint")
}
