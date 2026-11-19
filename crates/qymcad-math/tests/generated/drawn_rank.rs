//! The sparse rank and the sparse solve against dense references, over the seeded matrices the released program drew
//! for its sketch Jacobians, the rank held to the singular values where they leave no doubt of it: 2 to 41 rows and columns, one to four values a row taken from a few levels (1, -1, 0.5,
//! 2 and 1e-8, so equal magnitudes meet and a value far under the others is met), and rows laid twice or made as the
//! difference of the row before and the first, so the rank falls short. `tests/generated/rank.rs` draws whole-number
//! products up to 12 by 12; these are larger, sparser and hold the small level.

use qymcad_math::linalg::{self, DenseMatrix, Equations, Place, Shape};
use qymcad_math::tol;

use crate::numbers::Numbers;
use crate::sparse::sparse;

/// Matrices drawn per run, as the released probe drew.
const CASES: usize = 400;

/// The values a row is built from.
const LEVELS: [f64; 5] = [1.0, -1.0, 0.5, 2.0, 1e-8];

/// How far the sparse and the dense solution of one system may stand apart: the systems are `J^T J + I`, so every
/// eigenvalue is at least one and both factorisations lose only a few units of the last place per entry.
const AGREE: f64 = 1e-9;

/// A number in `0..n` from the seeded sequence.
fn below(numbers: &mut Numbers, n: usize) -> usize {
    usize::try_from(numbers.next() % u64::try_from(n).expect("a small count")).expect("below a small count")
}

/// One matrix the way the released probe drew it.
fn draw(numbers: &mut Numbers) -> Vec<Vec<f64>> {
    let size = Shape { rows: 2 + below(numbers, 40), columns: 2 + below(numbers, 40) };
    let mut dense = vec![vec![0.0; size.columns]; size.rows];
    for row in &mut dense {
        for _ in 0..=below(numbers, 4) {
            let column = below(numbers, size.columns);
            row[column] = LEVELS[below(numbers, LEVELS.len())];
        }
    }
    for r in 1..size.rows {
        match below(numbers, 4) {
            0 => {
                let (before, after) = dense.split_at_mut(r);
                after[0].clone_from(&before[r - 1]);
            }
            1 => dense[r] = dense[r - 1].iter().zip(&dense[0]).map(|(a, b)| a - b).collect(),
            _ => {}
        }
    }
    dense
}

/// The rank of the rows as the elimination reads them (scaled to unit length, a row shorter than the cut share of the
/// longest empty) where their singular values leave no doubt of it: the smallest one kept at least 1e-6 of the largest
/// and the largest one dropped under 1e-12 of it. `None` where a value lies between.
fn clear_rank(rows: &[Vec<f64>]) -> Option<usize> {
    const KEPT: f64 = 1e-6;
    const DROPPED: f64 = 1e-12;
    let length = |row: &Vec<f64>| row.iter().map(|v| v * v).sum::<f64>().sqrt();
    let longest = rows.iter().map(length).fold(0.0_f64, f64::max);
    let unit: Vec<Vec<f64>> = rows
        .iter()
        .map(|row| {
            let l = length(row);
            let kept = l > tol::RANK.share * longest && l > 0.0;
            row.iter().map(|v| if kept { v / l } else { 0.0 }).collect()
        })
        .collect();
    let matrix = faer::Mat::from_fn(unit.len(), unit[0].len(), |row, column| unit[row][column]);
    let values: Vec<f64> = matrix.thin_svd().ok()?.S().column_vector().iter().copied().collect();
    let largest = values.first().copied().unwrap_or(0.0);
    if largest <= 0.0 {
        return Some(0);
    }
    let kept = values.iter().filter(|value| **value >= KEPT * largest).count();
    let dropped = values.iter().filter(|value| **value <= DROPPED * largest).count();
    (kept + dropped == values.len()).then_some(kept)
}

#[test]
fn the_sparse_rank_of_a_drawn_jacobian_is_its_clear_rank_with_one_dependency_per_row_past_it() {
    let mut numbers = Numbers { state: 3 };
    let mut failures = Vec::new();
    let mut clear = 0;
    for case in 0..CASES {
        let dense = draw(&mut numbers);
        let report = linalg::rank(&sparse(&dense), tol::RANK);
        if report.dependent_rows.len() != dense.len() - report.rank {
            failures.push(format!(
                "case {case}: rank {} with {} dependent rows",
                report.rank,
                report.dependent_rows.len()
            ));
        }
        // where the singular values leave no doubt of the rank, the elimination counts it: a residue of rounding
        // divided up by two small pivots (2.5e-9 from 2.8e-17) is no direction, and neither is a value of 1e-8 the rows
        // hold standing as a pivot (6.7e-9, its rounding 4e-23) whose direction the others make up only as a whole
        // (case 262)
        if let Some(rank) = clear_rank(&dense) {
            clear += 1;
            if report.rank != rank {
                failures.push(format!(
                    "case {case}: the singular values hold rank {rank}, the elimination {}",
                    report.rank
                ));
            }
        }
    }
    assert!(clear > CASES / 2, "only {clear} of {CASES} matrices have a clear rank: the check holds too little");
    assert!(failures.is_empty(), "{} of {CASES} matrices disagree:\n{}", failures.len(), failures.join("\n"));
}

/// The normal system `J^T J + I` of a drawn Jacobian, row by row.
fn normal_system(jacobian: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let columns = jacobian[0].len();
    (0..columns)
        .map(|i| {
            (0..columns)
                .map(|j| {
                    let product: f64 = jacobian.iter().map(|row| row[i] * row[j]).sum();
                    if i == j { product + 1.0 } else { product }
                })
                .collect()
        })
        .collect()
}

#[test]
fn the_sparse_cholesky_solves_a_drawn_normal_system_as_the_dense_least_squares_does() {
    let mut numbers = Numbers { state: 3 };
    let mut failures = Vec::new();
    for case in 0..CASES {
        let system = normal_system(&draw(&mut numbers));
        let size = system.len();
        let wanted: Vec<f64> = (0..size).map(|_| LEVELS[below(&mut numbers, LEVELS.len())]).collect();
        let sides = DenseMatrix::column(&wanted);
        let by_sparse = linalg::solve_spd(&sparse(&system), &sides);
        let matrix = DenseMatrix::from_rows(&system).expect("a square matrix");
        let by_dense = linalg::least_squares(Equations { matrix: &matrix, sides: &sides }, tol::RANK);
        let by_sparse = match by_sparse {
            Ok(solved) => solved,
            Err(refusal) => {
                failures.push(format!("case {case} ({size} x {size}): the sparse solve refused: {refusal:?}"));
                continue;
            }
        };
        let by_dense = match by_dense {
            Ok(solved) => solved,
            Err(refusal) => {
                failures.push(format!("case {case} ({size} x {size}): the dense solve refused: {refusal:?}"));
                continue;
            }
        };
        let worst = (0..size)
            .map(|row| {
                let at = Place { row, column: 0 };
                match (by_sparse.get(at), by_dense.get(at)) {
                    (Some(a), Some(b)) => (a - b).abs(),
                    (None, _) | (_, None) => f64::INFINITY,
                }
            })
            .fold(0.0_f64, f64::max);
        if worst > AGREE {
            failures.push(format!("case {case} ({size} x {size}): the solutions stand {worst:.2e} apart"));
        }
    }
    assert!(failures.is_empty(), "{} of {CASES} systems disagree:\n{}", failures.len(), failures.join("\n"));
}
