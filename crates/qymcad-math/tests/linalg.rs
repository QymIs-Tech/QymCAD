//! The linear algebra through its public doors: known systems solved, least squares against exact answers, rank
//! unmoved by the scale of the rows, the eigen problem of a symmetric matrix, and every refusal reached.

use qymcad_math::linalg::{
    self, ColumnFreedom, DenseMatrix, Entry, Equations, LinalgRefusal, Place, RankReport, Shape, SparseRows,
};
use qymcad_math::{Matrix3, Relative, Unit3, Vec3, tol};

#[path = "common/sparse.rs"]
mod sparse;

use sparse::sparse;

/// The largest difference between a solution and the values expected, column by column.
fn worst_difference(solution: &DenseMatrix, expected: &[Vec<f64>]) -> f64 {
    let mut worst = 0.0_f64;
    for (column, values) in expected.iter().enumerate() {
        for (row, value) in values.iter().enumerate() {
            let Some(got) = solution.get(Place { row, column }) else {
                return f64::INFINITY;
            };
            if !got.is_finite() {
                return f64::INFINITY;
            }
            worst = worst.max((got - value).abs());
        }
    }
    worst
}

struct SpdCase {
    name: &'static str,
    system: Vec<Vec<f64>>,
    /// Right sides, one per inner vector.
    sides: Vec<Vec<f64>>,
    /// Solutions, one per right side.
    expected: Vec<Vec<f64>>,
}

/// The right sides as the columns of a dense matrix.
fn columns_of(sides: &[Vec<f64>]) -> DenseMatrix {
    let rows: Vec<Vec<f64>> =
        (0..sides.first().map_or(0, Vec::len)).map(|r| sides.iter().map(|side| side[r]).collect()).collect();
    DenseMatrix::from_rows(&rows).unwrap_or_else(|| DenseMatrix::zeros(Shape::default()))
}

/// A system of `n` unknowns, each tied to the next two and held firmly by itself, and a solution of whole numbers.
fn banded(n: usize) -> SpdCase {
    let place = |row: usize, column: usize| match row.abs_diff(column) {
        0 => 6.0,
        1 => -2.0,
        2 => 1.0,
        _ => 0.0,
    };
    let system: Vec<Vec<f64>> = (0..n).map(|row| (0..n).map(|column| place(row, column)).collect()).collect();
    let solution: Vec<f64> = (0..n).map(|k| if k % 3 == 0 { -2.0 } else { 1.0 }).collect();
    let side = system.iter().map(|row| row.iter().zip(&solution).map(|(a, x)| a * x).sum()).collect();
    SpdCase { name: "banded", system, sides: vec![side], expected: vec![solution] }
}

/// The dense factor of few unknowns and the sparse one of many answer alike on either side of where one takes over.
#[test]
fn a_system_is_solved_alike_by_the_dense_factor_and_by_the_sparse() {
    for n in 14..=18 {
        let case = banded(n);
        let x = linalg::solve_spd(&sparse(&case.system), &columns_of(&case.sides)).expect("a firm system");
        let worst = worst_difference(&x, &case.expected);
        assert!(worst < 1e-12, "{n} unknowns: off by {worst:e}");
        // one unknown held by nothing
        let mut loose = case.system.clone();
        loose[n - 1].fill(0.0);
        for row in &mut loose {
            row[n - 1] = 0.0;
        }
        let refused = linalg::solve_spd(&sparse(&loose), &columns_of(&case.sides));
        assert!(refused.is_err(), "{n} unknowns, one held by nothing: {refused:?}");
    }
}

#[test]
fn solve_spd_solves_known_systems() {
    let cases = [
        SpdCase {
            name: "2x2",
            system: vec![vec![4.0, 1.0], vec![1.0, 3.0]],
            sides: vec![vec![1.0, 2.0]],
            expected: vec![vec![1.0 / 11.0, 7.0 / 11.0]],
        },
        SpdCase {
            name: "tridiagonal",
            system: vec![vec![2.0, -1.0, 0.0], vec![-1.0, 2.0, -1.0], vec![0.0, -1.0, 2.0]],
            sides: vec![vec![1.0, 0.0, 1.0]],
            expected: vec![vec![1.0, 1.0, 1.0]],
        },
        SpdCase {
            name: "two right sides",
            system: vec![vec![2.0, 0.0, 0.0], vec![0.0, 4.0, 0.0], vec![0.0, 0.0, 8.0]],
            sides: vec![vec![2.0, 4.0, 8.0], vec![1.0, 1.0, 1.0]],
            expected: vec![vec![1.0, 1.0, 1.0], vec![0.5, 0.25, 0.125]],
        },
    ];
    let mut failures = Vec::new();
    for case in &cases {
        match linalg::solve_spd(&sparse(&case.system), &columns_of(&case.sides)) {
            Ok(x) => {
                let worst = worst_difference(&x, &case.expected);
                if worst > 1e-9 {
                    failures.push(format!("{}: off by {worst:e}", case.name));
                }
            }
            Err(refusal) => failures.push(format!("{}: refused {refusal:?}", case.name)),
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn solve_spd_sums_entries_at_one_place_and_reads_the_lower_half() {
    // 4 = 1 + 3 at (0, 0); the upper entry (0, 1) is left out and read from (1, 0)
    let mut system = SparseRows::new(Shape { rows: 2, columns: 2 });
    system.push(Entry { row: 0, column: 0, value: 1.0 });
    system.push(Entry { row: 1, column: 0, value: 1.0 });
    system.push(Entry { row: 1, column: 1, value: 3.0 });
    system.push(Entry { row: 0, column: 0, value: 3.0 });
    let x = linalg::solve_spd(&system, &DenseMatrix::column(&[1.0, 2.0])).expect("an SPD system");
    assert!(worst_difference(&x, &[vec![1.0 / 11.0, 7.0 / 11.0]]) < 1e-12);
}

struct RefusalCase {
    name: &'static str,
    got: Result<DenseMatrix, LinalgRefusal>,
    refusal: LinalgRefusal,
}

#[test]
fn solve_spd_refuses_what_it_cannot_solve() {
    let indefinite = sparse(&[vec![1.0, 2.0], vec![2.0, 1.0]]);
    let mut broken = sparse(&[vec![1.0, 0.0], vec![0.0, 1.0]]);
    broken.push(Entry { row: 1, column: 0, value: f64::NAN });
    let side = DenseMatrix::column(&[1.0, 1.0]);
    let cases = [
        RefusalCase {
            name: "indefinite",
            got: linalg::solve_spd(&indefinite, &side),
            refusal: LinalgRefusal::NotPositiveDefinite,
        },
        RefusalCase { name: "not finite", got: linalg::solve_spd(&broken, &side), refusal: LinalgRefusal::NotFinite },
        RefusalCase {
            name: "side of three rows",
            got: linalg::solve_spd(&indefinite, &DenseMatrix::column(&[1.0, 1.0, 1.0])),
            refusal: LinalgRefusal::Mismatched {
                first: Shape { rows: 2, columns: 2 },
                second: Shape { rows: 3, columns: 1 },
            },
        },
        RefusalCase {
            name: "not square",
            got: linalg::solve_spd(&sparse(&[vec![1.0, 0.0, 0.0], vec![0.0, 1.0, 0.0]]), &side),
            refusal: LinalgRefusal::Mismatched {
                first: Shape { rows: 2, columns: 3 },
                second: Shape { rows: 2, columns: 1 },
            },
        },
    ];
    for case in cases {
        assert_eq!(case.got.err(), Some(case.refusal), "{}", case.name);
    }
}

struct LeastSquaresCase {
    name: &'static str,
    a: Vec<Vec<f64>>,
    b: Vec<f64>,
    expected: Vec<f64>,
}

#[test]
fn least_squares_gives_the_exact_least_norm_answer() {
    let cases = [
        LeastSquaresCase {
            name: "square",
            a: vec![vec![2.0, 1.0], vec![1.0, 3.0]],
            b: vec![3.0, 5.0],
            expected: vec![0.8, 1.4],
        },
        LeastSquaresCase {
            // y = 2 x - 1 through five exact points
            name: "line through exact points",
            a: vec![vec![0.0, 1.0], vec![1.0, 1.0], vec![2.0, 1.0], vec![3.0, 1.0], vec![4.0, 1.0]],
            b: vec![-1.0, 1.0, 3.0, 5.0, 7.0],
            expected: vec![2.0, -1.0],
        },
        LeastSquaresCase {
            // the mean of two values that cannot both hold
            name: "inconsistent",
            a: vec![vec![1.0], vec![1.0]],
            b: vec![1.0, 3.0],
            expected: vec![2.0],
        },
        LeastSquaresCase {
            // x + y = 2 twice: the least-norm answer splits it evenly
            name: "rank deficient",
            a: vec![vec![1.0, 1.0], vec![1.0, 1.0]],
            b: vec![2.0, 2.0],
            expected: vec![1.0, 1.0],
        },
        LeastSquaresCase {
            // a direction 1e-12 of the largest is cut: the answer has no part along it
            name: "cut direction",
            a: vec![vec![1.0, 0.0], vec![0.0, 1e-12]],
            b: vec![3.0, 1.0],
            expected: vec![3.0, 0.0],
        },
        LeastSquaresCase {
            // the same system scaled by 1e6 cuts the same direction: the cut is relative
            name: "cut direction scaled",
            a: vec![vec![1e6, 0.0], vec![0.0, 1e-6]],
            b: vec![3e6, 1.0],
            expected: vec![3.0, 0.0],
        },
        LeastSquaresCase { name: "zero", a: vec![vec![0.0, 0.0]], b: vec![1.0], expected: vec![0.0, 0.0] },
    ];
    let mut failures = Vec::new();
    for case in &cases {
        let a = DenseMatrix::from_rows(&case.a).expect("rows of one length");
        match linalg::least_squares(Equations { matrix: &a, sides: &DenseMatrix::column(&case.b) }, tol::RANK) {
            Ok(x) => {
                let worst = worst_difference(&x, std::slice::from_ref(&case.expected));
                if worst > 1e-9 {
                    failures.push(format!("{}: off by {worst:e}", case.name));
                }
            }
            Err(refusal) => failures.push(format!("{}: refused {refusal:?}", case.name)),
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn least_squares_refuses_what_it_cannot_solve() {
    let a = DenseMatrix::from_rows(&[vec![1.0, 0.0], vec![0.0, f64::INFINITY]]).expect("rows of one length");
    assert_eq!(
        linalg::least_squares(Equations { matrix: &a, sides: &DenseMatrix::column(&[1.0, 1.0]) }, tol::RANK).err(),
        Some(LinalgRefusal::NotFinite)
    );
    let a = DenseMatrix::from_rows(&[vec![1.0, 0.0], vec![0.0, 1.0]]).expect("rows of one length");
    assert_eq!(
        linalg::least_squares(Equations { matrix: &a, sides: &DenseMatrix::column(&[1.0]) }, tol::RANK).err(),
        Some(LinalgRefusal::Mismatched { first: Shape { rows: 2, columns: 2 }, second: Shape { rows: 1, columns: 1 } })
    );
}

struct RankCase {
    name: &'static str,
    rows: Vec<Vec<f64>>,
    rank: usize,
    /// The rows some dependency holds, ascending.
    in_dependencies: Vec<usize>,
    freedom: Vec<ColumnFreedom>,
}

/// The rows some dependency of `report` holds, ascending and each once.
fn rows_in_dependencies(report: &RankReport) -> Vec<usize> {
    let mut rows: Vec<usize> =
        report.dependent_rows.iter().flat_map(|d| d.shares.iter().map(|share| share.row)).collect();
    rows.sort_unstable();
    rows.dedup();
    rows
}

fn rank_cases() -> Vec<RankCase> {
    use ColumnFreedom::{Held, Moves};
    vec![
        RankCase {
            name: "full rank",
            rows: vec![vec![1.0, 2.0, 0.0], vec![0.0, 1.0, 3.0], vec![4.0, 0.0, 1.0]],
            rank: 3,
            in_dependencies: vec![],
            freedom: vec![Held, Held, Held],
        },
        RankCase {
            // the third row is the sum of the first two; the null space (6, -3, 1) moves every column
            name: "sum of two rows",
            rows: vec![vec![1.0, 2.0, 0.0], vec![0.0, 1.0, 3.0], vec![1.0, 3.0, 3.0]],
            rank: 2,
            in_dependencies: vec![0, 1, 2],
            freedom: vec![Moves, Moves, Moves],
        },
        RankCase {
            // two columns pinned, the third untouched
            name: "pinned columns",
            rows: vec![vec![1.0, 0.0, 0.0], vec![0.0, 1.0, 0.0]],
            rank: 2,
            in_dependencies: vec![],
            freedom: vec![Held, Held, Moves],
        },
        RankCase {
            // a point fixed in x, then held twice at a distance along x from it: one row too many
            name: "repeated row",
            rows: vec![vec![1.0, 0.0, 0.0, 0.0], vec![-1.0, 0.0, 1.0, 0.0], vec![-1.0, 0.0, 1.0, 0.0]],
            rank: 2,
            in_dependencies: vec![1, 2],
            freedom: vec![Held, Moves, Held, Moves],
        },
        RankCase {
            // the second column is held only together with the third: both move
            name: "shared motion",
            rows: vec![vec![1.0, 0.0, 0.0], vec![0.0, 1.0, -1.0]],
            rank: 2,
            in_dependencies: vec![],
            freedom: vec![Held, Moves, Moves],
        },
        RankCase {
            name: "empty row",
            rows: vec![vec![0.0, 1.0], vec![0.0, 0.0]],
            rank: 1,
            in_dependencies: vec![1],
            freedom: vec![Moves, Held],
        },
    ]
}

#[test]
fn rank_is_the_same_whatever_the_scale_of_the_rows() {
    // each pattern scales row k by the k-th factor (cycled); 1e-3..1e3 is a sketch drawn in metres or in microns
    let patterns: [&[f64]; 5] = [&[1.0], &[1e-3], &[1e3], &[1e-3, 1e3, 1.0, 1e2], &[1e3, 1e-1, 1e-3, 1e1]];
    let mut failures = Vec::new();
    for case in rank_cases() {
        for pattern in patterns {
            let scaled: Vec<Vec<f64>> = case
                .rows
                .iter()
                .zip(pattern.iter().cycle())
                .map(|(row, factor)| row.iter().map(|v| v * factor).collect())
                .collect();
            let report = linalg::rank(&sparse(&scaled), tol::RANK);
            let dependent = case.rows.len() - case.rank;
            if report.rank != case.rank
                || report.dependent_rows.len() != dependent
                || rows_in_dependencies(&report) != case.in_dependencies
                || report.column_freedom != case.freedom
            {
                failures.push(format!("{} scaled by {pattern:?}: {report:?}", case.name));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn rank_counts_a_row_under_the_cut_as_dependent() {
    // the third row leaves the sum of the first two by 1e-12 of its length: under tol::RANK, so it follows from them
    let rows = vec![vec![1.0, 0.0, 0.0], vec![0.0, 1.0, 0.0], vec![1.0, 1.0, 1e-12]];
    assert_eq!(linalg::rank(&sparse(&rows), tol::RANK).rank, 2);
    // the same rows under a cut far below the gap hold three independent rows
    assert_eq!(linalg::rank(&sparse(&rows), Relative::of(1e-15)).rank, 3);
}

#[test]
fn symmetric_eigen_orders_and_pairs_values_and_vectors() {
    let diagonal = Matrix3 {
        x: Vec3 { x: 3.0, y: 0.0, z: 0.0 },
        y: Vec3 { x: 0.0, y: 1.0, z: 0.0 },
        z: Vec3 { x: 0.0, y: 0.0, z: 2.0 },
    };
    let eigen = linalg::symmetric_eigen(diagonal).expect("a finite matrix");
    assert!((eigen.values.smallest - 1.0).abs() < 1e-12);
    assert!((eigen.values.middle - 2.0).abs() < 1e-12);
    assert!((eigen.values.largest - 3.0).abs() < 1e-12);
    assert!(eigen.vectors.smallest.get().y.abs() > 1.0 - 1e-12);
    assert!(eigen.vectors.middle.get().z.abs() > 1.0 - 1e-12);
    assert!(eigen.vectors.largest.get().x.abs() > 1.0 - 1e-12);

    // a full symmetric matrix: every pair satisfies m v = value v, and the vectors are orthonormal
    let full = Matrix3 {
        x: Vec3 { x: 4.0, y: 1.0, z: -2.0 },
        y: Vec3 { x: 1.0, y: 2.0, z: 0.5 },
        z: Vec3 { x: -2.0, y: 0.5, z: 3.0 },
    };
    let eigen = linalg::symmetric_eigen(full).expect("a finite matrix");
    let check = |value: f64, vector: Unit3| {
        let v = vector.get();
        assert!((full.apply(v) - v * value).length() < 1e-12, "m v = {value} v");
    };
    check(eigen.values.smallest, eigen.vectors.smallest);
    check(eigen.values.middle, eigen.vectors.middle);
    check(eigen.values.largest, eigen.vectors.largest);
    assert!(eigen.values.smallest <= eigen.values.middle && eigen.values.middle <= eigen.values.largest);
    assert!(eigen.vectors.smallest.get().dot(eigen.vectors.middle.get()).abs() < 1e-12);
    assert!(eigen.vectors.middle.get().dot(eigen.vectors.largest.get()).abs() < 1e-12);

    let broken = Matrix3 { x: Vec3 { x: f64::NAN, y: 0.0, z: 0.0 }, ..diagonal };
    assert_eq!(linalg::symmetric_eigen(broken).err(), Some(LinalgRefusal::NotFinite));
}

/// The parts of several steps in the row space, from one decomposition, are each step's own part: a rank-deficient
/// matrix of rows (its third row the sum of the first two), steps of the length of a row, one shorter and one longer.
#[test]
fn the_parts_of_several_steps_are_each_steps_own_part() {
    let rows = sparse(&[vec![1.0, 2.0, 0.0, 1.0], vec![0.0, 1.0, -1.0, 0.0], vec![1.0, 3.0, -1.0, 1.0]]);
    let steps = [vec![1.0, 0.0, 0.0, 0.0], vec![0.3, -2.0, 5.0, 1.5], vec![0.0, 0.0, 0.0, 1.0]];
    let together = linalg::row_space_parts(&rows, &columns_of(&steps)).expect("the parts");
    let alone: Vec<Vec<f64>> =
        steps.iter().map(|step| linalg::row_space_part(&rows, step).expect("the part")).collect();
    assert!(worst_difference(&together, &alone) < 1e-12, "{together:?} against {alone:?}");
    // the row space of these rows: the part of a step is unchanged by its part
    for part in &alone {
        let again = linalg::row_space_part(&rows, part).expect("the part of the part");
        let off = part.iter().zip(&again).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        assert!(off < 1e-12, "a projection taken twice moved by {off}");
    }
    let short = linalg::row_space_part(&rows, &[1.0, 1.0]).expect("a short step");
    assert_eq!(short.len(), 2, "a part has the length of its step");
    let long = linalg::row_space_part(&rows, &[1.0, 1.0, 1.0, 1.0, 7.0]).expect("a long step");
    assert_eq!(long.len(), 5, "a part has the length of its step");
}
