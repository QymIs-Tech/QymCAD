//! THE ROW OF A CONSTRAINT ON CURVES and its slopes: the places read afresh by one search along the curves
//! ([`super::curves`]), the value at those places, the slopes by central differences at them, held still.
//!
//! A step relative to each unknown (a millionth of it, at least of a millimetre) keeps the slopes the same when a
//! sketch is scaled by 1e-3 or 1e3; an absolute step gave the freedom count of a small and of a large sketch apart.

use super::curves::{
    Foot, Nearest, Pair, Reading, Touching, end_turn, foot, gap_at, least, least_at, point_off_at, touching,
};
use super::layout::{Now, curves_of, points_of};
use super::rows::{Eval, Row, Slope, Want};
use super::{CurveVar, PointKey, SolverConstraint};

/// The step of a difference as a share of the unknown (at least of one millimetre).
const STEP_SHARE: f64 = 1e-6;

/// What a row on curves holds still while it is differentiated: the places one search found.
pub(crate) enum Frozen<'c> {
    Foot { point: PointKey, on: &'c CurveVar, foot: Foot },
    Touch(Touching<'c>),
    Turn { pair: Pair<'c>, end: PointKey },
    Least { at: Nearest<'c>, side: f64, value: f64 },
    Nothing,
}

impl Frozen<'_> {
    /// Whether the places held are those of a least distance.
    pub(crate) fn is_least(&self) -> bool {
        matches!(self, Frozen::Least { .. })
    }

    /// The value of the row at `now`, read at the places held.
    pub(crate) fn value(&self, now: &Now<'_>) -> f64 {
        match self {
            Frozen::Foot { point, on, foot } => point_off_at(now, *point, on, *foot).unwrap_or(0.0),
            Frozen::Touch(t) => gap_at(now, t).unwrap_or(0.0),
            Frozen::Turn { pair, end } => end_turn(now, *pair, *end).unwrap_or(0.0),
            Frozen::Least { at, side, value } => least_at(now, at).map_or(0.0, |v| side * v - value),
            Frozen::Nothing => 0.0,
        }
    }
}

/// THE PLACES OF A ROW ON CURVES found by one search at `now`: what its value, its slopes and the differences of the
/// rank of a sketch read, so the search runs once per row and not once per column. `None` for a constraint whose row
/// is not read by a search. A least distance at the places it stands at turns no faster than the distance itself:
/// read at the places held, a step of one unknown moves it as a fresh search does, to the first order. Measured: an
/// ellipse and a line 26 apart, its rows differenced over ten unknowns, read 0.4 s a diagnosis in the test build with
/// a search for every column.
pub(crate) fn frozen<'c>(constraint: &'c SolverConstraint, now: &Now<'_>) -> Option<Frozen<'c>> {
    Some(match constraint {
        SolverConstraint::PointOnCurve { point, curve } => {
            foot(now, *point, curve).map_or(Frozen::Nothing, |foot| Frozen::Foot { point: *point, on: curve, foot })
        }
        SolverConstraint::TangentCurves { first, second, near, at_end } => {
            let pair = Pair { first, second };
            match at_end {
                Some(end) => Frozen::Turn { pair, end: *end },
                None => touching(now, pair, *near, Reading::Touching).map_or(Frozen::Nothing, Frozen::Touch),
            }
        }
        SolverConstraint::CurveDistance { from, to, value } => {
            least(now, Pair { first: from, second: to }).map_or(Frozen::Nothing, |m| {
                let side = if m.value < 0.0 { -1.0 } else { 1.0 };
                Frozen::Least { at: m.at, side, value: value.mm }
            })
        }
        SolverConstraint::Coincident { .. }
        | SolverConstraint::Horizontal(_)
        | SolverConstraint::Vertical(_)
        | SolverConstraint::Orientation { .. }
        | SolverConstraint::Distance { .. }
        | SolverConstraint::EdgeDistance { .. }
        | SolverConstraint::Parallel { .. }
        | SolverConstraint::Perpendicular { .. }
        | SolverConstraint::EqualLength { .. }
        | SolverConstraint::Collinear { .. }
        | SolverConstraint::Angle { .. }
        | SolverConstraint::AngleLines { .. }
        | SolverConstraint::Midpoint { .. }
        | SolverConstraint::Turned(_)
        | SolverConstraint::MidpointOnArc { .. }
        | SolverConstraint::TangentLine { .. }
        | SolverConstraint::TangentCircles { .. }
        | SolverConstraint::Symmetric { .. }
        | SolverConstraint::Image { .. }
        | SolverConstraint::PointOnLine { .. }
        | SolverConstraint::DistanceToLine { .. }
        | SolverConstraint::Radius { .. }
        | SolverConstraint::EqualRadius { .. }
        | SolverConstraint::PointOnCircle { .. }
        | SolverConstraint::Concentric { .. }
        | SolverConstraint::PointOnEllipse { .. }
        | SolverConstraint::ArcLength { .. } => return None,
    })
}

/// The columns a row on curves is differentiated by: the coordinates of its free points and the radii its whole
/// circles read (an arc reads its radius off its points).
fn columns(constraint: &SolverConstraint, now: &Now<'_>) -> Vec<usize> {
    let layout = now.layout;
    let mut out: Vec<usize> = points_of(constraint).into_iter().flat_map(|p| layout.column_list(p)).collect();
    for curve in curves_of(constraint) {
        let centre = match curve {
            CurveVar::Circle { centre } => Some(*centre),
            CurveVar::Point { .. }
            | CurveVar::Line(_)
            | CurveVar::Arc(_)
            | CurveVar::Ellipse { .. }
            | CurveVar::Spline(_) => None,
        };
        out.extend(centre.and_then(|c| layout.radius_column(c)));
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// The row of a constraint on curves at `at`; with [`Want::Slopes`] its central differences at the frozen places.
pub(crate) fn curve_row(constraint: &SolverConstraint, at: &Eval<'_>, want: Want) -> Row {
    let now = &at.now;
    let held = frozen(constraint, now).unwrap_or(Frozen::Nothing);
    let value = held.value(now);
    let slopes = match want {
        Want::Values => Vec::new(),
        Want::Slopes => {
            let mut x = now.x.to_vec();
            let mut slopes = Vec::new();
            for column in columns(constraint, now) {
                let Some(base) = now.x.get(column).copied() else { continue };
                let step = STEP_SHARE * base.abs().max(1.0);
                let mut read = |shifted: f64| {
                    if let Some(slot) = x.get_mut(column) {
                        *slot = shifted;
                    }
                    held.value(&Now { layout: now.layout, x: &x })
                };
                let up = read(base + step);
                let down = read(base - step);
                read(base);
                slopes.push(Slope::Column { column, by: (up - down) / (2.0 * step) });
            }
            slopes
        }
    };
    Row { value, slopes }
}
