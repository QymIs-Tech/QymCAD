//! Fits of planes, circles, spheres and of the line a family of lines meets: the one place where scattered points
//! become a surface.
//!
//! Every fit is closed form (an eigenvector or one linear solve), never an iteration: the refinement of a first fit
//! belongs to the caller, which knows what tolerance the points carry. Every fit refuses its degenerate input with
//! `None` instead of returning a surface pinned by rounding noise: collinear points have no plane, coplanar points no
//! sphere, lines through one point no common line. "Degenerate" is decided by [`tol::RANK`] on the eigenvalues of
//! the points' scatter, a share of the largest, so the answer does not change when the points are scaled.

use crate::linalg::{self, DenseMatrix, Eigen3, Equations, Place};
use crate::{Angle, AxisLine, Frame3, Length, Matrix3, Plane, Point2, Point3, Unit3, Vec3, tol};

/// A circle fitted about a given axis direction: what the points of a rim or of a cylinder's wall dropped across the
/// axis lie on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CircleFit {
    centre: Point3,
    axis: Unit3,
    radius: Length,
    spread: Length,
}

/// A plane fitted through points of a planar face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaneFit {
    plane: Plane,
    spread: Length,
}

/// The line met by a family of lines: the axis of a surface of revolution found from the lines of its normals.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineFit {
    line: AxisLine,
    spread: Length,
}

/// A sphere fitted through points of a spherical face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SphereFit {
    centre: Point3,
    radius: Length,
    spread: Length,
}

impl PlaneFit {
    /// The plane: through the mean of the points, its normal turned by their order (see [`plane`]).
    #[must_use]
    pub fn plane(self) -> Plane {
        self.plane
    }

    /// The root mean square distance of the points from the plane. The caller judges with it whether the points were
    /// a plane at all: the fit accepts any scatter that is not on one line.
    #[must_use]
    pub fn spread(self) -> Length {
        self.spread
    }
}

impl LineFit {
    /// The line: through the point nearest the mean of the given lines' origins.
    #[must_use]
    pub fn line(self) -> AxisLine {
        self.line
    }

    /// The root mean square distance of the given lines from the found one (along their common normal, or across
    /// for a parallel line). Zero for the normals of an exact surface of revolution.
    #[must_use]
    pub fn spread(self) -> Length {
        self.spread
    }
}

impl CircleFit {
    /// The centre: on the fitted axis, at the mean height of the points along it.
    #[must_use]
    pub fn centre(self) -> Point3 {
        self.centre
    }

    /// The axis direction, as given to [`circle_about`].
    #[must_use]
    pub fn axis(self) -> Unit3 {
        self.axis
    }

    /// The fitted axis as a line: through [`CircleFit::centre`] along [`CircleFit::axis`].
    #[must_use]
    pub fn axis_line(self) -> AxisLine {
        AxisLine { origin: self.centre, direction: self.axis }
    }

    /// The radius, greater than [`tol::SAME_POINT`].
    #[must_use]
    pub fn radius(self) -> Length {
        self.radius
    }

    /// The root mean square distance of the points from the circle, measured across the axis. The caller judges with
    /// it whether the points were a circle at all: the fit accepts any scatter that is not on one line.
    #[must_use]
    pub fn spread(self) -> Length {
        self.spread
    }
}

impl SphereFit {
    /// The centre.
    #[must_use]
    pub fn centre(self) -> Point3 {
        self.centre
    }

    /// The radius, greater than [`tol::SAME_POINT`].
    #[must_use]
    pub fn radius(self) -> Length {
        self.radius
    }

    /// The root mean square distance of the points from the sphere. A flat patch with a round rim lies on endless
    /// spheres and is refused as coplanar; a cylinder's two rims lie on one sphere exactly, so a tight spread alone
    /// does not make a face spherical: the caller also checks that the face normals point away from
    /// [`SphereFit::centre`].
    #[must_use]
    pub fn spread(self) -> Length {
        self.spread
    }
}

/// The fewest lines that pin down one line meeting them all. A line has four degrees of freedom and four lines in
/// general position are met by two lines, so five are the least that leave one.
const LINES_FOR_AN_AXIS: usize = 5;

/// The plane nearest the points in the least squares sense: through their mean, square to the direction they spread
/// least along.
///
/// The normal is turned to agree with the order of the points: when they run round a face counter-clockwise seen
/// from the normal's side, the normal is the face's outward one. `None` for fewer than three points, a non-finite
/// point, or points on one line (any plane through the line fits them).
#[must_use]
pub fn plane(points: &[Point3]) -> Option<PlaneFit> {
    if points.len() < 3 {
        return None;
    }
    let centre = mean(points.iter().copied())?;
    let spread = linalg::symmetric_eigen(scatter(points.iter().map(|p| *p - centre))).ok()?;
    if collinear(&spread) {
        return None;
    }
    let found = Plane { origin: centre, normal: by_winding(spread.vectors.smallest, points, centre) };
    Some(PlaneFit { plane: found, spread: Length::mm(rms(points.iter().map(|p| found.depth(*p)))) })
}

/// The circle the points lie on when dropped across the axis direction: the algebraic fit
/// `x^2 + y^2 + D x + E y + F = 0`, linear in `D`, `E`, `F` and exact for points on a circle.
///
/// Only a direction is taken; where the axis runs is what the fit finds, because the axis a caller has is usually the
/// scatter direction of the face normals, and the centroid of a part of a cylinder's face is not on its axis. The
/// centre is placed at the mean height of the points along the axis. `None` for fewer than three points, a
/// non-finite point, points that drop onto one line, or a circle smaller than [`tol::SAME_POINT`].
#[must_use]
pub fn circle_about(points: &[Point3], axis: Unit3) -> Option<CircleFit> {
    if points.len() < 3 {
        return None;
    }
    let centre = mean(points.iter().copied())?;
    let frame = Frame3::from_normal(Plane { origin: centre, normal: axis }, Angle::ZERO);
    let flat: Vec<Point2> = points.iter().map(|p| frame.project(*p)).collect();
    let across = linalg::symmetric_eigen(scatter(flat.iter().map(|q| Vec3 { x: q.x, y: q.y, z: 0.0 }))).ok()?;
    if collinear(&across) {
        return None;
    }
    let rows: Vec<Vec<f64>> = flat.iter().map(|q| vec![q.x, q.y, 1.0]).collect();
    let sides: Vec<f64> = flat.iter().map(|q| -q.to_vec().dot(q.to_vec())).collect();
    let solved = linalg::least_squares(
        Equations { matrix: &DenseMatrix::from_rows(&rows)?, sides: &DenseMatrix::column(&sides) },
        tol::RANK,
    )
    .ok()?;
    let unknown = |row: usize| solved.get(Place { row, column: 0 });
    let middle = Point2 { x: -unknown(0)? / 2.0, y: -unknown(1)? / 2.0 };
    let radius = positive_root(middle.to_vec().dot(middle.to_vec()) - unknown(2)?)?;
    let spread = rms(flat.iter().map(|q| q.distance(middle) - radius));
    Some(CircleFit { centre: frame.lift(middle), axis, radius: Length::mm(radius), spread: Length::mm(spread) })
}

/// The algebraic sphere through the points: `|p|^2 + D . p + E = 0`, linear in the centre and in `E`, solved by least
/// squares over the points taken about their mean (which keeps the system well conditioned far from the origin).
///
/// `None` for fewer than four points, a non-finite point, coplanar points (a round rim lies on endless spheres: a flat
/// disc of radius 100 otherwise comes back as a sphere of radius 368 pinned by rounding noise), or a sphere smaller
/// than [`tol::SAME_POINT`].
#[must_use]
pub fn sphere(points: &[Point3]) -> Option<SphereFit> {
    if points.len() < 4 {
        return None;
    }
    let centre = mean(points.iter().copied())?;
    let spread = linalg::symmetric_eigen(scatter(points.iter().map(|p| *p - centre))).ok()?;
    if coplanar(&spread) {
        return None;
    }
    let rows: Vec<Vec<f64>> = points.iter().map(|p| *p - centre).map(|d| vec![d.x, d.y, d.z, 1.0]).collect();
    let sides: Vec<f64> = points.iter().map(|p| *p - centre).map(|d| -d.dot(d)).collect();
    let solved = linalg::least_squares(
        Equations { matrix: &DenseMatrix::from_rows(&rows)?, sides: &DenseMatrix::column(&sides) },
        tol::RANK,
    )
    .ok()?;
    let unknown = |row: usize| solved.get(Place { row, column: 0 });
    let offset = Vec3 { x: -unknown(0)? / 2.0, y: -unknown(1)? / 2.0, z: -unknown(2)? / 2.0 };
    let radius = positive_root(offset.dot(offset) - unknown(3)?)?;
    let found = centre + offset;
    let worst = rms(points.iter().map(|p| p.distance(found) - radius));
    Some(SphereFit { centre: found, radius: Length::mm(radius), spread: Length::mm(worst) })
}

/// The one line every given line meets: the axis of a surface of revolution from the lines of its normals, the same
/// for a cylinder, a cone and a torus.
///
/// In Plucker coordinates a line `(a, M)` meets the line through `p` along `n` when `a . (p x n) + M . n = 0`, linear
/// in the six numbers. The moment `M` is solved for each direction `a` in closed form (least squares, the part of
/// `M` the normals do not see left at zero), which leaves a quadratic form in `a` alone; the axis direction is its
/// least eigenvector under `|a| = 1`. Fixing the length of `a` rather than of all six numbers keeps the answer
/// independent of where the points sit: with all six normalised a cylinder's normals also admit the line at infinity
/// along the axis, and the two answers mix.
///
/// `None` for fewer than five lines, a non-finite line, lines all parallel (a flat patch: they meet only at
/// infinity), or lines that do not pin one line down (all through one point, as the normals of a sphere: every line
/// through that point meets them).
#[must_use]
pub fn line_met_by(lines: &[AxisLine]) -> Option<LineFit> {
    if lines.len() < LINES_FOR_AN_AXIS {
        return None;
    }
    let origins: Vec<Point3> = lines.iter().map(|l| l.origin).collect();
    let middle = mean(origins.iter().copied())?;
    let mut normal_scatter = nalgebra::Matrix3::<f64>::zeros();
    let mut moment_scatter = nalgebra::Matrix3::<f64>::zeros();
    let mut cross_scatter = nalgebra::Matrix3::<f64>::zeros();
    for line in lines {
        let n = column(line.direction.get());
        let m = column((line.origin - middle).cross(line.direction.get()));
        normal_scatter += n * n.transpose();
        moment_scatter += m * m.transpose();
        cross_scatter += n * m.transpose();
    }
    let directions = linalg::symmetric_eigen(matrix_of(&normal_scatter)).ok()?;
    if collinear(&directions) {
        return None;
    }
    let inverse = pseudo_inverse(&directions);
    let reduced = moment_scatter - cross_scatter.transpose() * inverse * cross_scatter;
    let left = linalg::symmetric_eigen(matrix_of(&reduced)).ok()?;
    if left.values.middle <= tol::RANK.share * moment_scatter.trace() {
        return None;
    }
    let direction = left.vectors.smallest;
    let axis_moment = vec_of(&(-(inverse * cross_scatter * column(direction.get()))));
    let origin = middle + direction.get().cross(axis_moment);
    if !origin.is_finite() {
        return None;
    }
    let found = AxisLine { origin, direction };
    let miss = |line: &AxisLine| match found.direction.get().cross(line.direction.get()).unit() {
        Some(across) => (line.origin - found.origin).dot(across.get()),
        None => found.distance(line.origin),
    };
    Some(LineFit { line: found, spread: Length::mm(rms(lines.iter().map(miss))) })
}

/// True when a scatter has one direction only: its middle eigenvalue is lost against the largest by [`tol::RANK`].
/// Eigenvalues are compared, not their roots (the spreads): an eigenvalue carries a rounding of about 1e-16 of the
/// largest, and its root would carry 1e-8, above the cut.
fn collinear(spread: &Eigen3) -> bool {
    spread.values.middle <= tol::RANK.share * spread.values.largest
}

/// True when a scatter has no third direction, by the same rule as [`collinear`].
fn coplanar(spread: &Eigen3) -> bool {
    spread.values.smallest <= tol::RANK.share * spread.values.largest
}

/// The pseudo-inverse of a symmetric matrix from its eigenpairs: each eigenvalue above the rank cut inverted, the
/// rest dropped.
fn pseudo_inverse(spread: &Eigen3) -> nalgebra::Matrix3<f64> {
    let cut = tol::RANK.share * spread.values.largest;
    let pairs = [
        Eigenpair { value: spread.values.smallest, vector: spread.vectors.smallest },
        Eigenpair { value: spread.values.middle, vector: spread.vectors.middle },
        Eigenpair { value: spread.values.largest, vector: spread.vectors.largest },
    ];
    pairs.into_iter().filter(|pair| pair.value > cut).fold(nalgebra::Matrix3::zeros(), |sum, pair| {
        let v = column(pair.vector.get());
        sum + v * v.transpose() * (1.0 / pair.value)
    })
}

/// One eigenvalue with its eigenvector.
struct Eigenpair {
    value: f64,
    vector: Unit3,
}

/// The sum of `v v^T` over the vectors: the scatter matrix whose eigenvectors are the directions of spread.
#[must_use]
pub fn scatter(vectors: impl Iterator<Item = Vec3>) -> Matrix3 {
    let zero = Matrix3 { x: Vec3::ZERO, y: Vec3::ZERO, z: Vec3::ZERO };
    vectors.fold(zero, |sum, v| Matrix3 { x: sum.x + v * v.x, y: sum.y + v * v.y, z: sum.z + v * v.z })
}

/// A nalgebra matrix as the linear map [`linalg::symmetric_eigen`] takes.
fn matrix_of(m: &nalgebra::Matrix3<f64>) -> Matrix3 {
    Matrix3 {
        x: vec_of(&m.column(0).into_owned()),
        y: vec_of(&m.column(1).into_owned()),
        z: vec_of(&m.column(2).into_owned()),
    }
}

/// The mean of the points, or `None` for no points or a non-finite one. Running, so no count is converted to `f64`.
#[must_use]
pub fn mean(points: impl IntoIterator<Item = Point3>) -> Option<Point3> {
    let mut all = points.into_iter();
    let mut centre = all.next()?;
    let mut count = 1.0;
    for p in all {
        count += 1.0;
        centre += (p - centre) * (1.0 / count);
    }
    centre.is_finite().then_some(centre)
}

/// The normal turned to agree with the turn of the points about their centre (Newell's sum). Points without a turn
/// (an unordered scatter whose sum cancels) keep the normal as it came.
fn by_winding(normal: Unit3, points: &[Point3], centre: Point3) -> Unit3 {
    let Some(mut previous) = points.last().copied() else {
        return normal;
    };
    let mut turn = Vec3::ZERO;
    for p in points {
        turn += (previous - centre).cross(*p - centre);
        previous = *p;
    }
    if turn.dot(normal.get()) < 0.0 { normal.reversed() } else { normal }
}

/// The root mean square of the misses; zero for none. Running, so no count is converted to `f64`.
pub fn rms(misses: impl Iterator<Item = f64>) -> f64 {
    let mut mean_square = 0.0;
    let mut count = 0.0;
    for miss in misses {
        count += 1.0;
        mean_square += (miss * miss - mean_square) / count;
    }
    mean_square.sqrt()
}

/// The root of a squared radius, or `None` when it is not a finite circle above [`tol::SAME_POINT`].
fn positive_root(squared: f64) -> Option<f64> {
    let root = squared.max(0.0).sqrt();
    (root.is_finite() && root > tol::SAME_POINT.mm).then_some(root)
}

/// A displacement as a nalgebra column.
fn column(v: Vec3) -> nalgebra::Vector3<f64> {
    nalgebra::Vector3::new(v.x, v.y, v.z)
}

/// A nalgebra column as a displacement.
fn vec_of(v: &nalgebra::Vector3<f64>) -> Vec3 {
    Vec3 { x: v[0], y: v[1], z: v[2] }
}
