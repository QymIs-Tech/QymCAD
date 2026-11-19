//! The rank of a set of rows: the elimination, the rows that follow from the others and the columns free to move.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    ColumnFreedom, Dependency, MOVES_SHARE, RankCuts, RankReport, RowLengths, RowShare, SHARE_NOISE, SparseRows,
};
use crate::Relative;

/// The rank of `rows`, the rows that follow from the others and the columns free to move.
///
/// Each row is first scaled to unit length, so the answer does not depend on the units or weights of the rows: a row
/// of a distance in millimetres and a row of an angle count alike, and a sketch scaled by 1e-3 or 1e3 gives the same
/// rank. A row shorter than `cut` share of the longest counts as empty. Then sparse Gaussian elimination with partial
/// pivoting runs column by column: in each column the row of the largest value among the rows not yet taken (the
/// first of them on a tie) becomes the pivot when that value is above `cut` (the rows being of unit length, the cut is
/// a share of the row it was taken from), and its column is cleared from every row not yet taken. Only the non-zeros
/// are kept and worked: a thousand rectangles are 8 000 columns of a few values each.
/// A pivot far under its row is checked by the singular values of the rows it was made of ([`checked_elimination`]).
///
/// A column moves when back substitution through the echelon rows gives it a share of a column without a pivot:
/// taken only as "its column has no pivot", the freedom would fall on whatever columns were eliminated last.
/// Reported behaviour: a rectangle drawn from its fixed centre showed one corner free and three held, though a width
/// typed moves all four.
///
/// A value that is not finite counts as zero: the rank of a broken row is not asked for, the caller refuses it first.
#[must_use]
pub fn rank(rows: &SparseRows, cut: Relative) -> RankReport {
    rank_with(rows, RankCuts::uniform(cut))
}

/// THE RANK ELIMINATION with its cuts given apart ([`RankCuts`]): what [`rank`] does with one cut for all three. The
/// sketch solver counts its rows, scaled to unit length by its own reading, with a pivot cut of 1e-7 and a share of a
/// dependency of 1e-9.
#[must_use]
pub fn rank_with(rows: &SparseRows, cuts: RankCuts) -> RankReport {
    let shape = rows.shape();
    let elimination = checked_elimination(rows, cuts);
    let dependent_rows = dependencies(&elimination, cuts.share);
    let column_freedom = freedom(&elimination.pivots, &elimination.echelon, shape.columns);
    let pivot_rows = elimination.pivot_rows.clone();
    RankReport { rank: elimination.pivots.len(), dependent_rows, column_freedom, pivot_rows }
}

/// The rank alone of [`rank_with`]: the elimination, without the dependencies and the freedom of the columns.
#[must_use]
pub fn rank_count(rows: &SparseRows, cuts: RankCuts) -> usize {
    checked_elimination(rows, cuts).pivots.len()
}

/// How far under the length of its row a pivot stands before the singular values of the rows it was made of are
/// asked whether its direction is one ([`counted_over`]).
const SUSPECT_PIVOT: f64 = 1e-6;

/// THE ELIMINATION WITH ITS SMALL PIVOTS CHECKED: partial pivoting bounds no singular value, so a pivot made of real
/// values can stand far above the direction the rows hold - on unit rows of the values 1 and 1e-8, rows laid twice and
/// rows made as differences, a pivot of 6.7e-9 (its rounding 4e-23) stood where the singular values of the rows went
/// from 1 to under 1e-12: the rows held one direction fewer than the elimination counted. A row whose small pivot the
/// singular values of the rows it was made of do not hold is a dependent row: it is taken out and the elimination
/// runs again, until every small pivot left is a direction of the rows.
fn checked_elimination(rows: &SparseRows, cuts: RankCuts) -> Elimination {
    let columns = rows.shape().columns;
    let mut given = unit_rows(rows, cuts.rows);
    loop {
        let elimination = eliminate(given.clone(), columns, cuts.pivot);
        match counted_over(&elimination, &given, cuts.pivot) {
            Some(row) => given[row].clear(),
            None => return elimination,
        }
    }
}

/// The first pivot row whose pivot stands under [`SUSPECT_PIVOT`] of its row and whose direction the rows it was
/// made of do not hold: the row together with every pivot row its elimination took from, followed back, has fewer
/// singular values above `cut` of the largest than it has rows.
fn counted_over(e: &Elimination, given: &[BTreeMap<usize, f64>], cut: Relative) -> Option<usize> {
    let length = |row: &BTreeMap<usize, f64>| row.values().map(|v| v * v).sum::<f64>().sqrt();
    let small = |at: usize| {
        let row = e.pivot_rows[at];
        e.echelon[at].first().is_some_and(|lead| lead.value.abs() < SUSPECT_PIVOT * length(&given[row]))
    };
    (0..e.pivot_rows.len()).filter(|at| small(*at)).map(|at| e.pivot_rows[at]).find(|row| {
        let mut made_of: BTreeSet<usize> = BTreeSet::from([*row]);
        let mut stack: Vec<usize> = e.taken[*row].iter().map(|t| t.pivot_row).collect();
        while let Some(p) = stack.pop() {
            if made_of.insert(p) {
                stack.extend(e.taken[p].iter().map(|t| t.pivot_row));
            }
        }
        held_directions(&made_of, given, cut) < made_of.len()
    })
}

/// How many directions the rows `of` hold: their singular values above `cut` of the largest.
fn held_directions(of: &BTreeSet<usize>, given: &[BTreeMap<usize, f64>], cut: Relative) -> usize {
    let columns: Vec<usize> =
        of.iter().flat_map(|r| given[*r].keys().copied()).collect::<BTreeSet<usize>>().into_iter().collect();
    let rows: Vec<&BTreeMap<usize, f64>> = of.iter().map(|r| &given[*r]).collect();
    let matrix = faer::Mat::from_fn(rows.len(), columns.len(), |r, c| rows[r].get(&columns[c]).copied().unwrap_or(0.0));
    let Ok(svd) = matrix.thin_svd() else { return of.len() };
    let values: Vec<f64> = svd.S().column_vector().iter().copied().collect();
    let largest = values.iter().copied().fold(0.0_f64, f64::max);
    values.iter().filter(|v| **v > cut.share * largest).count()
}

/// How many times the rounding a value carries it must stand above to be taken as a pivot. A residue of rounding
/// divided by two pivots of rows of 1e-8 (2e-8 and 5e-9) stood at 2.5e-9, over the cut of 1e-9, with a bound on its
/// rounding of the same size; a value of 1e-8 the rows hold stands fifteen decades above its own.
const ABOVE_NOISE: f64 = 100.0;

/// One non-zero value of a row, by its column.
#[derive(Clone, Copy)]
struct Nonzero {
    column: usize,
    value: f64,
}

/// What the elimination took from a row: the pivot row subtracted and its factor.
#[derive(Clone, Copy)]
struct Taken {
    pivot_row: usize,
    factor: f64,
}

struct Elimination {
    /// The pivot columns, in the order they were taken.
    pivots: Vec<usize>,
    /// The row of each pivot as it was taken, from its pivot column on, in the order of `pivots`.
    echelon: Vec<Vec<Nonzero>>,
    /// The rows given that became pivot rows, in the order of `pivots`.
    pivot_rows: Vec<usize>,
    /// The rows given that no pivot was taken from.
    left_rows: Vec<usize>,
    /// What was taken from each row given.
    taken: Vec<Vec<Taken>>,
}

/// The rows of `rows` as maps by column, values that are not finite or nought dropped; scaled to unit length where
/// `lengths` says so, the rows shorter than its share of the longest emptied.
fn unit_rows(rows: &SparseRows, lengths: RowLengths) -> Vec<BTreeMap<usize, f64>> {
    let mut a: Vec<BTreeMap<usize, f64>> = vec![BTreeMap::new(); rows.shape().rows];
    for e in rows.summed_by_column() {
        if e.value.is_finite() && e.value.abs() > 0.0 {
            a[e.row].insert(e.column, e.value);
        }
    }
    let RowLengths::Scaled { empty: cut } = lengths else {
        return a;
    };
    let norm = |row: &BTreeMap<usize, f64>| row.values().map(|v| v * v).sum::<f64>().sqrt();
    let longest = a.iter().map(norm).fold(0.0_f64, f64::max);
    for row in &mut a {
        let length = norm(row);
        if length > cut.share * longest && length > 0.0 {
            for v in row.values_mut() {
                *v /= length;
            }
        } else {
            row.clear();
        }
    }
    a
}

/// A value the elimination holds and a bound on the rounding it carries: what the subtractions that made it may have
/// left in it ([`Echelon::clear_below`]).
#[derive(Clone, Copy, Default)]
struct Held {
    value: f64,
    noise: f64,
}

/// A value of a pivot row, by its column, with its rounding.
#[derive(Clone, Copy)]
struct HeldAt {
    column: usize,
    held: Held,
}

/// The held value of `row` in `column`; nothing, with no rounding, where the row holds none.
fn held_at(row: &BTreeMap<usize, Held>, column: usize) -> Held {
    row.get(&column).copied().unwrap_or_default()
}

/// The size of the value of `row` in `column` as a pivot reads it: none when the value stands within
/// [`ABOVE_NOISE`] times the rounding it carries, so a residue of rounding divided up by small pivots is never taken
/// for a direction of the rows.
fn clear_size(row: &BTreeMap<usize, Held>, column: usize) -> f64 {
    let held = held_at(row, column);
    if held.value.abs() > ABOVE_NOISE * held.noise { held.value.abs() } else { 0.0 }
}

/// The working state of the elimination: the rows, which row stands at each place and where each row stands.
struct Echelon {
    rows: Vec<BTreeMap<usize, Held>>,
    /// The rows holding a value in each column.
    in_column: Vec<Vec<usize>>,
    /// The row standing at each place.
    at: Vec<usize>,
    /// The place of each row.
    place: Vec<usize>,
}

/// Where [`Echelon::largest`] looks: one column, from one place on.
#[derive(Clone, Copy, Debug)]
struct PivotSearch {
    /// The column searched.
    column: usize,
    /// The first place searched.
    next: usize,
}

impl Echelon {
    /// The place from `next` on whose row holds the largest value in `column`, the first of them on a tie, and the size
    /// of that value. Places without a value in the column hold 0.
    fn largest(&self, search: PivotSearch) -> Choice {
        let PivotSearch { column, next } = search;
        let mut chosen = next;
        let mut best = clear_size(&self.rows[self.at[next]], column);
        for holder in &self.in_column[column] {
            let spot = self.place[*holder];
            let size = clear_size(&self.rows[*holder], column);
            if spot > next && (size > best || (size >= best && spot < chosen)) {
                chosen = spot;
                best = size;
            }
        }
        Choice { place: chosen, size: best }
    }

    /// Clears `column` from every row standing after place `next` by the pivot row `pivot`; writes what was taken, and
    /// the rounding each subtraction may leave: the noise of the value and of the pivot row times the factor, the
    /// relative noise of the factor itself times what is taken, and a unit of the last place of the terms.
    fn clear_below(&mut self, pivot: &PivotRow<'_>, next: usize, taken: &mut [Vec<Taken>]) {
        for holder in self.in_column[pivot.column].clone() {
            if self.place[holder] <= next {
                continue;
            }
            let held = held_at(&self.rows[holder], pivot.column);
            let factor = held.value / pivot.lead.value;
            if factor.abs() > 0.0 {
                crate::work::did(crate::work::WorkKind::EntryEliminated, pivot.values.len());
                let of_factor =
                    held.noise / held.value.abs() + pivot.lead.noise / pivot.lead.value.abs() + f64::EPSILON;
                for p in pivot.values {
                    let in_column = &mut self.in_column;
                    let slot = self.rows[holder].entry(p.column).or_insert_with(|| {
                        in_column[p.column].push(holder);
                        Held::default()
                    });
                    // A value left within SHARE_NOISE of the larger of its two terms is rounding of an exact
                    // cancellation. Kept, it is divided by the next small pivot of its column: on unit rows where one
                    // row is the difference of two others and another holds 1e-8 (4.4e-9 at unit length) in the
                    // column they cancel in, the 1e-16 left was carried up to 1e-8 and taken as a pivot, a rank of 8
                    // where the rows hold 7.
                    let removed = factor * p.held.value;
                    let left = slot.value - removed;
                    slot.noise += factor.abs() * p.held.noise
                        + removed.abs() * of_factor
                        + f64::EPSILON * (slot.value.abs() + removed.abs());
                    slot.value =
                        if left.abs() <= SHARE_NOISE * slot.value.abs().max(removed.abs()) { 0.0 } else { left };
                }
                taken[holder].push(Taken { pivot_row: pivot.row, factor });
            }
        }
    }
}

/// The place a pivot is taken from and the size of its value.
struct Choice {
    place: usize,
    size: f64,
}

/// A pivot row as the elimination uses it.
struct PivotRow<'a> {
    /// The row given.
    row: usize,
    /// The pivot column.
    column: usize,
    /// The pivot value and its rounding.
    lead: Held,
    /// The row from its pivot column on, with the rounding of each value.
    values: &'a [HeldAt],
}

/// Sparse Gaussian elimination with partial pivoting over unit rows (see [`rank`]).
fn eliminate(given: Vec<BTreeMap<usize, f64>>, columns: usize, cut: Relative) -> Elimination {
    // a value of a unit row carries the rounding of its scaling, a unit of its last place
    let rows: Vec<BTreeMap<usize, Held>> = given
        .into_iter()
        .map(|row| row.into_iter().map(|(c, value)| (c, Held { value, noise: f64::EPSILON * value.abs() })).collect())
        .collect();
    let count = rows.len();
    let mut in_column: Vec<Vec<usize>> = vec![Vec::new(); columns];
    for (index, row) in rows.iter().enumerate() {
        for column in row.keys() {
            in_column[*column].push(index);
        }
    }
    let mut work = Echelon { rows, in_column, at: (0..count).collect(), place: (0..count).collect() };
    let mut taken: Vec<Vec<Taken>> = vec![Vec::new(); count];
    let mut pivots = Vec::new();
    let mut echelon = Vec::new();
    let mut next = 0_usize;
    let threshold = cut.share.max(0.0);
    for column in 0..columns {
        if next >= count {
            break;
        }
        let best = work.largest(PivotSearch { column, next });
        if best.size <= threshold {
            continue;
        }
        let chosen = best.place;
        let pivot_row = work.at[chosen];
        let values: Vec<HeldAt> =
            work.rows[pivot_row].range(column..).map(|(c, held)| HeldAt { column: *c, held: *held }).collect();
        let Some(first) = values.first().filter(|first| first.column == column) else {
            continue;
        };
        let lead = first.held;
        let displaced = work.at[next];
        work.at.swap(next, chosen);
        work.place[pivot_row] = next;
        work.place[displaced] = chosen;
        let row = PivotRow { row: pivot_row, column, lead, values: &values };
        work.clear_below(&row, next, &mut taken);
        pivots.push(column);
        echelon.push(values.iter().map(|at| Nonzero { column: at.column, value: at.held.value }).collect());
        next += 1;
    }
    let pivot_rows = work.at[..next].to_vec();
    let left_rows = work.at[next..].to_vec();
    Elimination { pivots, echelon, pivot_rows, left_rows, taken }
}

/// The sums of the rows given that each row left without a pivot came to stand for: a row is itself less each factor
/// times the sum of the pivot row it was taken by. The pivot rows reached are made first, in the order they became
/// pivots - a pivot row was itself taken from by earlier pivots alone. Made afterwards from what was taken instead of
/// followed through the elimination: followed, the sums grew with the fill, 42 ms against 9 ms of the elimination on a
/// sketch of 1 062 points on lines.
fn dependencies(e: &Elimination, cut: Relative) -> Vec<Dependency> {
    let mut reached: BTreeSet<usize> = BTreeSet::new();
    let mut stack: Vec<usize> = e.left_rows.iter().flat_map(|r| e.taken[*r].iter().map(|t| t.pivot_row)).collect();
    while let Some(p) = stack.pop() {
        if reached.insert(p) {
            stack.extend(e.taken[p].iter().map(|t| t.pivot_row));
        }
    }
    let combination_of = |row: usize, made: &BTreeMap<usize, BTreeMap<usize, f64>>| {
        let mut sum: BTreeMap<usize, f64> = BTreeMap::new();
        sum.insert(row, 1.0);
        for t in &e.taken[row] {
            if let Some(of_pivot) = made.get(&t.pivot_row) {
                for (k, v) in of_pivot {
                    *sum.entry(*k).or_insert(0.0) -= t.factor * v;
                }
            }
        }
        sum
    };
    let mut made: BTreeMap<usize, BTreeMap<usize, f64>> = BTreeMap::new();
    for p in e.pivot_rows.iter().filter(|p| reached.contains(p)) {
        let sum = combination_of(*p, &made);
        made.insert(*p, sum);
    }
    e.left_rows
        .iter()
        .map(|row| {
            let sum = combination_of(*row, &made);
            let biggest = sum.values().fold(0.0_f64, |m, v| m.max(v.abs()));
            let shares = sum
                .into_iter()
                .filter(|(_, f)| f.abs() > cut.share * biggest)
                .map(|(r, factor)| RowShare { row: r, factor })
                .collect();
            Dependency { row: *row, shares }
        })
        .collect()
}

/// Whether each column moves: a column without a pivot moves by itself; a pivot column moves when back substitution
/// of the echelon rows gives it a share of a free column above [`MOVES_SHARE`]. The free columns are carried as sparse
/// sums, so the work is the non-zeros of the echelon times the shares that reach each row.
fn freedom(pivots: &[usize], echelon: &[Vec<Nonzero>], columns: usize) -> Vec<ColumnFreedom> {
    let mut is_pivot = vec![false; columns];
    for c in pivots {
        is_pivot[*c] = true;
    }
    let mut moves: Vec<ColumnFreedom> =
        is_pivot.iter().map(|p| if *p { ColumnFreedom::Held } else { ColumnFreedom::Moves }).collect();
    let mut share: Vec<Option<BTreeMap<usize, f64>>> = (0..columns)
        .map(|c| {
            (!is_pivot[c]).then(|| {
                let mut own = BTreeMap::new();
                own.insert(c, 1.0);
                own
            })
        })
        .collect();
    for (c, row) in pivots.iter().zip(echelon).rev() {
        let Some((lead, rest)) = row.split_first() else {
            continue;
        };
        let mut sum: BTreeMap<usize, f64> = BTreeMap::new();
        for nz in rest {
            if let Some(of_column) = &share[nz.column] {
                for (f, w) in of_column {
                    *sum.entry(*f).or_insert(0.0) -= nz.value * w / lead.value;
                }
            }
        }
        sum.retain(|_, w| w.abs() > SHARE_NOISE);
        if sum.values().any(|w| w.abs() > MOVES_SHARE) {
            moves[*c] = ColumnFreedom::Moves;
        }
        share[*c] = Some(sum);
    }
    moves
}
