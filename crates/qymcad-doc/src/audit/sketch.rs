//! The shapes of sketch items: a dimension exactly on the eight kinds that measure, a figure's frame among its curves,
//! a spline of two nodes or more, an offset driven by a curve distance, contours nested without a loop, and the curves
//! of a free contour joined end to start.

use super::{AnyId, DocView, FaultCode, FaultFacts, FaultPlace, Faults, Id, RecordEntry, SketchRec};

use crate::record::Held;
use crate::records::{
    ConstraintKind, ConstraintRec, ContourRec, EntityKind, FigureRec, FigureShape, OffsetRec, PolygonFrame,
    RectDiagonals, RectFrame, RectSides,
};

/// Runs the checks of sketch items.
pub(super) fn check(view: DocView<'_>, entries: &[RecordEntry<'_>], faults: &mut Faults) {
    for entry in entries {
        match entry.held {
            Held::Constraint(constraint) => dimension(constraint, faults),
            Held::Figure(figure) => figure_frame(figure, faults),
            Held::Entity(entity) => {
                if let EntityKind::Spline { nodes, ends: _ } = &entity.kind
                    && nodes.len() < 2
                {
                    faults.say(
                        FaultCode::SplineTooShort,
                        FaultPlace::Record(AnyId::Entity(entity.id)),
                        FaultFacts::Count { found: nodes.len() },
                    );
                }
            }
            Held::Offset(offset) => offset_dimension(view, entry.sketch(), offset, faults),
            Held::Contour(contour) => contour_loop(view, entry.sketch(), contour, faults),
            Held::FreeContour(free) => {
                if free.contour().is_err() {
                    faults.plain(FaultCode::FreeContourBroken, AnyId::FreeContour(free.id));
                }
            }
            Held::Param(_)
            | Held::Sketch(_)
            | Held::SketchPoint(_)
            | Held::Pattern(_)
            | Held::Text(_)
            | Held::Note(_)
            | Held::Projection(_)
            | Held::Node(_)
            | Held::Plane(_)
            | Held::Point(_)
            | Held::Axis(_)
            | Held::Component(_)
            | Held::Connector(_)
            | Held::Joint(_)
            | Held::Mate(_)
            | Held::Relation(_)
            | Held::CompPattern(_)
            | Held::ExternalRef(_)
            | Held::Source(_) => {}
        }
    }
}

/// Whether a constraint kind measures, and so carries a dimension.
fn measures(kind: &ConstraintKind) -> Measures {
    if kind.dimension_kind().is_some() { Measures::Yes } else { Measures::No }
}

/// Whether a constraint kind measures.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Measures {
    /// One of the eight dimension kinds.
    Yes,
    /// A constraint that measures nothing.
    No,
}

/// A dimension is carried exactly by the kinds that measure.
fn dimension(constraint: &ConstraintRec, faults: &mut Faults) {
    let carries = if constraint.dimension.is_some() { Measures::Yes } else { Measures::No };
    if carries != measures(&constraint.kind) {
        faults.plain(FaultCode::DimensionMismatch, AnyId::Constraint(constraint.id));
    }
}

/// Every curve of a figure's frame is among its curves.
fn figure_frame(figure: &FigureRec, faults: &mut Faults) {
    let mut frame = Vec::new();
    match &figure.shape {
        FigureShape::Rectangle(RectFrame { corners: _, sides, centre: _, diagonals, anchor: _ }) => {
            let RectSides { first, second, third, fourth } = *sides;
            frame.extend([first, second, third, fourth]);
            if let Some(RectDiagonals { first_third, second_fourth }) = *diagonals {
                frame.extend([first_third, second_fourth]);
            }
        }
        FigureShape::Polygon(PolygonFrame { circle, on_circle: _, sides: _, turn: _ }) => frame.push(*circle),
        FigureShape::Slot => {}
    }
    for curve in frame {
        if !figure.curves.contains(&curve) {
            faults.say(
                FaultCode::FigureFrame,
                FaultPlace::Record(AnyId::Figure(figure.id)),
                FaultFacts::Reference { to: AnyId::Entity(curve) },
            );
        }
    }
}

/// The dimension driving an offset is a curve distance (a missing one is a dangling reference, checked with the
/// references).
fn offset_dimension(view: DocView<'_>, sketch: Option<Id<SketchRec>>, offset: &OffsetRec, faults: &mut Faults) {
    let Some(held) = sketch.and_then(|s| view.sketches().get(s)) else {
        return;
    };
    if let Some(dimension) = offset.dimension
        && let Some(constraint) = held.constraints.get(dimension)
        && !matches!(constraint.kind, ConstraintKind::CurveDistance { .. })
    {
        faults.say(
            FaultCode::OffsetDimension,
            FaultPlace::Record(AnyId::Offset(offset.id)),
            FaultFacts::Reference { to: AnyId::Constraint(dimension) },
        );
    }
}

/// A contour does not lie inside itself through its parents.
fn contour_loop(view: DocView<'_>, sketch: Option<Id<SketchRec>>, contour: &ContourRec, faults: &mut Faults) {
    let Some(held) = sketch.and_then(|s| view.sketches().get(s)) else {
        return;
    };
    if !round_of(held, contour).is_empty() {
        faults.plain(FaultCode::ContourLoop, AnyId::Contour(contour.id));
    }
}

/// The contours on the round of parents through `contour`, itself first; none where its parents do not lead back to
/// it. The walk takes at most as many steps as the sketch has contours, so a round that does not pass through this
/// contour cannot keep it going.
pub(super) fn round_of(held: &SketchRec, contour: &ContourRec) -> Vec<Id<ContourRec>> {
    let mut met = vec![contour.id];
    let mut at = contour.parent;
    for _ in 0..held.contours.len() {
        let Some(parent) = at else { break };
        if parent == contour.id {
            return met;
        }
        met.push(parent);
        at = held.contours.get(parent).and_then(|p| p.parent);
    }
    Vec::new()
}
