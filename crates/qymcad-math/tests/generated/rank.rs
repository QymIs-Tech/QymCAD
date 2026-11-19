//! The sparse rank against a dense reference over generated matrices of every rank up to their size: the same rank,
//! one dependency per row past it, a column held exactly where adding its unit row leaves the rank as it was, and the
//! least-squares answer of a consistent system solving it with the least norm.

use proptest::prelude::{prop_assert, prop_assert_eq, proptest};
use qymcad_math::linalg::{self, ColumnFreedom, DenseMatrix, Entry, Equations, Place, Shape, SparseRows};
use qymcad_math::tol;

use crate::strategies::{Product, config, product};

/// The singular value under which the dense reference counts a direction as missing, as a share of the largest:
/// the entries are whole numbers under 100, so a true singular value is far above it and rounding far below.
const DENSE_CUT: f64 = 1e-9;

/// The rank of the rows given, by the singular values of the dense matrix.
fn dense_rank(rows: &[Vec<f64>]) -> usize {
    let Some(matrix) = DenseMatrix::from_rows(rows) else { return 0 };
    let values = matrix.as_nalgebra().singular_values();
    let largest = values.iter().copied().fold(0.0_f64, f64::max);
    values.iter().filter(|v| **v > DENSE_CUT * largest && largest > 0.0).count()
}

/// The matrix with the unit row of `column` added under it.
fn with_unit_row(product: &Product, column: usize) -> Vec<Vec<f64>> {
    let columns = product.rows.shape().columns;
    let mut rows = product.dense.clone();
    rows.push((0..columns).map(|c| if c == column { 1.0 } else { 0.0 }).collect());
    rows
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn the_sparse_rank_is_the_dense_rank_with_one_dependency_per_row_past_it(product in product()) {
        let report = linalg::rank(&product.rows, tol::RANK);
        let rank = dense_rank(&product.dense);
        prop_assert_eq!(report.rank, rank);
        prop_assert_eq!(report.dependent_rows.len(), product.dense.len() - rank);
        prop_assert_eq!(report.column_freedom.len(), product.rows.shape().columns);
        for (column, freedom) in report.column_freedom.iter().enumerate() {
            let held = dense_rank(&with_unit_row(&product, column)) == rank;
            let want = if held { ColumnFreedom::Held } else { ColumnFreedom::Moves };
            prop_assert_eq!(*freedom, want, "column {}", column);
        }
    }

    #[test]
    fn a_consistent_system_is_solved_by_least_squares_with_the_least_norm(
        product in product(), seed in proptest::collection::vec(-5.0..5.0_f64, 12),
    ) {
        let shape = product.rows.shape();
        let truth: Vec<f64> = (0..shape.columns).map(|c| seed[c]).collect();
        let sides: Vec<f64> =
            product.dense.iter().map(|row| row.iter().zip(&truth).map(|pair| pair.0 * pair.1).sum()).collect();
        let matrix = DenseMatrix::from_rows(&product.dense).expect("a matrix");
        let solved = linalg::least_squares(
            Equations { matrix: &matrix, sides: &DenseMatrix::column(&sides) },
            tol::RANK,
        )
        .expect("an answer");
        let x: Vec<f64> = (0..shape.columns)
            .map(|row| solved.get(Place { row, column: 0 }).unwrap_or(f64::NAN))
            .collect();
        let scale = 1.0_f64.max(sides.iter().fold(0.0_f64, |m, v| m.max(v.abs())));
        for (row, side) in product.dense.iter().zip(&sides) {
            let got: f64 = row.iter().zip(&x).map(|pair| pair.0 * pair.1).sum();
            prop_assert!((got - side).abs() <= 1e-8 * scale, "the answer {x:?} gives {got} for {side}");
        }
        // The least-norm answer has no part along a direction the rows do not see: its norm is at most the truth's.
        let norm = |v: &[f64]| v.iter().map(|c| c * c).sum::<f64>().sqrt();
        prop_assert!(norm(&x) <= norm(&truth) * (1.0 + 1e-9) + 1e-9, "least norm");
        let mut rows = SparseRows::new(Shape { rows: 0, columns: shape.columns });
        for (row, values) in product.dense.iter().enumerate() {
            for (column, value) in values.iter().enumerate() {
                rows.push(Entry { row, column, value: *value });
            }
        }
        prop_assert_eq!(linalg::rank(&rows, tol::RANK).rank, linalg::rank(&product.rows, tol::RANK).rank,
            "zeros written as entries change no rank");
    }
}
