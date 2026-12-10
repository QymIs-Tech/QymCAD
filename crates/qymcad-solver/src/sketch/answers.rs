//! The answers of the sketch diagnostics and queries: the freedom left, the conflicts, the residual of each
//! constraint, the rows and their Jacobian, the touching places and the ends of a least distance.

use qymcad_math::Point2;
use qymcad_math::linalg::SparseRows;

use super::{ConstraintKey, CurveVar, PointKey, TouchPlaces};

/// The freedom a sketch has left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Freedom {
    /// Degrees of freedom left: unknowns less the rank of the constraint rows.
    pub free: u32,
    /// Constraint rows that follow from the others: rows less the rank.
    pub redundant: u32,
}

/// Constraints that cannot hold together: removing any one of them, or making it a reference, frees the rest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConflictSet {
    /// The constraints, by key, ascending.
    pub constraints: Vec<ConstraintKey>,
}

/// What [`diagnose`](super::diagnose) finds in a sketch at a solution.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Diagnosis {
    /// The freedom left.
    pub freedom: Freedom,
    /// The points some motion the constraints allow moves, in the order of the problem.
    pub free_points: Vec<PointKey>,
    /// The circles whose radius some motion the constraints allow changes, each by its centre, in the order of the
    /// problem: a circle whose centre is held may still grow.
    pub free_radii: Vec<PointKey>,
    /// The driving constraints whose removal frees nothing, ascending; counted only where the rows exceed the rank. A
    /// constraint of a contradiction may be among them as well: it is both.
    pub redundant: Vec<ConstraintKey>,
    /// The sets of driving constraints that contradict each other: one for each sum of rows whose values cancel while
    /// its residual stays, each set once.
    pub conflicts: Vec<ConflictSet>,
}

/// The residual of one constraint at a solution.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConstraintResidual {
    /// The constraint.
    pub key: ConstraintKey,
    /// The length of its residual rows.
    pub residual: f64,
}

/// Two curves of a sketch whose touching places are asked ([`touching_places`](super::touching_places)).
#[derive(Clone, Debug, PartialEq)]
pub struct CurvePair {
    /// One curve.
    pub first: CurveVar,
    /// The other.
    pub second: CurveVar,
    /// Where they touched last; of several places the nearest to it is taken.
    pub near: Option<TouchPlaces>,
}

/// A point or a curve and a curve whose least distance is drawn ([`distance_ends`](super::distance_ends)).
#[derive(Clone, Debug, PartialEq)]
pub struct CurvesApart {
    /// A point or a curve.
    pub from: CurveVar,
    /// A curve.
    pub to: CurveVar,
}

/// The two ends of a least distance, the first on [`CurvesApart::from`]: what a dimension of it is drawn between.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DistanceEnds {
    /// The end on the first.
    pub from: Point2,
    /// The end on the second.
    pub to: Point2,
}

/// What a column of the unknowns of a sketch is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unknown {
    /// The `x` of a free point.
    X(PointKey),
    /// The `y` of a free point.
    Y(PointKey),
    /// The radius of the circle of a centre.
    Radius(PointKey),
}

/// The rows of the constraints of a sketch where it stands ([`constraint_rows`](super::constraint_rows)).
#[derive(Clone, Debug, PartialEq)]
pub struct ConstraintRows {
    /// The residual of every row.
    pub values: Vec<f64>,
    /// The constraint of every row.
    pub owners: Vec<ConstraintKey>,
    /// The derivative of every row by every unknown.
    pub jacobian: SparseRows,
    /// What each column is.
    pub unknowns: Vec<Unknown>,
}
