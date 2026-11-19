//! What the picks of the dimension tool make: the dimension one pick makes alone, two picks between them, the length of
//! an arc, the edge distance of two round ends. The one job owned here: from the things picked, as they stand, to the
//! kind of the dimension laid on them.

use qymcad_doc::{ConstraintKind, DistanceAxis, EdgeEnd, EdgeSide, LinePoints, RoundSize};
use qymcad_math::Point2;

use super::geometry::{TwoStraights, axis_by_place, ends, point_from_line, straights};
use super::shared::{Held, RoundShape, Sheet, Straight, StraightOf};

/// The dimension one pick makes alone: the length of a line, the size of a circle (its diameter), of an arc (its
/// radius), of an ellipse (its major half axis); a point, an axis or a spline waits for a second pick.
pub(super) fn alone(sheet: Sheet<'_>, first: Held, place: Option<Point2>) -> Option<ConstraintKind> {
    match first {
        Held::Straight(Straight { line, of: StraightOf::Drawn }) => Some(ConstraintKind::Distance {
            first: line.start,
            second: line.end,
            axis: axis_by_place(ends(sheet, line)?, place),
        }),
        Held::Round(round) => Some(ConstraintKind::Diameter {
            centre: round.centre,
            size: match round.shape {
                RoundShape::Circle => RoundSize::Diameter,
                RoundShape::Arc(_) => RoundSize::Radius,
            },
        }),
        Held::Oval(oval) => Some(ConstraintKind::Distance {
            first: oval.frame.centre,
            second: oval.frame.major,
            axis: DistanceAxis::Aligned,
        }),
        Held::Straight(Straight { line: _, of: StraightOf::Axis })
        | Held::Point(_)
        | Held::Spline(_)
        | Held::Middle(_)
        | Held::Spot(_) => None,
    }
}

/// Two picks of the sketch, in the order picked.
#[derive(Clone, Copy)]
pub(super) struct TwoPicks {
    /// The first.
    pub(super) first: Held,
    /// The second.
    pub(super) second: Held,
}

/// The dimension two picks make: between two points, from a point to a line, between two parallel lines or from a
/// line to an axis, and the least distance when either is a curve.
pub(super) fn between(sheet: Sheet<'_>, picks: TwoPicks, place: Option<Point2>) -> Option<ConstraintKind> {
    let TwoPicks { first, second } = picks;
    match [first, second] {
        [Held::Point(a), Held::Point(b)] => {
            let between = ends(sheet, LinePoints { start: a, end: b })?;
            Some(ConstraintKind::Distance { first: a, second: b, axis: axis_by_place(between, place) })
        }
        [Held::Point(point), Held::Straight(line)] | [Held::Straight(line), Held::Point(point)] => {
            point_from_line(sheet, point, line.line)
        }
        [Held::Straight(one), Held::Straight(two)] => straights(sheet, TwoStraights { one, two }),
        [Held::Middle(_) | Held::Spot(_), _] | [_, Held::Middle(_) | Held::Spot(_)] => None,
        [_, _] => Some(ConstraintKind::CurveDistance { from: first.curve()?, to: second.curve()? }),
    }
}

/// The length of the arc picked.
pub(super) fn arc_length(first: Held) -> Option<ConstraintKind> {
    match first {
        Held::Round(round) => match round.shape {
            RoundShape::Arc(arc) => Some(ConstraintKind::ArcLength { arc }),
            RoundShape::Circle => None,
        },
        Held::Point(_) | Held::Straight(_) | Held::Oval(_) | Held::Spline(_) | Held::Middle(_) | Held::Spot(_) => None,
    }
}

/// An end of an edge distance: a point at itself, a circle or an arc at its edge nearer the other end.
pub(super) fn edge_end(held: Held) -> Option<EdgeEnd> {
    match held {
        Held::Point(point) => Some(EdgeEnd { centre: point, side: EdgeSide::Centre }),
        Held::Round(round) => Some(EdgeEnd { centre: round.centre, side: EdgeSide::Near }),
        Held::Straight(_) | Held::Oval(_) | Held::Spline(_) | Held::Middle(_) | Held::Spot(_) => None,
    }
}

/// The edge distance two picks make: two ends, at least one of them a circle or an arc.
pub(super) fn edge_distance(picks: TwoPicks) -> Option<ConstraintKind> {
    let one = edge_end(picks.first)?;
    let two = edge_end(picks.second)?;
    (one.side != EdgeSide::Centre || two.side != EdgeSide::Centre)
        .then_some(ConstraintKind::EdgeDistance { first: one, second: two })
}
