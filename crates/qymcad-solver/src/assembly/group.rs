//! THE ASSEMBLY SOLVE DOOR: what of a problem may be solved, the groups no joint ties together, each group placed
//! alone (the drive of a free slot clamped to its limits, the slots left free kept inside them by an active set), and
//! the answers put together in the order of the groups.
//!
//! A group with nothing grounded floats: it is held by its first body, which stands where it was left. A group that
//! does not hold is not moved: a compromise between contradictory joints satisfies none of them, and two rigid joints
//! to different grounded anchors carried a body to the exact midpoint between them. One sick group does not freeze the
//! others.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use qymcad_math::{Angle, Groups, Joined, Length, Placement, Vec3, tol};

use super::kinds::{Geared, Pins, ReadyMate, held_driver_period, primitives, ratio_period, slot_is_free, slot_measure};
use super::motion::{Grip, lead, return_free, settle, start_of};
use super::pose::finite;
use super::prims::{Centring, Frame, Primitive, RatioRelation, measure};
use super::report::{diagnose, freedoms_of};
use super::system::{GroupSys, Owned, Settled};
use super::{
    Amount, Anchor, Anchoring, AsmProblem, AsmRefusal, AsmRequest, AsmSolution, AsmVerdict, BodyFreedom, BodyKey,
    BodyUnknown, Bounds, GroupReport, JointKind, JointRows, Mate, Motion, PullOutcome, RollKnowledge, SlotIndex,
    SlotMotion, SlotReading, SlotRef, SolveStart, SolveSteps,
};
use crate::parallel::each;

/// How many times limits are pinned and the group solved again: each pass pins the slots that left their range at the
/// bound they passed.
const LIMIT_PASSES: usize = 4;

/// A slot is past a bound by more than this before it is pinned there.
const PAST_BOUND: f64 = 1e-9;

/// A range of a slot in solver units.
#[derive(Clone, Copy, Debug, Default)]
struct Range {
    low: Option<f64>,
    high: Option<f64>,
}

impl Range {
    /// `value` raised to the low end and lowered to the high one, where they are set.
    fn clamp(self, value: f64) -> f64 {
        let raised = self.low.map_or(value, |low| value.max(low));
        self.high.map_or(raised, |high| raised.min(high))
    }
}

/// Whether the roll of both anchors of a joint is known: the turn about the main axis is held only then.
fn roll_of(mate: &Mate) -> RollKnowledge {
    if mate.first.roll == RollKnowledge::Known && mate.second.roll == RollKnowledge::Known {
        RollKnowledge::Known
    } else {
        RollKnowledge::Unknown
    }
}

/// The ranges of the three slots of a joint in solver units.
#[derive(Clone, Copy, Debug, Default)]
struct SlotRanges {
    first: Range,
    second: Range,
    third: Range,
}

impl SlotRanges {
    fn get(self, slot: SlotIndex) -> Range {
        slot_of(slot, PerSlot { first: self.first, second: self.second, third: self.third })
    }

    fn set(&mut self, slot: SlotIndex, range: Range) {
        match slot {
            SlotIndex::First => self.first = range,
            SlotIndex::Second => self.second = range,
            SlotIndex::Third => self.third = range,
        }
    }
}

/// A joint the solve takes: its place in the problem, its bodies by their places, its values and ranges in solver
/// units.
#[derive(Clone, Debug)]
struct Taken {
    mate: usize,
    first: usize,
    second: usize,
    pins: Pins,
    ranges: SlotRanges,
}

/// A relation the solve takes, its joints by their places among the joints taken.
#[derive(Clone, Copy, Debug)]
struct TakenRelation {
    relation: usize,
    driver: usize,
    driven: usize,
    ratio: f64,
    phase: f64,
}

/// A width mate the solve takes: its place in the problem, its three bodies by their places.
#[derive(Clone, Copy, Debug)]
struct TakenWidth {
    width: usize,
    first_wall: usize,
    second_wall: usize,
    tab: usize,
}

struct Prepared {
    taken: Vec<Taken>,
    widths: Vec<TakenWidth>,
    relations: Vec<TakenRelation>,
    refusals: Vec<AsmRefusal>,
    body_of: BTreeMap<BodyKey, usize>,
}

/// Degrees per radian of a turn, one for a travel: how many units of the boundary (degrees, millimetres) a solver
/// unit (radian, millimetre) is.
fn unit_of(motion: SlotMotion) -> f64 {
    match motion {
        SlotMotion::Turn => Angle::radians(1.0).to_degrees(),
        SlotMotion::Travel => 1.0,
    }
}

/// An amount in the solver units of a motion; `None` for a turn given for a travel or the other way.
fn solver_value(amount: Amount, motion: SlotMotion) -> Option<f64> {
    match (amount, motion) {
        (Amount::Turn(angle), SlotMotion::Turn) => Some(angle.to_radians()),
        (Amount::Travel(length), SlotMotion::Travel) => Some(length.mm),
        (Amount::Turn(_), SlotMotion::Travel) | (Amount::Travel(_), SlotMotion::Turn) => None,
    }
}

fn amount_of(value: f64, motion: SlotMotion) -> Amount {
    match motion {
        SlotMotion::Turn => Amount::Turn(Angle::radians(value)),
        SlotMotion::Travel => Amount::Travel(Length::mm(value)),
    }
}

/// The values of the three slots of a joint, read by [`slot_of`].
#[derive(Clone, Copy, Debug)]
struct PerSlot<T> {
    first: T,
    second: T,
    third: T,
}

fn slot_of<T: Copy>(slot: SlotIndex, values: PerSlot<T>) -> T {
    match slot {
        SlotIndex::First => values.first,
        SlotIndex::Second => values.second,
        SlotIndex::Third => values.third,
    }
}

fn bounds_of(mate: &Mate, slot: SlotIndex) -> Bounds {
    slot_of(slot, PerSlot { first: mate.limits.first, second: mate.limits.second, third: mate.limits.third })
}

fn prepare(problem: &AsmProblem) -> Prepared {
    let mut refusals = Vec::new();
    let mut body_of = BTreeMap::new();
    for (i, body) in problem.bodies.iter().enumerate() {
        if let Entry::Vacant(slot) = body_of.entry(body.key) {
            slot.insert(i);
        } else {
            refusals.push(AsmRefusal::DuplicateBody { body: body.key });
        }
    }
    let mut taken = Vec::new();
    let mut taken_of: BTreeMap<super::MateKey, usize> = BTreeMap::new();
    for (index, mate) in problem.mates.iter().enumerate() {
        let (Some(&first), Some(&second)) = (body_of.get(&mate.first.body), body_of.get(&mate.second.body)) else {
            let body = if body_of.contains_key(&mate.first.body) { mate.second.body } else { mate.first.body };
            refusals.push(AsmRefusal::UnknownBody { mate: mate.key, body });
            continue;
        };
        if first == second {
            refusals.push(AsmRefusal::OneBody { mate: mate.key });
            continue;
        }
        let MateSlots { pins, ranges } = mate_slots(mate, &mut refusals);
        taken_of.insert(mate.key, taken.len());
        taken.push(Taken { mate: index, first, second, pins, ranges });
    }
    let widths = widths_taken(problem, &body_of, &mut refusals);
    let mut relations = Vec::new();
    for (index, relation) in problem.relations.iter().enumerate() {
        match take_relation(problem, &taken, &taken_of, index) {
            Some(r) => relations.push(r),
            None => refusals.push(AsmRefusal::LooseRelation { relation: relation.key }),
        }
    }
    Prepared { taken, widths, relations, refusals, body_of }
}

/// What a mate pins and bounds in each of its slots.
struct MateSlots {
    pins: Pins,
    ranges: SlotRanges,
}

/// The pins and the ranges of each slot of `mate`, a drive of a free slot clamped to its range; a value or a limit
/// given to a slot its kind has not, or of the wrong motion, is refused.
fn mate_slots(mate: &Mate, refusals: &mut Vec<AsmRefusal>) -> MateSlots {
    let mut pins = Pins::default();
    let mut ranges = SlotRanges::default();
    let roll = roll_of(mate);
    for slot in SlotIndex::ALL {
        let given =
            slot_of(slot, PerSlot { first: mate.drive.first, second: mate.drive.second, third: mate.drive.third });
        let bounds = bounds_of(mate, slot);
        let asked = given.is_some() || bounds.low.is_some() || bounds.high.is_some();
        let Some(meaning) = mate.kind.slot(slot) else {
            if asked {
                refusals.push(AsmRefusal::NotOfSlot { mate: mate.key, slot });
            }
            continue;
        };
        let convert = |a: Option<Amount>| a.map(|a| solver_value(a, meaning.motion));
        let (value, low, high) = (convert(given), convert(bounds.low), convert(bounds.high));
        if [value, low, high].iter().any(|v| matches!(v, Some(None))) {
            refusals.push(AsmRefusal::NotOfSlot { mate: mate.key, slot });
        }
        let range = Range { low: low.flatten(), high: high.flatten() };
        if let Some(Some(v)) = value {
            // A drive of a free slot is clamped to its range before it is pinned: a value typed, worked out by a
            // formula or left past a limit changed afterwards places the joint at the limit, as a drive the hand
            // gives does. The settings of a rigid joint are no freedom and are taken as given.
            let v = if slot_is_free(mate.kind, slot, roll) { range.clamp(v) } else { v };
            pins.set(slot, v);
        }
        ranges.set(slot, range);
    }
    MateSlots { pins, ranges }
}

/// The widths whose walls and tab stand on bodies of the problem, on more than one body; the rest are refused.
fn widths_taken(
    problem: &AsmProblem,
    body_of: &BTreeMap<BodyKey, usize>,
    refusals: &mut Vec<AsmRefusal>,
) -> Vec<TakenWidth> {
    let mut widths = Vec::new();
    for (index, width) in problem.widths.iter().enumerate() {
        let place = |anchor: &Anchor| body_of.get(&anchor.body).copied();
        match (place(&width.first_wall), place(&width.second_wall), place(&width.tab)) {
            (Some(first_wall), Some(second_wall), Some(tab)) => {
                if first_wall == tab && second_wall == tab {
                    refusals.push(AsmRefusal::OneBody { mate: width.key });
                    continue;
                }
                widths.push(TakenWidth { width: index, first_wall, second_wall, tab });
            }
            (first_wall, second_wall, _) => {
                let body = if first_wall.is_none() {
                    width.first_wall.body
                } else if second_wall.is_none() {
                    width.second_wall.body
                } else {
                    width.tab.body
                };
                refusals.push(AsmRefusal::UnknownBody { mate: width.key, body });
            }
        }
    }
    widths
}

fn take_relation(
    problem: &AsmProblem,
    taken: &[Taken],
    taken_of: &BTreeMap<super::MateKey, usize>,
    index: usize,
) -> Option<TakenRelation> {
    let relation = problem.relations.get(index)?;
    let drives = *taken_of.get(&relation.driver.mate)?;
    let follows = *taken_of.get(&relation.driven.mate)?;
    let kind_of = |t: usize| taken.get(t).and_then(|t| problem.mates.get(t.mate)).map(|m| m.kind);
    // a relation ties freedoms only: on a setting (the turn of a slider) it is loose, and said so
    let freed = |kind: JointKind, slot: SlotIndex| kind.frees(slot).then(|| kind.slot(slot)).flatten();
    let drive_motion = freed(kind_of(drives)?, relation.driver.slot)?.motion;
    let follow_motion = freed(kind_of(follows)?, relation.driven.slot)?.motion;
    let ratio = relation.ratio * unit_of(drive_motion) / unit_of(follow_motion);
    let phase = solver_value(relation.phase, follow_motion)?;
    Some(TakenRelation { relation: index, driver: drives, driven: follows, ratio, phase })
}

/// A group: its bodies, joints, width mates and relations by their places, each ascending.
#[derive(Clone, Debug, Default)]
struct Group {
    bodies: Vec<usize>,
    taken: Vec<usize>,
    widths: Vec<usize>,
    relations: Vec<usize>,
}

/// The groups of bodies joints tie together, in the order of their first body; a width mate ties its three bodies, a
/// relation the bodies of its two joints, so a gear pair is one group.
fn groups(problem: &AsmProblem, prepared: &Prepared) -> Vec<Group> {
    let mut up = Groups::new(problem.bodies.len());
    for t in &prepared.taken {
        up.join(Joined { one: t.first, other: t.second });
    }
    for w in &prepared.widths {
        up.join(Joined { one: w.tab, other: w.first_wall });
        up.join(Joined { one: w.tab, other: w.second_wall });
    }
    for r in &prepared.relations {
        if let (Some(a), Some(b)) = (prepared.taken.get(r.driver), prepared.taken.get(r.driven)) {
            up.join(Joined { one: a.first, other: b.first });
        }
    }
    let mut of_root: BTreeMap<usize, Group> = BTreeMap::new();
    for (k, t) in prepared.taken.iter().enumerate() {
        let group = of_root.entry(up.group(t.first)).or_default();
        group.taken.push(k);
        group.bodies.extend([t.first, t.second]);
    }
    for (k, w) in prepared.widths.iter().enumerate() {
        let group = of_root.entry(up.group(w.tab)).or_default();
        group.widths.push(k);
        group.bodies.extend([w.first_wall, w.second_wall, w.tab]);
    }
    for (k, r) in prepared.relations.iter().enumerate() {
        if let Some(t) = prepared.taken.get(r.driver) {
            of_root.entry(up.group(t.first)).or_default().relations.push(k);
        }
    }
    of_root
        .into_values()
        .map(|mut g| {
            g.bodies.sort_unstable();
            g.bodies.dedup();
            g
        })
        .collect()
}

/// A group ready to be solved: its bodies' places, their poses and anchoring as solved.
struct Staged<'a> {
    problem: &'a AsmProblem,
    prepared: &'a Prepared,
    group: &'a Group,
    local: BTreeMap<usize, usize>,
    origin: Vec<Placement>,
    anchoring: Vec<Anchoring>,
    floating: bool,
}

fn stage<'a>(problem: &'a AsmProblem, prepared: &'a Prepared, group: &'a Group) -> Staged<'a> {
    let local = group.bodies.iter().enumerate().map(|(l, b)| (*b, l)).collect();
    let body = |b: &usize| problem.bodies.get(*b);
    let origin = group.bodies.iter().map(|b| body(b).map_or(Placement::IDENTITY, |x| x.pose)).collect();
    let mut anchoring: Vec<Anchoring> =
        group.bodies.iter().map(|b| body(b).map_or(Anchoring::Grounded, |x| x.anchoring)).collect();
    let floating = !anchoring.contains(&Anchoring::Grounded);
    if let Some(first) = anchoring.first_mut().filter(|_| floating) {
        *first = Anchoring::Grounded;
    }
    Staged { problem, prepared, group, local, origin, anchoring, floating }
}

impl Staged<'_> {
    fn ready(&self, t: &Taken, pins: Pins) -> Option<ReadyMate> {
        let mate = self.problem.mates.get(t.mate)?;
        let roll = roll_of(mate);
        Some(ReadyMate {
            kind: mate.kind,
            first: Frame { body: *self.local.get(&t.first)?, local: mate.first.local },
            second: Frame { body: *self.local.get(&t.second)?, local: mate.second.local },
            side: mate.side,
            roll,
            pins,
        })
    }

    fn key_of(&self, t: &Taken) -> Option<super::MateKey> {
        self.problem.mates.get(t.mate).map(|m| m.key)
    }

    /// The system of the group with the slots of `pins` (by place among the joints taken) held.
    fn system(&self, pins: &BTreeMap<usize, Pins>) -> GroupSys {
        let mut prims = Vec::new();
        for k in &self.group.taken {
            let Some(t) = self.prepared.taken.get(*k) else { continue };
            let held = pins.get(k).copied().unwrap_or(t.pins);
            let (Some(ready), Some(owner)) = (self.ready(t, held), self.key_of(t)) else { continue };
            prims.extend(primitives(&ready).into_iter().map(|primitive| Owned { primitive, owner }));
        }
        for k in &self.group.widths {
            if let Some(owned) = self.width_prim(*k) {
                prims.push(owned);
            }
        }
        for k in &self.group.relations {
            if let Some(owned) = self.relation_prim(*k) {
                prims.push(owned);
            }
        }
        GroupSys::new(prims, &self.anchoring)
    }

    fn width_prim(&self, k: usize) -> Option<Owned> {
        let w = self.prepared.widths.get(k)?;
        let width = self.problem.widths.get(w.width)?;
        let frame = |place: usize, anchor: &Anchor| Some(Frame { body: *self.local.get(&place)?, local: anchor.local });
        let primitive = Primitive::Width(Box::new(Centring {
            first_wall: frame(w.first_wall, &width.first_wall)?,
            second_wall: frame(w.second_wall, &width.second_wall)?,
            tab: frame(w.tab, &width.tab)?,
        }));
        Some(Owned { primitive, owner: width.key })
    }

    fn relation_prim(&self, k: usize) -> Option<Owned> {
        let r = self.prepared.relations.get(k)?;
        let relation = self.problem.relations.get(r.relation)?;
        let drives = self.prepared.taken.get(r.driver)?;
        let follows = self.prepared.taken.get(r.driven)?;
        let drive = slot_measure(&self.ready(drives, Pins::default())?, relation.driver.slot)?;
        let follow = slot_measure(&self.ready(follows, Pins::default())?, relation.driven.slot)?;
        let ratio = r.ratio * drive.sign * follow.sign;
        let geared = Geared { follows: follow.measure.motion, drives: drive.measure.motion };
        // a driver held at a value is read about it, its whole turns kept: only the driven turn is then circular
        let driver_near = drives.pins.get(relation.driver.slot).map(|held| held * drive.sign);
        let period = match driver_near {
            Some(_) => held_driver_period(geared),
            None => ratio_period(geared, ratio),
        };
        let primitive = Primitive::Ratio(Box::new(RatioRelation {
            driven: follow.measure,
            driver: drive.measure,
            ratio,
            offset: r.phase * follow.sign,
            period,
            driver_near,
        }));
        Some(Owned { primitive, owner: relation.key })
    }

    /// The reading of every slot of the group's joints at `poses`.
    fn readings(&self, poses: &[Placement]) -> Vec<SlotReading> {
        let mut out = Vec::new();
        for k in &self.group.taken {
            let Some(t) = self.prepared.taken.get(*k) else { continue };
            let (Some(ready), Some(mate)) = (self.ready(t, Pins::default()), self.key_of(t)) else { continue };
            for slot in SlotIndex::ALL {
                let Some(signed) = slot_measure(&ready, slot) else { continue };
                let value = signed.sign * measure(&signed.measure, poses).value;
                out.push(SlotReading { slot: SlotRef { mate, slot }, value: amount_of(value, signed.measure.motion) });
            }
        }
        out
    }

    /// The slots that left their range at `poses`, pinned at the bound they passed; `None` when none did.
    fn past_limits(&self, poses: &[Placement], pins: &BTreeMap<usize, Pins>) -> Option<BTreeMap<usize, Pins>> {
        let mut next = pins.clone();
        let mut added = false;
        for k in &self.group.taken {
            let Some(t) = self.prepared.taken.get(*k) else { continue };
            let Some(ready) = self.ready(t, Pins::default()) else { continue };
            let held = next.get(k).copied().unwrap_or(t.pins);
            for slot in SlotIndex::ALL {
                if held.get(slot).is_some() || !slot_is_free(ready.kind, slot, ready.roll) {
                    continue;
                }
                let range = t.ranges.get(slot);
                let Some(signed) = slot_measure(&ready, slot) else { continue };
                let value = signed.sign * measure(&signed.measure, poses).value;
                let below = range.low.filter(|low| value < low - PAST_BOUND);
                let bound = below.or_else(|| range.high.filter(|high| value > high + PAST_BOUND));
                if let Some(bound) = bound {
                    let mut pinned = held;
                    pinned.set(slot, bound);
                    next.insert(*k, pinned);
                    added = true;
                }
            }
        }
        added.then_some(next)
    }
}

/// What a group came to.
struct GroupOutcome {
    poses: Vec<Placement>,
    readings: Vec<SlotReading>,
    report: GroupReport,
    pull: Option<PullOutcome>,
}

fn held(settled: &Settled) -> bool {
    settled.residual < tol::ASM_RESIDUAL.mm && settled.poses.iter().all(|p| finite(*p))
}

/// A group settled within its limits, and the system it was settled by (its limit pins held).
struct Limited {
    sys: GroupSys,
    settled: Settled,
}

/// The group settled with its limits kept: solved, the slots past a bound pinned there, solved again. Without it a
/// limit only clamped a value typed, and a slider limited to 0..50 mm was dragged to 300.
fn settle_within_limits(staged: &Staged<'_>) -> Limited {
    let mut pins: BTreeMap<usize, Pins> = BTreeMap::new();
    let mut sys = staged.system(&pins);
    let mut settled = settle(&sys, &staged.origin);
    for _ in 0..LIMIT_PASSES {
        if !held(&settled) {
            break;
        }
        let Some(next) = staged.past_limits(&settled.poses, &pins) else { break };
        pins = next;
        sys = staged.system(&pins);
        settled = settle(&sys, &staged.origin);
    }
    Limited { sys, settled }
}

fn solve_group(staged: &Staged<'_>, pull: Option<super::Pull>) -> GroupOutcome {
    let Limited { sys, settled } = settle_within_limits(staged);
    let grip = pull.and_then(|p| {
        let body = *staged.local.get(staged.prepared.body_of.get(&p.body)?)?;
        Some(Grip { body, point: p.grip, to: p.to })
    });
    let mut pull_outcome = None;
    let settled = match grip {
        Some(grip) if !staged.floating => {
            let led = lead(&sys, settled, grip);
            pull_outcome = Some(led.outcome);
            led.settled
        }
        Some(_) | None => return_free(&sys, settled, &staged.origin),
    };
    let mut poses = settled.poses.clone();
    if let Some(grip) = grip.filter(|_| staged.floating) {
        let at = poses.get(grip.body).map_or(grip.to, |p| p.point(grip.point));
        let by = grip.to - at;
        for pose in &mut poses {
            pose.shift += by;
        }
        pull_outcome = Some(PullOutcome::Moved);
    }
    let finite_now = settled.residual.is_finite() && poses.iter().all(|p| finite(*p));
    let verdict = if !finite_now {
        AsmVerdict::Stuck
    } else if settled.residual < tol::ASM_RESIDUAL.mm {
        AsmVerdict::Held
    } else {
        AsmVerdict::NotHeld { residual: settled.residual }
    };
    let diagnosed = diagnose(&sys, if finite_now { &poses } else { &staged.origin });
    let (poses, readings) = match verdict {
        AsmVerdict::Held => {
            let readings = staged.readings(&poses);
            (poses, readings)
        }
        AsmVerdict::NotHeld { .. } | AsmVerdict::Stuck => (staged.origin.clone(), Vec::new()),
    };
    let bodies = staged.group.bodies.iter().filter_map(|b| staged.problem.bodies.get(*b)).map(|b| b.key).collect();
    let report = GroupReport {
        bodies,
        verdict,
        freedom: diagnosed.freedom,
        redundant: diagnosed.redundant,
        violated: diagnosed.violated,
        steps: settled.steps,
        start: start_of(&staged.origin),
    };
    GroupOutcome { poses, readings, report, pull: pull_outcome }
}

/// THE ASSEMBLY SOLVE DOOR. Places the bodies of every group so its joints hold, each group alone and nearest where its
/// bodies stood, the pulled body led along its free motions; a group that does not hold stays where it stood. Sides
/// are taken as given and nothing is written back. The same request gives the same bits on any number of threads.
#[must_use]
pub fn solve(problem: &AsmProblem, request: &AsmRequest<'_>) -> AsmSolution {
    let prepared = prepare(problem);
    let groups = groups(problem, &prepared);
    let outcomes = each(&groups, request.threads, |g| solve_group(&stage(problem, &prepared, g), request.pull));
    let mut poses: Vec<Placement> = problem.bodies.iter().map(|b| b.pose).collect();
    let mut readings = Vec::new();
    let mut reports = Vec::new();
    let mut pull = None;
    for (group, outcome) in groups.iter().zip(outcomes) {
        let outcome = outcome.unwrap_or_else(|| GroupOutcome {
            poses: group.bodies.iter().filter_map(|b| problem.bodies.get(*b)).map(|b| b.pose).collect(),
            readings: Vec::new(),
            report: GroupReport {
                bodies: group.bodies.iter().filter_map(|b| problem.bodies.get(*b)).map(|b| b.key).collect(),
                verdict: AsmVerdict::Stuck,
                freedom: 0,
                redundant: Vec::new(),
                violated: Vec::new(),
                steps: SolveSteps::Within,
                start: SolveStart::AsStood,
            },
            pull: None,
        });
        for (b, pose) in group.bodies.iter().zip(&outcome.poses) {
            if let Some(slot) = poses.get_mut(*b) {
                *slot = *pose;
            }
        }
        readings.extend(outcome.readings);
        reports.push(outcome.report);
        pull = pull.or(outcome.pull);
    }
    if let Some(asked) = request.pull {
        pull = pull.or_else(|| Some(loose_pull(problem, &prepared, &groups, asked, &mut poses)));
    }
    AsmSolution { poses, readings, groups: reports, pull, refusals: prepared.refusals }
}

/// A pull on a body in no group: a free one follows the pointer whole, a grounded one does not.
fn loose_pull(
    problem: &AsmProblem,
    prepared: &Prepared,
    groups: &[Group],
    asked: super::Pull,
    poses: &mut [Placement],
) -> PullOutcome {
    let Some(&b) = prepared.body_of.get(&asked.body) else { return PullOutcome::UnknownBody };
    if groups.iter().any(|g| g.bodies.contains(&b)) {
        return PullOutcome::Held;
    }
    match problem.bodies.get(b).map(|x| x.anchoring) {
        Some(Anchoring::Free) => {
            if let Some(pose) = poses.get_mut(b) {
                let by: Vec3 = asked.to - pose.point(asked.grip);
                pose.shift += by;
            }
            PullOutcome::Moved
        }
        Some(Anchoring::Grounded) | None => PullOutcome::Grounded,
    }
}

/// THE FREEDOM OF EVERY BODY OF THE GROUP `body` stands in, where the group comes to stand: how many independent
/// motions its joints allow that move each body, the whole chain counted (a body held rigidly to a free chain moves
/// with it), in the order of the problem. One staged solve of the group answers all of its bodies, so a panel listing
/// the parts of a mechanism solves the mechanism once, not once per part. 0 for a grounded body; 6 for a free body in
/// no joint, and for every body of a group with nothing grounded: a set attached to nothing moves as a whole, whatever
/// its joints hold between its bodies (the solve holds such a group by its first body only to place it). Empty for a
/// body the problem does not have.
#[must_use]
pub fn group_freedoms(problem: &AsmProblem, body: BodyKey) -> Vec<BodyFreedom> {
    let prepared = prepare(problem);
    let Some(&b) = prepared.body_of.get(&body) else { return Vec::new() };
    let groups = groups(problem, &prepared);
    let Some(group) = groups.iter().find(|g| g.bodies.contains(&b)) else {
        let freedom = match problem.bodies.get(b).map(|x| x.anchoring) {
            Some(Anchoring::Free) => 6,
            Some(Anchoring::Grounded) | None => 0,
        };
        return vec![BodyFreedom { body, freedom }];
    };
    let staged = stage(problem, &prepared, group);
    let members =
        group.bodies.iter().filter_map(|b| problem.bodies.get(*b).map(|body| Member { place: *b, key: body.key }));
    if staged.floating {
        return members.map(|member| BodyFreedom { body: member.key, freedom: 6 }).collect();
    }
    let Limited { sys, settled } = settle_within_limits(&staged);
    let settled = return_free(&sys, settled, &staged.origin);
    let poses = if held(&settled) { settled.poses } else { staged.origin.clone() };
    let freedoms = freedoms_of(&sys, &poses, group.bodies.len());
    members
        .map(|member| BodyFreedom {
            body: member.key,
            freedom: staged.local.get(&member.place).and_then(|l| freedoms.get(*l)).copied().unwrap_or(0),
        })
        .collect()
}

/// A body of a group: its place among the bodies of the problem and its key.
#[derive(Clone, Copy)]
struct Member {
    place: usize,
    key: BodyKey,
}

/// THE ROWS OF THE JOINTS of `problem` where its bodies stand, every joint, width mate and relation the solve takes, every free
/// body an unknown (no body grounded in its stead): their values, owners and Jacobian by the six motions of each free
/// body. What an outside check of the derivatives reads.
#[must_use]
pub fn joint_rows(problem: &AsmProblem) -> JointRows {
    let prepared = prepare(problem);
    let all = Group {
        bodies: (0..problem.bodies.len()).collect(),
        taken: (0..prepared.taken.len()).collect(),
        widths: (0..prepared.widths.len()).collect(),
        relations: (0..prepared.relations.len()).collect(),
    };
    let mut staged = stage(problem, &prepared, &all);
    staged.anchoring = problem.bodies.iter().map(|b| b.anchoring).collect();
    let sys = staged.system(&BTreeMap::new());
    let rows = sys.all_rows(&staged.origin);
    let values = rows.iter().map(|r| r.row.value).collect();
    let owners = rows.iter().filter_map(|r| sys.prims.get(r.prim)).map(|p| p.owner).collect();
    let jacobian = sys.jacobian(&staged.origin, 1.0);
    let mut unknowns = Vec::new();
    for (b, body) in problem.bodies.iter().enumerate() {
        if sys.column(b).is_some() {
            unknowns.extend(Motion::ALL.into_iter().map(|motion| BodyUnknown { body: body.key, motion }));
        }
    }
    JointRows { values, owners, jacobian, unknowns }
}
