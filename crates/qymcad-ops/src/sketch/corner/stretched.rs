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

use std::f64::consts::FRAC_PI_2;

use qymcad_curve2::{Conjugate, EllipseArc2, Sweep};
use qymcad_doc::{
    ConstraintKind, EllipseFrame, EllipseSpan, EllipseValues, EntityKind, EntityRec, EntityUse, Id, LinePoints,
    Refusal, SketchPointRec, Turning,
};
use qymcad_math::{Angle, Point2};

use super::super::draw::{Touching, tangency};
use super::super::work::Work;
use super::Cut;

/// A corner cut back for a rounding of two distances: its sharp point, the two touch points, the sides left (by their
/// curves) and the use the arc takes.
pub(in crate::sketch) struct Stretch<'s> {
    pub(in crate::sketch) sharp: Id<SketchPointRec>,
    pub(in crate::sketch) first_at: Id<SketchPointRec>,
    pub(in crate::sketch) second_at: Id<SketchPointRec>,
    pub(in crate::sketch) sides: &'s [Id<EntityRec>],
    pub(in crate::sketch) usage: EntityUse,
}

/// A corner cut for a rounding of two distances: its sharp and the two touch points.
#[derive(Clone, Copy, Debug)]
pub(in crate::sketch) struct Touches {
    /// The sharp corner.
    pub(in crate::sketch) sharp: Point2,
    /// The touch point on the first side.
    pub(in crate::sketch) first: Point2,
    /// The touch point on the second side.
    pub(in crate::sketch) second: Point2,
}

/// THE ARC OF THE ROUNDING, from the first touch point to the second: what the write lays and the ghost shows. The
/// two touch points as seen from its centre are conjugate semi-diameters of the ellipse, a quarter turn of its angle
/// apart. `None` where the two sides lie along one line.
pub(in crate::sketch) fn arc_between(at: &Touches) -> Option<EllipseArc2> {
    let centre = at.first + (at.second - at.sharp);
    let pair = Conjugate { centre, along: at.first - centre, across: at.second - centre };
    EllipseArc2::of_conjugate(pair, Angle::ZERO, Sweep::Part(Angle::radians(FRAC_PI_2)))
}

impl Cut {
    /// The arc of a rounding of two distances laid at this cut ([`arc_between`]).
    pub(in crate::sketch) fn stretched(&self) -> Option<EllipseArc2> {
        arc_between(&Touches { sharp: self.sharp, first: self.first_at, second: self.second_at })
    }
}

/// Lays the arc of the rounding of two distances between the touch points of `stretch`, touching the sides left, its
/// centre held on the line through the first touch point along the second side.
pub(in crate::sketch) fn lay(work: &mut Work<'_, '_>, stretch: &Stretch<'_>) -> Result<(), Refusal> {
    let at = |point: Id<SketchPointRec>| work.at(point).ok_or_else(super::super::refusals::not_a_corner);
    let touches = Touches { sharp: at(stretch.sharp)?, first: at(stretch.first_at)?, second: at(stretch.second_at)? };
    let oval = arc_between(&touches).ok_or_else(super::super::refusals::not_a_corner)?;
    let frame = EllipseFrame {
        centre: work.point(oval.centre)?,
        major: work.point(oval.centre + oval.major)?,
        minor: work.point(oval.centre + oval.minor)?,
    };
    // the quarter from the first touch point to the second runs by the growing eccentric angle
    let span = EllipseSpan { from: stretch.first_at, to: stretch.second_at, turning: Turning::CounterClockwise };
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
