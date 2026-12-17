//! The corner two edges of an answer leave where the piece between them came to nothing: a curve in the corner of a
//! block offset past it leaves its neighbours with their ends apart. The one job owned here: to run the two on, or cut
//! them, to where they meet.

use qymcad_math::{Point2, tol};

use super::joint::rerun;
use crate::offset::Ray;
use crate::{Arc2, Curve, Ends2, MeetReach, Segment2, Sweep};

/// How far from the ends of two edges, by the gap between the ends, their corner is looked for: the sides of a corner
/// of 6 deg run ten gaps to it, and of a flatter one the crossing says nothing.
const REACH: f64 = 10.0;

/// Two neighbouring edges whose ends stand apart.
#[derive(Clone)]
pub(super) struct Corner {
    /// The edge that runs into the corner.
    pub(super) into: Curve,
    /// The edge that runs out of it.
    pub(super) out_of: Curve,
}

impl Corner {
    /// The two run on to where they cross by the ends, for two lines and for a line beside an arc. Of two sides 0.012 mm
    /// apart the second drawn to the end of the first leaned that much into the block; of a side and the round end of a
    /// spline, 0.015 mm. `None` for other edges, for ends that stand apart no more than a profile is welded over, and
    /// where they run along each other or cross farther than [`REACH`].
    pub(super) fn closed(&self) -> Option<Corner> {
        let (end, start) = (self.into.ends()?.end, self.out_of.ends()?.start);
        let gap = end.distance(start);
        if gap <= tol::PROFILE_WELD.mm {
            return None;
        }
        let by = |at: &Point2| at.distance(end) <= REACH * gap && at.distance(start) <= REACH * gap;
        let closed = |into: Curve, out_of: Curve| Some(Corner { into, out_of });
        match (&self.into, &self.out_of) {
            (Curve::Line(into), Curve::Line(out_of)) => {
                let at = Ray::of(*into).meet(&Ray::of(*out_of)).filter(by)?;
                closed(Curve::Line(Segment2 { to: at, ..*into }), Curve::Line(Segment2 { from: at, ..*out_of }))
            }
            (Curve::Line(into), Curve::Round(arc)) => {
                let at = Crossing { line: *into, arc, by: end.lerp(start, 0.5), reach: REACH * gap }.nearest()?;
                let run = Ends2 { start: at, end: self.out_of.ends()?.end };
                closed(Curve::Line(Segment2 { to: at, ..*into }), Curve::Round(rerun(arc, run)?))
            }
            (Curve::Round(arc), Curve::Line(out_of)) => {
                let at = Crossing { line: *out_of, arc, by: end.lerp(start, 0.5), reach: REACH * gap }.nearest()?;
                let run = Ends2 { start: self.into.ends()?.start, end: at };
                closed(Curve::Round(rerun(arc, run)?), Curve::Line(Segment2 { from: at, ..*out_of }))
            }
            (Curve::Line(_) | Curve::Round(_) | Curve::Oval(_) | Curve::Spline(_), _) => None,
        }
    }
}

/// A line and an arc beside it, and the place their crossing is looked for by.
struct Crossing<'a> {
    line: Segment2,
    arc: &'a Arc2,
    by: Point2,
    reach: f64,
}

impl Crossing<'_> {
    /// Where the line, run on by the reach either way, crosses the circle of the arc nearest the place asked.
    fn nearest(&self) -> Option<Point2> {
        let Segment2 { from, to } = self.line;
        let way = (to - from).unit()?.get() * self.reach;
        let run_on = Curve::Line(Segment2 { from: from - way, to: to + way });
        let ring = Curve::Round(Arc2 { sweep: Sweep::Whole, ..*self.arc });
        let met = run_on.meet(&ring, MeetReach::Stitch).into_iter().map(|m| m.at);
        met.filter(|at| at.distance(self.by) <= self.reach)
            .min_by(|a, b| a.distance(self.by).total_cmp(&b.distance(self.by)))
    }
}
