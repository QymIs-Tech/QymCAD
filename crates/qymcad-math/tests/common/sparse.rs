//! The sparse matrix of dense rows, shared by the checks that write their matrices out in full.

use qymcad_math::linalg::{Entry, Shape, SparseRows};

/// A sparse matrix holding every value of `rows` that is not zero.
pub(crate) fn sparse(rows: &[Vec<f64>]) -> SparseRows {
    let columns = rows.first().map_or(0, Vec::len);
    let mut out = SparseRows::new(Shape { rows: rows.len(), columns });
    for (row, values) in rows.iter().enumerate() {
        for (column, value) in values.iter().enumerate() {
            if value.abs() > 0.0 {
                out.push(Entry { row, column, value: *value });
            }
        }
    }
    out
}
