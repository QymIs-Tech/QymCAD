//! THE REDUCTION OF THE SKETCH DIAGNOSTICS: the rows of the constraints with their residuals reduced to row echelon
//! form, which tells a contradiction from a repetition ([`reduce`]). The rank of the rows, the rows left dependent and
//! the columns free to move are the one rank elimination of the program ([`qymcad_math::linalg::rank_with`]).
//!
//! It runs over sparse rows - an array of 1 000 rectangles is 8 000 columns of a few values each - column by column,
//! the pivot of a column the largest value among the rows not yet taken.

use std::collections::{BTreeMap, BTreeSet};

/// A value of a row, by its column.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Value {
    pub(crate) column: usize,
    pub(crate) value: f64,
}

/// A row of `[J | r]` for [`reduce`]: its values by column, its residual and the constraint it is a row of.
pub(crate) struct AugmentedRow {
    pub(crate) values: Vec<Value>,
    pub(crate) residual: f64,
    pub(crate) owner: usize,
}

/// A row of `[J | r]` reduced.
pub(crate) struct Reduced {
    /// No value is left on any column: moving the geometry can no longer meet the row.
    pub(crate) null: bool,
    /// The residual it came to.
    pub(crate) residual: f64,
    /// The constraints whose rows went into it; given for a null row only.
    pub(crate) from: BTreeSet<usize>,
}

/// A pivot of the reduction is taken above this.
const REDUCE_PIVOT: f64 = 1e-9;

/// A value at or under this is not cleared from its row.
const REDUCE_CLEAR: f64 = 1e-12;

/// A reduced row whose values are all at or under this is null.
const NULL_ROW: f64 = 1e-7;

/// THE ROWS OF `[J | r]` REDUCED TO ROW ECHELON FORM, unscaled: for each column the row not yet taken with the largest
/// value - the last of equal ones - when above [`REDUCE_PIVOT`], the column cleared from every row not yet taken where
/// it stands above [`REDUCE_CLEAR`], the residual carried along. A row whose values cancelled while its residual did not
/// is a sum of constraints with an inconsistent right side: those constraints disagree together.
pub(crate) fn reduce(rows: Vec<AugmentedRow>, columns: usize) -> Vec<Reduced> {
    let count = rows.len();
    let mut values: Vec<BTreeMap<usize, f64>> = Vec::with_capacity(count);
    let mut residual = Vec::with_capacity(count);
    let mut owner = Vec::with_capacity(count);
    for row in rows {
        values.push(row.values.iter().map(|v| (v.column, v.value)).collect());
        residual.push(row.residual);
        owner.push(row.owner);
    }
    let mut in_column: Vec<Vec<usize>> = vec![Vec::new(); columns];
    for (r, row) in values.iter().enumerate() {
        for c in row.keys() {
            in_column[*c].push(r);
        }
    }
    let mut used = vec![false; count];
    let mut taken: Vec<Vec<usize>> = vec![Vec::new(); count];
    let mut order = Vec::new();
    for col in 0..columns {
        let value = |values: &[BTreeMap<usize, f64>], r: usize| values[r].get(&col).copied().unwrap_or(0.0);
        let mut pivot: Option<usize> = None;
        for r in in_column[col].iter().filter(|r| !used[**r]) {
            let size = value(&values, *r).abs();
            let wins = pivot.is_none_or(|p| {
                let held = value(&values, p).abs();
                size > held || (size >= held && *r > p)
            });
            if wins {
                pivot = Some(*r);
            }
        }
        let Some(pivot) = pivot.filter(|p| value(&values, *p).abs() > REDUCE_PIVOT) else { continue };
        used[pivot] = true;
        order.push(pivot);
        let row: Vec<Value> = values[pivot].range(col..).map(|(c, v)| Value { column: *c, value: *v }).collect();
        let (lead, carried) = (value(&values, pivot), residual[pivot]);
        for r in in_column[col].clone() {
            if used[r] || value(&values, r).abs() <= REDUCE_CLEAR {
                continue;
            }
            let factor = value(&values, r) / lead;
            for v in &row {
                let slot = values[r].entry(v.column).or_insert_with(|| {
                    in_column[v.column].push(r);
                    0.0
                });
                *slot -= factor * v.value;
            }
            residual[r] -= factor * carried;
            taken[r].push(pivot);
        }
    }
    let null: Vec<bool> = values.iter().map(|row| row.values().all(|v| v.abs() <= NULL_ROW)).collect();
    let from = from_of(&null, &owner, &taken, &order);
    null.into_iter().zip(residual).zip(from).map(|((null, residual), from)| Reduced { null, residual, from }).collect()
}

/// The constraints each null row came to stand for: its own and those of every pivot row it was taken from, through
/// theirs. A pivot row is taken from only by pivots taken before it (`order`).
fn from_of(null: &[bool], owner: &[usize], taken: &[Vec<usize>], order: &[usize]) -> Vec<BTreeSet<usize>> {
    let mut reached = vec![false; owner.len()];
    let mut stack: Vec<usize> = (0..owner.len()).filter(|r| null[*r]).flat_map(|r| taken[r].iter().copied()).collect();
    while let Some(p) = stack.pop() {
        if !core::mem::replace(&mut reached[p], true) {
            stack.extend(taken[p].iter().copied());
        }
    }
    let mut of: Vec<Option<BTreeSet<usize>>> = vec![None; owner.len()];
    let gather = |r: usize, of: &[Option<BTreeSet<usize>>]| -> BTreeSet<usize> {
        let mut set: BTreeSet<usize> = core::iter::once(owner[r]).collect();
        for p in &taken[r] {
            set.extend(of[*p].iter().flatten().copied());
        }
        set
    };
    for p in order.iter().filter(|p| reached[**p]) {
        of[*p] = Some(gather(*p, &of));
    }
    (0..owner.len()).map(|r| if null[r] { gather(r, &of) } else { BTreeSet::new() }).collect()
}
