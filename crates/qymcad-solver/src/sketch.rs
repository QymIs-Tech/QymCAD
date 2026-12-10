//! THE SKETCH SOLVER: points and circle radii placed so that the constraints of a sketch hold.
//!
//! The unknowns are two coordinates of every free point and the radius of every circle ([`RadiusVar`], keyed by its
//! centre). A fixed point ([`Fixedness::Fixed`]) is not an unknown at all: it stays exactly where it stands, and
//! nothing measured from it drifts. Every constraint gives one or two residual rows; the rows of constraints on points
//! are differentiated analytically, the rows of constraints on curves of any kind (a spline, an ellipse) by central
//! differences with a relative step at places found once where the solve stands. That one Jacobian serves the solve,
//! the freedom count, the free points, the redundant constraints and the conflicts alike.
//!
//! [`solve`] is THE solve door: the sketch is split into parts no constraint ties together, each part is solved alone
//! by Levenberg-Marquardt with plain damping, whose elimination refuses a pivot under 1e-12, in stages - a settle
//! pulled softly towards where the sketch stands, a retry without the soft holds where they fought a dimension, a
//! polish, and a flip of an axis dimension to its other side - and the answers come back in the order of the parts.
//! [`diagnose`] is THE diagnostics door: the freedom left, the free points, the redundant and the contradictory
//! constraints, from the rank of that Jacobian at a solution, remembered part by part.

mod answers;
mod curve_rows;
mod curves;
mod echelon;
mod focus;
mod freedom;
mod kept;
mod layout;
mod linear;
mod measure;
mod memory;
mod parts;
mod plain;
mod rows;
mod run;
mod said;
mod system;
mod touch;

use qymcad_curve2::{Closure, NodeTangents, Winding};
use qymcad_math::lm::Clock;
use qymcad_math::{Angle, Length, Point2};
use qymcad_threads::ThreadBudget;

pub use answers::{
    ConflictSet, ConstraintResidual, ConstraintRows, CurvePair, CurvesApart, Diagnosis, DistanceEnds, Freedom, Unknown,
};
pub use focus::{PartPlaces, SketchSize, part_holding, solve_part};
pub use freedom::{
    DiagnosisMemo, checks_standing, conflicts_standing, diagnose, diagnose_standing, freedom_taken, residuals,
    residuals_standing,
};
pub use kept::{KeptLayout, Touched};
pub use linear::{RunAt, constraint_rows, constraint_rows_at};
pub use measure::measure;
pub use run::solve;
pub use touch::{DistanceSide, SidesApart, distance_ends, least_apart, touching_places};

/// The key of a sketch point, passed through unchanged: the document's id of the point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PointKey {
    /// The caller's number.
    pub raw: u64,
}

/// The key of a constraint, passed through unchanged: the document's id of the constraint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ConstraintKey {
    /// The caller's number.
    pub raw: u64,
}

/// Whether a point is an unknown of the solve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fixedness {
    /// The solve may move it.
    Free,
    /// It stays where it stands: an anchor, a projected point, the origin.
    Fixed,
}

/// A point of the sketch where it stands now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointVar {
    /// Its key.
    pub key: PointKey,
    /// Where it stands.
    pub at: Point2,
    /// Whether the solve may move it.
    pub fixed: Fixedness,
}

/// The radius of a circle or an arc as an unknown of the solve, keyed by its centre (every circle owns its centre).
/// A radius is an unknown on a par with a coordinate: that is what makes the freedom count, tangency and equal radii
/// come out right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RadiusVar {
    /// The centre of the circle.
    pub centre: PointKey,
    /// The radius now.
    pub value: Length,
}

/// A straight run between two points, from `from` to `to`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineKeys {
    /// The first end.
    pub from: PointKey,
    /// The second end.
    pub to: PointKey,
}

/// An arc of a circle by its centre and its ends, run from `start` to `end` the way `winding` says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArcKeys {
    /// The centre.
    pub centre: PointKey,
    /// The end it runs from.
    pub start: PointKey,
    /// The end it runs to.
    pub end: PointKey,
    /// Which way it runs.
    pub winding: Winding,
}

/// An ellipse by its centre and the ends of its two semi-axes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EllipseKeys {
    /// The centre.
    pub centre: PointKey,
    /// The end of the major semi-axis.
    pub major: PointKey,
    /// The end of the minor semi-axis.
    pub minor: PointKey,
}

/// The run of an arc of an ellipse between two points on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EllipseSpan {
    /// The end it runs from.
    pub from: PointKey,
    /// The end it runs to.
    pub to: PointKey,
    /// Which way it runs.
    pub winding: Winding,
}

/// A spline through sketch points as it stands for a solve.
#[derive(Clone, Debug, PartialEq)]
pub struct SplineVar {
    /// The nodes, in order; at least two.
    pub nodes: Vec<PointKey>,
    /// The tangents a node is held by, one entry per node; `None` leaves the node free.
    pub handles: Vec<Option<NodeTangents>>,
    /// Whether the spline closes through its first node.
    pub closure: Closure,
}

/// A curve of the sketch a constraint names, of any kind, by the points it stands on.
#[derive(Clone, Debug, PartialEq)]
pub enum CurveVar {
    /// A point, where a distance is measured from a point to a curve.
    Point {
        /// The point.
        point: PointKey,
    },
    /// A line between its ends; read along the whole straight it lies on where a distance or a touching is measured.
    Line(LineKeys),
    /// A whole circle; its radius is the [`RadiusVar`] of its centre.
    Circle {
        /// The centre.
        centre: PointKey,
    },
    /// An arc of a circle as drawn between its ends.
    Arc(ArcKeys),
    /// An ellipse, whole or as drawn between the ends of its span.
    Ellipse {
        /// Its frame.
        ellipse: EllipseKeys,
        /// The run of an arc of it; `None` for the whole ellipse.
        span: Option<EllipseSpan>,
    },
    /// A spline through sketch points.
    Spline(SplineVar),
}

/// Which way an axis-bound distance is measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DistanceAxis {
    /// The straight distance between the points.
    Direct,
    /// The distance along the X axis of the sketch.
    AlongX,
    /// The distance along the Y axis of the sketch.
    AlongY,
}

/// Where a tangent dimension meets a circle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RimSide {
    /// At the centre itself: an ordinary point.
    Centre,
    /// On the rim nearer the other end.
    Near,
    /// On the rim farther from the other end.
    Far,
}

/// One end of a tangent dimension: a centre and where on its circle the dimension stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rim {
    /// The centre of the circle (or the point, for [`RimSide::Centre`]).
    pub centre: PointKey,
    /// Where on the circle.
    pub side: RimSide,
}

/// How two circles touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    /// From outside: the centres stand the sum of the radii apart.
    Outside,
    /// One inside the other: the centres stand the difference of the radii apart.
    Inside,
}

/// Where two curves touch, a place along each, as a share of the curve from its start (0) to its end (1). Places
/// below 0 or above 1 stand on the tangent past an end of an open curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TouchPlaces {
    /// The place along the first curve.
    pub first: f64,
    /// The place along the second curve.
    pub second: f64,
}

/// THE CONSTRAINTS OF A SKETCH, every kind the solver holds. Values are already evaluated: a solver never sees a
/// formula.
#[derive(Clone, Debug, PartialEq)]
pub enum SolverConstraint {
    /// The two points are one.
    Coincident {
        /// One point.
        first: PointKey,
        /// The other.
        second: PointKey,
    },
    /// The two ends stand at one height.
    Horizontal(LineKeys),
    /// The two ends stand on one vertical.
    Vertical(LineKeys),
    /// The side from `from` to `to` stands at `angle` to the X axis: the turn of a rectangle, held by the rectangle
    /// itself. Linear in the points, and at 0 deg exactly a [`SolverConstraint::Horizontal`].
    Orientation {
        /// The side.
        side: LineKeys,
        /// Its turn from the X axis.
        angle: Angle,
    },
    /// The distance between two points.
    Distance {
        /// The two points.
        between: LineKeys,
        /// How it is measured.
        along: DistanceAxis,
        /// The distance.
        value: Length,
    },
    /// The distance between two centres, measured to their rims: `|c2 - c1| -+ r1 -+ r2`.
    EdgeDistance {
        /// One end.
        first: Rim,
        /// The other end.
        second: Rim,
        /// The distance.
        value: Length,
    },
    /// The two lines run parallel.
    Parallel {
        /// One line.
        first: LineKeys,
        /// The other.
        second: LineKeys,
    },
    /// The two lines stand square.
    Perpendicular {
        /// One line.
        first: LineKeys,
        /// The other.
        second: LineKeys,
    },
    /// The two lines are equally long.
    EqualLength {
        /// One line.
        first: LineKeys,
        /// The other.
        second: LineKeys,
    },
    /// Both ends of the second line lie on the straight of the first.
    Collinear {
        /// The line whose straight is held.
        first: LineKeys,
        /// The line laid on it.
        second: LineKeys,
    },
    /// The angle at `vertex` between the rays to `first_arm` and `second_arm`, between 0 and 180 deg.
    Angle {
        /// The vertex.
        vertex: PointKey,
        /// The end of one arm.
        first_arm: PointKey,
        /// The end of the other arm.
        second_arm: PointKey,
        /// The angle.
        value: Angle,
    },
    /// The angle between the directions of two lines that share no vertex.
    AngleLines {
        /// One line.
        first: LineKeys,
        /// The other.
        second: LineKeys,
        /// The angle.
        value: Angle,
    },
    /// `to` stands where `from` stands turned about `centre` by `turn`, counter-clockwise: the next corner of a regular
    /// polygon from one, `turn` 360 deg / n. Linear in the points. The count of corners is the person's alone: a polygon
    /// held by equal sides on its circle alone could fold its corners back on one another, and a corner dragged through
    /// the centre folded it. Reported behaviour: a polygon dragged by a corner fell apart.
    Turned(Turning),
    /// `point` is the middle of the line `of`.
    Midpoint {
        /// The point held.
        point: PointKey,
        /// The line.
        of: LineKeys,
    },
    /// `point` is the middle of the arc `of`: on its circle, at equal angles from its two ends. Reported behaviour: a
    /// midpoint could not be put on an arc at all.
    MidpointOnArc {
        /// The point held.
        point: PointKey,
        /// The arc.
        of: ArcKeys,
    },
    /// The line touches the circle of `centre`: the distance of the centre from its straight is the radius.
    TangentLine {
        /// The line.
        line: LineKeys,
        /// The centre of the circle; its [`RadiusVar`] is the radius.
        centre: PointKey,
    },
    /// Two circles touch.
    TangentCircles {
        /// The centre of one.
        first: PointKey,
        /// The centre of the other.
        second: PointKey,
        /// How they touch.
        touch: Touch,
    },
    /// The two points of `pair` stand mirrored about the straight of `axis`.
    Symmetric {
        /// The mirrored points.
        pair: LineKeys,
        /// The axis.
        axis: LineKeys,
    },
    /// `image` stands where `map` takes `source`: a copy of a pattern held to its source, so the copy follows when the
    /// source is edited and a size given to the copy sizes the source, as a pattern of pro CAD holds its instances.
    /// Linear in the points.
    Image {
        /// The point of the source.
        source: PointKey,
        /// The point of the copy.
        image: PointKey,
        /// The rigid map of the instance: a shift for a linear pattern, a turn about the centre for a circular one.
        map: qymcad_curve2::Map2,
    },
    /// `point` lies on the straight of `line`.
    PointOnLine {
        /// The point.
        point: PointKey,
        /// The line.
        line: LineKeys,
    },
    /// The signed distance of `point` from the straight of `line`, positive to its left: the side is kept, so a solve
    /// never mirrors the point across the line.
    DistanceToLine {
        /// The point.
        point: PointKey,
        /// The line.
        line: LineKeys,
        /// The signed distance.
        value: Length,
    },
    /// The radius of the circle of `centre`.
    Radius {
        /// The centre.
        centre: PointKey,
        /// The radius (a diameter is halved by the caller).
        value: Length,
    },
    /// The two circles have equal radii.
    EqualRadius {
        /// The centre of one.
        first: PointKey,
        /// The centre of the other.
        second: PointKey,
    },
    /// `point` lies on the circle of `centre`; it keeps the ends of an arc on its circle.
    PointOnCircle {
        /// The point.
        point: PointKey,
        /// The centre.
        centre: PointKey,
    },
    /// The two centres are one.
    Concentric {
        /// One centre.
        first: PointKey,
        /// The other.
        second: PointKey,
    },
    /// `point` lies on the ellipse; it keeps the ends of an arc of an ellipse on its ellipse.
    PointOnEllipse {
        /// The point.
        point: PointKey,
        /// The ellipse.
        ellipse: EllipseKeys,
    },
    /// `point` lies on the curve, of any kind.
    PointOnCurve {
        /// The point.
        point: PointKey,
        /// The curve.
        curve: CurveVar,
    },
    /// The two curves touch: they meet where they run the same way.
    TangentCurves {
        /// One curve.
        first: CurveVar,
        /// The other.
        second: CurveVar,
        /// Where they touched after the last solve: of several places of touching, the nearest to it is taken.
        near: Option<TouchPlaces>,
        /// The end of one of them the two touch at: then the ways of the two are held alike there, the end being held
        /// on the other curve by a constraint of its own.
        at_end: Option<PointKey>,
    },
    /// The least distance between a point or a curve and a curve.
    CurveDistance {
        /// A point or a curve.
        from: CurveVar,
        /// A curve.
        to: CurveVar,
        /// The distance.
        value: Length,
    },
    /// The length of the arc, radius times swept angle.
    ArcLength {
        /// The arc.
        arc: ArcKeys,
        /// The length.
        value: Length,
    },
}

/// What a constraint is to the sketch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Put by the person: it holds the geometry and is reported when redundant.
    Driving,
    /// Implied by an entity (the ends of an arc on its circle): it holds the geometry and is never reported redundant.
    Intrinsic,
    /// A reference dimension: it holds nothing and only reads its value back ([`Reading`]).
    Reference,
}

/// A constraint with its key and its role.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyedConstraint {
    /// The caller's key.
    pub key: ConstraintKey,
    /// What it holds.
    pub constraint: SolverConstraint,
    /// What it is to the sketch.
    pub role: Role,
}

/// A sketch as the solver sees it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SketchProblem {
    /// Every point, once.
    pub points: Vec<PointVar>,
    /// Every circle radius, once per centre.
    pub radii: Vec<RadiusVar>,
    /// Every constraint.
    pub constraints: Vec<KeyedConstraint>,
}

/// A point led by the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drag {
    /// The point.
    pub point: PointKey,
    /// Where the pointer is.
    pub to: Point2,
}

/// What a solve does with the size of a circle no constraint sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SizeHold {
    /// Held softly where it stood, so a circle tied to lines that move goes with them.
    Held,
    /// Left free as a position is: a frame of a drag, which must come out the same whatever part the drag keeps.
    Free,
}

/// What a solve may spend: steps of each run and the caller's clock for the whole solve.
#[derive(Clone, Copy)]
pub struct Budget<'c> {
    /// The most Levenberg-Marquardt steps of one run. The steps make the answer; the clock only stops it early.
    pub steps: u32,
    /// The caller's clock, asked before every part and every step. A solve whose answer is built or saved passes a
    /// clock that never runs out ([`qymcad_math::lm::NoDeadline`]): cut by time, the answer would depend on how fast
    /// and how busy the machine is.
    pub clock: &'c (dyn Clock + Sync),
}

impl Budget<'_> {
    /// The steps of a run of a whole solve. Measured: 120 settle every example sketch, and a circle with a new
    /// diameter takes 5 of them.
    pub const WHOLE_STEPS: u32 = 120;
    /// The steps of a run of a frame of a drag: the release solves in full, and every frame starts from the last.
    pub const FRAME_STEPS: u32 = 40;
}

/// What a solve is asked to do.
#[derive(Clone, Copy)]
pub struct SolveRequest<'c> {
    /// A point led by the pointer; only its part is solved.
    pub drag: Option<Drag>,
    /// What the solve may spend.
    pub budget: Budget<'c>,
    /// What happens to sizes no constraint sets.
    pub sizes: SizeHold,
    /// The thread budget the parts spread over, through [`ThreadBudget::map`]. The answer does not depend on it.
    pub threads: &'c ThreadBudget,
}

/// A part of a sketch, named by the first of its points in the order of the problem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartId {
    /// The first point of the part.
    pub first: PointKey,
}

/// Why a part has no answer of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartFailure {
    /// The solve of the part came to numbers that are not finite; the part is left as it stood.
    NotFinite,
    /// A radius came out at or under zero; the part is left as it stood.
    RadiusNotPositive,
    /// The solve of the part unwound; the part is left as it stood and the other parts keep their answers.
    Unwound,
}

/// What became of one part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PartOutcome {
    /// Its constraints hold.
    Solved,
    /// Its constraints do not all hold: the least residual reachable is left.
    NotSolved,
    /// The clock ran out while it was solved: it keeps the best it reached.
    Cut,
    /// The clock ran out before it was begun: it is left as it stood.
    NotBegun,
    /// A drag solved another part; this one is left as it stood.
    Untouched,
    /// It has no answer.
    Failed {
        /// Why.
        failure: PartFailure,
    },
}

impl PartOutcome {
    /// Whether a part of this outcome had its residual read: every part but one a drag left untouched.
    #[must_use]
    pub fn reads_residual(self) -> bool {
        match self {
            PartOutcome::Untouched => false,
            PartOutcome::Solved
            | PartOutcome::NotSolved
            | PartOutcome::Cut
            | PartOutcome::NotBegun
            | PartOutcome::Failed { .. } => true,
        }
    }
}

/// The report of one part.
#[derive(Clone, Debug, PartialEq)]
pub struct PartReport {
    /// Which part.
    pub id: PartId,
    /// Its points, in the order of the part: shared by every report of the part a kept split gives
    /// ([`KeptLayout`]).
    pub points: std::sync::Arc<[PointKey]>,
    /// The length of the residual vector of its constraints, as returned; none for a part left untouched
    /// ([`PartOutcome::Untouched`]): a drag asks its own part alone and leaves the others unread.
    pub residual: Option<f64>,
    /// What became of it.
    pub outcome: PartOutcome,
}

/// THE VERDICT OF A SOLVE, compared with what was asked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SolveVerdict {
    /// Every constraint holds.
    Solved,
    /// Some constraint does not hold; the residual of all of them together.
    NotSolved {
        /// The length of the residual vector of every constraint.
        residual: f64,
    },
    /// The clock ran out: these parts were not solved to the end.
    OutOfTime {
        /// How many parts were cut or not begun.
        parts_left: u32,
    },
    /// A part has no answer; it is left as it stood.
    PartFailed {
        /// The first such part.
        part: PartId,
        /// Why.
        failure: PartFailure,
    },
}

/// A measured value of a constraint that carries one: a reference dimension's reading, and the value a driving one
/// actually reached.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReadValue {
    /// A length.
    Length(Length),
    /// An angle.
    Angle(Angle),
}

/// The value a constraint measures at the solution.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    /// The constraint.
    pub key: ConstraintKey,
    /// What it measures.
    pub value: ReadValue,
}

/// The geometry a solve came to: points and radii in the order of the problem, and the readings.
#[derive(Clone, Debug, PartialEq)]
pub struct SolvedGeometry {
    /// Where each point of the problem stands, in the order of [`SketchProblem::points`].
    pub points: Vec<Point2>,
    /// Each radius of the problem, in the order of [`SketchProblem::radii`].
    pub radii: Vec<Length>,
    /// The value of every constraint that carries one, in the order of the constraints.
    pub readings: Vec<Reading>,
}

/// THE ANSWER OF A SOLVE. The geometry is reached only through [`SketchSolution::result`], which says first whether
/// it holds.
#[derive(Clone, Debug, PartialEq)]
pub struct SketchSolution {
    geometry: SolvedGeometry,
    verdict: SolveVerdict,
    parts: Vec<PartReport>,
    refusals: Vec<SketchRefusal>,
}

/// The geometry of a solve, by its verdict.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SketchResult<'s> {
    /// Every constraint holds.
    Solved {
        /// The geometry.
        geometry: &'s SolvedGeometry,
    },
    /// Not every constraint holds, or not every part was solved: the best reached, and why it falls short.
    Unsolved {
        /// The best geometry reached; failed and unbegun parts stand as they were given.
        best: &'s SolvedGeometry,
        /// Why it falls short.
        verdict: &'s SolveVerdict,
    },
}

impl SketchSolution {
    /// The geometry, by its verdict.
    #[must_use]
    pub fn result(&self) -> SketchResult<'_> {
        match self.verdict {
            SolveVerdict::Solved => SketchResult::Solved { geometry: &self.geometry },
            SolveVerdict::NotSolved { .. } | SolveVerdict::OutOfTime { .. } | SolveVerdict::PartFailed { .. } => {
                SketchResult::Unsolved { best: &self.geometry, verdict: &self.verdict }
            }
        }
    }

    /// The verdict.
    #[must_use]
    pub fn verdict(&self) -> SolveVerdict {
        self.verdict
    }

    /// What became of each part, in the order of the parts.
    #[must_use]
    pub fn parts(&self) -> &[PartReport] {
        &self.parts
    }

    /// How many parts the solve left unsolved: their constraints do not all hold, the clock ran out in them or before
    /// them, or they have no answer. A part a drag did not touch is not counted: it stands as it was, solved or not,
    /// and the drag asked nothing of it. What the line of a sketch says beside its freedom.
    #[must_use]
    pub fn unsolved_parts(&self) -> u32 {
        let unsolved = self.parts.iter().filter(|part| match part.outcome {
            PartOutcome::Solved | PartOutcome::Untouched => false,
            PartOutcome::NotSolved | PartOutcome::Cut | PartOutcome::NotBegun | PartOutcome::Failed { .. } => true,
        });
        qymcad_value::count32(unsolved.count())
    }

    /// What of the problem the solve could not take: constraints naming points it does not have, repeated keys.
    #[must_use]
    pub fn refusals(&self) -> &[SketchRefusal] {
        &self.refusals
    }
}

/// What of a sketch problem a solve could not take. The rest is solved; what is refused is left as it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SketchRefusal {
    /// A constraint names a point the problem does not have.
    UnknownPoint {
        /// The constraint.
        constraint: ConstraintKey,
        /// The point.
        point: PointKey,
    },
    /// A constraint needs the radius of a circle whose centre has no [`RadiusVar`].
    NoRadius {
        /// The constraint.
        constraint: ConstraintKey,
        /// The centre.
        centre: PointKey,
    },
    /// A constraint names a spline of fewer than two nodes, or one no spline runs through.
    UnreadableSpline {
        /// The constraint.
        constraint: ConstraintKey,
    },
    /// Two points of the problem have one key; the second is left out.
    DuplicatePoint {
        /// The key.
        point: PointKey,
    },
    /// Two radii of the problem have one centre; the second is left out.
    DuplicateRadius {
        /// The centre.
        centre: PointKey,
    },
    /// A radius whose centre is not a point of the problem; it is left as it stands.
    RadiusWithoutPoint {
        /// The centre.
        centre: PointKey,
    },
    /// A point whose coordinates are not finite; it is left out, and so is every constraint naming it.
    PointNotFinite {
        /// The point.
        point: PointKey,
    },
}

/// A corner turned about a centre into the next ([`SolverConstraint::Turned`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turning {
    /// The centre.
    pub centre: PointKey,
    /// The corner turned.
    pub from: PointKey,
    /// The corner it gives.
    pub to: PointKey,
    /// The turn, counter-clockwise.
    pub turn: Angle,
}
