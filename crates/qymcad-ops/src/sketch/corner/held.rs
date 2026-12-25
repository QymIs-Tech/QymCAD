//! What a cut corner holds itself by: the sharp held on its sides, the legs of a bevel, the equal sides carried, the
//! sides shortened to the cut, and the points of a line and a leg.

use qymcad_math::work::{WorkKind, did};

use super::{
    Anchors, Before, ConstraintKind, DimMode, Dimension, DistanceAxis, EntityKind, EntityRec, Id, LinePoints, Refusal,
    SketchPointRec, SketchRec, Span, Spline, StoreEdit, ValueInput, Work, default_label, ends_of, point_on, relay,
};

/// The sharp of a cut corner and one side it is held on.
#[derive(Clone, Copy)]
pub(super) struct Sharp {
    /// The sharp point.
    pub(super) point: Id<SketchPointRec>,
    /// The side.
    pub(super) side: Before,
    /// Where the cut meets the side.
    pub(super) at: Id<SketchPointRec>,
    /// The centre of a rounding.
    pub(super) centre: Option<Id<SketchPointRec>>,
}

/// Holds the sharp where the side went on: on the curve the side is, or, for a spline, on the line square to the radius
/// of the rounding where it touches (a bevel of a spline leaves the sharp to the other side and the legs).
pub(super) fn hold_sharp(work: &mut Work<'_, '_>, sharp: Sharp) -> Result<(), Refusal> {
    let Sharp { point, side, at, centre } = sharp;
    match side.spline {
        Spline::Yes => {
            if let Some(centre) = centre {
                let radius = LinePoints { start: centre, end: at };
                let way = LinePoints { start: at, end: point };
                work.constraint(ConstraintKind::Perpendicular { first: radius, second: way })?;
            }
        }
        Spline::No => {
            if let Some(kind) = work.sketch.entities.get(side.entity).map(|e| e.kind.clone()) {
                work.constraint(point_on(&kind, side.entity, point))?;
            }
        }
    }
    Ok(())
}

/// A leg of a bevel: from the sharp corner to an end of the bevel line.
#[derive(Clone, Copy)]
pub(super) struct Leg {
    /// The sharp corner.
    pub(super) from: Id<SketchPointRec>,
    /// The end of the bevel line.
    pub(super) to: Id<SketchPointRec>,
}

/// The dimension of a leg of a bevel.
pub(super) fn leg(work: &mut Work<'_, '_>, leg: Leg, value: &ValueInput) -> Result<(), Refusal> {
    let kind = ConstraintKind::Distance { first: leg.from, second: leg.to, axis: DistanceAxis::Aligned };
    let held = Dimension {
        value: qymcad_doc::Value::typed(value.clone()),
        mode: DimMode::Driving,
        label: default_label(),
        kept: None,
    };
    work.constraint_with(kind, Some(held))?;
    Ok(())
}

/// A line side of a corner cut back: its far end and the point it now ends at by the corner.
#[derive(Clone, Copy)]
pub(super) struct SideCut {
    pub(super) far: Id<SketchPointRec>,
    pub(super) at: Id<SketchPointRec>,
}

/// AN EQUALITY IS A LENGTH: an equality naming a side of the corner by the corner is carried onto the sides as they are
/// cut back only where they are still equal - both sides of the corner shortened alike. Carried regardless, it said
/// 55 = 58 for a chamfer of 3 on one of two equal sides of 58, and the solve bent everything tied to the drawing to
/// meet it. Otherwise it stays on the corner, which stays as the sharp.
pub(super) fn carry_equal(work: &mut Work<'_, '_>, corner: Id<SketchPointRec>, cuts: &[Option<SideCut>]) {
    let moved = |line: LinePoints| {
        for cut in cuts.iter().flatten() {
            if cut.far != cut.at
                && ((line.start == cut.far && line.end == corner) || (line.start == corner && line.end == cut.far))
            {
                return LinePoints { start: cut.far, end: cut.at };
            }
        }
        line
    };
    let length = |line: LinePoints| Some(work.at(line.start)?.distance(work.at(line.end)?));
    let mut carried = Vec::new();
    for c in work.sketch.constraints.iter() {
        let ConstraintKind::Equal { first, second } = c.kind else { continue };
        let (a, b) = (moved(first), moved(second));
        if (a == first && b == second) || a == b {
            continue;
        }
        if let (Some(x), Some(y)) = (length(a), length(b))
            && (x - y).abs() <= EQUAL_STILL * x.max(y).max(1.0)
        {
            carried.push(Rewrite { id: c.id, kind: ConstraintKind::Equal { first: a, second: b } });
        }
    }
    let mut constraints = StoreEdit::over(&mut work.sketch.constraints);
    for Rewrite { id, kind } in carried {
        if let Some(c) = constraints.get_mut(id) {
            c.kind = kind;
        }
    }
}

/// A constraint and what it ties from now on.
struct Rewrite {
    id: Id<qymcad_doc::ConstraintRec>,
    kind: ConstraintKind,
}

/// How near two lengths are to be equal still, as a share of the longer.
const EQUAL_STILL: f64 = 1e-9;

/// A curve to lay again short of its corner.
#[derive(Clone, Copy)]
pub(super) struct Shorten {
    /// The curve.
    pub(super) entity: Id<EntityRec>,
    /// The corner it ends at.
    pub(super) corner: Id<SketchPointRec>,
    /// The place it is cut at.
    pub(super) t: f64,
    /// The point its new end is.
    pub(super) at: Id<SketchPointRec>,
}

/// Lays a curve again short of its corner end: from its far end to the cut.
pub(super) fn shorten(work: &mut Work<'_, '_>, cut: Shorten) -> Result<(), Refusal> {
    let Some(record) = work.sketch.entities.get(cut.entity).cloned() else {
        return Ok(());
    };
    let (Some(curve), Some(ends)) = (work.sketch.curve(&record), ends_of(&record.kind)) else {
        return Ok(());
    };
    let range = curve.range();
    if ends.end == cut.corner {
        let piece = curve.piece(Span { from: range.from, to: cut.t });
        relay(work, cut.entity, &piece, Anchors { start: Some(ends.start), end: Some(cut.at) })
    } else {
        let piece = curve.piece(Span { from: cut.t, to: range.to });
        relay(work, cut.entity, &piece, Anchors { start: Some(cut.at), end: Some(ends.end) })
    }
}

/// The ends of a line, if the curve is one.
pub(in crate::sketch) fn line_points(sketch: &SketchRec, entity: Id<EntityRec>) -> Option<LinePoints> {
    match sketch.entities.get(entity).map(|e| &e.kind) {
        Some(EntityKind::Line(line)) => Some(*line),
        Some(
            EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Ellipse { .. } | EntityKind::Spline { .. },
        )
        | None => None,
    }
}

/// The dimension of a leg of a bevel ending at `end`: the distance from the sharp to that end of the bevel line.
pub(in crate::sketch) fn leg_to(sketch: &SketchRec, end: Id<SketchPointRec>) -> Option<Id<qymcad_doc::ConstraintRec>> {
    did(WorkKind::RecordWalked, sketch.constraints.len());
    sketch.constraints.iter().find(|c| leg_end(c) == Some(end)).map(|c| c.id)
}

/// The end of a bevel line the dimension `held` measures a leg to; `None` for a constraint that is no distance held by
/// a number.
pub(in crate::sketch) fn leg_end(held: &qymcad_doc::ConstraintRec) -> Option<Id<SketchPointRec>> {
    let ConstraintKind::Distance { second, .. } = held.kind else { return None };
    held.dimension.is_some().then_some(second)
}
