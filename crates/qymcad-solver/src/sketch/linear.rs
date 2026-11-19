//! THE ROWS OF A SKETCH where it stands: the residual of every constraint that holds geometry and the one Jacobian the
//! solve, the freedom count and the conflicts read, with the unknowns laid out as the solve lays them. What an outside
//! check of the derivatives, or a person tracing a stuck sketch, reads.

use qymcad_math::linalg::{Shape, SparseRows};

use super::layout::{Layout, Now};
use super::parts::accept;
use super::rows::{Eval, Want, rows};
use super::system::place;
use super::{ConstraintKey, ConstraintRows, Role, SketchProblem, Unknown};

/// The rows of every constraint of `problem` that holds geometry (no reference dimension), at its points and radii:
/// their values, the constraint of each, the Jacobian, and what each column is - a run starting where it stands.
#[must_use]
pub fn constraint_rows(problem: &SketchProblem) -> ConstraintRows {
    constraint_rows_at(RunAt { problem, start: problem })
}

/// A sketch where it stands, and where the run that reached it started.
#[derive(Clone, Copy)]
pub struct RunAt<'p> {
    /// The sketch where it stands.
    pub problem: &'p SketchProblem,
    /// The same sketch where the run started, its points and radii moved.
    pub start: &'p SketchProblem,
}

/// THE ROWS OF A SKETCH IN A RUN THAT STARTED ELSEWHERE: what a row weighs by the place its run began (the size of an
/// ellipse a point on it is measured against) is read at `at.start`, the rest at `at.problem`. The start is the same
/// sketch, its points and radii moved, so both lay out alike.
#[must_use]
pub fn constraint_rows_at(at: RunAt<'_>) -> ConstraintRows {
    let RunAt { problem, start } = at;
    let accepted = accept(problem);
    let laid = Layout::of(&accepted.points, &accepted.radii);
    let layout = &laid.layout;
    let from = accept(start);
    let began = Layout::of(&from.points, &from.radii);
    let now = Now { layout, x: &laid.start };
    // a start that lays out otherwise (a point it does not take) is no start of this run: the run starts where it is
    let start = if began.start.len() == laid.start.len() { Now { layout, x: &began.start } } else { now };
    let eval = Eval { now, start };
    let mut values = Vec::new();
    let mut owners: Vec<ConstraintKey> = Vec::new();
    let mut made = Vec::new();
    for keyed in accepted.constraints.iter().filter(|k| k.role != Role::Reference) {
        let before = made.len();
        rows(&keyed.constraint, &eval, Want::Slopes, &mut made);
        owners.extend(core::iter::repeat_n(keyed.key, made.len() - before));
    }
    let mut jacobian = SparseRows::new(Shape { rows: made.len(), columns: layout.unknowns() });
    for (r, row) in made.iter().enumerate() {
        values.push(row.value);
        place(r, &row.slopes, layout, &mut jacobian);
    }
    let mut unknowns: Vec<Option<Unknown>> = vec![None; layout.unknowns()];
    for point in &accepted.points {
        if let Some(c) = layout.columns(point.key) {
            if let Some(slot) = unknowns.get_mut(c.x) {
                *slot = Some(Unknown::X(point.key));
            }
            if let Some(slot) = unknowns.get_mut(c.y) {
                *slot = Some(Unknown::Y(point.key));
            }
        }
    }
    for radius in &accepted.radii {
        if let Some(slot) = layout.radius_column(radius.centre).and_then(|c| unknowns.get_mut(c)) {
            *slot = Some(Unknown::Radius(radius.centre));
        }
    }
    ConstraintRows { values, owners, jacobian, unknowns: unknowns.into_iter().flatten().collect() }
}
