//! THE STEP OF [`super::Damping::Pivoted`]: `(J^T J + lambda I) d = -J^T r` over the unknowns some row holds, summed
//! and solved as the released sketch solver did - by Gauss-Jordan elimination with partial pivoting on the dense
//! normal matrix up to [`super::PivotedSteps::dense_up_to`] unknowns, refusing a pivot at or under
//! [`super::PivotedSteps::pivot`], and by the sparse Cholesky factor of [`crate::linalg::solve_spd`] past it.
//!
//! Every product is summed in the order the released solver summed it: the gradient and the dense matrix row by row
//! in the order the rows give their entries, the sparse matrix place by place with the damping first. The sketch's
//! answers are held to the released program's bit for bit (qymcad-ops `sketch_as_released`).

use crate::linalg::{DenseMatrix, Entry, Place, Shape, SparseRows, solve_spd};

use super::{EMPTY_COLUMN, PivotedSteps};

/// What a step is asked with: the damping, how it steps, and the plan of the sparse sums kept from step to step.
pub(super) struct Asked<'a> {
    pub(super) lambda: f64,
    pub(super) steps: &'a PivotedSteps,
    pub(super) plan: &'a mut SumPlan,
}

/// The rows of a Jacobian in the order they were pushed, each the entries of one row.
fn rows_of(jacobian: &SparseRows) -> Vec<&[Entry]> {
    jacobian.entries().chunk_by(|a, b| a.row == b.row).collect()
}

/// The step of `(J^T J + lambda I) d = -J^T r` over the unknowns some row holds; `None` where the damped system is
/// singular.
pub(super) fn step(jacobian: &SparseRows, r: &[f64], asked: Asked<'_>) -> Option<Vec<f64>> {
    let columns = jacobian.shape().columns;
    let rows = rows_of(jacobian);
    let mut gradient = vec![0.0; columns];
    for row in &rows {
        for entry in *row {
            gradient[entry.column] += entry.value * r[entry.row];
        }
    }
    let Asked { lambda, steps, plan } = asked;
    if columns <= steps.dense_up_to {
        dense_step(&rows, &gradient, Dense { lambda, pivot: steps.pivot })
    } else {
        sparse_step(&rows, &gradient, Sparse { lambda, plan })
    }
}

/// The damping of a dense step and the pivot it refuses under.
#[derive(Clone, Copy)]
struct Dense {
    lambda: f64,
    pivot: f64,
}

/// The step on the dense normal matrix, every product summed row by row in the order the rows give them.
fn dense_step(rows: &[&[Entry]], gradient: &[f64], dense: Dense) -> Option<Vec<f64>> {
    let columns = gradient.len();
    let mut normal = Square::zero(columns);
    for row in rows {
        for left in *row {
            for right in *row {
                *normal.at_mut(Place { row: left.column, column: right.column }) += left.value * right.value;
            }
        }
    }
    for k in 0..columns {
        *normal.at_mut(Place { row: k, column: k }) += dense.lambda;
    }
    let free: Vec<usize> = (0..columns).filter(|k| normal.at(Place { row: *k, column: *k }) > EMPTY_COLUMN).collect();
    let mut reduced = Square::zero(free.len());
    for (i, from) in free.iter().enumerate() {
        for (j, to) in free.iter().enumerate() {
            *reduced.at_mut(Place { row: i, column: j }) = normal.at(Place { row: *from, column: *to });
        }
    }
    let sides: Vec<f64> = free.iter().map(|i| -gradient[*i]).collect();
    let solved = gauss_jordan(reduced, Pivoting { sides, refused: dense.pivot })?;
    let mut full = vec![0.0; columns];
    for (k, value) in free.iter().zip(solved) {
        full[*k] = value;
    }
    Some(full)
}

/// The row the pivot of column `col` stands in.
#[derive(Clone, Copy)]
struct Pivot {
    col: usize,
    row: usize,
}

/// A square matrix laid out row after row in one buffer.
struct Square {
    size: usize,
    values: Vec<f64>,
}

impl Square {
    fn zero(size: usize) -> Square {
        Square { size, values: vec![0.0; size * size] }
    }

    fn at(&self, place: Place) -> f64 {
        self.values.get(place.row * self.size + place.column).copied().unwrap_or(0.0)
    }

    fn at_mut(&mut self, place: Place) -> &mut f64 {
        let size = self.size;
        &mut self.values[place.row * size + place.column]
    }

    fn row(&self, row: usize) -> &[f64] {
        &self.values[row * self.size..(row + 1) * self.size]
    }

    fn row_mut(&mut self, row: usize) -> &mut [f64] {
        let size = self.size;
        &mut self.values[row * size..(row + 1) * size]
    }

    /// Rows `col` and `pivot` swapped: what partial pivoting does at column `col`.
    fn pivot_to(&mut self, pivot: Pivot) {
        let Pivot { col, row } = pivot;
        if col != row {
            for k in 0..self.size {
                self.values.swap(col * self.size + k, row * self.size + k);
            }
        }
    }
}

/// The damping of a sparse step and the plan of its sums.
struct Sparse<'p> {
    lambda: f64,
    plan: &'p mut SumPlan,
}

/// The same step on the sparse normal matrix.
fn sparse_step(rows: &[&[Entry]], gradient: &[f64], sparse: Sparse<'_>) -> Option<Vec<f64>> {
    let Sparse { lambda, plan } = sparse;
    let columns = gradient.len();
    let mut products = SparseRows::new(Shape { rows: columns, columns });
    for k in 0..columns {
        products.push(Entry { row: k, column: k, value: lambda });
    }
    // THE ENTRIES OF A ROW AT ONE COLUMN ARE ADDED FIRST, AND ITS NOUGHTS LEFT OUT: a row on a line lays its slope by
    // each end as two entries, a level row a nought for the coordinate it does not hold. Measured on the part of 2 382
    // unknowns of `samples/pref_sketch.qcad`: 67 314 products summed into 13 361 places as laid, 13 047 into 6 115 so,
    // the factor 3.2 -> 1.4 ms; a full solve of the sketch 8.9 ms in a release build (13.8 with one entry a column, as
    // the slopes were summed before; the released program 16.1). A step this size is solved by its factor in another
    // order than the released one, so its last bits are its own either way. Most noughts are noughts by their kind (the
    // coordinate a level row does not hold) and stay so at every step, so the plan of the sum is kept (`SumPlan`).
    let mut merged: Vec<Entry> = Vec::new();
    for row in rows {
        merged.clear();
        for entry in *row {
            match merged.iter_mut().find(|m| m.column == entry.column) {
                Some(m) => m.value += entry.value,
                None => merged.push(*entry),
            }
        }
        merged.retain(|m| m.value != 0.0);
        for left in &merged {
            for right in merged.iter().filter(|right| right.column <= left.column) {
                products.push(Entry { row: left.column, column: right.column, value: left.value * right.value });
            }
        }
    }
    let summed = plan.summed(products.entries());
    let mut diagonal = vec![0.0; columns];
    for entry in summed.iter().filter(|e| e.row == e.column) {
        diagonal[entry.row] = entry.value;
    }
    let free: Vec<usize> = (0..columns).filter(|k| diagonal[*k] > EMPTY_COLUMN).collect();
    let mut place: Vec<Option<usize>> = vec![None; columns];
    for (index, k) in free.iter().enumerate() {
        place[*k] = Some(index);
    }
    let mut system = SparseRows::new(Shape { rows: free.len(), columns: free.len() });
    for entry in &summed {
        if let (Some(row), Some(column)) = (place[entry.row], place[entry.column]) {
            system.push(Entry { row, column, value: entry.value });
        }
    }
    let sides: Vec<f64> = free.iter().map(|k| -gradient[*k]).collect();
    let solved = solve_spd(&system, &DenseMatrix::column(&sides)).ok()?;
    let mut full = vec![0.0; columns];
    for (k, value) in free.iter().zip(solved.column_values(0).unwrap_or_default()) {
        full[*k] = value;
    }
    Some(full)
}

/// HOW THE PRODUCTS OF A STEP ARE SUMMED BY PLACE, kept from step to step of a run: every step of one run pushes its
/// products at the same places in the same order (the rows of one problem, the same unknowns), so the sort that finds
/// the order of the places - 12 % of a frame of the drag of a sketch of 973 curves, with the plain sum another 4.5 % -
/// is done once and each step only adds the values in that order. The places pushed are compared with the plan's at
/// every step; a step that pushes others makes the plan again.
#[derive(Debug, Default)]
pub(super) struct SumPlan {
    /// The places pushed, in the order pushed.
    pushed: Vec<Place>,
    /// The products, by their place in the push, in the order summed: place by place, column by column and row by row
    /// within a column, and within one place in the order pushed.
    order: Vec<usize>,
    /// Where in `order` each place starts, and where the last ends.
    starts: Vec<usize>,
}

impl SumPlan {
    /// The entries of one place summed, in the order of their places: column by column, row by row within a column;
    /// the values of one place added in the order they were pushed.
    fn summed(&mut self, entries: &[Entry]) -> Vec<Entry> {
        let same = self.pushed.len() == entries.len()
            && self.pushed.iter().zip(entries).all(|(p, e)| p.row == e.row && p.column == e.column);
        if !same {
            self.make(entries);
        }
        self.starts
            .windows(2)
            .map(|span| {
                let first = self.order[span[0]];
                let value: f64 = self.order[span[0]..span[1]].iter().map(|k| entries[*k].value).sum();
                Entry { row: entries[first].row, column: entries[first].column, value }
            })
            .collect()
    }

    /// The plan for the places of `entries`.
    fn make(&mut self, entries: &[Entry]) {
        self.pushed = entries.iter().map(|e| Place { row: e.row, column: e.column }).collect();
        let mut order: Vec<usize> = (0..entries.len()).collect();
        order.sort_by(|a, b| {
            let first = &entries[*a];
            let second = &entries[*b];
            first.column.cmp(&second.column).then(first.row.cmp(&second.row))
        });
        let mut starts = Vec::new();
        for (at, k) in order.iter().enumerate() {
            let place = self.pushed[*k];
            if at == 0 || self.pushed[order[at - 1]] != place {
                starts.push(at);
            }
        }
        starts.push(order.len());
        self.order = order;
        self.starts = starts;
    }
}

/// The right sides of an elimination and the pivot it refuses at or under.
struct Pivoting {
    sides: Vec<f64>,
    refused: f64,
}

/// `a x = b` by Gauss-Jordan elimination with partial pivoting; `None` when a pivot is at or under the refused size.
///
/// A row is reduced only at the columns where the pivot row holds a number: a zero of the pivot row leaves the entry as
/// it is, as subtracting the product with it would (but for the sign of a zero). The normal matrix of a sketch part
/// is sparse - a constraint ties a few points - and every row was reduced at every column past the pivot: 0.18 ms a
/// step of a part of 62 unknowns, 92 % of a frame of a drag in a sketch of 18 curves.
fn gauss_jordan(mut matrix: Square, pivoting: Pivoting) -> Option<Vec<f64>> {
    let Pivoting { mut sides, refused } = pivoting;
    let size = matrix.size;
    let mut pivot_row = vec![0.0; size];
    let mut held: Vec<usize> = Vec::with_capacity(size);
    for col in 0..size {
        let mut pivot = col;
        for r in col + 1..size {
            if matrix.at(Place { row: r, column: col }).abs() > matrix.at(Place { row: pivot, column: col }).abs() {
                pivot = r;
            }
        }
        if matrix.at(Place { row: pivot, column: col }).abs() < refused {
            return None;
        }
        matrix.pivot_to(Pivot { col, row: pivot });
        sides.swap(col, pivot);
        pivot_row.copy_from_slice(matrix.row(col));
        let pivot_side = sides[col];
        let diagonal = pivot_row[col];
        held.clear();
        held.extend((col..size).filter(|k| pivot_row[*k] != 0.0));
        let dense = 2 * held.len() > size - col;
        for (r, side) in sides.iter_mut().enumerate() {
            if r == col {
                continue;
            }
            let row = matrix.row_mut(r);
            let factor = row[col] / diagonal;
            if factor.abs() > 0.0 {
                if dense {
                    for (value, by) in row[col..].iter_mut().zip(&pivot_row[col..]) {
                        *value -= factor * by;
                    }
                } else {
                    for k in &held {
                        row[*k] -= factor * pivot_row[*k];
                    }
                }
                *side -= factor * pivot_side;
            }
        }
    }
    Some(sides.iter().enumerate().map(|(i, side)| side / matrix.at(Place { row: i, column: i })).collect())
}
