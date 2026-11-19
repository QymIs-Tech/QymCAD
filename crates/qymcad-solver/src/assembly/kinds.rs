//! THE ONE TABLE OF JOINT KINDS: the freedom each kind leaves, what each slot of it moves, the turn of a side, and the
//! primitives a joint is taken apart into. A value of a joint is no mechanism of its own: it turns or shifts the first
//! anchor by the motion its slot names, and pins that slot, so the drive cannot drift apart from the joint.

use core::f64::consts::PI;

use qymcad_math::{Angle, Placement, Vec3};

use super::pose::{axis, main_along, shifted, turned};
use super::prims::{Frame, FramePair, Measure, Prim, Primitive, SlotHeld};
use super::{AxisIndex, Contact, JointKind, RollKnowledge, Side, Slot, SlotFrame, SlotIndex, SlotMotion};

/// A strict win in the score of a side: a turn is taken only when it is nearer by more than this.
const SIDE_WIN: f64 = 1e-9;

impl JointKind {
    /// How many degrees of freedom the kind leaves: the definition of the kind. If the solve counts another number,
    /// the solve is wrong.
    #[must_use]
    pub fn free_dof(self) -> u8 {
        match self {
            JointKind::Rigid => 0,
            JointKind::Revolute | JointKind::Slider(_) => 1,
            JointKind::Cylindrical | JointKind::PinSlot => 2,
            JointKind::Planar | JointKind::Ball => 3,
            JointKind::Parallel => 4,
            JointKind::Tangent(t) => match t.contact {
                Contact::CylinderOnCylinder => 3,
                Contact::CylinderOnPlane => 4,
                Contact::SphereOnPlane | Contact::SphereOnSphere => 5,
            },
        }
    }

    /// THE SLOT TABLE: what a value of the kind moves, along or about which axis. One table for driving a slot,
    /// reading it back and limiting it; three tables would hold one motion, show another and limit a third. A rigid
    /// joint has slots too - a turn about its axis and a gap along it - but they are settings, not freedom.
    #[must_use]
    pub fn slot(self, slot: SlotIndex) -> Option<Slot> {
        let turn = |axis: AxisIndex| Some(Slot { axis, motion: SlotMotion::Turn });
        let travel = |axis: AxisIndex| Some(Slot { axis, motion: SlotMotion::Travel });
        match (self, slot) {
            (
                JointKind::Rigid
                | JointKind::Revolute
                | JointKind::Slider(_)
                | JointKind::Cylindrical
                | JointKind::Planar
                | JointKind::Ball
                | JointKind::PinSlot,
                SlotIndex::First,
            ) => turn(AxisIndex::Z),
            (JointKind::Slider(along), SlotIndex::Second) => travel(along),
            (JointKind::Rigid | JointKind::Cylindrical, SlotIndex::Second) => travel(AxisIndex::Z),
            (JointKind::Planar | JointKind::PinSlot, SlotIndex::Second) => travel(AxisIndex::X),
            (JointKind::Planar, SlotIndex::Third) => travel(AxisIndex::Y),
            (JointKind::Ball, SlotIndex::Second) => turn(AxisIndex::X),
            (JointKind::Ball, SlotIndex::Third) => turn(AxisIndex::Y),
            (
                JointKind::Rigid
                | JointKind::Revolute
                | JointKind::Slider(_)
                | JointKind::Cylindrical
                | JointKind::PinSlot
                | JointKind::Parallel
                | JointKind::Tangent(_),
                SlotIndex::Third,
            )
            | (JointKind::Revolute | JointKind::Parallel | JointKind::Tangent(_), SlotIndex::Second)
            | (JointKind::Parallel | JointKind::Tangent(_), SlotIndex::First) => None,
        }
    }
}

impl JointKind {
    /// Which anchor the axis of a slot is an axis of: the first, as the joint's side lays it, but for the travel of a
    /// pin in its slot, which runs along the slot, the second anchor's X. The one rule a slot is measured by and a
    /// handle or a sweep of the slot is laid along.
    #[must_use]
    pub fn slot_frame(self, slot: SlotIndex) -> SlotFrame {
        match (self, slot) {
            (JointKind::PinSlot, SlotIndex::Second) => SlotFrame::Second,
            (
                JointKind::Rigid
                | JointKind::Revolute
                | JointKind::Slider(_)
                | JointKind::Cylindrical
                | JointKind::Planar
                | JointKind::Ball
                | JointKind::PinSlot
                | JointKind::Parallel
                | JointKind::Tangent(_),
                SlotIndex::First | SlotIndex::Second | SlotIndex::Third,
            ) => SlotFrame::First,
        }
    }
}

impl JointKind {
    /// WHETHER A SLOT IS A FREEDOM OF THE KIND as a person drives, ties, drags and bounds it: every slot of the table
    /// but the settings of a rigid joint and the turn of a slider, whose one freedom is its travel. The solve would free
    /// the turn of a rigid joint or a slider besides for an anchor of an unknown roll, which no connector gives.
    #[must_use]
    pub fn frees(self, slot: SlotIndex) -> bool {
        slot_is_free(self, slot, RollKnowledge::Known)
    }
}

/// Whether a slot is a freedom of the joint: every slot of the table is, but the settings of a rigid joint, and the
/// turn of a rigid joint or a slider, which is free only for an anchor of an unknown roll (none a connector gives).
pub(crate) fn slot_is_free(kind: JointKind, slot: SlotIndex, roll: RollKnowledge) -> bool {
    if kind.slot(slot).is_none() {
        return false;
    }
    match (kind, slot) {
        (JointKind::Rigid | JointKind::Slider(_), SlotIndex::First) => roll == RollKnowledge::Unknown,
        (JointKind::Rigid, SlotIndex::Second | SlotIndex::Third) => false,
        (
            JointKind::Revolute
            | JointKind::Slider(_)
            | JointKind::Cylindrical
            | JointKind::Planar
            | JointKind::Ball
            | JointKind::PinSlot
            | JointKind::Parallel
            | JointKind::Tangent(_),
            SlotIndex::First | SlotIndex::Second | SlotIndex::Third,
        ) => true,
    }
}

/// The turn of the first frame for a side.
pub(crate) fn side_turn(side: Side) -> Placement {
    let half = |about: AxisIndex| turned(Placement::IDENTITY, about, Angle::radians(PI));
    match side {
        Side::AsIs => Placement::IDENTITY,
        Side::MainReversed => half(AxisIndex::X),
        Side::RollReversed => half(AxisIndex::Z),
        Side::BothReversed => half(AxisIndex::Z).then(half(AxisIndex::X)),
    }
}

/// The first frame laid by its side.
pub(crate) fn sided(local: Placement, side: Side) -> Placement {
    side_turn(side).then(local)
}

/// The world frames of the two anchors of a joint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldFrames {
    /// The first anchor in the world, before any side.
    pub first: Placement,
    /// The second anchor in the world.
    pub second: Placement,
}

/// THE SIDE NEAREST TO HOW THE BODIES STAND: of the four ways of laying the first frame on the second, the smallest
/// turn. The diagonal of `Ra^T Rb` read with the signs of each half turn gives the trace of the turn left; the
/// largest trace is the smallest turn. On a tie the way with fewer turns stays: reversing an axis that comes from the
/// geometry for nothing is moving a body for nothing. Asked once for a new joint; the side is then the joint's.
#[must_use]
pub fn nearest_side(frames: WorldFrames) -> Side {
    let diagonal = |which: AxisIndex| axis(frames.first, which).dot(axis(frames.second, which));
    let (dx, dy, dz) = (diagonal(AxisIndex::X), diagonal(AxisIndex::Y), diagonal(AxisIndex::Z));
    let candidates = [
        SideScore { side: Side::AsIs, score: dx + dy + dz },
        SideScore { side: Side::MainReversed, score: dx - dy - dz },
        SideScore { side: Side::RollReversed, score: -dx - dy + dz },
        SideScore { side: Side::BothReversed, score: -dx + dy - dz },
    ];
    let mut best = SideScore { side: Side::AsIs, score: f64::NEG_INFINITY };
    for candidate in candidates {
        if candidate.score > best.score + SIDE_WIN {
            best = candidate;
        }
    }
    best.side
}

struct SideScore {
    side: Side,
    score: f64,
}

/// The values of the three slots of a joint in solver units (radians, millimetres).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Pins {
    pub(crate) first: Option<f64>,
    pub(crate) second: Option<f64>,
    pub(crate) third: Option<f64>,
}

impl Pins {
    pub(crate) fn get(self, slot: SlotIndex) -> Option<f64> {
        match slot {
            SlotIndex::First => self.first,
            SlotIndex::Second => self.second,
            SlotIndex::Third => self.third,
        }
    }

    pub(crate) fn set(&mut self, slot: SlotIndex, value: f64) {
        match slot {
            SlotIndex::First => self.first = Some(value),
            SlotIndex::Second => self.second = Some(value),
            SlotIndex::Third => self.third = Some(value),
        }
    }
}

/// A joint ready to be taken apart: its kind, its two frames in the group, its side and roll, and its values.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ReadyMate {
    pub(crate) kind: JointKind,
    pub(crate) first: Frame,
    pub(crate) second: Frame,
    pub(crate) side: Side,
    pub(crate) roll: RollKnowledge,
    pub(crate) pins: Pins,
}

/// The first frame with its side and the values of its slots applied, each by the motion its slot names.
fn driven_first(mate: &ReadyMate) -> Frame {
    let local = sided(mate.first.local, mate.side);
    let v = |slot: SlotIndex| mate.pins.get(slot).unwrap_or(0.0);
    let turn_z = |local: Placement| turned(local, AxisIndex::Z, Angle::radians(v(SlotIndex::First)));
    let along_z = Vec3 { x: 0.0, y: 0.0, z: v(SlotIndex::Second) };
    let local = match mate.kind {
        JointKind::Rigid | JointKind::Cylindrical => shifted(turn_z(local), along_z),
        JointKind::Slider(along) => shifted(turn_z(local), axis(Placement::IDENTITY, along) * v(SlotIndex::Second)),
        JointKind::Revolute | JointKind::PinSlot => turn_z(local),
        JointKind::Planar => turn_z(shifted(local, Vec3 { x: v(SlotIndex::Second), y: v(SlotIndex::Third), z: 0.0 })),
        JointKind::Ball => {
            let local = turn_z(local);
            let local = turned(local, AxisIndex::X, Angle::radians(v(SlotIndex::Second)));
            turned(local, AxisIndex::Y, Angle::radians(v(SlotIndex::Third)))
        }
        JointKind::Parallel | JointKind::Tangent(_) => local,
    };
    Frame { body: mate.first.body, local }
}

fn pair(frames: FramePair) -> Primitive {
    Primitive::Pair(Box::new(frames))
}

fn main_frame(frame: Frame, which: AxisIndex) -> Frame {
    Frame { body: frame.body, local: main_along(frame.local, which) }
}

/// The primitives a joint is taken apart into; their rank removes exactly what the kind promises.
pub(crate) fn primitives(mate: &ReadyMate) -> Vec<Primitive> {
    let a = driven_first(mate);
    let b = mate.second;
    let mut out: Vec<Primitive> = match mate.kind {
        JointKind::Rigid => {
            vec![
                pair(FramePair { prim: Prim::PointCoincident, a, b }),
                pair(FramePair { prim: Prim::AxisAligned, a, b }),
                pair(FramePair { prim: Prim::RollAligned, a, b }),
            ]
        }
        JointKind::Revolute => vec![
            pair(FramePair { prim: Prim::PointCoincident, a, b }),
            pair(FramePair { prim: Prim::AxisAligned, a, b }),
        ],
        // the second's origin on the axis the slider travels along: the first frame laid with its Z along that axis
        JointKind::Slider(along) => {
            vec![
                pair(FramePair { prim: Prim::OnAxis, a: main_frame(a, along), b }),
                pair(FramePair { prim: Prim::AxisAligned, a, b }),
                pair(FramePair { prim: Prim::RollAligned, a, b }),
            ]
        }
        JointKind::Cylindrical => {
            vec![pair(FramePair { prim: Prim::OnAxis, a, b }), pair(FramePair { prim: Prim::AxisAligned, a, b })]
        }
        JointKind::Planar => vec![
            pair(FramePair { prim: Prim::OnPlane { offset: 0.0 }, a, b }),
            pair(FramePair { prim: Prim::AxisAligned, a, b }),
        ],
        JointKind::Ball => vec![pair(FramePair { prim: Prim::PointCoincident, a, b })],
        // The slot belongs to the second anchor and the pin to the first: the pin lies on the slot's X line (a whole
        // transverse component, smooth - two planes instead were measured badly conditioned) and the axes agree.
        JointKind::PinSlot => vec![
            pair(FramePair { prim: Prim::OnAxis, a: main_frame(b, AxisIndex::X), b: a }),
            pair(FramePair { prim: Prim::AxisAligned, a: b, b: a }),
        ],
        JointKind::Parallel => vec![pair(FramePair { prim: Prim::AxisAligned, a, b })],
        JointKind::Tangent(t) => {
            let distance = t.distance.mm;
            match t.contact {
                Contact::CylinderOnPlane => {
                    vec![
                        pair(FramePair { prim: Prim::Angle { angle: PI / 2.0 }, a, b }),
                        pair(FramePair { prim: Prim::OnPlane { offset: distance }, a, b }),
                    ]
                }
                Contact::CylinderOnCylinder => {
                    vec![
                        pair(FramePair { prim: Prim::AxisAligned, a, b }),
                        pair(FramePair { prim: Prim::AxisDistance { distance }, a, b }),
                    ]
                }
                Contact::SphereOnPlane => vec![pair(FramePair { prim: Prim::OnPlane { offset: distance }, a, b })],
                Contact::SphereOnSphere => vec![pair(FramePair { prim: Prim::PointDistance { distance }, a, b })],
            }
        }
    };
    if mate.roll == RollKnowledge::Unknown {
        out.retain(|p| !matches!(p, Primitive::Pair(pair) if pair.prim == Prim::RollAligned));
    }
    for slot in SlotIndex::ALL {
        let Some(value) = mate.pins.get(slot) else { continue };
        let Some(meaning) = mate.kind.slot(slot) else { continue };
        if !slot_is_free(mate.kind, slot, mate.roll) {
            continue;
        }
        if matches!(mate.kind, JointKind::PinSlot) && slot == SlotIndex::Second {
            out.push(pair(FramePair { prim: Prim::OnPlane { offset: -value }, a: main_frame(b, AxisIndex::X), b: a }));
            continue;
        }
        // The three turns of a ball share no axis: the roll about one aligned held two of them (a ball driven at one
        // turn kept one freedom, where it promises two). Its slot is held by its own measure instead, one row.
        if matches!(mate.kind, JointKind::Ball)
            && let Some(signed) = slot_measure(mate, slot)
        {
            let period = match meaning.motion {
                SlotMotion::Turn => core::f64::consts::TAU,
                SlotMotion::Travel => 0.0,
            };
            out.push(Primitive::Held(Box::new(SlotHeld {
                measure: signed.measure,
                value: signed.sign * value,
                period,
            })));
            continue;
        }
        let (ta, tb) = (main_frame(a, meaning.axis), main_frame(b, meaning.axis));
        out.push(match meaning.motion {
            SlotMotion::Turn => pair(FramePair { prim: Prim::RollAligned, a: ta, b: tb }),
            SlotMotion::Travel => pair(FramePair { prim: Prim::OnPlane { offset: 0.0 }, a: ta, b: tb }),
        });
    }
    out
}

/// A measure of a slot and the sign it reads with.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SignedMeasure {
    pub(crate) measure: Measure,
    pub(crate) sign: f64,
}

/// The measure of a slot of a joint, between the first frame laid by its side (no value applied) and the second. The
/// travel of a pin in its slot is read along the slot, the second anchor's X: the frames swap and the reading turns
/// negative, so the sign comes back with the measure instead of hiding in it.
pub(crate) fn slot_measure(mate: &ReadyMate, slot: SlotIndex) -> Option<SignedMeasure> {
    let meaning = mate.kind.slot(slot)?;
    let first = Frame { body: mate.first.body, local: sided(mate.first.local, mate.side) };
    let second = mate.second;
    match mate.kind.slot_frame(slot) {
        SlotFrame::Second => {
            let measure = Measure { a: second, b: first, axis: meaning.axis, motion: meaning.motion };
            Some(SignedMeasure { measure, sign: -1.0 })
        }
        SlotFrame::First => Some(SignedMeasure {
            measure: Measure { a: first, b: second, axis: meaning.axis, motion: meaning.motion },
            sign: 1.0,
        }),
    }
}

/// How the two slots of a relation move: the one that follows and the one that drives it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Geared {
    pub(crate) follows: SlotMotion,
    pub(crate) drives: SlotMotion,
}

/// The period of a relation's residual: an angle is circular, a travel is not. A driven turn alone repeats every
/// turn; a driver turn alone every `|ratio|` turns of travel; two turns every turn over the denominator of the ratio
/// (1:2 repeats twice a turn); an irrational ratio never, and works within one turn.
pub(crate) fn ratio_period(geared: Geared, ratio: f64) -> f64 {
    let Geared { follows, drives } = geared;
    let turn = core::f64::consts::TAU;
    match (follows, drives) {
        (SlotMotion::Travel, SlotMotion::Travel) => 0.0,
        (SlotMotion::Turn, SlotMotion::Travel) => turn,
        (SlotMotion::Travel, SlotMotion::Turn) => turn * ratio.abs(),
        (SlotMotion::Turn, SlotMotion::Turn) => denominator_of(ratio).map_or(0.0, |q| turn / q),
    }
}

/// The period of a relation whose driver is held at a value and read with its whole turns: the driven turn repeats
/// every turn, a driven travel never.
pub(crate) fn held_driver_period(geared: Geared) -> f64 {
    match geared.follows {
        SlotMotion::Turn => core::f64::consts::TAU,
        SlotMotion::Travel => 0.0,
    }
}

/// The largest denominator a ratio is read as a fraction with.
const MOST_DENOMINATOR: f64 = 10_000.0;

/// How near a fraction must come to a ratio to be it.
const FRACTION_NEAR: f64 = 1e-9;

/// The denominator of `x` as an irreducible fraction, by continued fractions: 17/53 is found on the third step where
/// a search finds it on the 53rd, and an irrational number honestly has none.
fn denominator_of(x: f64) -> Option<f64> {
    let x = x.abs();
    if !x.is_finite() {
        return None;
    }
    let (mut h0, mut h1, mut k0, mut k1) = (0.0_f64, 1.0_f64, 1.0_f64, 0.0_f64);
    let mut v = x;
    for _ in 0..40 {
        let a = v.floor();
        if !a.is_finite() || a > MOST_DENOMINATOR * MOST_DENOMINATOR {
            return None;
        }
        let (h2, k2) = (a * h1 + h0, a * k1 + k0);
        if k2 <= 0.0 || k2 > MOST_DENOMINATOR {
            return None;
        }
        (h0, h1, k0, k1) = (h1, h2, k1, k2);
        if (x - h1 / k1).abs() <= FRACTION_NEAR {
            return Some(k1);
        }
        let fraction = v - a;
        if fraction.abs() < f64::EPSILON {
            return None;
        }
        v = 1.0 / fraction;
    }
    None
}
