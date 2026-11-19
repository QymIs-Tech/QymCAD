//! THE SPLIT OF A PROBLEM KEPT FOR THE NEXT SOLVE of a problem of the same shape: what [`super::parts::accept`] took
//! of it and the parts [`super::parts::parts`] split it into depend only on which points, radii and constraints it
//! holds and what each constraint names, never on where the points stand. The frames of a drag solve one sketch again
//! and again with the points elsewhere; on a sketch of 95 curves the accept and the split were half of each solve, two
//! solves a frame. A problem of another shape (a point or a constraint more or less, a constraint naming other points,
//! a point fixed or let go) is split again and kept in place of the old split; a problem with a point or a radius at no
//! number is split as [`super::solve`] splits it, and not kept.
//!
//! With the split the answer of each of its parts is kept ([`super::memory`]), by the part, with what it was worked out
//! from: a part is worked out again only where something its answer reads differs. The answers outlive a split: a
//! problem of another shape keeps the answers of the parts it still has, so a constraint laid works the part it ties
//! and no other.

use std::sync::Arc;

mod touched;

pub use touched::Touched;
use touched::{Asked, Last, Solved};

use super::layout::{curves_of, points_of, radii_needed};
use super::memory::PartMemory;
use super::parts::{Accepted, Part, accept, parts};
use super::run::{Taken, part_keys};
use super::{
    ConstraintKey, CurveVar, Fixedness, PointKey, Role, SketchProblem, SketchRefusal, SketchSolution, SolveRequest,
};

/// The split of the last problem solved through it, kept for the next one of the same shape.
#[derive(Clone, Debug, Default)]
pub struct KeptLayout {
    kept: Option<Kept>,
}

/// A split and the shape of the problem it was made of, the answers of its parts, and the last solve by part.
#[derive(Clone, Debug)]
struct Kept {
    /// The split of the last problem split whole; `None` once a solve of what a step touched answered past it.
    split: Option<Shaped>,
    memory: PartMemory,
    /// The last solve, by part ([`touched`]); `None` where a solve of what a step touched could not start from it.
    last: Option<Last>,
}

/// A split to solve through and the answers of its parts.
struct Ready {
    shaped: Shaped,
    memory: PartMemory,
}

/// A split and the shape of the problem it was made of.
#[derive(Clone, Debug)]
struct Shaped {
    shape: Shape,
    split: Split,
}

/// What the accept and the split made of a problem, by places in the problem.
#[derive(Clone, Debug)]
pub(crate) struct Split {
    /// The places of the points taken, in the order taken.
    point_places: Vec<usize>,
    /// The places of the radii taken.
    radius_places: Vec<usize>,
    /// The places of the constraints taken.
    constraint_places: Vec<usize>,
    /// What was not taken.
    refusals: Vec<SketchRefusal>,
    /// The parts, by places among what was taken.
    pub(crate) parts: Vec<Part>,
    /// The keys of the points of each part, in the order of the part.
    keys: Vec<Arc<[PointKey]>>,
}

/// THE SHAPE OF A PROBLEM: everything the accept and the split read, nothing of where the points stand.
#[derive(Clone, Debug, Default, PartialEq)]
struct Shape {
    /// The key of every point, in order.
    points: Vec<PointKey>,
    /// Whether each is free.
    fixed: Vec<Fixedness>,
    /// The centre of every radius, in order.
    centres: Vec<PointKey>,
    /// Every constraint, in order.
    rows: Vec<RowShape>,
    /// The points every constraint names, one after another.
    named: Vec<PointKey>,
    /// The centres whose radii every constraint reads, one after another.
    radii: Vec<PointKey>,
    /// The number of nodes of every spline every constraint names, one after another.
    nodes: Vec<usize>,
}

/// What of one constraint the shape holds: its key and role, and where its lists end in the shape's lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RowShape {
    key: ConstraintKey,
    role: Role,
    named: usize,
    radii: usize,
    nodes: usize,
}

impl Shape {
    fn of(problem: &SketchProblem) -> Shape {
        let mut shape = Shape {
            points: problem.points.iter().map(|p| p.key).collect(),
            fixed: problem.points.iter().map(|p| p.fixed).collect(),
            centres: problem.radii.iter().map(|r| r.centre).collect(),
            ..Shape::default()
        };
        for keyed in &problem.constraints {
            shape.named.extend(points_of(&keyed.constraint));
            shape.radii.extend(radii_needed(&keyed.constraint));
            for curve in curves_of(&keyed.constraint) {
                if let CurveVar::Spline(spline) = curve {
                    shape.nodes.push(spline.nodes.len());
                }
            }
            shape.rows.push(RowShape {
                key: keyed.key,
                role: keyed.role,
                named: shape.named.len(),
                radii: shape.radii.len(),
                nodes: shape.nodes.len(),
            });
        }
        shape
    }
}

/// Whether every point and every radius of `problem` stands at a number: what the accept checks of where things stand.
fn finite(problem: &SketchProblem) -> bool {
    problem.points.iter().all(|p| p.at.is_finite()) && problem.radii.iter().all(|r| r.value.mm.is_finite())
}

impl Split {
    /// The split of what `accepted` took of `problem`.
    fn of(accepted: &Accepted<'_>) -> Split {
        let parts = parts(accepted);
        Split {
            point_places: accepted.point_places.clone(),
            radius_places: accepted.radius_places.clone(),
            constraint_places: accepted.constraint_places.clone(),
            refusals: accepted.refusals.clone(),
            keys: part_keys(accepted, &parts),
            parts,
        }
    }

    /// What the accept takes of `problem`, a problem of the shape this split was made of, read through the split:
    /// the same lists the accept makes, with the points where `problem` has them.
    fn accepted<'p>(&self, problem: &'p SketchProblem) -> Accepted<'p> {
        let points = self.point_places.iter().filter_map(|place| problem.points.get(*place)).copied().collect();
        Accepted {
            points,
            point_places: self.point_places.clone(),
            radii: self.radius_places.iter().filter_map(|place| problem.radii.get(*place)).copied().collect(),
            radius_places: self.radius_places.clone(),
            constraints: self.constraint_places.iter().filter_map(|place| problem.constraints.get(*place)).collect(),
            constraint_places: self.constraint_places.clone(),
            refusals: self.refusals.clone(),
        }
    }
}

impl KeptLayout {
    /// THE SOLVE OF A PROBLEM SOLVED AGAIN AND AGAIN: the answer of [`super::solve`] for the same problem and request,
    /// bit for bit, the split taken from the last solve through this layout where the problem has its shape, and the
    /// answer of a part taken from the last solve where the part and what the solve asks of it are as they were.
    #[must_use]
    pub fn solve(&mut self, problem: &SketchProblem, request: &SolveRequest<'_>) -> SketchSolution {
        self.solve_touched(problem, None, request)
    }

    /// THE SOLVE OF A PROBLEM A STEP TOUCHED: [`KeptLayout::solve`], bit for bit, told by the caller what `touched`
    /// the problem since the problem solved last through this layout, so only the parts it touches are posed to the
    /// solver ([`Touched`]); told nothing, or where the last solve is no ground to stand on, the whole problem is.
    #[must_use]
    pub fn solve_touched(
        &mut self,
        problem: &SketchProblem,
        touched: Option<&Touched>,
        request: &SolveRequest<'_>,
    ) -> SketchSolution {
        if !finite(problem) {
            self.kept = None;
            return super::solve(problem, request);
        }
        if let Some(touched) = touched
            && let Some(kept) = self.kept.as_mut()
            && let Some(last) = kept.last.as_mut()
            && let Some(solution) = last.solve(Asked { problem, touched, request }, &mut kept.memory)
        {
            kept.split = None;
            return solution;
        }
        let shape = Shape::of(problem);
        // a problem of another shape is split again, and the answers of the parts it did not touch are kept
        let Ready { shaped: split, mut memory } = match self.kept.take() {
            Some(Kept { split: Some(shaped), memory, .. }) if shaped.shape == shape => Ready { shaped, memory },
            was => {
                let accepted = accept(problem);
                let split = Split::of(&accepted);
                let mut memory = was.map(|was| was.memory).unwrap_or_default();
                memory.keep_only(&split.parts, &accepted);
                Ready { shaped: Shaped { shape, split }, memory }
            }
        };
        let accepted = split.split.accepted(problem);
        let taken = Taken { problem, accepted: &accepted, parts: &split.split.parts, keys: &split.split.keys };
        let scale = super::run::Scale::of(&accepted.points);
        let solution = super::run::solve_split(taken, request, super::run::Split { scale, memory: Some(&mut memory) });
        let solved = Solved { accepted: &accepted, parts: &split.split.parts, solution: &solution, scale, request };
        let last = Last::of(solved);
        self.kept = Some(Kept { split: Some(split), memory, last });
        solution
    }
}
