//! THE DIAGNOSTICS DOOR: the freedom left in a sketch, its free points, its redundant and its contradictory
//! constraints, part by part, each part remembered.
//!
//! The freedom, the free points and the redundant constraints come from the rank of the rows of the holding constraints
//! differenced over the unknowns, each row scaled to unit length so the rank does not depend on the scale of the sketch
//! or on the weights of the rows ([`qymcad_math::linalg::rank_with`]). A constraint that a dependency among the rows
//! holds is a candidate, and it is redundant where the count without it frees nothing. The contradictory constraints
//! come from the rows with their residuals reduced to row echelon form ([`echelon::reduce`]): a row whose values
//! cancelled while its residual stayed above a millionth of the largest residual of the sketch names constraints that
//! disagree together.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::curve_rows::{Frozen, frozen};
use super::echelon::{self, AugmentedRow, Reduced, Value};
use super::layout::{LaidOut, Layout, Now, image_ties, points_of};
use super::measure::rows_of;
use super::parts::{Accepted, Part, accept, parts};
use super::rows::{Eval, Row, Slope, Want, rows};
use super::system::place;
use super::{
    ConflictSet, ConstraintKey, ConstraintResidual, Diagnosis, Fixedness, KeyedConstraint, PointKey, PointVar,
    RadiusVar, Role, SketchProblem, SketchSolution,
};
use qymcad_math::Relative;
use qymcad_math::linalg::{ColumnFreedom, Entry, RankCuts, RowLengths, rank_count, rank_with};
use qymcad_math::linalg::{Shape, SparseRows};
use qymcad_math::lm::norm;
use qymcad_value::count32;

/// The residual of a reduced row past which its constraints disagree: this share of the largest residual of any row of
/// the sketch, at least of one. A fixed threshold reddened nothing on a 3 m frame and everything on a 2 mm part.
const CONFLICT_SHARE: f64 = 1e-6;

/// The step of the differences the rank reads: absolute, a millionth of a millimetre, taken each way. A forward step
/// left h / (2 L) in the columns a distance along a vertical line of length L does not move (2.5e-7 at L = 2), above
/// the share of the rank a lone column is read against, and a trial Horizontal on that line was counted as a freedom
/// taken; the central difference leaves 1e-16 there.
const STEP: f64 = 1e-6;

/// A row shorter than this is left as it is: it holds nothing, and scaled it would hold noise.
const EMPTY_ROW: f64 = 1e-12;

/// What the memo remembers of one part: the part as it was diagnosed, and the answer.
#[derive(Clone, Debug)]
struct MemoEntry {
    part: PartData,
    answer: PartAnswer,
}

/// What a part is made of, every field of it bearing on the diagnosis: the key of the memo, compared whole on a hit.
#[derive(Clone, Debug, PartialEq)]
struct PartData {
    points: Vec<PointVar>,
    radii: Vec<RadiusVar>,
    constraints: Vec<KeyedConstraint>,
}

/// The diagnosis of one part, as much of it as was asked so far.
#[derive(Clone, Debug, Default)]
struct PartAnswer {
    holds: Option<PartHolds>,
    /// Every row of `[J | r]` reduced: whether it is null, its residual, the driving constraints of a null one.
    reduced: Option<Vec<ReducedRow>>,
}

/// What the rank of a part says: its freedom, its rows in excess, its free points and radii and its redundant
/// constraints.
#[derive(Clone, Debug, Default)]
struct PartHolds {
    free: u32,
    redundant_rows: u32,
    free_points: Vec<PointKey>,
    free_radii: Vec<PointKey>,
    redundant: Vec<ConstraintKey>,
}

/// What a diagnosis is asked for. The rank and the reduction with the residuals are two eliminations of their own,
/// each about as long as the other: on a ladder of 500 rungs held on two rails, 0.3 s and 0.7 s of 2.6 s in a test
/// build, the rest the counts without each constraint a dependency holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    /// The freedom, the free points, the redundant constraints.
    Holds,
    /// The contradictory constraints.
    Conflicts,
    /// Everything.
    Both,
}

impl Asked {
    fn holds(self) -> bool {
        matches!(self, Asked::Holds | Asked::Both)
    }

    fn conflicts(self) -> bool {
        matches!(self, Asked::Conflicts | Asked::Both)
    }
}

/// A row of `[J | r]` of a part reduced, its constraints by key.
#[derive(Clone, Debug, Default)]
struct ReducedRow {
    null: bool,
    residual: f64,
    from: Vec<ConstraintKey>,
}

/// THE DIAGNOSES REMEMBERED part by part: a part whose points stand where they stood, held by the same constraints,
/// has the answer it had. Found by a hash of its keys and coordinates and then compared whole, so two parts that hash
/// alike never share an answer. Each diagnosis keeps the parts it met and lets the others go.
#[derive(Clone, Debug, Default)]
pub struct DiagnosisMemo {
    parts: HashMap<u64, Vec<MemoEntry>>,
}

impl DiagnosisMemo {
    fn take(&mut self, print: u64, part: &PartData) -> Option<PartAnswer> {
        let entries = self.parts.get_mut(&print)?;
        let at = entries.iter().position(|e| e.part == *part)?;
        Some(entries.swap_remove(at).answer)
    }
}

/// The print of a part: keys, coordinate bits and roles mixed a word at a time.
fn print_of(part: &PartData) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mix = |word: u64| h = (h.rotate_left(5) ^ word).wrapping_mul(0x0100_0000_01b3);
    for p in &part.points {
        mix(p.key.raw);
        mix(p.at.x.to_bits());
        mix(p.at.y.to_bits());
        mix(match p.fixed {
            Fixedness::Free => 1,
            Fixedness::Fixed => 2,
        });
    }
    for r in &part.radii {
        mix(r.centre.raw);
        mix(r.value.mm.to_bits());
    }
    for c in &part.constraints {
        mix(c.key.raw);
    }
    h
}

/// THE SKETCH DIAGNOSTICS DOOR: the freedom, free points, redundant constraints and conflicts of `problem` with its
/// points and radii where `at` puts them. `memo` carries the answers of unchanged parts from one call to the next.
#[must_use]
pub fn diagnose(problem: &SketchProblem, at: &SketchSolution, memo: &mut DiagnosisMemo) -> Diagnosis {
    diagnose_standing(&moved(problem, at), memo)
}

/// THE DIAGNOSTICS OF A SKETCH WHERE IT STANDS: [`diagnose`] with the points and radii where `problem` puts them - what
/// a sketch shows between two solves, as it was drawn or opened.
#[must_use]
pub fn diagnose_standing(problem: &SketchProblem, memo: &mut DiagnosisMemo) -> Diagnosis {
    diagnosed(problem, memo, Asked::Both)
}

/// THE CHECKS OF A SKETCH WHERE IT STANDS: [`diagnose_standing`] but the contradictory constraints, which it leaves
/// empty - the freedom, the free points and the redundant constraints a sketch shows on every change.
#[must_use]
pub fn checks_standing(problem: &SketchProblem, memo: &mut DiagnosisMemo) -> Diagnosis {
    diagnosed(problem, memo, Asked::Holds)
}

/// THE CONTRADICTORY CONSTRAINTS OF A SKETCH WHERE IT STANDS: [`diagnose_standing`] with nothing but its conflicts;
/// the freedom and the free and redundant are left empty.
#[must_use]
pub fn conflicts_standing(problem: &SketchProblem, memo: &mut DiagnosisMemo) -> Diagnosis {
    diagnosed(problem, memo, Asked::Conflicts)
}

/// The diagnosis of what is asked, each part from the memo where it holds the answer, worked out where not.
fn diagnosed(problem: &SketchProblem, memo: &mut DiagnosisMemo, asked: Asked) -> Diagnosis {
    let accepted = accept(problem);
    let mut kept: HashMap<u64, Vec<MemoEntry>> = HashMap::new();
    let mut diagnosis = Diagnosis::default();
    let mut free_points = BTreeSet::new();
    let mut free_radii = BTreeSet::new();
    let mut reduced: Vec<ReducedRow> = Vec::new();
    for part in parts(&accepted) {
        let data = data_of(&part, &accepted);
        let print = print_of(&data);
        let mut answer = memo.take(print, &data).unwrap_or_default();
        if asked.holds() {
            let holds = answer.holds.get_or_insert_with(|| holds_of(&data));
            diagnosis.freedom.free = diagnosis.freedom.free.saturating_add(holds.free);
            diagnosis.freedom.redundant = diagnosis.freedom.redundant.saturating_add(holds.redundant_rows);
            free_points.extend(holds.free_points.iter().copied());
            free_radii.extend(holds.free_radii.iter().copied());
            diagnosis.redundant.extend(holds.redundant.iter().copied());
        }
        if asked.conflicts() {
            reduced.extend(answer.reduced.get_or_insert_with(|| reduced_of(&data)).iter().cloned());
        }
        kept.entry(print).or_default().push(MemoEntry { part: data, answer });
    }
    memo.parts = kept;
    diagnosis.free_points = accepted.points.iter().map(|p| p.key).filter(|k| free_points.contains(k)).collect();
    diagnosis.free_radii = accepted.radii.iter().map(|r| r.centre).filter(|k| free_radii.contains(k)).collect();
    diagnosis.redundant.sort_unstable();
    diagnosis.redundant.dedup();
    // The rows of every part judged together, against the largest residual of the sketch.
    let scale = reduced.iter().map(|r| r.residual.abs()).fold(1.0_f64, f64::max);
    for row in reduced.iter().filter(|r| r.null && r.residual.abs() > CONFLICT_SHARE * scale) {
        let set = ConflictSet { constraints: row.from.clone() };
        if !set.constraints.is_empty() && !diagnosis.conflicts.contains(&set) {
            diagnosis.conflicts.push(set);
        }
    }
    diagnosis
}

/// The residual of each constraint the solve took, at the geometry of `at`, in the order of the problem.
#[must_use]
pub fn residuals(problem: &SketchProblem, at: &SketchSolution) -> Vec<ConstraintResidual> {
    residuals_standing(&moved(problem, at))
}

/// The residual of each constraint the solve takes, with the points and radii where `problem` puts them, in the order of
/// the problem.
#[must_use]
pub fn residuals_standing(problem: &SketchProblem) -> Vec<ConstraintResidual> {
    let accepted = accept(problem);
    rows_of(&accepted.points, &accepted.radii, &accepted.constraints)
        .iter()
        .zip(&accepted.constraints)
        .map(|(rows, keyed)| ConstraintResidual { key: keyed.key, residual: norm(rows) })
        .collect()
}

/// THE FREEDOM THE CONSTRAINT `key` TAKES, with the points and radii where `problem` puts them: the freedom of its part
/// without it less the freedom with it - 0 for a constraint that follows from the others, or a reference. Counted in
/// its own part alone, as no other part changes its rank with it: a constraint laid while drawing among 10 000 lines
/// counted the whole sketch twice. 0 for a key the problem does not hold.
#[must_use]
pub fn freedom_taken(problem: &SketchProblem, key: ConstraintKey) -> u32 {
    let accepted = accept(problem);
    let found = parts(&accepted).iter().map(|part| data_of(part, &accepted)).find_map(|data| {
        let at = data.constraints.iter().position(|k| k.key == key)?;
        Some(Holding { data, at })
    });
    let Some(Holding { data, at }) = found else { return 0 };
    if data.constraints.get(at).is_none_or(|k| k.role == Role::Reference) {
        return 0;
    }
    // the row asked about is counted as a row: read through its source, an image row would leave no row to take out
    let counted = counted(&data, Kept::Row(at));
    let with = rank_count(&sparse(&counted.rows.rows, counted.columns), CUTS);
    let without = rank_without(&counted.rows, Leaving { without: at, columns: counted.columns });
    count32(with.saturating_sub(without))
}

/// Which row of a part a count keeps as a row of its own, never read through its source.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kept {
    /// None: every image row the layout may read is read.
    None,
    /// The row at this place among the constraints.
    Row(usize),
}

/// A part and the place among its constraints of the one asked about.
struct Holding {
    data: PartData,
    at: usize,
}

/// The rows a rank of a part is counted over - its holding constraints differenced, its fixed points pinned - and the
/// columns: every point a column, as [`answer_of`] counts them.
struct Counted {
    rows: Differenced,
    columns: usize,
    /// The layout of every point a column.
    open: LaidOut,
}

fn counted(data: &PartData, kept: Kept) -> Counted {
    // the copies of a pattern counted through their source: an image row and the two columns of its copy take nothing
    // from the freedom, and a copy moves where its source moves
    let loose: Vec<PointVar> = data.points.iter().map(|p| PointVar { fixed: Fixedness::Free, ..*p }).collect();
    let rows = data.constraints.iter().enumerate().filter(|(place, _)| kept != Kept::Row(*place)).map(|(_, k)| k);
    let open = Layout::condensed(&loose, &data.radii, &image_ties(rows, None));
    let holding: Vec<usize> = (0..data.constraints.len())
        .filter(|c| {
            data.constraints.get(*c).is_some_and(|k| k.role != Role::Reference && !open.layout.reads(&k.constraint))
        })
        .collect();
    let mut rows = differenced(data, &open.layout, &open.start, &holding);
    pins(&data.points, &open.layout, &mut rows);
    Counted { rows, columns: open.layout.unknowns(), open }
}

/// The problem with its points and radii where the solution puts them.
fn moved(problem: &SketchProblem, at: &SketchSolution) -> SketchProblem {
    let geometry = &at.geometry;
    SketchProblem {
        points: problem
            .points
            .iter()
            .enumerate()
            .map(|(i, p)| PointVar { at: geometry.points.get(i).copied().unwrap_or(p.at), ..*p })
            .collect(),
        radii: problem
            .radii
            .iter()
            .enumerate()
            .map(|(j, r)| RadiusVar { value: geometry.radii.get(j).copied().unwrap_or(r.value), ..*r })
            .collect(),
        constraints: problem.constraints.clone(),
    }
}

fn data_of(part: &Part, accepted: &Accepted<'_>) -> PartData {
    let own = part.own(accepted);
    PartData { points: own.points, radii: own.radii, constraints: own.constraints.into_iter().cloned().collect() }
}

/// The rows of the holding constraints of a part differenced over its unknowns, each row scaled to unit length, and
/// the constraint of each row by its place in the part.
struct Differenced {
    rows: Vec<Vec<Value>>,
    /// The constraint of each row; none for a row pinning a fixed point.
    owner: Vec<Option<usize>>,
}

/// The rows of the constraints `holding` of a part at `x`, each differenced over the columns of the points it names
/// and the radii of those points, by a central step of [`STEP`] each way - the constraint read again twice for every
/// column it holds, the others not; a row on curves at the places one search found at `x` ([`frozen`]) - and scaled
/// to unit length.
fn differenced(data: &PartData, layout: &Layout, x: &[f64], holding: &[usize]) -> Differenced {
    let mut out = Differenced { rows: Vec::new(), owner: Vec::new() };
    let mut moved = x.to_vec();
    for c in holding {
        let Some(keyed) = data.constraints.get(*c) else { continue };
        // a least distance is read at the places its search finds where the part stands, held for every column; a
        // touching is searched afresh, its places held lost the freedom of a tangency 1e5 off the origin
        let held = frozen(&keyed.constraint, &Now { layout, x }).filter(Frozen::is_least);
        let read = |at: &[f64]| -> Vec<f64> {
            if let Some(held) = &held {
                return vec![held.value(&Now { layout, x: at })];
            }
            let eval = Eval { now: Now { layout, x: at }, start: Now { layout, x } };
            let mut made: Vec<Row> = Vec::new();
            rows(&keyed.constraint, &eval, Want::Values, &mut made);
            made.iter().map(|r| r.value).collect()
        };
        let count = read(x).len();
        let mut columns: Vec<usize> = Vec::new();
        for point in points_of(&keyed.constraint) {
            columns.extend(layout.column_list(point));
            columns.extend(layout.radius_column(point));
        }
        columns.sort_unstable();
        columns.dedup();
        let mut made: Vec<Vec<Value>> = vec![Vec::new(); count];
        for column in columns {
            let at = x.get(column).copied().unwrap_or(0.0);
            let mut read_at = |by: f64| {
                let slot = moved.get_mut(column)?;
                *slot = at + by;
                let values = read(&moved);
                if let Some(slot) = moved.get_mut(column) {
                    *slot = at;
                }
                Some(values)
            };
            let Some(ahead) = read_at(STEP) else { continue };
            let Some(behind) = read_at(-STEP) else { continue };
            for (row, (now, then)) in made.iter_mut().zip(ahead.iter().zip(&behind)) {
                let value = (now - then) / (2.0 * STEP);
                if value.abs() > 0.0 {
                    row.push(Value { column, value });
                }
            }
        }
        for mut row in made {
            let length = row.iter().map(|v| v.value * v.value).sum::<f64>().sqrt();
            if length > EMPTY_ROW {
                for v in &mut row {
                    v.value /= length;
                }
            }
            out.rows.push(row);
            out.owner.push(Some(*c));
        }
    }
    out
}

/// The rows of `[J | r]` of the holding constraints of a part where it stands: the derivatives as the solve takes them,
/// summed by the column, unscaled.
fn augmented(data: &PartData, layout: &Layout, x: &[f64], holding: &[usize]) -> Vec<AugmentedRow> {
    let now = Now { layout, x };
    let eval = Eval { now, start: now };
    let mut out = Vec::new();
    for c in holding {
        let Some(keyed) = data.constraints.get(*c) else { continue };
        let mut made: Vec<Row> = Vec::new();
        rows(&keyed.constraint, &eval, Want::Slopes, &mut made);
        for row in made {
            out.push(AugmentedRow { values: by_column(&row.slopes, layout), residual: row.value, owner: *c });
        }
    }
    out
}

/// The slopes of a row put into the columns of the layout and summed by the column, in the order of the columns.
fn by_column(slopes: &[Slope], layout: &Layout) -> Vec<Value> {
    let mut single = SparseRows::new(Shape { rows: 1, columns: layout.unknowns() });
    place(0, slopes, layout, &mut single);
    let mut summed: BTreeMap<usize, f64> = BTreeMap::new();
    for entry in single.entries() {
        *summed.entry(entry.column).or_insert(0.0) += entry.value;
    }
    summed.into_iter().map(|(column, value)| Value { column, value }).collect()
}

/// A constraint left out of a count of rank, and the columns the rows hold.
#[derive(Clone, Copy)]
struct Leaving {
    /// The constraint whose rows are left out.
    without: usize,
    /// The columns of the rows.
    columns: usize,
}

/// The rank of the rows of `differenced` but those of the constraint left out.
fn rank_without(rows: &Differenced, leaving: Leaving) -> usize {
    let Leaving { without, columns } = leaving;
    let kept: Vec<Vec<Value>> =
        rows.rows.iter().zip(&rows.owner).filter(|(_, o)| **o != Some(without)).map(|(r, _)| r.clone()).collect();
    rank_count(&sparse(&kept, columns), CUTS)
}

/// The cuts the rank of a part is counted with: a pivot of 1e-7 of its row and above, as the released count took it
/// (`solver/freedom.rs`: `if best < 1e-7 { continue }`), and a row of a dependency held above 1e-9 of the largest
/// factor. The rows come scaled to unit length by [`differenced`] and are taken as given.
const CUTS: RankCuts =
    RankCuts { pivot: Relative::of(UNDER_RELEASED_PIVOT), share: Relative::of(1e-9), rows: RowLengths::Given };

/// The float just under 1e-7: the one elimination skips a pivot at or under its cut, so a cut of this takes a pivot of
/// 1e-7 itself, as the released count did.
const UNDER_RELEASED_PIVOT: f64 = f64::from_bits(1e-7_f64.to_bits() - 1);

/// The rows of a part as the one sparse matrix of the linear algebra.
fn sparse(rows: &[Vec<Value>], columns: usize) -> SparseRows {
    let mut out = SparseRows::new(Shape { rows: rows.len(), columns });
    for (row, values) in rows.iter().enumerate() {
        for v in values {
            out.push(Entry { row, column: v.column, value: v.value });
        }
    }
    out
}

/// The rows pinning each fixed point where it stands: one row of a unit value by each of its coordinates. The rank is
/// counted with the fixed points as columns held by these rows, so the elimination meets the columns in the order of the
/// points and takes the same rows for pivots wherever a point is fixed.
fn pins(points: &[PointVar], layout: &Layout, rows: &mut Differenced) {
    for point in points.iter().filter(|p| p.fixed == Fixedness::Fixed) {
        for column in layout.column_list(point.key) {
            rows.rows.push(vec![Value { column, value: 1.0 }]);
            rows.owner.push(None);
        }
    }
}

/// What the rank of a part says. A constraint a dependency holds is redundant where taken out it frees nothing: where
/// its rows are independent in the left null space of the rows ([`LeftNull`]) - one whose every row the elimination
/// left without a pivot always is. A part the elimination took a row out of as no direction of its rows is counted
/// again without each such constraint: that row's dependency holds it alone, its partners not told.
fn holds_of(data: &PartData) -> PartHolds {
    // The freedom with every point a column, the fixed ones held by rows of their own.
    let Counted { rows: all, columns, open } = counted(data, Kept::None);
    let found = rank_with(&sparse(&all.rows, columns), CUTS);
    let rank = found.rank;
    let free = columns.saturating_sub(rank);
    let excess = all.rows.len().saturating_sub(rank);
    let moves = |c: &usize| found.column_freedom.get(*c) == Some(&ColumnFreedom::Moves);
    let free_points =
        data.points.iter().filter(|p| open.layout.column_list(p.key).iter().any(moves)).map(|p| p.key).collect();
    let free_radii = data
        .radii
        .iter()
        .filter(|r| open.layout.radius_column(r.centre).as_ref().is_some_and(moves))
        .map(|r| r.centre)
        .collect();
    let mut redundant = Vec::new();
    if excess > 0 {
        let held: BTreeSet<usize> = found
            .dependent_rows
            .iter()
            .flat_map(|d| d.shares.iter().map(|s| s.row))
            .filter_map(|r| all.owner.get(r).copied().flatten())
            .collect();
        let null = LeftNull::of(&found.dependent_rows);
        // a row taken out by the check of small pivots stands in a dependency of its own, its partners not told
        let told =
            if found.dependent_rows.iter().all(|d| d.shares.len() > 1) { Partners::Told } else { Partners::Lost };
        let mut rows_of: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (row, owner) in all.owner.iter().enumerate() {
            if let Some(c) = owner {
                rows_of.entry(*c).or_default().push(row);
            }
        }
        for c in held {
            let Some(keyed) = data.constraints.get(c) else { continue };
            let frees_nothing = || match told {
                Partners::Told => rows_of.get(&c).is_some_and(|rows| null.independent(rows)),
                Partners::Lost => columns.saturating_sub(rank_without(&all, Leaving { without: c, columns })) == free,
            };
            if keyed.role == Role::Driving && frees_nothing() {
                redundant.push(keyed.key);
            }
        }
    }
    PartHolds { free: count32(free), redundant_rows: count32(excess), free_points, free_radii, redundant }
}

/// THE LEFT NULL SPACE OF THE ROWS OF A PART, by row: each dependency of the elimination is a sum of rows that comes to
/// nothing - the dependent row once, less its shares of the pivot rows - and the dependencies, one for each row left
/// without a pivot, span every such sum. Rows taken out of a part leave its rank as it was exactly where they are
/// independent in that space: the rank without them is the rank less their number plus the rank of their factors
/// there. Read off the one elimination of the part: the sketch of a grill of 198 points and 521 rows, 237 of its
/// constraints redundant, is diagnosed in 7 ms, where a count again without each took 371 ms.
struct LeftNull {
    /// The factor of each row in each dependency it stands in, by row.
    by_row: HashMap<usize, Vec<NullShare>>,
}

/// Whether every dependency of an elimination tells the rows it is a sum of.
#[derive(Clone, Copy)]
enum Partners {
    /// Every one does.
    Told,
    /// A row taken out by the check of small pivots stands in one of its own.
    Lost,
}

/// The factor of a row in one dependency.
#[derive(Clone, Copy)]
struct NullShare {
    dependency: usize,
    factor: f64,
}

/// How far a row's factors may come under their length, left by the rows before it, before it counts as following from
/// them: the cut of a pivot of the elimination ([`UNDER_RELEASED_PIVOT`]), the one the count without it skipped by.
const NULL_SHARE: f64 = UNDER_RELEASED_PIVOT;

impl LeftNull {
    fn of(dependencies: &[qymcad_math::linalg::Dependency]) -> LeftNull {
        let mut by_row: HashMap<usize, Vec<NullShare>> = HashMap::new();
        for (dependency, d) in dependencies.iter().enumerate() {
            for share in &d.shares {
                by_row.entry(share.row).or_default().push(NullShare { dependency, factor: share.factor });
            }
        }
        LeftNull { by_row }
    }

    /// Whether `rows` are independent in the space: taken out together, they leave the rank as it was.
    fn independent(&self, rows: &[usize]) -> bool {
        let mut basis: Vec<BTreeMap<usize, f64>> = Vec::with_capacity(rows.len());
        for row in rows {
            let mut v: BTreeMap<usize, f64> = BTreeMap::new();
            for share in self.by_row.get(row).into_iter().flatten() {
                *v.entry(share.dependency).or_insert(0.0) += share.factor;
            }
            let length = v.values().map(|f| f * f).sum::<f64>().sqrt();
            for b in &basis {
                let along: f64 = v.iter().filter_map(|(k, f)| b.get(k).map(|g| f * g)).sum();
                for (k, g) in b {
                    *v.entry(*k).or_insert(0.0) -= along * g;
                }
            }
            let left = v.values().map(|f| f * f).sum::<f64>().sqrt();
            if length == 0.0 || left.is_nan() || left <= NULL_SHARE * length {
                return false;
            }
            basis.push(v.into_iter().map(|(k, f)| (k, f / left)).collect());
        }
        true
    }
}

/// The rows of `[J | r]` of a part reduced, their constraints by key.
fn reduced_of(data: &PartData) -> Vec<ReducedRow> {
    let laid = Layout::condensed(&data.points, &data.radii, &image_ties(data.constraints.iter(), None));
    let holding: Vec<usize> = (0..data.constraints.len())
        .filter(|c| {
            data.constraints.get(*c).is_some_and(|k| k.role != Role::Reference && !laid.layout.reads(&k.constraint))
        })
        .collect();
    let driving = |c: &usize| data.constraints.get(*c).filter(|k| k.role == Role::Driving).map(|k| k.key);
    echelon::reduce(augmented(data, &laid.layout, &laid.start, &holding), laid.layout.unknowns())
        .into_iter()
        .map(|Reduced { null, residual, from }| ReducedRow {
            null,
            residual,
            from: from.iter().filter_map(driving).collect(),
        })
        .collect()
}
