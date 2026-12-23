//! The only linear algebra of the program: [`solve_spd`] (sparse Cholesky), [`least_squares`] (SVD with a relative
//! cut), [`rank`] (dependent rows, free columns) and [`symmetric_eigen`], over [`SparseRows`] (a matrix written as
//! [`Entry`] values, the form of a Jacobian) and [`DenseMatrix`].
//!
//! Every function is sequential and reads its input in a fixed order, so the same input gives the same bits at any
//! thread count. The sparse Cholesky and the SVD are faer's, which picks its vector instructions by the processor at
//! run time: two machines of different instruction sets can differ in the last bits.

use faer::linalg::solvers::Solve;
use faer::sparse::linalg::LltError;
use faer::sparse::{SparseColMat, Triplet};
use nalgebra::DMatrix;
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

use crate::{Matrix3, Relative, Unit3, Vec3};

mod rank;

pub use rank::{rank, rank_count, rank_with};

/// A share in a free column's motion smaller than this is dropped while the shares are carried down the echelon rows:
/// it is rounding of the elimination, and keeping it only grows the sums. A value an elimination step leaves within this
/// share of the larger of its two terms is the rounding of an exact cancellation and is zero, for the same reason.
const SHARE_NOISE: f64 = 1e-12;

/// A column moves when some motion the rows allow gives it a share above this. Shares are ratios of values of unit
/// rows, of the order of 1 where a column moves; 1e-6 stands six decades under that and far above the rounding of
/// the back substitution.
const MOVES_SHARE: f64 = 1e-6;

/// The number of rows and columns of a matrix.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Shape {
    /// Number of rows.
    pub rows: usize,
    /// Number of columns.
    pub columns: usize,
}

/// One place of a matrix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    /// The row, from 0.
    pub row: usize,
    /// The column, from 0.
    pub column: usize,
}

/// One value of a sparse matrix at its place. Entries at one place sum.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    /// The row, from 0.
    pub row: usize,
    /// The column, from 0.
    pub column: usize,
    /// The value added at that place.
    pub value: f64,
}

/// A sparse matrix built entry by entry, the form a Jacobian is written in.
///
/// The shape is at least the one it was made with and grows to cover every entry pushed, so an entry outside the
/// matrix cannot exist; a reader that expects a shape compares [`SparseRows::shape`] with it.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SparseRows {
    shape: Shape,
    entries: Vec<Entry>,
}

/// A dense matrix of `f64`.
#[derive(Clone, Debug, PartialEq)]
pub struct DenseMatrix {
    m: DMatrix<f64>,
}

/// Why a linear algebra request has no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinalgRefusal {
    /// The system is not symmetric positive definite: a zero or negative pivot met in the Cholesky factor.
    NotPositiveDefinite,
    /// A value of the input is NaN or infinite.
    NotFinite,
    /// The system is so close to singular that the solution is not finite, or the decomposition did not settle.
    Singular,
    /// The shapes of the two inputs do not fit each other (a system that is not square, a right side of another
    /// number of rows).
    Mismatched {
        /// The shape of the first input (the system).
        first: Shape,
        /// The shape of the second input (the right sides).
        second: Shape,
    },
}

impl Said for LinalgRefusal {
    fn phrase(&self) -> Phrase {
        match *self {
            LinalgRefusal::NotPositiveDefinite => Phrase::new(key!("math-linalg-not-positive-definite")),
            LinalgRefusal::NotFinite => Phrase::new(key!("math-linalg-not-finite")),
            LinalgRefusal::Singular => Phrase::new(key!("math-linalg-singular")),
            LinalgRefusal::Mismatched { first, second } => {
                with_shapes(Phrase::new(key!("math-linalg-mismatched")), &TwoShapes { first, second })
            }
        }
    }

    fn tone(&self) -> Tone {
        match self {
            LinalgRefusal::NotPositiveDefinite
            | LinalgRefusal::NotFinite
            | LinalgRefusal::Singular
            | LinalgRefusal::Mismatched { .. } => Tone::Error,
        }
    }
}

/// Two shapes that did not fit each other, as a refusal tells them.
pub(crate) struct TwoShapes {
    pub(crate) first: Shape,
    pub(crate) second: Shape,
}

/// `phrase` with the rows and columns of two shapes as counts: `first-rows`, `first-columns`, `second-rows`,
/// `second-columns`.
pub(crate) fn with_shapes(phrase: Phrase, shapes: &TwoShapes) -> Phrase {
    phrase
        .with("first-rows", Arg::count(shapes.first.rows))
        .with("first-columns", Arg::count(shapes.first.columns))
        .with("second-rows", Arg::count(shapes.second.rows))
        .with("second-columns", Arg::count(shapes.second.columns))
}

/// What [`rank`] finds in a set of rows.
#[derive(Clone, Debug, PartialEq)]
pub struct RankReport {
    /// The number of independent rows.
    pub rank: usize,
    /// One dependency for every row that follows from the others: as many as the rows less the rank.
    pub dependent_rows: Vec<Dependency>,
    /// For every column, whether some motion the rows allow moves it.
    pub column_freedom: Vec<ColumnFreedom>,
    /// The rows that became pivots, in the order taken: they alone hold the rank.
    pub pivot_rows: Vec<usize>,
}

/// What a rank elimination ([`rank_with`]) cuts at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RankCuts {
    /// A pivot is taken where its value is above this share of its row (the rows being of unit length).
    pub pivot: Relative,
    /// A row of a dependency counts as held by it where its factor is above this share of the largest factor.
    pub share: Relative,
    /// How the rows are brought to unit length.
    pub rows: RowLengths,
}

/// How the rows of a rank elimination come to unit length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RowLengths {
    /// Each row scaled to unit length here; a row shorter than this share of the longest counts as empty.
    Scaled {
        /// The share of the longest row under which a row counts as empty.
        empty: Relative,
    },
    /// The rows are of unit length as given: the caller scaled them, and they are taken bit for bit.
    Given,
}

impl RankCuts {
    /// One cut for all three, the rows scaled here: what [`rank`] eliminates with.
    #[must_use]
    pub fn uniform(cut: Relative) -> RankCuts {
        RankCuts { pivot: cut, share: cut, rows: RowLengths::Scaled { empty: cut } }
    }
}

/// A row that follows from the others, and the sum of rows that comes to nothing with it.
///
/// The factors are those of the rows scaled to unit length, so they say which rows stand together, not by how much
/// each one weighs.
#[derive(Clone, Debug, PartialEq)]
pub struct Dependency {
    /// The row left without a pivot.
    pub row: usize,
    /// The rows of the sum (the row itself included) with their factors, by row. Factors smaller than the cut share
    /// of the largest are left out.
    pub shares: Vec<RowShare>,
}

/// One row of a [`Dependency`] and its factor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowShare {
    /// The row.
    pub row: usize,
    /// Its factor in the sum.
    pub factor: f64,
}

/// Whether a column (an unknown) can move while every row holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColumnFreedom {
    /// No motion the rows allow moves it.
    Held,
    /// Some motion the rows allow moves it.
    Moves,
}

/// Three values of one kind in ascending order of the eigenvalues they belong to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ascending<T> {
    /// Belongs to the smallest eigenvalue.
    pub smallest: T,
    /// Belongs to the middle eigenvalue.
    pub middle: T,
    /// Belongs to the largest eigenvalue.
    pub largest: T,
}

/// The eigenvalues of a symmetric 3x3 matrix and their unit eigenvectors, matched by name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eigen3 {
    /// The eigenvalues, ascending.
    pub values: Ascending<f64>,
    /// The eigenvector of each eigenvalue; the three are orthonormal.
    pub vectors: Ascending<Unit3>,
}

impl SparseRows {
    /// An empty matrix of at least `shape`.
    #[must_use]
    pub fn new(shape: Shape) -> SparseRows {
        SparseRows { shape, entries: Vec::new() }
    }

    /// Adds `entry`; the shape grows to cover it.
    pub fn push(&mut self, entry: Entry) {
        self.shape.rows = self.shape.rows.max(entry.row.saturating_add(1));
        self.shape.columns = self.shape.columns.max(entry.column.saturating_add(1));
        self.entries.push(entry);
    }

    /// The shape: the one given, grown to cover every entry.
    #[must_use]
    pub fn shape(&self) -> Shape {
        self.shape
    }

    /// The entries in the order they were pushed.
    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// True when every value is finite.
    #[must_use]
    pub fn is_finite(&self) -> bool {
        self.entries.iter().all(|e| e.value.is_finite())
    }

    /// The matrix as a dense one, entries at one place summed in the order they were pushed.
    #[must_use]
    pub fn to_dense(&self) -> DenseMatrix {
        let mut m = DMatrix::zeros(self.shape.rows, self.shape.columns);
        for e in &self.entries {
            m[(e.row, e.column)] += e.value;
        }
        DenseMatrix { m }
    }

    /// The entries summed by place, sorted by column, then row: the order a column-major sparse matrix is built in. The
    /// sort is stable, so values at one place are summed in the order they were pushed, the same bits every time.
    pub(crate) fn summed_by_column(&self) -> Vec<Entry> {
        if self.entries.is_sorted_by_key(|e| e.row) {
            return sum_neighbours(by_column(&self.entries, self.shape.columns));
        }
        let mut parts = self.entries.clone();
        parts.sort_by(|a, b| a.column.cmp(&b.column).then(a.row.cmp(&b.row)));
        sum_neighbours(parts)
    }
}

/// Entries pushed row by row laid column by column, each column in the order of the rows: the order the stable sort by
/// column, then row, gives, in two walks. A Jacobian is written row by row, and the fits of a recognition of a mesh
/// spent an eighth of their time sorting it.
fn by_column(entries: &[Entry], columns: usize) -> Vec<Entry> {
    let mut next = vec![0_usize; columns.saturating_add(1)];
    for e in entries {
        next[e.column + 1] += 1;
    }
    for column in 0..columns {
        next[column + 1] += next[column];
    }
    let mut laid = entries.to_vec();
    for e in entries {
        laid[next[e.column]] = *e;
        next[e.column] += 1;
    }
    laid
}

/// Entries sorted so that one place stands together, each place summed into one entry.
fn sum_neighbours(sorted: Vec<Entry>) -> Vec<Entry> {
    let mut sums: Vec<Entry> = Vec::with_capacity(sorted.len());
    for e in sorted {
        match sums.last_mut() {
            Some(last) if last.row == e.row && last.column == e.column => last.value += e.value,
            Some(_) | None => sums.push(e),
        }
    }
    sums
}

impl DenseMatrix {
    /// A matrix of zeros.
    #[must_use]
    pub fn zeros(shape: Shape) -> DenseMatrix {
        DenseMatrix { m: DMatrix::zeros(shape.rows, shape.columns) }
    }

    /// A matrix from its rows. `None` when the rows are not of one length.
    #[must_use]
    pub fn from_rows(rows: &[Vec<f64>]) -> Option<DenseMatrix> {
        let columns = rows.first().map_or(0, Vec::len);
        if rows.iter().any(|r| r.len() != columns) {
            return None;
        }
        Some(DenseMatrix { m: DMatrix::from_fn(rows.len(), columns, |r, c| rows[r][c]) })
    }

    /// A matrix of one column.
    #[must_use]
    pub fn column(values: &[f64]) -> DenseMatrix {
        DenseMatrix { m: DMatrix::from_column_slice(values.len(), 1, values) }
    }

    /// The shape.
    #[must_use]
    pub fn shape(&self) -> Shape {
        Shape { rows: self.m.nrows(), columns: self.m.ncols() }
    }

    /// The value at `at`; `None` outside the matrix.
    #[must_use]
    pub fn get(&self, at: Place) -> Option<f64> {
        self.m.get((at.row, at.column)).copied()
    }

    /// The values of column `column`, top to bottom; `None` outside the matrix.
    #[must_use]
    pub fn column_values(&self, column: usize) -> Option<Vec<f64>> {
        (column < self.m.ncols()).then(|| self.m.column(column).iter().copied().collect())
    }

    /// True when every value is finite.
    #[must_use]
    pub fn is_finite(&self) -> bool {
        self.m.iter().all(|v| v.is_finite())
    }

    /// The matrix as `nalgebra` holds it.
    #[must_use]
    pub fn as_nalgebra(&self) -> &DMatrix<f64> {
        &self.m
    }
}

impl From<DMatrix<f64>> for DenseMatrix {
    fn from(m: DMatrix<f64>) -> DenseMatrix {
        DenseMatrix { m }
    }
}

/// At most this many unknowns are worked in a table of every place, a couple of kilobytes. The fits of a recognition of
/// a mesh hold five to seven unknowns over two dozen rows: sorting their products took a third of their time, and
/// ordering their factor for sparsity another quarter.
pub(crate) const FEW_COLUMNS: usize = 16;

/// The share of the trace the least eigenvalue of a sum of products stands over for its rows to span the space: a ratio
/// of singular values of a millionth, a thousand times over [`crate::tol::RANK`] and far over the rounding of the sums.
const HELD_WELL: f64 = 1e-12;

/// The solution `x` of `system x = sides` for every column of `sides`, `system` symmetric positive definite.
///
/// Only the lower triangle of `system` (row >= column) is read: a symmetric matrix is whole there, and the solvers of
/// the program write only that half. The factor is the sparse Cholesky factor, ordered to keep it sparse, so the cost
/// follows the non-zeros instead of the cube of the unknowns; a system of up to [`FEW_COLUMNS`] unknowns, where the
/// ordering costs more than the factor, is factored dense. Where the sparse factorisation cannot run for a reason
/// that is not the matrix (allocation, index range), the dense Cholesky factor of the same matrix answers.
///
/// # Errors
///
/// [`LinalgRefusal::Mismatched`] when `system` is not square or `sides` has another number of rows;
/// [`LinalgRefusal::NotFinite`] when an input value is not finite; [`LinalgRefusal::NotPositiveDefinite`] when the
/// factor meets a pivot that is not positive; [`LinalgRefusal::Singular`] when the solution is not finite.
pub fn solve_spd(system: &SparseRows, sides: &DenseMatrix) -> Result<DenseMatrix, LinalgRefusal> {
    let shape = system.shape();
    if shape.rows != shape.columns || sides.m.nrows() != shape.rows {
        return Err(LinalgRefusal::Mismatched { first: shape, second: sides.shape() });
    }
    if !system.is_finite() || !sides.is_finite() {
        return Err(LinalgRefusal::NotFinite);
    }
    if shape.rows == 0 {
        return Ok(DenseMatrix::zeros(sides.shape()));
    }
    let lower: Vec<Entry> = system.summed_by_column().into_iter().filter(|e| e.row >= e.column).collect();
    let solved = if shape.rows <= FEW_COLUMNS {
        dense_cholesky(shape.rows, &lower, sides)?
    } else {
        match sparse_cholesky(shape.rows, &lower, sides) {
            SparseAnswer::Solved(x) => x,
            SparseAnswer::NotPositiveDefinite => return Err(LinalgRefusal::NotPositiveDefinite),
            SparseAnswer::CouldNotRun => dense_cholesky(shape.rows, &lower, sides)?,
        }
    };
    if solved.iter().all(|v| v.is_finite()) { Ok(DenseMatrix { m: solved }) } else { Err(LinalgRefusal::Singular) }
}

/// Whether the symmetric `lower` (its lower triangle, summed by place) of `n` unknowns holds each of them well: its
/// least eigenvalue over [`HELD_WELL`] of its trace. The rows whose products it sums then span the whole space.
pub(crate) fn holds_every_unknown(n: usize, lower: &[Entry]) -> bool {
    let mut full = DMatrix::zeros(n, n);
    for e in lower {
        full[(e.row, e.column)] = e.value;
        full[(e.column, e.row)] = e.value;
    }
    let least = HELD_WELL * full.trace();
    for unknown in 0..n {
        full[(unknown, unknown)] -= least;
    }
    least > 0.0 && full.cholesky().is_some()
}

/// What the sparse factorisation gave.
enum SparseAnswer {
    Solved(DMatrix<f64>),
    NotPositiveDefinite,
    CouldNotRun,
}

fn sparse_cholesky(n: usize, lower: &[Entry], sides: &DenseMatrix) -> SparseAnswer {
    let triplets: Vec<Triplet<usize, usize, f64>> =
        lower.iter().map(|e| Triplet::new(e.row, e.column, e.value)).collect();
    let Ok(matrix) = SparseColMat::<usize, f64>::try_new_from_triplets(n, n, &triplets) else {
        return SparseAnswer::CouldNotRun;
    };
    let factor = match matrix.sp_cholesky(faer::Side::Lower) {
        Ok(factor) => factor,
        Err(LltError::Numeric(_)) => return SparseAnswer::NotPositiveDefinite,
        Err(LltError::Generic(_)) => return SparseAnswer::CouldNotRun,
    };
    let count = sides.m.ncols();
    let x = factor.solve(faer::Mat::<f64>::from_fn(n, count, |r, c| sides.m[(r, c)]));
    let mut out = DMatrix::zeros(n, count);
    for c in 0..count {
        for (r, v) in x.col(c).iter().enumerate() {
            out[(r, c)] = *v;
        }
    }
    SparseAnswer::Solved(out)
}

fn dense_cholesky(n: usize, lower: &[Entry], sides: &DenseMatrix) -> Result<DMatrix<f64>, LinalgRefusal> {
    crate::work::did(crate::work::WorkKind::DenseEntry, n.saturating_mul(n));
    let mut full = DMatrix::zeros(n, n);
    for e in lower {
        full[(e.row, e.column)] = e.value;
        full[(e.column, e.row)] = e.value;
    }
    let factor = full.cholesky().ok_or(LinalgRefusal::NotPositiveDefinite)?;
    Ok(factor.solve(&sides.m))
}

/// The system `a x = b` [`least_squares`] solves: the matrix `a` and the right sides `b`, one column per solution.
#[derive(Clone, Copy, Debug)]
pub struct Equations<'a> {
    /// The matrix `a`.
    pub matrix: &'a DenseMatrix,
    /// The right sides `b`, as many rows as `a`.
    pub sides: &'a DenseMatrix,
}

/// THE PART OF `step` IN THE ROW SPACE OF `jacobian`: the least-norm `d` with `J d = J step`, singular values under
/// [`crate::tol::RANK`] of the largest counting as zero (a direction the rows do not determine). The one projection
/// the curvature damping of Levenberg-Marquardt and the motions of the assembly solver take. A matrix of no rows
/// holds nothing: the part is zero. The part has the length of `step`.
///
/// # Errors
///
/// The refusal of [`least_squares`]: a value or the solution not finite, a decomposition that did not settle.
pub fn row_space_part(jacobian: &SparseRows, step: &[f64]) -> Result<Vec<f64>, LinalgRefusal> {
    let parts = row_space_parts(jacobian, &DenseMatrix::column(step))?;
    Ok(parts.column_values(0).unwrap_or_default())
}

/// THE PARTS OF SEVERAL STEPS IN THE ROW SPACE OF `jacobian`, one per column of `steps`: what [`row_space_part`] gives
/// each column, from one decomposition of the rows for all of them. The freedom of every body of an assembly group
/// takes six steps per body; one decomposition per step was measured at 535 ms for a chain of 20 hinges. Each part has
/// the length of a column of `steps`.
///
/// # Errors
///
/// The refusal of [`least_squares`]: a value or the solution not finite, a decomposition that did not settle.
pub fn row_space_parts(jacobian: &SparseRows, steps: &DenseMatrix) -> Result<DenseMatrix, LinalgRefusal> {
    let shape = jacobian.shape();
    let (length, count) = (steps.m.nrows(), steps.m.ncols());
    let mut out = DMatrix::zeros(length, count);
    if shape.rows == 0 {
        return Ok(DenseMatrix { m: out });
    }
    let mut image = DMatrix::zeros(shape.rows, count);
    for entry in jacobian.entries() {
        if entry.row < shape.rows && entry.column < length {
            for c in 0..count {
                image[(entry.row, c)] += entry.value * steps.m[(entry.column, c)];
            }
        }
    }
    let part =
        least_squares(Equations { matrix: &jacobian.to_dense(), sides: &DenseMatrix { m: image } }, crate::tol::RANK)?;
    let rows = part.m.nrows().min(length);
    out.rows_mut(0, rows).copy_from(&part.m.rows(0, rows));
    Ok(DenseMatrix { m: out })
}

/// The least-norm least-squares solution `x` of `a x = b` for every column of `b`, through the SVD of `a`.
///
/// The SVD is faer's: on the normal systems `J^T J + I` of sparse sketch Jacobians with values of 1 and 1e-8 (smallest
/// singular value 1, largest about 13) it multiplies back to rounding, where a decomposition 4.8e-9 off its matrix
/// refused 4 of 400 such systems and answered 4 more up to 8e-9 off.
///
/// A singular value at or below `cut` share of the largest counts as zero: the solution has no part along its
/// direction. Relative, so the answer does not change when `a` is scaled; the program passes [`crate::tol::RANK`].
/// An empty `a` gives the zero solution.
///
/// # Errors
///
/// [`LinalgRefusal::Mismatched`] when `b` has another number of rows than `a`; [`LinalgRefusal::NotFinite`] when an
/// input value or the solution is not finite; [`LinalgRefusal::Singular`] when the decomposition did not settle.
pub fn least_squares(equations: Equations<'_>, cut: Relative) -> Result<DenseMatrix, LinalgRefusal> {
    let Equations { matrix: a, sides: b } = equations;
    if a.m.nrows() != b.m.nrows() {
        return Err(LinalgRefusal::Mismatched { first: a.shape(), second: b.shape() });
    }
    if !a.is_finite() || !b.is_finite() {
        return Err(LinalgRefusal::NotFinite);
    }
    if a.m.nrows() == 0 || a.m.ncols() == 0 {
        return Ok(DenseMatrix { m: DMatrix::zeros(a.m.ncols(), b.m.ncols()) });
    }
    let matrix = faer::Mat::from_fn(a.m.nrows(), a.m.ncols(), |row, column| a.m[(row, column)]);
    let svd = matrix.thin_svd().map_err(|_| LinalgRefusal::Singular)?;
    let left = svd.U();
    let right = svd.V();
    let values = svd.S().column_vector();
    let largest = values.iter().copied().fold(0.0_f64, f64::max);
    let zero_below = (cut.share * largest).max(0.0);
    let mut solution = DMatrix::<f64>::zeros(a.m.ncols(), b.m.ncols());
    for (direction, sigma) in values.iter().copied().enumerate() {
        if sigma <= zero_below {
            continue;
        }
        for side in 0..b.m.ncols() {
            let along = (0..a.m.nrows()).map(|row| left[(row, direction)] * b.m[(row, side)]).sum::<f64>() / sigma;
            for unknown in 0..a.m.ncols() {
                solution[(unknown, side)] += right[(unknown, direction)] * along;
            }
        }
    }
    if solution.iter().all(|value| value.is_finite()) {
        Ok(DenseMatrix { m: solution })
    } else {
        Err(LinalgRefusal::NotFinite)
    }
}

/// The eigenvalues and unit eigenvectors of the symmetric matrix `m`, ascending.
///
/// `m` is read as symmetric: its lower triangle is taken. The smallest eigenvector of a scatter matrix is the normal
/// of the best plane, the largest the direction of the best line; the names say which is which.
///
/// # Errors
///
/// [`LinalgRefusal::NotFinite`] when a value of `m` is not finite; [`LinalgRefusal::Singular`] when the
/// decomposition did not settle.
pub fn symmetric_eigen(m: Matrix3) -> Result<Eigen3, LinalgRefusal> {
    if !(m.x.is_finite() && m.y.is_finite() && m.z.is_finite()) {
        return Err(LinalgRefusal::NotFinite);
    }
    let n = nalgebra::Matrix3::new(
        m.x.x, m.y.x, m.z.x, //
        m.x.y, m.y.y, m.z.y, //
        m.x.z, m.y.z, m.z.z,
    );
    let eigen = n.try_symmetric_eigen(f64::EPSILON, 0).ok_or(LinalgRefusal::Singular)?;
    let mut order = [0_usize, 1, 2];
    order.sort_by(|a, b| eigen.eigenvalues[*a].total_cmp(&eigen.eigenvalues[*b]));
    let vector = |k: usize| {
        let c = eigen.eigenvectors.column(order[k]);
        Vec3 { x: c[0], y: c[1], z: c[2] }.unit().ok_or(LinalgRefusal::Singular)
    };
    let value = |k: usize| eigen.eigenvalues[order[k]];
    Ok(Eigen3 {
        values: Ascending { smallest: value(0), middle: value(1), largest: value(2) },
        vectors: Ascending { smallest: vector(0)?, middle: vector(1)?, largest: vector(2)? },
    })
}
