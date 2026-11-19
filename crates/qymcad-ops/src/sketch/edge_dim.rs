//! A dimension on a body edge ([`DimensionOnEdge`]): the edge projected into the sketch as construction that follows
//! its body ([`super::project::project_edge`]), a second edge measured from projected the same way, and the dimension
//! laid on the curve it gives, in one step and one undo. The one job owned here: the kind of dimension a measure of the laid curve is ([`EdgeMeasure`]), each curve
//! giving the kind the dimension tool gives for a curve of the sketch.
//!
//! What the dimension ties are the points of a curve the request lays, which the document does not hold before the
//! request runs. So the check runs the whole request on a scratch history made from a copy of the document
//! ([`on_scratch`]): the edge laid, then the dimension judged by the one check of a dimension
//! ([`super::check::dimension`]) against the sketch with the curve in it: its range, its name, and whether a driving
//! one holds anything of its own. The mode it would be laid in is read off the same scratch run
//! ([`laid_mode`]), so what a tool says before Apply is what the write lays.

use qymcad_doc::{
    ConstraintKind, CurveRef, DimMode, DistanceAxis, EdgeEnd, EdgeSide, Edit, EntityKind, EntityRec, Id,
    ProjectionFollow, Refusal, RoundSize, SketchRec,
};

use super::geometry::{LineFrom, curve_ref, farther_end, point_from_line};
use super::project::project_edge;
use super::refusals;
use super::work::Work;
use crate::scratch::on_scratch;
use crate::{
    AddDimension, Applied, ApplyCtx, CheckCtx, DimensionOnEdge, EdgeGap, EdgeMeasure, EdgeRef, Operation, ProjSource,
    ProjectInto, SketchOp,
};

/// The projection a dimension on a body edge makes, as the check of a projection reads it: the records it reads are
/// there, and the body is built before the sketch.
pub(super) fn projecting(on: &DimensionOnEdge) -> ProjectInto {
    let mut edges = vec![on.edge.clone()];
    if let EdgeMeasure::FromEdge(other) = &on.measure {
        edges.push(EdgeRef::clone(other));
    }
    ProjectInto {
        sketch: on.sketch,
        source: ProjSource::Edges(edges),
        follow: ProjectionFollow::Associative,
        usage: qymcad_doc::EntityUse::Construction,
    }
}

/// The check of a dimension on a body edge past its records: the request run on a scratch history, its refusal the
/// request's (see the module documentation).
pub(super) fn refusal(ctx: &CheckCtx<'_>, on: &DimensionOnEdge) -> Option<Refusal> {
    laid_mode(ctx, on).err()
}

/// The mode the dimension on a body edge would be laid in: the request run on a scratch history, the mode its
/// dimension landed in read off the run (a reference where a driving one is held and asked to be laid as one).
///
/// # Errors
///
/// The request's refusal.
pub(super) fn laid_mode(ctx: &CheckCtx<'_>, on: &DimensionOnEdge) -> Result<DimMode, Refusal> {
    let apply = ApplyCtx { context: ctx.context, facts: ctx.facts, probe: ctx.probe };
    let name = SketchOp::DimensionOnEdge(on.clone()).name(&ctx.view);
    let mut landed = on.mode;
    let refused = on_scratch(ctx, name, &mut |edit| {
        landed = lay(edit, on, &apply)?.mode;
        Ok(())
    });
    refused.map_or(Ok(landed), Err)
}

/// Projects the edge as construction and lays the dimension on the curve it gives, the dimension checked against the
/// sketch with that curve in it.
///
/// # Errors
///
/// The edge lays no curve or more than one; the measure does not fit the curve; the refusal of the dimension's own
/// check (a value out of range, a name taken, a driving size of a curve that follows its body).
pub(super) fn dimension_on_edge(
    edit: &mut Edit<'_>,
    on: &DimensionOnEdge,
    ctx: &ApplyCtx<'_>,
) -> Result<Applied, Refusal> {
    lay(edit, on, ctx).map(|laid| laid.applied)
}

/// What a dimension on a body edge laid: the records written, and the mode its dimension landed in.
struct LaidOnEdge {
    /// The records written.
    applied: Applied,
    /// The mode the dimension landed in.
    mode: DimMode,
}

/// Projects the edge and lays the dimension (see [`dimension_on_edge`]); answers the mode it landed in with what it
/// wrote.
fn lay(edit: &mut Edit<'_>, on: &DimensionOnEdge, ctx: &ApplyCtx<'_>) -> Result<LaidOnEdge, Refusal> {
    let mut work = Work::open(edit, on.sketch)?;
    let curve = project_edge(&mut work, &on.edge, ctx.facts)?;
    let kind = match &on.measure {
        EdgeMeasure::FromEdge(other) => {
            if **other == on.edge {
                return Err(refusals::measures_nothing());
            }
            let second = project_edge(&mut work, other, ctx.facts)?;
            let laid = super::curve_ref_of(&work.sketch, second);
            let from_second = laid.ok_or_else(refusals::edge_no_curve)?;
            measured(&work.sketch, curve, &EdgeMeasure::From(from_second))?
        }
        EdgeMeasure::Size(_) | EdgeMeasure::ArcLength | EdgeMeasure::From(_) | EdgeMeasure::Gap(_) => {
            measured(&work.sketch, curve, &on.measure)?
        }
    };
    let mut applied = work.close()?;
    let add = AddDimension {
        sketch: on.sketch,
        kind,
        value: on.value.clone(),
        mode: on.mode,
        label: on.label,
        name: on.name.clone(),
        if_held: on.if_held,
    };
    let mode = super::check::over(edit.view().as_view(), |at| super::check::dimension(at, &add, ctx.probe))?;
    let laid = super::constrain::dimension(edit, &add, mode)?;
    applied.made.extend(laid.made);
    Ok(LaidOnEdge { applied, mode })
}

/// The kind of dimension `measure` is of the curve `curve` an edge laid.
///
/// # Errors
///
/// [`refusals::measures_nothing`] when the measure does not fit the curve: the size of a spline, the length of what is
/// no arc, a gap from what is not round, a gap taken at two centres (a distance, not a gap).
fn measured(sketch: &SketchRec, curve: Id<EntityRec>, measure: &EdgeMeasure) -> Result<ConstraintKind, Refusal> {
    let kind = sketch.entities.get(curve).map(|e| e.kind.clone()).ok_or_else(refusals::edge_no_curve)?;
    let made = match measure {
        EdgeMeasure::Size(axis) => size(&kind, *axis),
        EdgeMeasure::ArcLength => match kind {
            EntityKind::Arc(arc) => Some(ConstraintKind::ArcLength { arc }),
            EntityKind::Line(_)
            | EntityKind::Circle { .. }
            | EntityKind::Ellipse { .. }
            | EntityKind::Spline { .. } => None,
        },
        EdgeMeasure::From(other) => Some(from(sketch, &kind, curve, other)),
        EdgeMeasure::Gap(gap) => gap_of(&kind, *gap),
        // a second edge is laid before the measure is read, which then is a distance from its curve
        EdgeMeasure::FromEdge(_) => None,
    };
    made.ok_or_else(refusals::measures_nothing)
}

/// The size of a curve: a line's length along `axis`, a circle's diameter, an arc's radius, an ellipse's major half
/// axis (along its axis, whatever `axis` says); a spline has none.
fn size(kind: &EntityKind, axis: DistanceAxis) -> Option<ConstraintKind> {
    match kind {
        EntityKind::Line(line) => Some(ConstraintKind::Distance { first: line.start, second: line.end, axis }),
        EntityKind::Circle { centre, .. } => {
            Some(ConstraintKind::Diameter { centre: *centre, size: RoundSize::Diameter })
        }
        EntityKind::Arc(arc) => Some(ConstraintKind::Diameter { centre: arc.centre, size: RoundSize::Radius }),
        EntityKind::Ellipse { frame, .. } => {
            Some(ConstraintKind::Distance { first: frame.centre, second: frame.major, axis: DistanceAxis::Aligned })
        }
        EntityKind::Spline { .. } => None,
    }
}

/// The distance from `other` to the curve: square from a point to a line; between two straights from the end of the
/// curve's line farther from the other straight; the least distance otherwise.
fn from(sketch: &SketchRec, kind: &EntityKind, curve: Id<EntityRec>, other: &CurveRef) -> ConstraintKind {
    match (other, kind) {
        (CurveRef::Point { point }, EntityKind::Line(line)) => point_from_line(sketch, *point, *line),
        (CurveRef::Line(straight), EntityKind::Line(line)) => {
            let point = farther_end(sketch, LineFrom { line: *line, from: *straight });
            point_from_line(sketch, point, *straight)
        }
        (
            CurveRef::Point { .. }
            | CurveRef::Line(_)
            | CurveRef::Round { .. }
            | CurveRef::Arc(_)
            | CurveRef::Oval { .. }
            | CurveRef::Spline { .. },
            _,
        ) => ConstraintKind::CurveDistance { from: other.clone(), to: curve_ref(kind, curve) },
    }
}

/// The gap between the round curve and the other end of `gap`; `None` for a curve that is not round, or a gap taken at
/// two centres.
fn gap_of(kind: &EntityKind, gap: EdgeGap) -> Option<ConstraintKind> {
    let centre = kind.round_centre()?;
    if gap.own == EdgeSide::Centre && gap.other.side == EdgeSide::Centre {
        return None;
    }
    Some(ConstraintKind::EdgeDistance { first: EdgeEnd { centre, side: gap.own }, second: gap.other })
}
