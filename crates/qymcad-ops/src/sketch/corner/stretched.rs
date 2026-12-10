//! THE ROUNDING OF TWO DISTANCES: a corner of two lines rounded by the arc of an ellipse that touches the first line
//! `d1` from the sharp corner and the second `d2` from it - the image of a round corner stretched along the two sides.
//! The one job owned here: that arc laid, with what holds it.
//!
//! With `p` and `q` the ways from the sharp corner `C` to the two touch points, the ellipse has its centre at
//! `E = C + p + q` and the conjugate semi-diameters `-q` (to the first touch point) and `-p` (to the second): at each
//! touch point its tangent runs along the side, and between them it bows towards the corner as a round does. The
//! sizes are held as a bevel of two legs holds them, by the distances from the sharp corner; the ellipse by touching
//! both sides at the ends of its arc and by its centre on the line through the first touch point along the second
//! side - a conic touching two lines at two points is one of a pencil, and the centre on that line is this one.

use qymcad_doc::{
    ConstraintKind, EllipseFrame, EllipseSpan, EllipseValues, EntityKind, EntityRec, EntityUse, Id, LinePoints,
    Refusal, SketchPointRec, Turning,
};
use qymcad_math::Point2;

use super::super::draw::{Touching, tangency};
use super::super::work::Work;

/// A corner cut back for a rounding of two distances: its sharp point, the two touch points, the sides left (by their
/// curves) and the use the arc takes.
pub(in crate::sketch) struct Stretch<'s> {
    pub(in crate::sketch) sharp: Id<SketchPointRec>,
    pub(in crate::sketch) first_at: Id<SketchPointRec>,
    pub(in crate::sketch) second_at: Id<SketchPointRec>,
    pub(in crate::sketch) sides: &'s [Id<EntityRec>],
    pub(in crate::sketch) usage: EntityUse,
}

/// The touch points of the arc and the point between them bowed towards the corner.
struct Through {
    from: Point2,
    middle: Point2,
    to: Point2,
}

/// The way the arc runs by the eccentric angle from the first touch point to the second through the point bowed
/// towards the corner.
fn turning(oval: &qymcad_curve2::EllipseArc2, through: &Through) -> Turning {
    let angle = |p: Point2| oval.eccentric_of(p).to_radians();
    let from = angle(through.from);
    let ahead = |at: f64| (at - from).rem_euclid(std::f64::consts::TAU);
    if ahead(angle(through.middle)) < ahead(angle(through.to)) { Turning::CounterClockwise } else { Turning::Clockwise }
}

/// Lays the arc of the rounding of two distances between the touch points of `stretch`, touching the sides left, its
/// centre held on the line through the first touch point along the second side.
pub(in crate::sketch) fn lay(work: &mut Work<'_, '_>, stretch: &Stretch<'_>) -> Result<(), Refusal> {
    let at = |point: Id<SketchPointRec>| work.at(point).ok_or_else(super::super::refusals::not_a_corner);
    let sharp = at(stretch.sharp)?;
    let first = at(stretch.first_at)?;
    let second = at(stretch.second_at)?;
    let centre = first + (second - sharp);
    // the two touch points as seen from the centre are conjugate semi-diameters of the ellipse touching both sides
    let pair = qymcad_curve2::Conjugate { centre, along: first - centre, across: second - centre };
    let oval = qymcad_curve2::EllipseArc2::of_conjugate(pair, qymcad_math::Angle::ZERO, qymcad_curve2::Sweep::Whole)
        .ok_or_else(super::super::refusals::not_a_corner)?;
    let bowed = centre + ((first - centre) + (second - centre)) * std::f64::consts::FRAC_1_SQRT_2;
    let frame = EllipseFrame {
        centre: work.point(centre)?,
        major: work.point(centre + oval.major)?,
        minor: work.point(centre + oval.minor)?,
    };
    let way = turning(&oval, &Through { from: first, middle: bowed, to: second });
    let span = EllipseSpan { from: stretch.first_at, to: stretch.second_at, turning: way };
    let values = Box::new(EllipseValues { width: None, height: None, turn: None });
    let arc = work.entity(EntityKind::Ellipse { frame, span: Some(span), values }, stretch.usage)?;
    for side in stretch.sides {
        if let Some(tie) = tangency(work, Touching { other: *side, round: arc }) {
            work.constraint(tie)?;
        }
    }
    work.constraint(ConstraintKind::Parallel {
        first: LinePoints { start: stretch.first_at, end: frame.centre },
        second: LinePoints { start: stretch.sharp, end: stretch.second_at },
    })?;
    Ok(())
}
