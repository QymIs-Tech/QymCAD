//! A curve stretched from one of its ends to another curve, and the way a curve goes on past an end: a line along
//! its own line, an arc round its own circle, an elliptic arc round its ellipse, a spline by a straight span along
//! the tangent of its end, joined on smooth to the tangent.

use core::f64::consts::TAU;

use qymcad_math::{Angle, Point2, tol};

use crate::{BSpline, CubicSpan, Curve, MeetReach, Segment2, Span, Sweep};

/// How far a line or a spline is looked along past its end for the curve it goes to, in millimetres: ten times the
/// largest sheet a sketch is drawn on (10 m).
const REACH: f64 = 1e5;

/// Which end of a curve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// The end at the start of the parameter range.
    Start,
    /// The end at the end of the parameter range.
    Finish,
}

impl Curve {
    /// The way the curve goes on past `end`, running away from the curve: the line beyond it, the rest of the circle
    /// or of the ellipse, the line along the tangent of a spline's end (1e5 mm on, and never past [`tol::MAX_COORD`],
    /// past which no drawing reaches). `None` for a closed curve, which has no end, or where the curve has no tangent at that end.
    #[must_use]
    pub fn way_on(&self, end: End) -> Option<Curve> {
        let forward = match end {
            End::Finish => self.clone(),
            End::Start => self.reversed(),
        };
        let finish = forward.ends()?.end;
        let rest = |sweep: Sweep| match sweep {
            Sweep::Part(angle) => {
                let radians = angle.to_radians();
                let left = TAU - radians.abs();
                (left > 0.0).then(|| Sweep::Part(Angle::radians(radians.signum() * left)))
            }
            Sweep::Whole => None,
        };
        match &forward {
            Curve::Line(_) | Curve::Spline(_) => {
                let way = forward.tangent(forward.range().to)?;
                // The way on stops at the edge of the coordinates a curve may have: reaching MAX_COORD past the end
                // put the far end beyond it, every meet refused it, and Extend met nothing at all (measured: every
                // line of the comparison with the released program refused "meets nothing"). Within it, the way runs
                // `REACH` on, as the sketch looked: the meeting is read off the way, and on a way of 1e7 mm a line
                // extended to x = 30 ended at 29.999999999999996.
                let reach = REACH.min(tol::MAX_COORD.mm - finish.x.abs().max(finish.y.abs()));
                (reach > 0.0).then(|| Curve::Line(Segment2 { from: finish, to: finish + way.get() * reach }))
            }
            Curve::Round(arc) => {
                let mut on = *arc;
                on.start = Angle::radians(arc.start.to_radians() + arc.sweep.radians());
                on.sweep = rest(arc.sweep)?;
                Some(Curve::Round(on))
            }
            Curve::Oval(oval) => {
                let mut on = *oval;
                on.start = Angle::radians(oval.start.to_radians() + oval.sweep.radians());
                on.sweep = rest(oval.sweep)?;
                Some(Curve::Oval(on))
            }
        }
    }

    /// The curve stretched from `end` to the nearest place on its way on where it meets `to` (by the sketch's stitch,
    /// [`MeetReach::Stitch`]), the same kind; `None` for a closed curve, or when its way on never meets `to`. A spline gets a straight span along the tangent of
    /// its end, joined at the pace the curve ends with, so it stays smooth to the tangent there.
    #[must_use]
    pub fn stretched(&self, end: End, to: &Curve) -> Option<Curve> {
        let forward = match end {
            End::Finish => self.clone(),
            End::Start => self.reversed(),
        };
        let finish = forward.ends()?.end;
        let way = forward.way_on(End::Finish)?;
        let hit = way
            .meet(to, MeetReach::Stitch)
            .into_iter()
            .filter(|m| m.at.distance(finish) > tol::SAME_POINT.mm)
            .min_by(|a, b| a.on_first.total_cmp(&b.on_first))?;
        let longer = match (&forward, &way) {
            (Curve::Line(s), Curve::Line(_)) => Curve::Line(Segment2 { from: s.from, to: hit.at }),
            (Curve::Round(arc), Curve::Round(on)) => {
                let mut out = *arc;
                out.sweep = Sweep::of_radians(arc.sweep.radians() + on.sweep.radians() * hit.on_first);
                Curve::Round(out)
            }
            (Curve::Oval(oval), Curve::Oval(on)) => {
                let mut out = *oval;
                out.sweep = Sweep::of_radians(oval.sweep.radians() + on.sweep.radians() * hit.on_first);
                Curve::Oval(out)
            }
            (Curve::Spline(b), Curve::Line(_)) => Curve::Spline(spline_on(b, hit.at)?),
            (Curve::Line(_) | Curve::Round(_) | Curve::Oval(_) | Curve::Spline(_), _) => return None,
        };
        Some(match end {
            End::Finish => longer,
            End::Start => longer.reversed(),
        })
    }
}

/// The spline with a straight span on from its end to `target`, the span's parameter as wide as keeps the pace the
/// curve ends with.
fn spline_on(b: &BSpline, target: Point2) -> Option<BSpline> {
    let hi = b.range().to;
    let last = b.at(hi);
    let run = target - last;
    let pace = b.velocity(hi).length();
    let reach = run.length();
    let usable = pace > 0.0 && reach > tol::SAME_POINT.mm;
    if !usable {
        return None;
    }
    let width = reach / pace;
    let slope = run * (1.0 / width);
    let span = CubicSpan { from: last, leave: slope, to: target, arrive: slope, run: Span { from: 0.0, to: width } };
    let on = BSpline::of_spans(&[span]).ok()?;
    Some(b.joined(&on))
}
