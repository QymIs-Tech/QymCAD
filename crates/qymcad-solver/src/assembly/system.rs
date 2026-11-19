//! THE LEAST SQUARES OF A GROUP of joined bodies: six unknowns of every free body (a shift and a weighed turn), the
//! rows of the primitives, and one run of [`qymcad_math::lm::minimise`] with curvature damping whose steps are applied
//! to the poses themselves.
//!
//! The point the engine carries is, for each free body, its shift and `lever x log(R R0^-1)` - its rotation as a turn
//! from where the run started, weighed. A step is applied to the pose it reaches ([`Residuals::advance`]): steps added
//! into one vector are not the same once a body has turned, and two revolute joints driven to 45 deg crawled to a
//! residual of 2.4e-7 in all 200 steps, though the linearised residual left was 1.9e-14.

use qymcad_math::linalg::{Entry, Shape, SparseRows};
use qymcad_math::lm::{Damping, LmSettings, LmVerdict, NoDeadline, Residuals, StopWhen, Stride, minimise};
use qymcad_math::{Placement, Relative, Vec3, tol};

use super::pose::{Twist, exp, finite, log, retract};
use super::prims::{AsmRow, Primitive, row_count, rows};
use super::{Anchoring, MateKey};
use qymcad_math::lm::norm;

/// How a turn is weighed against a shift in the solve's own step: a radian counts as this many millimetres. Weighed
/// as one, the least-norm step met a shift by swinging a body about its origin: a tab 140 mm from its origin turned
/// 1.1 rad on the first step. Heavier, a turn falls under the damping floor (1e-6 of the largest curvature) and is
/// out of reach; at 1000 the tab turned 0.013 rad and the choice between solutions took the rest back.
pub(crate) const STEP_LEVER: f64 = 1000.0;

/// The most steps of one run.
const STEPS: u32 = 200;

/// The damping of the first step.
const FIRST_DAMPING: f64 = 1e-3;

/// A run is done when its residual is this share of the tolerance of a held joint: the step stops improving anything
/// well inside it.
const DONE_SHARE: f64 = 0.01;

/// A step that lowers the sum of squares by less than this ends the run.
const LEAST_GAIN: f64 = 1e-24;

/// A primitive and the joint or relation it comes from.
#[derive(Clone, Debug)]
pub(crate) struct Owned {
    pub(crate) primitive: Primitive,
    pub(crate) owner: MateKey,
}

/// The unknowns and rows of a group.
pub(crate) struct GroupSys {
    pub(crate) prims: Vec<Owned>,
    columns: Vec<Option<usize>>,
    unknowns: usize,
    rows: usize,
}

/// Where the bodies of a group stand now and where they stood when the run began, by their place in the group.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Departure<'a> {
    pub(crate) poses: &'a [Placement],
    pub(crate) origin: &'a [Placement],
}

impl GroupSys {
    /// The system of `prims` over bodies of which the grounded ones have no unknowns.
    pub(crate) fn new(prims: Vec<Owned>, anchoring: &[Anchoring]) -> GroupSys {
        let mut columns = Vec::with_capacity(anchoring.len());
        let mut unknowns = 0;
        for a in anchoring {
            match a {
                Anchoring::Grounded => columns.push(None),
                Anchoring::Free => {
                    columns.push(Some(unknowns));
                    unknowns += 6;
                }
            }
        }
        let rows = prims.iter().map(|p| row_count(&p.primitive)).sum();
        GroupSys { prims, columns, unknowns, rows }
    }

    pub(crate) fn column(&self, body: usize) -> Option<usize> {
        self.columns.get(body).copied().flatten()
    }

    pub(crate) fn unknowns(&self) -> usize {
        self.unknowns
    }

    pub(crate) fn bodies(&self) -> usize {
        self.columns.len()
    }

    /// Every row, and the place in `prims` of the primitive it comes from.
    pub(crate) fn all_rows(&self, poses: &[Placement]) -> Vec<OwnedRow> {
        let mut out = Vec::with_capacity(self.rows);
        for (k, owned) in self.prims.iter().enumerate() {
            out.extend(rows(&owned.primitive, poses).into_iter().map(|row| OwnedRow { row, prim: k }));
        }
        out
    }

    /// The length of the residual vector at `poses`.
    pub(crate) fn residual(&self, poses: &[Placement]) -> f64 {
        let values: Vec<f64> = self.all_rows(poses).iter().map(|r| r.row.value).collect();
        norm(&values)
    }

    /// The Jacobian at `poses`, a turn's columns divided by `lever` (the derivative by a weighed turn).
    pub(crate) fn jacobian(&self, poses: &[Placement], lever: f64) -> SparseRows {
        let mut out = SparseRows::new(Shape { rows: self.rows, columns: self.unknowns });
        for (r, owned) in self.all_rows(poses).iter().enumerate() {
            self.place(r, &owned.row, lever, &mut out);
        }
        out
    }

    /// The Jacobian at `poses` of the rows of the joints `keep` keeps, unweighed, the rows numbered anew.
    pub(crate) fn jacobian_where(&self, poses: &[Placement], keep: &dyn Fn(MateKey) -> bool) -> SparseRows {
        let kept: Vec<OwnedRow> = self
            .all_rows(poses)
            .into_iter()
            .filter(|r| self.prims.get(r.prim).is_some_and(|p| keep(p.owner)))
            .collect();
        let mut out = SparseRows::new(Shape { rows: kept.len(), columns: self.unknowns });
        for (r, owned) in kept.iter().enumerate() {
            self.place(r, &owned.row, 1.0, &mut out);
        }
        out
    }

    fn place(&self, r: usize, row: &AsmRow, lever: f64, out: &mut SparseRows) {
        for slope in &row.slopes {
            let Some(c) = self.column(slope.body) else { continue };
            let turn = slope.six.turn * (1.0 / lever);
            for (k, value) in [slope.six.shift.x, slope.six.shift.y, slope.six.shift.z, turn.x, turn.y, turn.z]
                .into_iter()
                .enumerate()
            {
                out.push(Entry { row: r, column: c + k, value });
            }
        }
    }

    /// The poses a step away, the turn part of the step weighed by `lever`.
    pub(crate) fn stepped(&self, poses: &[Placement], step: &[f64], lever: f64) -> Vec<Placement> {
        poses
            .iter()
            .enumerate()
            .map(|(b, pose)| match self.column(b) {
                Some(c) => retract(*pose, twist(step, c, lever)),
                None => *pose,
            })
            .collect()
    }

    /// How far the free bodies stand from `origin`, as a step would read: shifts and weighed turns.
    pub(crate) fn deviation(&self, departure: Departure<'_>, lever: f64) -> Vec<f64> {
        let Departure { poses, origin } = departure;
        let mut out = vec![0.0; self.unknowns];
        for (b, (pose, from)) in poses.iter().zip(origin).enumerate() {
            let Some(c) = self.column(b) else { continue };
            let shift = pose.shift - from.shift;
            let turn = log(pose.rotation.after(from.rotation.inverse())) * lever;
            for (k, value) in [shift.x, shift.y, shift.z, turn.x, turn.y, turn.z].into_iter().enumerate() {
                if let Some(slot) = out.get_mut(c + k) {
                    *slot = value;
                }
            }
        }
        out
    }
}

/// A row and the primitive it comes from.
pub(crate) struct OwnedRow {
    pub(crate) row: AsmRow,
    pub(crate) prim: usize,
}

fn read3(values: &[f64], at: usize) -> Vec3 {
    let v = |k: usize| values.get(at + k).copied().unwrap_or(0.0);
    Vec3 { x: v(0), y: v(1), z: v(2) }
}

fn twist(step: &[f64], c: usize, lever: f64) -> Twist {
    Twist { shift: read3(step, c), turn: read3(step, c + 3) * (1.0 / lever) }
}

/// One run from `base`.
struct Run<'g> {
    sys: &'g GroupSys,
    base: &'g [Placement],
}

impl Run<'_> {
    fn decode(&self, at: &[f64]) -> Vec<Placement> {
        self.base
            .iter()
            .enumerate()
            .map(|(b, base)| match self.sys.column(b) {
                Some(c) => Placement {
                    rotation: exp(read3(at, c + 3) * (1.0 / STEP_LEVER)).after(base.rotation),
                    shift: read3(at, c),
                },
                None => *base,
            })
            .collect()
    }

    fn encode(&self, poses: &[Placement], out: &mut [f64]) {
        for (b, (pose, base)) in poses.iter().zip(self.base).enumerate() {
            let Some(c) = self.sys.column(b) else { continue };
            let turn = log(pose.rotation.after(base.rotation.inverse())) * STEP_LEVER;
            for (k, value) in [pose.shift.x, pose.shift.y, pose.shift.z, turn.x, turn.y, turn.z].into_iter().enumerate()
            {
                if let Some(slot) = out.get_mut(c + k) {
                    *slot = value;
                }
            }
        }
    }
}

impl Residuals for Run<'_> {
    fn unknowns(&self) -> usize {
        self.sys.unknowns
    }

    fn rows(&self) -> usize {
        self.sys.rows
    }

    fn residuals(&self, at: &[f64], out: &mut [f64]) {
        let poses = self.decode(at);
        for (slot, owned) in out.iter_mut().zip(self.sys.all_rows(&poses)) {
            *slot = owned.row.value;
        }
    }

    fn jacobian(&self, at: &[f64], out: &mut SparseRows) {
        let poses = self.decode(at);
        for (r, owned) in self.sys.all_rows(&poses).iter().enumerate() {
            self.sys.place(r, &owned.row, STEP_LEVER, out);
        }
    }

    fn advance(&self, stride: Stride<'_>, out: &mut [f64]) {
        let Stride { from: at, by: step } = stride;
        let moved = self.sys.stepped(&self.decode(at), step, STEP_LEVER);
        self.encode(&moved, out);
    }
}

/// Where a run left the bodies, and the residual there.
#[derive(Clone, Debug)]
pub(crate) struct Settled {
    pub(crate) poses: Vec<Placement>,
    pub(crate) residual: f64,
    /// Whether the run that gave the poses settled within its steps ([`STEPS`]).
    pub(crate) steps: crate::assembly::SolveSteps,
}

/// One Levenberg-Marquardt run from `start`. Only the joints are solved: keeping a body where it was is the separate
/// return along the free motions. A pull towards the start inside the cost competed with the joints: measured on a
/// cylindrical joint, the cost was 1.6e-8 of which the joints 1.3e-14, and the run held a residual of 1.1e-7, above the
/// tolerance, to lower the pull.
pub(crate) fn run(sys: &GroupSys, start: &[Placement]) -> Settled {
    let run = Run { sys, base: start };
    let mut at = vec![0.0; sys.unknowns];
    run.encode(start, &mut at);
    let stop = StopWhen { residual: tol::ASM_RESIDUAL.mm * DONE_SHARE, step: Relative::of(0.0), gain: LEAST_GAIN };
    let settings = LmSettings { steps: STEPS, damping: Damping::Curvature { start: FIRST_DAMPING }, stop };
    let outcome = minimise(&run, &at, &settings, &NoDeadline);
    let steps = if matches!(outcome.verdict, LmVerdict::StepsSpent) {
        crate::assembly::SolveSteps::RanOut
    } else {
        crate::assembly::SolveSteps::Within
    };
    let poses = match outcome.verdict {
        LmVerdict::Converged | LmVerdict::StepsSpent | LmVerdict::OutOfTime => run.decode(&outcome.at),
        LmVerdict::NotFinite | LmVerdict::Mismatched { .. } => start.to_vec(),
    };
    let residual = if poses.iter().all(|p| finite(*p)) { sys.residual(&poses) } else { f64::INFINITY };
    Settled { poses, residual, steps }
}
