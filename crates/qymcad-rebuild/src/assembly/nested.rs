//! THE PLACES A SOLVE WRITES, parents before children: a component the solve moved stands where the solve put it in the
//! world; every other one keeps its place in its parent and travels with it, so the parts of a sub-assembly a joint
//! moves go with it. A component carried that way that a joint or a mate holds is solved again from where it was
//! carried, at most [`NESTED_PASSES`] times, as the released program solved a nested assembly until it settled.
//! Reported behaviour: a slider driving a sub-assembly 10 mm left the part inside it standing where it was.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::{ComponentRec, DocView, Id, WorldPoses};
use qymcad_math::{Placement, tol};
use qymcad_solver::assembly::{AsmProblem, AsmRequest, AsmResult, AsmSolution, BodyKey as SolverBody, solve};

use super::solver_body;

/// How many times an assembly is solved at most, each from where the last one carried its nested components. The
/// released program took three: a nested joint is solved against the place its parent was carried to by the pass
/// before, and the answer settles in the second pass; the third checks it.
const NESTED_PASSES: usize = 3;

/// Where a component of the problem stood before a solve and where the solve put it, in the world.
#[derive(Clone, Copy)]
struct Stand {
    start: Placement,
    solved: Placement,
}

/// The new places of the components of a problem: in their parents, in the world, and whether a component a joint or
/// a mate holds was carried off the place the solve gave it.
struct Placed {
    local: BTreeMap<Id<ComponentRec>, Placement>,
    world: BTreeMap<Id<ComponentRec>, Placement>,
    held: HeldStand,
}

/// Whether every component a joint or a mate holds stands where the solve put it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum HeldStand {
    /// Each stands where the solve put it.
    AsSolved,
    /// One was carried off it by a parent: the assembly is solved again from there.
    Carried,
}

/// A component and how many parents stand above it: the order a solve is written in, parents first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct ByDepth {
    depth: usize,
    id: Id<ComponentRec>,
}

/// Where a component stands after a solve: in its parent and in the world.
#[derive(Clone, Copy)]
struct Stood {
    local: Placement,
    world: Placement,
}

/// What a solve of an assembly comes to: the place of every component of the problem in its parent, and the last
/// solution.
pub(super) struct Written {
    pub(super) local: BTreeMap<Id<ComponentRec>, Placement>,
    pub(super) solution: AsmSolution,
}

/// The revision an assembly is solved in, and the world placements where the person put its components, kept
/// ([`WorldPoses`]): a parent's place is read from them, not walked again.
#[derive(Clone, Copy)]
pub(super) struct Solving<'a> {
    pub(super) view: DocView<'a>,
    pub(super) authored: &'a WorldPoses,
}

/// THE ASSEMBLY SOLVED AND WRITTEN parents before children ([`place`]), solved again from where the components a joint
/// holds were carried by their parents while any was, at most [`NESTED_PASSES`] times.
pub(super) fn solve_written(solving: Solving<'_>, mut asm: AsmProblem, request: &AsmRequest<'_>) -> Written {
    let view = solving.view;
    let ids: BTreeMap<SolverBody, Id<ComponentRec>> =
        view.components().store().iter().map(|c| (solver_body(c.id), c.id)).collect();
    let mut pass = 1;
    loop {
        let solution = solve(&asm, request);
        let placed = place(solving, &ids, &asm, &solution);
        if placed.held == HeldStand::AsSolved || pass >= NESTED_PASSES {
            return Written { local: placed.local, solution };
        }
        for body in &mut asm.bodies {
            if let Some(world) = ids.get(&body.key).and_then(|id| placed.world.get(id)) {
                body.pose = *world;
            }
        }
        pass += 1;
    }
}

/// The new place of every component of `asm` after `solution`: one the solve moved by more than
/// [`tol::SAME_POINT`] at the world place it was given, in its parent as the parent now stands; one it did not move at
/// its place in its parent before the solve, so it goes where its parent goes.
fn place(
    solving: Solving<'_>,
    ids: &BTreeMap<SolverBody, Id<ComponentRec>>,
    asm: &AsmProblem,
    solution: &AsmSolution,
) -> Placed {
    let poses = match solution.result() {
        AsmResult::Held { poses, .. } | AsmResult::Partly { poses, .. } => poses,
    };
    let stands: BTreeMap<Id<ComponentRec>, Stand> = asm
        .bodies
        .iter()
        .zip(poses)
        .filter_map(|(body, solved)| ids.get(&body.key).map(|id| (*id, Stand { start: body.pose, solved: *solved })))
        .collect();
    let held: BTreeSet<SolverBody> = solution.groups().iter().flat_map(|g| g.bodies.iter().copied()).collect();
    // a parent's world place reads unless the document's chain of parents is broken, which its audit says; a component
    // whose parent's place does not read is not written and keeps its place in its parent as the document holds it
    let view = solving.view;
    let authored = |id: Id<ComponentRec>| {
        solving.authored.world(&view, id).or_else(|| qymcad_doc::component_world(&view, id, &qymcad_doc::Authored).ok())
    };
    let mut order: Vec<ByDepth> =
        stands.keys().map(|id| ByDepth { depth: view.components().depth(*id), id: *id }).collect();
    order.sort_unstable();
    let mut placed = Placed { local: BTreeMap::new(), world: BTreeMap::new(), held: HeldStand::AsSolved };
    for ByDepth { id, .. } in order {
        let Some(stand) = stands.get(&id).copied() else { continue };
        let parent = view.component(id).and_then(|c| c.parent);
        let parent_start = match parent {
            None => Some(Placement::IDENTITY),
            Some(p) => stands.get(&p).map(|s| s.start).or_else(|| authored(p)),
        };
        let parent_now = match parent {
            None => Some(Placement::IDENTITY),
            Some(p) => placed.world.get(&p).copied().or_else(|| authored(p)),
        };
        let (Some(parent_start), Some(parent_now)) = (parent_start, parent_now) else { continue };
        let stood = if stand.solved.same_as(stand.start, tol::SAME_POINT) {
            let local = stand.start.then(parent_start.inverse());
            Stood { local, world: local.then(parent_now) }
        } else {
            Stood { local: stand.solved.then(parent_now.inverse()), world: stand.solved }
        };
        if !stood.world.same_as(stand.solved, tol::SAME_POINT) && held.contains(&solver_body(id)) {
            placed.held = HeldStand::Carried;
        }
        placed.local.insert(id, stood.local);
        placed.world.insert(id, stood.world);
    }
    placed
}
