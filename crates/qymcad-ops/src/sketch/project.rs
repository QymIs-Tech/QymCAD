//! Body geometry projected into a sketch: a projection record per edge reference or face outline, its curves laid from
//! the edges the derived data puts into the sketch's plane ([`crate::DerivedFacts::edges_in_sketch`]), each curve with
//! the name of its edge so a rebuild lays it again under the same id; released (its curves stay as plain geometry and
//! stop following the body) or removed with its curves.
//!
//! The curves of one projection share their ends where two edges meet (within `tol::SAME_POINT`, the place a body's
//! edges share a vertex), so the outline of a face closes and bounds a region. A centre is never shared: every round
//! curve owns its centre, which carries its radius in the solve. A projection that follows its body
//! ([`ProjectionFollow::Associative`]) keeps its points driven; a fixed one ([`ProjectionFollow::Fixed`]) is laid once
//! as plain geometry.
//!
//! Where nothing is derived yet the record is made with no curves. The rebuild that builds its body then finds edges no
//! curve holds, and the session runs [`crate::SketchOp::LayProjections`] once: every edge of a source that follows its
//! body and that no curve of it names, and every edge of a fixed projection still empty, is laid then, its ends shared
//! with the curves the projection holds already where their edges stand now (the curves the rebuild laid again, not
//! the stored points, which stay where the last edit left them). Two held curves whose shared end came apart (a face
//! that gained an edge between them) share it no more: the later one gets its own point there. A curve whose edge is of
//! another kind now (a circle seen as an ellipse, a line bent into a spline) is laid again under its id as that kind,
//! and the ties on it are carried onto it or removed ([`super::recast`]). Once laid, the same request is refused
//! (nothing is left to lay), so no edge is laid twice.

use std::collections::BTreeMap;

use qymcad_curve2::Curve;
use qymcad_doc::{
    AnyId, BodyRef, BodySlot, DocView, Edit, EntityKind, EntityRec, EntityUse, Id, IdMap, IdMove, ProjectedCurve,
    ProjectionFollow, ProjectionRec, ProjectionSource, Record, Refusal, SketchPointRec, SketchRec, StoreEdit, TopoRef,
};
use qymcad_math::{Point2, tol};

use super::geometry::ends_of;
use super::lay::{Anchors, lay};
use super::recast::{Turned, carry_ties, left_alone, recast};
use super::refusals;
use super::relaid::{of_another_kind, places, relaid};
use super::work::Work;
use crate::feature::{PastReads, past_its_reads};
use crate::remove::{deletion, remove_all};
use crate::{
    Applied, Cascade, DerivedFacts, EdgeRef, FaceRef, LayProjections, ProjSource, ProjectInto, ProjectedEdge,
    ProjectionAt,
};

/// One record a projection request makes: what it stores and what the derived data is asked for.
struct Asked {
    /// The source as the record stores it.
    record: ProjectionSource,
    /// The source as the derived data is asked about it.
    source: ProjSource,
}

/// The records a request makes: one per edge reference, or one for a face outline.
fn asked(source: &ProjSource) -> Vec<Asked> {
    match source {
        ProjSource::Edges(edges) => edges
            .iter()
            .map(|edge| Asked {
                record: ProjectionSource::Edge { body: edge.body, edge: edge.edges.clone() },
                source: ProjSource::Edges(vec![EdgeRef { body: edge.body, edges: edge.edges.clone() }]),
            })
            .collect(),
        ProjSource::FaceOutline(FaceRef { body, face }) => vec![Asked {
            record: ProjectionSource::Face { body: *body, face: face.clone() },
            source: ProjSource::FaceOutline(FaceRef { body: *body, face: face.clone() }),
        }],
    }
}

/// THE BODY A PROJECTION INTO `sketch` READS ITS EDGES ON: the body clicked, unless that body is built on the sketch
/// itself (an extrusion of it, a fillet of that extrusion). A sketch is out of the history, so the elements are read
/// then where they were made - the latest node of the part that made a face of the elements `names` name
/// ([`qymcad_doc::nodes_of_name`]), standing no later than the node clicked and not built on the sketch. Reported
/// behaviour: an edge of a body a fillet rounded after the sketch's own extrusion could not be projected into the
/// sketch ("the sketch cannot read what is built from itself"), and was taken once the bar was rolled back above the
/// fillet. `clicked` when no such maker is known: what is truly built from the sketch is still refused.
fn read_where_made(view: DocView<'_>, facts: &dyn DerivedFacts, sketch: Id<SketchRec>, picked: AskedOn<'_>) -> BodyRef {
    let AskedOn { clicked, names } = picked;
    let built = crate::built_on(view, &[AnyId::Sketch(sketch)]);
    if !built.contains(&AnyId::Node(clicked.node)) {
        return clicked;
    }
    let timeline = view.timeline();
    let Some(part) = timeline.node(clicked.node).map(|node| node.part) else { return clicked };
    let Some(until) = timeline.position(clicked.node) else { return clicked };
    let maker = names
        .query
        .picked()
        .iter()
        .flat_map(|pick| qymcad_doc::nodes_of_name(facts.names(), pick.name))
        .filter(|node| !built.contains(&AnyId::Node(*node)))
        .filter(|node| timeline.node(*node).is_some_and(|held| held.part == part))
        .filter_map(|node| timeline.position(node).filter(|at| *at <= until).map(|at| PlacedNode { node, at }))
        .max_by_key(|placed| placed.at);
    maker.map_or(clicked, |placed| BodyRef { node: placed.node, slot: BodySlot::OWN })
}

/// The body a projection was asked on, and the elements on it.
#[derive(Clone, Copy)]
struct AskedOn<'a> {
    clicked: BodyRef,
    names: &'a TopoRef,
}

/// A node and its place in the order of building.
#[derive(Clone, Copy)]
struct PlacedNode {
    node: Id<qymcad_doc::Node>,
    at: usize,
}

/// The records the request `op` makes, each reading its edges on a body not built on its sketch
/// ([`read_where_made`]).
fn asked_where_made(view: DocView<'_>, facts: &dyn DerivedFacts, op: &ProjectInto) -> Vec<Asked> {
    let read = |clicked: BodyRef, names: &TopoRef| read_where_made(view, facts, op.sketch, AskedOn { clicked, names });
    let source = match &op.source {
        ProjSource::Edges(edges) => ProjSource::Edges(
            edges
                .iter()
                .map(|edge| EdgeRef { body: read(edge.body, &edge.edges), edges: edge.edges.clone() })
                .collect(),
        ),
        ProjSource::FaceOutline(FaceRef { body, face }) => {
            ProjSource::FaceOutline(FaceRef { body: read(*body, face), face: face.clone() })
        }
    };
    asked(&source)
}

/// Makes the projections of body geometry into a sketch, their curves laid from the edges `facts` puts into it.
pub(super) fn project(edit: &mut Edit<'_>, op: &ProjectInto, facts: &dyn DerivedFacts) -> Result<Applied, Refusal> {
    let wanted = asked_where_made(edit.view().as_view(), facts, op);
    let mut work = Work::open(edit, op.sketch)?;
    for one in wanted {
        // a source the rebuild cannot lay is refused in its words: a part placed nowhere, an edge that does not
        // resolve - never laid as an empty projection said nothing of
        if let Some(refusal) = facts.projection_refusal(op.sketch, &one.source) {
            return Err(refusal);
        }
        let edges = facts.edges_in_sketch(op.sketch, &one.source).unwrap_or_default();
        let laid = lay_edges(&mut work, &edges, Vec::new(), op.usage)?;
        let id = work.edit.new_id();
        StoreEdit::over(&mut work.sketch.projections).insert(ProjectionRec {
            id,
            source: one.record,
            follow: op.follow,
            points: laid.points,
            curves: laid.curves,
            usage: op.usage,
        })?;
        work.made(AnyId::Projection(id));
    }
    let applied = work.close()?;
    let cycle = refusals::seat_built_on_it(op.sketch);
    past_its_reads(edit, PastReads { held: AnyId::Sketch(op.sketch), facts, cycle })?;
    Ok(applied)
}

/// What the edges of one projection were laid as.
#[derive(Default)]
struct Laid {
    /// Every point the curves stand on, each once.
    points: Vec<Id<SketchPointRec>>,
    /// The curves, each with the edge it came from.
    curves: Vec<ProjectedCurve>,
}

/// An end of a curve of a projection, where its edge stands now: the point, and its place read from the curve as the
/// rebuild laid it again, or from the stored point where nothing was laid again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct HeldEnd {
    /// The point.
    pub(super) point: Id<SketchPointRec>,
    /// Where it stands now.
    pub(super) at: Point2,
}

/// Adds the ends of a curve laid as `kind` to `ends`, each point once.
pub(super) fn hold_ends(work: &Work<'_, '_>, kind: &EntityKind, ends: &mut Vec<HeldEnd>) {
    let Some(made) = ends_of(kind) else { return };
    for point in [made.start, made.end] {
        if !ends.iter().any(|e| e.point == point)
            && let Some(at) = work.at(point)
        {
            ends.push(HeldEnd { point, at });
        }
    }
}

/// Lays the edges as curves of the sketch of `usage`, touching edges sharing their end points with each other and with
/// `ends` (the ends of the curves the projection holds already, where their edges stand now); an edge of no length is
/// no curve.
fn lay_edges(
    work: &mut Work<'_, '_>,
    edges: &[ProjectedEdge],
    mut ends: Vec<HeldEnd>,
    usage: EntityUse,
) -> Result<Laid, Refusal> {
    let mut laid = Laid::default();
    for edge in edges.iter().filter(|e| has_length(e)) {
        let anchors = match edge.curve.ends() {
            Some(at) => Anchors { start: shared(&ends, at.start), end: shared(&ends, at.end) },
            None => Anchors::default(),
        };
        let entity = lay(work, &edge.curve, anchors, usage)?;
        if let Some(kind) = work.sketch.entities.get(entity).map(|e| e.kind.clone()) {
            hold_ends(work, &kind, &mut ends);
            for point in kind.points() {
                if !laid.points.contains(&point) {
                    laid.points.push(point);
                }
            }
        }
        laid.curves.push(ProjectedCurve { entity, edge: edge.name });
    }
    Ok(laid)
}

/// Whether an edge lays as a curve: one of no length lays as none.
fn has_length(edge: &ProjectedEdge) -> bool {
    edge.curve.length() > tol::SAME_POINT.mm
}

/// The source of a stored projection as the derived data is asked about it.
fn source_of(record: &ProjectionSource) -> ProjSource {
    match record {
        ProjectionSource::Edge { body, edge } => ProjSource::Edges(vec![EdgeRef { body: *body, edges: edge.clone() }]),
        ProjectionSource::Face { body, face } => ProjSource::FaceOutline(FaceRef { body: *body, face: face.clone() }),
    }
}

/// The edges of one projection no curve of it holds yet.
struct Fresh {
    /// The projection.
    projection: Id<ProjectionRec>,
    /// Its edges to lay, each of some length.
    edges: Vec<ProjectedEdge>,
}

/// The edges of `edges` a projection has no curve for: for one that follows its body, every edge no curve of it names
/// (a face that gained edges since); for a fixed one, every edge while it holds no curve (it was made where nothing
/// was derived), and none once it holds some (a fixed projection does not follow its body).
fn fresh_of(projection: &ProjectionRec, edges: Vec<ProjectedEdge>) -> Vec<ProjectedEdge> {
    let laid = |edge: &ProjectedEdge| match projection.follow {
        ProjectionFollow::Associative => projection.curves.iter().any(|c| c.edge == edge.name),
        ProjectionFollow::Fixed => !projection.curves.is_empty(),
    };
    edges.into_iter().filter(|e| has_length(e) && !laid(e)).collect()
}

/// Every projection of `sketch` with edges `facts` gives that no curve of it holds.
fn to_lay(sketch: &SketchRec, facts: &dyn DerivedFacts) -> Vec<Fresh> {
    sketch
        .projections
        .iter()
        .filter_map(|p| {
            let edges = fresh_of(p, facts.edges_in_sketch(sketch.id, &source_of(&p.source))?);
            (!edges.is_empty()).then_some(Fresh { projection: p.id, edges })
        })
        .collect()
}

/// The refusal of a lay of the projections of a sketch where there is nothing to lay: every edge the derived data
/// gives is held by a curve already, and every curve stands where its body lays it now, or nothing is built for them.
/// `None` when there is something to lay - an edge new, a curve its rebuilt body moved, resized or bent, which is
/// written back ([`super::relaid::write_back`]), or one whose edge is of another kind now, which is laid again
/// ([`super::recast`]) - or the sketch is not there (the check of the records refuses that).
pub(super) fn nothing_to_lay(view: DocView<'_>, lay: LayProjections, facts: &dyn DerivedFacts) -> Option<Refusal> {
    let sketch = view.sketch(lay.sketch)?;
    let still = to_lay(sketch, facts).is_empty() && !super::relaid::relaid_moved(sketch, facts);
    still.then(|| refusals::nothing_to_lay(lay.sketch))
}

/// Lays the projections of a sketch as `facts` lay them now: a curve whose edge is of another kind is laid again under
/// its id, the edges no curve holds are laid as new curves sharing their ends with the curves the projection held, and
/// every other curve is written where its edge stands. The ties on a curve laid as another kind are carried onto it;
/// those it gives no meaning go, with the points nothing stands on any more.
pub(super) fn lay_projections(
    edit: &mut Edit<'_>,
    lay: LayProjections,
    facts: &dyn DerivedFacts,
) -> Result<Applied, Refusal> {
    let mut work = Work::open(edit, lay.sketch)?;
    let now = relaid(&work.sketch, facts);
    let turned = of_another_kind(&work.sketch, &now);
    let mut fresh = to_lay(&work.sketch, facts);
    let projections: Vec<ProjectionRec> = work.sketch.projections.iter().cloned().collect();
    let mut recasts = Vec::new();
    for held in projections {
        let new = fresh.iter().position(|one| one.projection == held.id);
        let edges = new.map(|at| fresh.swap_remove(at).edges).unwrap_or_default();
        let turning: Vec<Id<EntityRec>> =
            held.curves.iter().map(|curve| curve.entity).filter(|entity| turned.contains(entity)).collect();
        if edges.is_empty() && turning.is_empty() {
            continue;
        }
        let mut ends = held_ends(&mut work, &held, &now)?;
        for entity in turning {
            if let Some(curve) = now.get(&entity) {
                recasts.extend(recast(&mut work, Turned { entity, curve }, &mut ends)?);
            }
        }
        let usage = usage_of(&work.sketch, &held);
        let laid = lay_edges(&mut work, &edges, ends, usage)?;
        let mut curves = held.curves;
        curves.extend(laid.curves);
        let points = points_under(&work.sketch, &curves);
        if let Some(record) = StoreEdit::over(&mut work.sketch.projections).get_mut(held.id) {
            record.points = points;
            record.curves = curves;
        }
    }
    // the curves its rebuilt body moved stand where the body lays them now; the settle of the sketch this touches
    // solves what is tied or dimensioned to them
    let moved = relaid(&work.sketch, facts);
    super::relaid::write_back(&mut work.sketch, &moved);
    let mut gone: Vec<AnyId> = Vec::new();
    for one in &recasts {
        gone.extend(carry_ties(&mut work, one));
    }
    gone.extend(left_alone(&work.sketch, &recasts));
    let mut applied = work.close()?;
    if !gone.is_empty() {
        let doomed = deletion(edit.view().as_view(), &gone, Cascade::Alone);
        remove_all(edit, &doomed)?;
        applied.removed.extend(doomed);
    }
    Ok(applied)
}

/// Every point the curves of a projection stand on, each once, in the order of the curves.
fn points_under(sketch: &SketchRec, curves: &[ProjectedCurve]) -> Vec<Id<SketchPointRec>> {
    let mut under = Vec::new();
    for point in curves.iter().filter_map(|c| sketch.entities.get(c.entity)).flat_map(|e| e.kind.points()) {
        if !under.contains(&point) {
            under.push(point);
        }
    }
    under
}

/// What the curves of a projection are laid as: what its first curve is now (the person may have switched it), and
/// for a projection that holds none, what it was made as - a construction projection made before its body was built
/// lays its edges as construction when they come.
fn usage_of(sketch: &SketchRec, projection: &ProjectionRec) -> EntityUse {
    projection.curves.first().and_then(|c| sketch.entities.get(c.entity)).map_or(projection.usage, |e| e.usage)
}

/// The end of a curve laid before that stands at `at` now, which a curve laid after shares.
pub(super) fn shared(ends: &[HeldEnd], at: Point2) -> Option<Id<SketchPointRec>> {
    ends.iter().find(|e| e.at.distance(at) <= tol::SAME_POINT.mm).map(|e| e.point)
}

/// The ends of the curves of the projection `held` where their edges stand now (`now`, the curves the rebuild laid
/// again; a curve not laid again stands on its stored points). Two curves that shared an end whose edges no longer
/// meet there (a face that gained an edge between them) share it no more: the later curve gets a point of its own
/// where its edge ends, so each curve follows its own edge and the edge laid between them takes both ends. A curve
/// whose edge is of another kind now holds no end: its points stand where the edge was, and it takes its ends when it
/// is laid again ([`super::recast::recast`]).
fn held_ends(
    work: &mut Work<'_, '_>,
    held: &ProjectionRec,
    now: &BTreeMap<Id<EntityRec>, Curve>,
) -> Result<Vec<HeldEnd>, Refusal> {
    let mut held_now: Vec<HeldEnd> = Vec::new();
    for curve in &held.curves {
        let Some(record) = work.sketch.entities.get(curve.entity).cloned() else {
            continue;
        };
        let Some(ends) = ends_of(&record.kind) else {
            continue;
        };
        let laid = now.get(&curve.entity);
        let places = laid.map(|laid| places(&work.sketch, &record.kind, laid)).unwrap_or_default();
        if laid.is_some() && places.is_empty() {
            continue;
        }
        let place = |point: Id<SketchPointRec>| places.iter().find(|m| m.point == point).map(|m| m.to);
        let mut split = IdMap::default();
        for point in [ends.start, ends.end] {
            let Some(at) = place(point).or_else(|| work.at(point)) else {
                continue;
            };
            match held_now.iter().find(|e| e.point == point) {
                Some(end) if end.at.distance(at) > tol::SAME_POINT.mm => {
                    let own = work.point(at)?;
                    split.insert(IdMove { from: point, to: own });
                    held_now.push(HeldEnd { point: own, at });
                }
                Some(_) => {}
                None => held_now.push(HeldEnd { point, at }),
            }
        }
        // The end given its own point through the one remap of references: a projected curve owns its centre (never
        // shared, see the module documentation), so only an end can name the point that came apart.
        let mut reshaped = record.clone();
        reshaped.remap(&split);
        if reshaped.kind != record.kind {
            work.reshape(curve.entity, reshaped.kind);
        }
    }
    Ok(held_now)
}

/// Releases a projection: the record goes, its points and curves stay as plain geometry.
pub(super) fn release(edit: &mut Edit<'_>, op: ProjectionAt) -> Result<Applied, Refusal> {
    let mut work = Work::open(edit, op.sketch)?;
    StoreEdit::over(&mut work.sketch.projections)
        .remove(op.projection)
        .ok_or_else(|| Refusal::gone(AnyId::Projection(op.projection)))?;
    work.close()?;
    Ok(Applied { made: Vec::new(), removed: vec![AnyId::Projection(op.projection)] })
}

/// Removes a projection with its points and curves, by the one delete policy.
pub(super) fn remove(edit: &mut Edit<'_>, op: ProjectionAt) -> Result<Applied, Refusal> {
    let doomed = deletion(edit.view().as_view(), &[AnyId::Projection(op.projection)], Cascade::Alone);
    remove_all(edit, &doomed)?;
    Ok(Applied { made: Vec::new(), removed: doomed.into_iter().collect() })
}

/// Whether a projection keeps its points driven in the solve: one that follows its body does; a fixed one is plain
/// geometry the solve moves.
pub(super) fn drives(projection: &ProjectionRec) -> bool {
    projection.follow == ProjectionFollow::Associative
}
