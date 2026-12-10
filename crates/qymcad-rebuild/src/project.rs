//! Body geometry projected into a sketch, as derived data: the edges a projection takes, laid into the plane of its
//! sketch from the bodies this rebuild built. The one job owned here is "an edge of a body as a curve of a sketch":
//! a projection that follows its body ([`ProjectionFollow::Associative`]) has each of its driven curves laid again
//! from the edge it names ([`ProjectedCurve::edge`]), so the curve and every dimension on it follow the body; a
//! projection made where nothing was derived yet (no curves) is handed back with the curves its source gives now, for
//! the operation that writes them into the sketch once ([`crate::ToLay`]).
//!
//! An edge lies in the frame of its body's part; the plane of the sketch in the frame of the sketch's part. A body of
//! another component is carried across by the placements the pass reads, as a sketch on a face of another component
//! is. A circle or an arc whose axis stands along the normal of the plane lands as a circle or an arc; a line as a
//! line; any other edge as the spline through the points the kernel laid it as.

use core::f64::consts::TAU;
use std::collections::BTreeMap;

use qymcad_curve2::{Arc2, ArcRun, BSpline, Closure, Curve, Ends2, Segment2, SplineThrough, Sweep, Winding};
use qymcad_doc::{
    AnyId, ComponentRec, DocState, DocView, EntityRec, Id, NameId, Placements, ProjectionFollow, ProjectionSource,
    Refusal, RefusalPlace, SketchRec, Unplaced,
};
use qymcad_kernel_port::EdgeLine;
use qymcad_math::{Angle, Frame3, Placement, Point2, Point3, tol};
use qymcad_mesh::{EdgeShape, MeshEdge};
use qymcad_ops::ProjectedEdge;
use qymcad_phrase::key;

use crate::chain::Chain;
use crate::ctx::{Ctx, WitnessDesk, carried, what};
use crate::{BodyKey, Derived, RebuildRefusal, ToLay};

/// The projections of one sketch as this rebuild lays them.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Laid {
    /// The driven curves laid again, by curve.
    pub(crate) projected: BTreeMap<Id<EntityRec>, Curve>,
    /// The projections with edges no curve of theirs holds yet.
    pub(crate) to_lay: Vec<ToLay>,
}

/// Where the part of a body stands in the frame of the sketch's part, by `placements`; `None` when either cannot be
/// placed.
fn carry_of(view: DocView<'_>, between: Between, placements: &dyn Placements) -> Result<Placement, Unplaced> {
    let Between { from, into } = between;
    if from == into {
        return Ok(Placement::IDENTITY);
    }
    let world = |component: Id<ComponentRec>| qymcad_doc::component_world(&view, component, placements);
    Ok(world(from)?.then(world(into)?.inverse()))
}

/// The part of a body and the part of the sketch it is projected into.
#[derive(Clone, Copy)]
struct Between {
    from: Id<ComponentRec>,
    into: Id<ComponentRec>,
}

/// What a projection lays its edges onto: the plane of the sketch and the part it stands in.
pub(crate) struct Onto<'a> {
    /// The plane, in the frame of the sketch's part.
    pub(crate) frame: Frame3,
    /// The sketch's part.
    pub(crate) part: Id<ComponentRec>,
    /// The placements the pass reads.
    pub(crate) placements: &'a dyn Placements,
}

/// The edges a projection source takes on the bodies as built: the body they are of, their live names, and the names
/// the reading carried.
pub(crate) struct SourceEdges {
    pub(crate) body: BodyKey,
    pub(crate) names: Vec<NameId>,
    pub(crate) found: Vec<crate::Found>,
}

/// The edges of the outline of a face, and the live name of the face.
pub(crate) struct FaceEdges {
    pub(crate) edges: SourceEdges,
    pub(crate) face: NameId,
}

/// THE EDGES `source` TAKES on the bodies as built, by their live names: the edges picked, or every edge of the outline
/// of a face, its outer loop and its holes.
pub(crate) fn source_names(ctx: &Ctx<'_>, source: &ProjectionSource) -> Result<SourceEdges, Refusal> {
    match source {
        ProjectionSource::Edge { body, edge } => {
            let body = BodyKey::from(*body);
            let read = ctx.resolve(edge, body, what(key!("rebuild-what-projected-edges")))?;
            Ok(SourceEdges { body, found: carried(&read), names: read.names })
        }
        ProjectionSource::Face { body, face } => Ok(face_edges(ctx, *body, face)?.edges),
    }
}

/// THE EDGES OF THE OUTLINE OF `face` on `body` as built, its outer loop and its holes, by their live names: the edges
/// the kernel lists with the face on one of their sides now ([`qymcad_kernel_port::EdgeLine::faces`]). Read by the
/// faces an edge's name says it was made between, the edges of a strip of a face split by a piece added on it do not
/// all name the strip, and the strip has no closed outline.
pub(crate) fn face_edges(
    ctx: &Ctx<'_>,
    body: qymcad_doc::BodyRef,
    face: &qymcad_doc::TopoRef,
) -> Result<FaceEdges, Refusal> {
    let body = BodyKey::from(body);
    let one = ctx.resolve_one(face, body, what(key!("rebuild-what-projected-face")))?;
    let derived = ctx.body(body)?;
    let names = derived.edges_on(one.name).collect();
    Ok(FaceEdges { edges: SourceEdges { body, names, found: carried(&one.resolved) }, face: one.name })
}

/// THE EDGES `edges` LAID INTO THE PLANE `frame`, their points first carried by `carry`, each with its name; an edge
/// standing along the normal lands as no curve and is left out.
pub(crate) fn laid_edges(
    ctx: &Ctx<'_>,
    edges: &SourceEdges,
    frame: Frame3,
    carry: Placement,
) -> Result<Vec<ProjectedEdge>, Refusal> {
    let derived = ctx.body(edges.body)?;
    let mut out = Vec::new();
    for live in &edges.names {
        let Some(edge) = derived.built.edges().iter().find(|e| e.name == *live) else { continue };
        let Some(name) = ctx.names.edge_name(*live).copied() else { continue };
        let line = derived.lines.iter().find(|l| l.name == *live);
        if let Some(curve) = flat(edge, line, frame, carry) {
            out.push(ProjectedEdge { name, curve });
        }
    }
    Ok(out)
}

/// The edges `source` takes on the bodies as built, each laid into the plane of `onto` with its name.
pub(crate) fn source_edges(
    ctx: &Ctx<'_>,
    onto: &Onto<'_>,
    source: &ProjectionSource,
) -> Result<Vec<ProjectedEdge>, Refusal> {
    let edges = source_names(ctx, source)?;
    let from = ctx.view.node(edges.body.node).map_or(onto.part, |n| n.part);
    let between = Between { from, into: onto.part };
    // a part that stands nowhere the sketch's part does is refused in words, never carried as if it stood at its origin
    let carry = carry_of(ctx.view, between, onto.placements)
        .map_err(|why| RebuildRefusal::PartNotPlaced { part: from, why }.at(RefusalPlace::Whole))?;
    laid_edges(ctx, &edges, onto.frame, carry)
}

/// The projections of `sketch` laid onto `onto`: every driven curve of a projection that follows its body by the edge
/// it names, and every edge a projection takes that none of its curves holds. A projection whose source does not
/// resolve keeps its curves as they stand: the curves do not vanish with a face, and the reference says why.
pub(crate) fn lay_projections(ctx: &Ctx<'_>, sketch: &SketchRec, onto: &Onto<'_>) -> Laid {
    let mut laid = Laid::default();
    for projection in sketch.projections.iter() {
        let Ok(edges) = source_edges(ctx, onto, &projection.source) else { continue };
        if projection.follow == ProjectionFollow::Associative {
            for curve in &projection.curves {
                if let Some(edge) = edges.iter().find(|e| e.name == curve.edge) {
                    laid.projected.insert(curve.entity, edge.curve.clone());
                }
            }
        }
        let fresh: Vec<ProjectedEdge> = match projection.follow {
            ProjectionFollow::Associative => {
                edges.into_iter().filter(|e| !projection.curves.iter().any(|c| c.edge == e.name)).collect()
            }
            ProjectionFollow::Fixed if projection.curves.is_empty() => edges,
            ProjectionFollow::Fixed => Vec::new(),
        };
        if !fresh.is_empty() {
            laid.to_lay.push(ToLay { projection: projection.id, edges: fresh });
        }
    }
    laid
}

impl Derived {
    /// THE EDGES A PROJECTION TAKES of the bodies of this derived data, laid into the plane of `sketch` as its curves,
    /// each with the name of the edge it comes from: what an operation that projects body geometry into a sketch lays,
    /// and what the rebuild lays a projection again from. `None` when the sketch is not placed or the source does not
    /// resolve on the bodies as built.
    #[must_use]
    pub fn edges_in_sketch(
        &self,
        state: &DocState,
        sketch: Id<SketchRec>,
        source: &ProjectionSource,
    ) -> Option<Vec<ProjectedEdge>> {
        self.laid_in_sketch(state, sketch, source)?.ok()
    }

    /// WHY A PROJECTION CANNOT BE LAID into `sketch` from `source`: the edge or the face does not resolve on the
    /// bodies as built, or the part it is on stands nowhere the sketch's part does. `None` when it can, or when the
    /// sketch is not placed yet.
    #[must_use]
    pub fn projection_refusal(
        &self,
        state: &DocState,
        sketch: Id<SketchRec>,
        source: &ProjectionSource,
    ) -> Option<Refusal> {
        self.laid_in_sketch(state, sketch, source)?.err()
    }

    /// The edges a projection takes laid into `sketch`, or why they cannot be; `None` when the sketch is not placed.
    fn laid_in_sketch(
        &self,
        state: &DocState,
        sketch: Id<SketchRec>,
        source: &ProjectionSource,
    ) -> Option<Result<Vec<ProjectedEdge>, Refusal>> {
        let view = state.view();
        let frame = self.sketch(sketch)?.frame;
        let holder = qymcad_doc::node_holding(view, AnyId::Sketch(sketch))?;
        let part = holder.part;
        let chain = Chain::of(view);
        let names = self.names_shared();
        let imports = BTreeMap::new();
        let ctx = Ctx {
            view,
            evaluation: &state.evaluation,
            chain: &chain,
            bodies: self.bodies(),
            datums: self.datums(),
            sketches: self.sketches(),
            names: &names,
            imports: &imports,
            witnesses: WitnessDesk { before: self.witnesses(), seen: None },
            read: None,
            standing: self.standing(holder.id),
        };
        Some(source_edges(&ctx, &Onto { frame, part, placements: self.assembly() }, source))
    }
}

/// An edge laid into the plane `frame`, its points first carried by `carry`; `None` for an edge that lands as no curve
/// (one standing along the normal of the plane).
fn flat(edge: &MeshEdge<NameId>, line: Option<&EdgeLine>, frame: Frame3, carry: Placement) -> Option<Curve> {
    let on = |p: Point3| frame.project(carry.point(p));
    if let EdgeShape::Circular(circle) = edge.shape {
        let axis = carry.rotation.apply_unit(circle.axis);
        if (axis.get().dot(frame.normal().get()).abs() - 1.0).abs() <= tol::SAME_WAY {
            let centre = on(circle.centre);
            let radius = circle.radius.mm;
            if edge.start.distance(edge.end) <= tol::WELD.mm {
                return Some(Curve::Round(Arc2 { centre, radius, start: Angle::ZERO, sweep: Sweep::Whole }));
            }
            let run = ArcRun { from: (on(edge.start) - centre).heading(), to: (on(edge.end) - centre).heading() };
            let start = run.from.to_radians();
            let ccw = (run.to.to_radians() - start).rem_euclid(TAU);
            let middle = ((on(edge.middle) - centre).heading().to_radians() - start).rem_euclid(TAU);
            // the arc runs the way that passes its middle
            let winding = if middle <= ccw { Winding::CounterClockwise } else { Winding::Clockwise };
            // the one arc from its ends, at the radius of its circle; an edge it cannot make one of is drawn as its line
            let ends = Ends2 { start: on(edge.start), end: on(edge.end) };
            if let Some(arc) = Arc2::from_ends(centre, ends, winding) {
                return Some(Curve::Round(Arc2 { radius, ..arc }));
            }
        }
    }
    let mut points: Vec<Point2> = match line {
        Some(line) if line.points.len() >= 2 => line.points.iter().map(|p| on(*p)).collect(),
        Some(_) | None => vec![on(edge.start), on(edge.middle), on(edge.end)],
    };
    points.dedup_by(|a, b| a.distance(*b) <= tol::WELD.mm);
    let (Some(first), Some(last)) = (points.first().copied(), points.last().copied()) else { return None };
    let chord = last - first;
    let straight = chord.length() > tol::WELD.mm
        && points.iter().all(|p| {
            let off = *p - first;
            (off.x * chord.y - off.y * chord.x).abs() / chord.length() <= tol::WELD.mm
        });
    if straight {
        return Some(Curve::Line(Segment2 { from: first, to: last }));
    }
    let closure = if points.len() > 2 && first.distance(last) <= tol::WELD.mm {
        points.pop();
        Closure::Closed
    } else {
        Closure::Open
    };
    if points.len() < 2 {
        return None;
    }
    thinned(&points, closure).map(Curve::Spline)
}

/// How many nodes the spline of a curved edge is first laid through, doubled until it runs within the sag of the
/// mesh: few enough that a gentle curve stays light, enough that the first try is a spline of a few spans.
const NODES_FIRST: usize = 8;
/// The most nodes the spline of a curved edge is laid through: each node is a point of the sketch the solver holds.
/// Measured: a circle 20 across projected onto a plane tilted 30 deg, laid through every point of its mesh, put more
/// than 70 points into the sketch; through at most 64 nodes it runs within the sag of the mesh.
const NODES_MOST: usize = 64;

/// THE SPLINE OF A CURVED EDGE THROUGH A FEW OF ITS POINTS: through `NODES_FIRST` points picked evenly along it, then
/// twice as many, until every point of the edge stands within the sag of the mesh (`tol::SAG_MAX`) of the spline, or
/// `NODES_MOST` are taken, or every point is. The ends of an open edge are always nodes. Reported behaviour: faces and
/// edges projected from a 3D pick hung the program, a curve projected as a heap of points.
fn thinned(points: &[Point2], closure: Closure) -> Option<BSpline> {
    let mut count = NODES_FIRST.min(points.len());
    loop {
        let nodes = evenly(points, count, closure);
        let spline = BSpline::through(&SplineThrough { handles: vec![None; nodes.len()], nodes, closure }).ok()?;
        let laid = Curve::Spline(spline.clone());
        let within = points.iter().all(|p| laid.nearest(*p).point.distance(*p) <= tol::SAG_MAX.mm);
        if within || count >= points.len() || count >= NODES_MOST {
            return Some(spline);
        }
        count = (count * 2).min(points.len()).min(NODES_MOST);
    }
}

/// `count` of `points` picked evenly by their order: an open run keeps its first and its last.
fn evenly(points: &[Point2], count: usize, closure: Closure) -> Vec<Point2> {
    let n = points.len();
    if count >= n {
        return points.to_vec();
    }
    let gaps = match closure {
        Closure::Open => count.saturating_sub(1).max(1),
        Closure::Closed => count,
    };
    (0..count).filter_map(|k| points.get((k * (n - 1) / gaps).min(n - 1)).copied()).collect()
}
