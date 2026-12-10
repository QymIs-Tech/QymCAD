//! WHAT EACH CONSTRAINT MEASURES at a geometry: its residual rows, and for a constraint that carries a value the value
//! it reads (the asked value plus its residual). A reference dimension reads its value here; a driving one shows the
//! value it actually reached, so a solved value that differs from the asked one is seen.

use qymcad_math::{Angle, Length};

use std::collections::BTreeSet;

use super::layout::{Layout, Now, points_of};
use super::rows::{Eval, Want, rows};
use super::{
    ConstraintKey, KeyedConstraint, PointKey, PointVar, RadiusVar, ReadValue, Reading, Role, SketchProblem,
    SolverConstraint,
};

/// The residual rows of each constraint at the geometry of `points` and `radii`, in the order of `constraints`.
pub(crate) fn rows_of(points: &[PointVar], radii: &[RadiusVar], constraints: &[&KeyedConstraint]) -> Vec<Vec<f64>> {
    let laid = Layout::of(points, radii);
    let now = Now { layout: &laid.layout, x: &laid.start };
    let eval = Eval { now, start: now };
    constraints
        .iter()
        .map(|keyed| {
            let mut made = Vec::new();
            rows(&keyed.constraint, &eval, Want::Values, &mut made);
            made.iter().map(|r| r.value).collect()
        })
        .collect()
}

/// What the value of a constraint is, where it carries one.
enum Unit {
    Length(f64),
    Angle(f64),
}

fn value_of(constraint: &SolverConstraint) -> Option<Unit> {
    match constraint {
        SolverConstraint::Distance { value, .. }
        | SolverConstraint::EdgeDistance { value, .. }
        | SolverConstraint::DistanceToLine { value, .. }
        | SolverConstraint::Radius { value, .. }
        | SolverConstraint::CurveDistance { value, .. }
        | SolverConstraint::ArcLength { value, .. } => Some(Unit::Length(value.mm)),
        SolverConstraint::Angle { value, .. } | SolverConstraint::AngleLines { value, .. } => {
            Some(Unit::Angle(value.to_radians()))
        }
        SolverConstraint::Coincident { .. }
        | SolverConstraint::Horizontal(_)
        | SolverConstraint::Vertical(_)
        | SolverConstraint::Orientation { .. }
        | SolverConstraint::Parallel { .. }
        | SolverConstraint::Perpendicular { .. }
        | SolverConstraint::EqualLength { .. }
        | SolverConstraint::Collinear { .. }
        | SolverConstraint::Midpoint { .. }
        | SolverConstraint::Turned(_)
        | SolverConstraint::MidpointOnArc { .. }
        | SolverConstraint::TangentLine { .. }
        | SolverConstraint::TangentCircles { .. }
        | SolverConstraint::Symmetric { .. }
        | SolverConstraint::Image { .. }
        | SolverConstraint::PointOnLine { .. }
        | SolverConstraint::EqualRadius { .. }
        | SolverConstraint::PointOnCircle { .. }
        | SolverConstraint::Concentric { .. }
        | SolverConstraint::PointOnEllipse { .. }
        | SolverConstraint::PointOnCurve { .. }
        | SolverConstraint::TangentCurves { .. } => None,
    }
}

/// The reading of every constraint that carries a value, in the order of `constraints`. Only those are measured, over
/// a layout of the points they name and the radii of those points: what a row reads. On the case example a solve of
/// "Sketch 26" laid out all its 576 points to read the values of a few dimensions, two solves a frame of a drag.
pub(crate) fn readings(points: &[PointVar], radii: &[RadiusVar], constraints: &[&KeyedConstraint]) -> Vec<Reading> {
    let valued: Vec<&KeyedConstraint> =
        constraints.iter().copied().filter(|k| value_of(&k.constraint).is_some()).collect();
    if valued.is_empty() {
        return Vec::new();
    }
    let named: BTreeSet<PointKey> = valued.iter().flat_map(|k| points_of(&k.constraint)).collect();
    let points: Vec<PointVar> = points.iter().filter(|p| named.contains(&p.key)).copied().collect();
    let radii: Vec<RadiusVar> = radii.iter().filter(|r| named.contains(&r.centre)).copied().collect();
    let measured = rows_of(&points, &radii, &valued);
    valued
        .iter()
        .zip(measured)
        .filter_map(|(keyed, rows)| {
            let residual = rows.first().copied()?;
            let value = match value_of(&keyed.constraint)? {
                Unit::Length(mm) => ReadValue::Length(Length::mm(mm + residual)),
                Unit::Angle(radians) => ReadValue::Angle(Angle::radians(radians + residual)),
            };
            Some(Reading { key: keyed.key, value })
        })
        .collect()
}

/// WHAT A CONSTRAINT MEASURES where `problem` puts its points and radii: the value its row reads (the value asked plus
/// its residual) - the one measure a dimension is laid at, read again after a solve and shown by. `None` for a
/// constraint that carries no value, names a point or a radius the problem does not have, or reads no finite number.
#[must_use]
pub fn measure(problem: &SketchProblem, constraint: &SolverConstraint) -> Option<ReadValue> {
    let keyed =
        KeyedConstraint { key: ConstraintKey { raw: u64::MAX }, constraint: constraint.clone(), role: Role::Driving };
    let value = readings(&problem.points, &problem.radii, &[&keyed]).first()?.value;
    let finite = match value {
        ReadValue::Length(length) => length.mm.is_finite(),
        ReadValue::Angle(angle) => angle.to_radians().is_finite(),
    };
    finite.then_some(value)
}
