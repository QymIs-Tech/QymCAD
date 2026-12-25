//! What a settle keeps of the solves of one sketch from frame to frame: the splits of its three problems (every point
//! held but those a value typed anew sizes, the points held for a size, the problem as it stands), the problem patched
//! from step to step, what its preparing remembers, the cuts of its corners, whether the revision before held and the
//! curves of its contours; and what a step touched in each problem, told to its split.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::{EntityRec, Id, SketchRec};
use qymcad_solver::sketch::{KeptLayout, SketchProblem, SketchSolution};

use super::reached::BaseSaid;
use super::{Marked, Solving, request_of};
use crate::sketch::contours::KeptCurves;
use crate::sketch::preparing::KeptPreparing;
use crate::sketch::sizes::CutsKept;
use crate::sketch::translate::KeptProblem;

/// What a settle keeps from frame to frame: the problem given out last with its three splits, what the preparing
/// remembers, the cuts of the corners, what the base of the edit said, and the curves the contours were found from.
#[derive(Clone, Debug, Default)]
pub(crate) struct SettleLayouts {
    /// The split of the problem with the points held for a size.
    held: KeptLayout,
    /// The split of the problem as it stands.
    plain: KeptLayout,
    /// The split of the problem with every point held but those a value typed anew sizes ([`super::still_for_values`]):
    /// fixed otherwise than the other two, so kept apart from them.
    still: KeptLayout,
    /// The problem of the sketch the settle before put to the solver, patched to the next ([`KeptProblem`]).
    pub(super) problem: KeptProblem,
    /// What the preparing of the sketch remembers ([`KeptPreparing`]).
    pub(in crate::sketch) preparing: KeptPreparing,
    /// The cuts of the corners of the sketch, caught up at every settle ([`CutsKept`]).
    pub(super) cuts: CutsKept,
    /// What the solve of the revision an edit started from said, where it was asked last ([`BaseSaid`]).
    pub(super) base: Option<BaseSaid>,
    /// The curves the frame before found its contours from.
    pub(super) curves: KeptCurves,
    /// The mark of the problem given out that `plain` solved last ([`KeptProblem::given`]); `None` where it solved
    /// another problem last.
    plain_mark: Option<u64>,
    /// The problem given out that `held` solved last, and the points it held; `None` where it solved another last.
    held_mark: Option<HeldMark>,
    /// The problem given out that `still` solved last, and the points it held; `None` where it solved another last.
    still_mark: Option<HeldMark>,
}

/// Which of the problems of a settle is solved.
#[derive(Clone, Copy)]
pub(super) enum Posed<'k> {
    /// With every point held but those a value typed anew sizes: the points `keys` held ([`super::still_for_values`]).
    Still(&'k BTreeSet<qymcad_solver::sketch::PointKey>),
    /// With the points `keys` held for a size held still.
    Held(&'k BTreeSet<qymcad_solver::sketch::PointKey>),
    /// As it stands.
    Plain,
}

/// The problem given out that a split of a problem holding points solved last, and the points it held.
#[derive(Clone, Debug)]
struct HeldMark {
    mark: u64,
    keys: BTreeSet<qymcad_solver::sketch::PointKey>,
}

impl SettleLayouts {
    /// What the whole pass of the contours finds in `sketch`, where the last frame found it ([`KeptCurves`]).
    pub(crate) fn found_for(
        &self,
        sketch: &SketchRec,
        relaid: &BTreeMap<Id<EntityRec>, qymcad_curve2::Curve>,
    ) -> Option<&[crate::sketch::contours::Found]> {
        self.curves.found_for(sketch, relaid)
    }
}

impl SettleLayouts {
    /// The solve of `problem`, posed as `posed`, asked by `request`: answered by the split of that problem kept.
    /// The problem given out under a mark is posed as what changed in it since the problem that split solved last,
    /// where that was the one it was patched from ([`qymcad_solver::sketch::Touched`]); a problem holding points is
    /// told besides every point held now and not before, or before and not now ([`held_touched`]).
    pub(super) fn solve(&mut self, problem: &SketchProblem, posed: Posed<'_>, solving: Solving<'_>) -> SketchSolution {
        let request = request_of(solving);
        match posed {
            Posed::Still(keys) => {
                let touched = held_touched(solving.given, self.still_mark.as_ref(), keys);
                let solution = self.still.solve_touched(problem, touched.as_ref(), &request);
                self.still_mark = solving.given.map(|given| HeldMark { mark: given.mark, keys: keys.clone() });
                solution
            }
            Posed::Held(keys) => {
                let touched = held_touched(solving.given, self.held_mark.as_ref(), keys);
                let solution = self.held.solve_touched(problem, touched.as_ref(), &request);
                self.held_mark = solving.given.map(|given| HeldMark { mark: given.mark, keys: keys.clone() });
                solution
            }
            Posed::Plain => {
                let since = solving.given.and_then(|given| given.since).filter(|c| Some(c.from) == self.plain_mark);
                let solution = self.plain.solve_touched(problem, since.map(|c| &c.touched), &request);
                self.plain_mark = solving.given.map(|given| given.mark);
                solution
            }
        }
    }
}

/// WHAT A STEP TOUCHED in a problem holding the points `keys`, against the problem holding the points of `was` a split
/// solved last: what the patch of the problem touched, and every point held now and not before or before and not now;
/// `None` where the problem is not given out, was built whole, or the split solved another problem last.
fn held_touched(
    given: Option<Marked<'_>>,
    was: Option<&HeldMark>,
    keys: &BTreeSet<qymcad_solver::sketch::PointKey>,
) -> Option<qymcad_solver::sketch::Touched> {
    let change = given?.since?;
    let was = was.filter(|was| was.mark == change.from)?;
    let mut touched = change.touched.clone();
    touched.points.extend(was.keys.symmetric_difference(keys).copied());
    Some(touched)
}
