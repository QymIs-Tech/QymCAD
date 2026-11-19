//! HOW A GROUP IS PLACED: two attempts at its joints, the return of every body along the motions its joints leave free
//! to where it stood, and the lead of the pointer along those same motions.
//!
//! Of all placements the joints allow, the one nearest where the bodies stood is chosen by a step of its own, not by a
//! weight in the cost: a weak pull everywhere either fails to hold or fights the joints (at 1e-6 a body was carried
//! 1134 mm away, at 1e-3 a false conflict appeared at 7e-6 mm). The deviation from where the bodies stood is split
//! into the part the joints hold (the row space of their Jacobian) and the rest, and only the rest is taken back. The
//! pointer is followed the same way: towards it, along what the joints do not hold, so a joint is never broken by a
//! drag and a mechanism follows as a chain.

use core::f64::consts::PI;

use qymcad_math::linalg::{DenseMatrix, Entry, Equations, Shape, SparseRows, least_squares};
use qymcad_math::{Angle, Placement, Point3, Rotation3, Vec3, tol};

use super::pose::{axis, finite};
use super::prims::{Frame, FramePair, Prim, Primitive, bodies_of};
use super::system::{Departure, GroupSys, Settled, run};
use super::{AxisIndex, PullOutcome, SolveStart};
use qymcad_math::lm::norm;

/// How a turn is weighed against a shift where the nearest of the allowed placements is chosen: a radian counts as
/// this many millimetres. Weighed as one, a point held on a plane was met by turning its part about its own origin: a
/// tab 90 mm off the mid-plane, built 140 mm from its part's origin, turned and moved 0.009. Any finite weight leaves a
/// turn of `lever x shift / weight^2`, so the weight is made so heavy that a turn is taken back first and a shift
/// chosen instead. Pure turns still stand far above the rank cut (1e-6 against 1e-9).
const TURN_LEVER: f64 = 1.0e6;

/// The passes of the return and of the lead: the free motions are free only locally, so a second look is taken from
/// where the first left the bodies.
const RETURN_PASSES: usize = 2;
const LEAD_PASSES: usize = 4;

/// A step that does not help is halved down to this share, then given up.
const LEAST_SCALE: f64 = 1.0 / 16.0;

/// A return is taken only where it brings the bodies this share nearer; a lead where the grip comes this share nearer.
const RETURN_GAIN: f64 = 0.99;
const LEAD_GAIN: f64 = 0.999;

/// A free deviation shorter than this is no deviation; a lead shorter than [`NO_LEAD`] no lead.
const NO_DEVIATION: f64 = 1e-9;
const NO_LEAD: f64 = 1e-12;

fn held_tolerance() -> f64 {
    tol::ASM_RESIDUAL.mm
}

/// The joints of a group met from where the bodies stand; where that finds no placement that holds, again from the
/// guess that lays anchors on anchors (a local method from a body turned nearly half about lands in the flipped
/// minimum). The guess is a rescue, not a start: as a start it zeroes every travel along an axis, and a body jumped
/// 75 mm to its anchor on every opening. Poses that are not finite are replaced by the guess.
pub(crate) fn settle(sys: &GroupSys, origin: &[Placement]) -> Settled {
    let clean: Vec<Placement> = origin.iter().map(|p| if finite(*p) { *p } else { Placement::IDENTITY }).collect();
    let start = match start_of(origin) {
        SolveStart::Guessed => guess(sys, &clean),
        SolveStart::AsStood => clean.clone(),
    };
    let first = run(sys, &start);
    if first.residual < held_tolerance() {
        return first;
    }
    let second = run(sys, &guess(sys, &clean));
    if second.residual < first.residual { second } else { first }
}

/// Where a solve from the poses `origin` starts: from them, or from the guess where one of them is not finite.
pub(crate) fn start_of(origin: &[Placement]) -> SolveStart {
    if origin.iter().all(|p| finite(*p)) { SolveStart::AsStood } else { SolveStart::Guessed }
}

/// Every free body placed so its anchors lie on the anchors of bodies already placed, by exactly what each primitive
/// asks and not a hair more: full alignment fixes six degrees where a primitive asks two or three, and turned a beam
/// 180 deg and carried an axle 908 mm on a real document. Primitives that keep anchors apart (an angle, a distance)
/// place nothing; their bodies are taken as placed where they stand.
fn guess(sys: &GroupSys, poses: &[Placement]) -> Vec<Placement> {
    let mut poses = poses.to_vec();
    let mut placed: Vec<bool> = (0..sys.bodies()).map(|b| sys.column(b).is_none()).collect();
    for owned in &sys.prims {
        if let Primitive::Pair(pair) = &owned.primitive
            && matches!(pair.prim, Prim::AxisDistance { .. } | Prim::PointDistance { .. })
        {
            for b in bodies_of(&owned.primitive) {
                if let Some(slot) = placed.get_mut(b) {
                    *slot = true;
                }
            }
        }
    }
    if !placed.iter().any(|p| *p) {
        return poses;
    }
    for _ in 0..sys.bodies() {
        let mut newly = Vec::new();
        for owned in &sys.prims {
            let Primitive::Pair(pair) = &owned.primitive else { continue };
            let FramePair { prim, a, b } = **pair;
            if matches!(prim, Prim::Angle { .. } | Prim::AxisDistance { .. } | Prim::PointDistance { .. }) {
                continue;
            }
            let is_placed = |body: usize| placed.get(body).copied().unwrap_or(true);
            let moving = match (is_placed(a.body), is_placed(b.body)) {
                (true, false) => Moving::Second,
                (false, true) => Moving::First,
                (true, true) | (false, false) => continue,
            };
            place_minimally(&Laying { prim, a, b, moving }, &mut poses);
            newly.push(match moving {
                Moving::First => a.body,
                Moving::Second => b.body,
            });
        }
        if newly.is_empty() {
            break;
        }
        for b in newly {
            if let Some(slot) = placed.get_mut(b) {
                *slot = true;
            }
        }
    }
    poses
}

/// Which body of a primitive the guess moves.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Moving {
    First,
    Second,
}

/// A primitive laid by the guess.
struct Laying {
    prim: Prim,
    a: Frame,
    b: Frame,
    moving: Moving,
}

/// A direction and the direction it is turned to.
#[derive(Clone, Copy, Debug)]
struct Swing {
    from: Vec3,
    to: Vec3,
}

/// The rotation taking `from` to `to`; opposite directions turn half about `spare`.
fn rotation_between(swing: Swing, spare: Vec3) -> Rotation3 {
    let Swing { from, to } = swing;
    let cross = from.cross(to);
    match cross.unit() {
        Some(way) => Rotation3::about(way, Angle::radians(cross.length().atan2(from.dot(to)))),
        None if from.dot(to) > 0.0 => Rotation3::IDENTITY,
        None => spare.unit().map_or(Rotation3::IDENTITY, |s| Rotation3::about(s, Angle::radians(PI))),
    }
}

fn place_minimally(laying: &Laying, poses: &mut [Placement]) {
    let pose_of = |b: usize, poses: &[Placement]| poses.get(b).copied().unwrap_or(Placement::IDENTITY);
    let (wa, wb) =
        (laying.a.local.then(pose_of(laying.a.body, poses)), laying.b.local.then(pose_of(laying.b.body, poses)));
    let (moving_frame, moving_body) = match laying.moving {
        Moving::First => (wa, laying.a.body),
        Moving::Second => (wb, laying.b.body),
    };
    let sign = match laying.moving {
        Moving::First => 1.0,
        Moving::Second => -1.0,
    };
    let Some(pose) = poses.get_mut(moving_body) else { return };
    let za = axis(wa, AxisIndex::Z);
    let d = wb.shift - wa.shift;
    let turn_about = |pose: &mut Placement, q: Rotation3, pivot: Vec3| {
        *pose = Placement { rotation: q.after(pose.rotation), shift: q.apply(pose.shift - pivot) + pivot };
    };
    match laying.prim {
        Prim::PointCoincident => pose.shift += d * sign,
        Prim::OnAxis => pose.shift += (d - za * za.dot(d)) * sign,
        Prim::OnPlane { offset } => pose.shift += za * ((za.dot(d) - offset) * sign),
        Prim::AxisAligned | Prim::RollAligned => {
            let which = if laying.prim == Prim::AxisAligned { AxisIndex::Z } else { AxisIndex::X };
            let (va, vb) = (axis(wa, which), axis(wb, which));
            let (from, to) = match laying.moving {
                Moving::First => (va, vb),
                Moving::Second => (vb, va),
            };
            // a half turn of a roll is taken about the main axis, square to the roll by construction, so the travel
            // set before is not disturbed: about any other axis a slider between facing faces never assembled
            let spare = if laying.prim == Prim::AxisAligned {
                from.unit().map_or(Vec3::ZERO, |u| u.any_perpendicular().get())
            } else {
                axis(moving_frame, AxisIndex::Z)
            };
            turn_about(pose, rotation_between(Swing { from, to }, spare), moving_frame.shift);
        }
        Prim::Angle { .. } | Prim::PointDistance { .. } | Prim::AxisDistance { .. } => {}
    }
}

/// The free part of the deviation of the bodies at `poses` from `origin`, in weighed coordinates: what the joints did
/// not ask for.
fn free_deviation(sys: &GroupSys, departure: Departure<'_>) -> Option<Vec<f64>> {
    let j = sys.jacobian(departure.poses, TURN_LEVER);
    if !j.is_finite() {
        return None;
    }
    let deviation = sys.deviation(departure, TURN_LEVER);
    let held = qymcad_math::linalg::row_space_part(&j, &deviation).ok()?;
    Some(deviation.iter().zip(&held).map(|(d, h)| d - h).collect())
}

/// Every body returned along its free motions towards where it stood. A free motion is free only locally: a return of
/// 1134 mm raised the residual from 3.6e-11 to 5.2e-4, so the bodies are moved and then brought back onto the joints
/// by a short run, and the step is halved while that does not bring them nearer.
pub(crate) fn return_free(sys: &GroupSys, settled: Settled, origin: &[Placement]) -> Settled {
    let mut best = settled;
    for _ in 0..RETURN_PASSES {
        let Some(free) = free_deviation(sys, Departure { poses: &best.poses, origin }) else { return best };
        let before = norm(&free);
        if before < NO_DEVIATION {
            return best;
        }
        let allowed = held_tolerance().max(best.residual);
        let mut scale = 1.0;
        let mut taken = None;
        while scale >= LEAST_SCALE {
            let step: Vec<f64> = free.iter().map(|v| -v * scale).collect();
            let moved = sys.stepped(&best.poses, &step, TURN_LEVER);
            let back = run(sys, &moved);
            let after =
                free_deviation(sys, Departure { poses: &back.poses, origin }).map_or(f64::INFINITY, |f| norm(&f));
            if back.residual <= allowed && after < before * RETURN_GAIN {
                taken = Some(back);
                break;
            }
            scale *= 0.5;
        }
        match taken {
            Some(back) => best = back,
            None => return best,
        }
    }
    best
}

/// How much heavier the rows of the joints weigh than the grip where the step towards the pointer is chosen: the
/// joints are held to a millionth of the grip, so the step lies in what they leave free, and the cut of the rank
/// (1e-9 of the largest) still sees the grip.
const HOLD_WEIGHT: f64 = 1.0e6;

/// The least-norm step of the bodies that moves the grip towards the pointer while the joints hold, to first order:
/// the grip rows (`dt + dw x lever`) against the gap, the joint rows weighed by [`HOLD_WEIGHT`] against nought. A pure
/// shift of the gripped body cut to what the joints leave free gives nothing on a hinge whose origin lies on its axis;
/// the grip rows find the turn.
fn toward(sys: &GroupSys, poses: &[Placement], grip: Grip, column: usize) -> Option<Vec<f64>> {
    let j = sys.jacobian(poses, 1.0);
    if !j.is_finite() {
        return None;
    }
    let rows = j.shape().rows;
    let mut system = SparseRows::new(Shape { rows: rows + 3, columns: sys.unknowns() });
    for entry in j.entries() {
        system.push(Entry { row: entry.row, column: entry.column, value: entry.value * HOLD_WEIGHT });
    }
    let pose = poses.get(grip.body).copied().unwrap_or(Placement::IDENTITY);
    let at = pose.point(grip.point);
    let lever = at - Point3::from_vec(pose.shift);
    let gap = grip.to - at;
    let axes = [Vec3 { x: 1.0, y: 0.0, z: 0.0 }, Vec3 { x: 0.0, y: 1.0, z: 0.0 }, Vec3 { x: 0.0, y: 0.0, z: 1.0 }];
    let mut sides = vec![0.0; rows];
    for (k, e) in axes.iter().enumerate() {
        let turn = lever.cross(*e);
        let values = [e.x, e.y, e.z, turn.x, turn.y, turn.z];
        for (m, value) in values.into_iter().enumerate() {
            system.push(Entry { row: rows + k, column: column + m, value });
        }
        sides.push(e.dot(gap));
    }
    let step =
        least_squares(Equations { matrix: &system.to_dense(), sides: &DenseMatrix::column(&sides) }, tol::RANK).ok()?;
    let mut out = step.column_values(0)?;
    out.resize(sys.unknowns(), 0.0);
    Some(out)
}

/// The grip of the pointer on a body.
#[derive(Clone, Copy)]
pub(crate) struct Grip {
    pub(crate) body: usize,
    pub(crate) point: Point3,
    pub(crate) to: Point3,
}

/// Where a lead left the bodies.
pub(crate) struct Led {
    pub(crate) settled: Settled,
    pub(crate) outcome: PullOutcome,
}

/// The gripped body led towards the pointer along what its joints leave free, the whole chain with it. What the drag
/// asks for is a shift of the gripped body by "pointer less grip"; what the joints hold is cut away, and where a turn
/// is needed the free motions carry it. A limit stays a limit: no freedom is left there and the lead is nought.
pub(crate) fn lead(sys: &GroupSys, settled: Settled, grip: Grip) -> Led {
    let Some(column) = sys.column(grip.body) else {
        return Led { settled, outcome: PullOutcome::Grounded };
    };
    let miss = |poses: &[Placement]| {
        let pose = poses.get(grip.body).copied().unwrap_or(Placement::IDENTITY);
        pose.point(grip.point).distance(grip.to)
    };
    let first_miss = miss(&settled.poses);
    let mut best = settled;
    for _ in 0..LEAD_PASSES {
        let before = miss(&best.poses);
        if before < NO_DEVIATION {
            break;
        }
        let Some(free) = toward(sys, &best.poses, grip, column) else { break };
        if norm(&free) < NO_LEAD {
            break;
        }
        let allowed = held_tolerance().max(best.residual);
        let mut scale = 1.0;
        let mut taken = None;
        while scale >= LEAST_SCALE {
            let step: Vec<f64> = free.iter().map(|v| v * scale).collect();
            let back = run(sys, &sys.stepped(&best.poses, &step, 1.0));
            if back.residual <= allowed && miss(&back.poses) < before * LEAD_GAIN {
                taken = Some(back);
                break;
            }
            scale *= 0.5;
        }
        match taken {
            Some(back) => best = back,
            None => break,
        }
    }
    let outcome = if miss(&best.poses) < first_miss * LEAD_GAIN || first_miss < NO_DEVIATION {
        PullOutcome::Moved
    } else {
        PullOutcome::Held
    };
    Led { settled: best, outcome }
}
