//! A drag of a body whose part a joint places, turned into the drive of that joint: the slot the pull leads (the
//! freedom that moves the grip most the way the pointer moved) and the value its drive takes with the pointer where
//! it is, snapped as the drag snaps and held within the slot's limits ([`drive_within`]); and the freedoms a hand may
//! move at all, with where their axes stand ([`hand_slots`]), which the drag chooses among and the gizmo of a part a
//! joint places lays its handles on. The one job owned here; the axes come from the one slot table ([`slot_axis`]), laid in the world on
//! the frame of the connector the slot is measured in, which the range of a play reads too ([`super::sweep`]).
//!
//! The drive is a deliberate act of the hand, so the drag writes the drive, never the reading: a reading written would
//! be taken back by the next solve, and the part would spring back to where the solve left it. A drive given by a
//! formula is the formula's: the drag leaves that slot alone.

use qymcad_doc::{
    Axis3, DocView, Evaluation, Id, JointKind, JointRec, JointSlot, JointValue, RelationMotion, RelationSlot,
    SideChoice, SideFacing, SideRoll, SlotRole, ValueKey,
};
use qymcad_math::{Angle, AxisLine, Frame3, Point3, Vec3, tol};

use super::side::side_in_effect;
use crate::{DerivedFacts, DragSnap, JointEnd, SlotAxis, slot_axis, slot_frees, slot_motion};

/// The least share of the pointer's move along a slot's axis for the slot to be led by it: an axis within 0.06 deg of
/// square to the move (it points into the screen) cannot be told from the others by the move.
const LEAST_SHARE: f64 = 1e-3;

/// A drag of a body a joint places: the joint, where the body was grabbed and where the pointer is now, in the world,
/// and whether the drag snaps.
#[derive(Clone, Copy)]
pub struct DragDriveAsk<'a> {
    /// The document.
    pub view: DocView<'a>,
    /// Its values: the drives and the limits of the slots.
    pub evaluation: &'a Evaluation,
    /// The derived facts: the frames of the connectors, the readings of the slots.
    pub facts: &'a dyn DerivedFacts,
    /// The joint the drag drives.
    pub joint: Id<JointRec>,
    /// The point grabbed, where the drag began.
    pub grip: Point3,
    /// Where the pointer is now.
    pub to: Point3,
    /// Whether the amount dragged snaps to the steps of the grid and of a turn.
    pub snap: DragSnap,
}

impl DragDriveAsk<'_> {
    /// What the freedoms of its joint are read over.
    #[must_use]
    pub fn hand(&self) -> HandAsk<'_> {
        HandAsk { view: self.view, evaluation: self.evaluation, facts: self.facts, joint: self.joint }
    }
}

/// What the freedoms of a joint a hand may move are read over: the document, its values and the derived facts.
#[derive(Clone, Copy)]
pub struct HandAsk<'a> {
    /// The document.
    pub view: DocView<'a>,
    /// Its values: the drives of the slots.
    pub evaluation: &'a Evaluation,
    /// The derived facts: the frames of the connectors, the readings of the slots.
    pub facts: &'a dyn DerivedFacts,
    /// The joint.
    pub joint: Id<JointRec>,
}

/// A freedom of a joint a hand may move: the slot, whether it turns or travels, the axis it moves along or about in
/// the world, and the value its drive stands at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HandSlot {
    /// The slot.
    pub slot: JointSlot,
    /// A turn about the axis or a travel along it.
    pub motion: RelationMotion,
    /// The axis, through the origin of the connector the slot is measured in.
    pub line: AxisLine,
    /// Its drive now, in the units of the drive (deg for a turn, mm for a travel): the drive given, or the reading
    /// where none is given.
    pub from: f64,
}

/// THE FREEDOMS OF A JOINT A HAND MAY MOVE, in the order of the slots: each slot that is a freedom of the joint's
/// kind ([`slot_frees`]: no slot of a rigid joint, no turn of a slider), that no formula drives (the drag of a slot a
/// formula drives would fight the formula), whose axis stands placed and whose drive or reading is known. Empty for a joint gone. What a drag of a part the
/// joint places chooses among and what the gizmo of such a part lays its handles on, as the old gizmo of a joint laid
/// a handle for every slot an expression did not drive.
#[must_use]
pub fn hand_slots(ask: &HandAsk<'_>) -> Vec<HandSlot> {
    let Some(joint) = ask.view.joint(ask.joint) else { return Vec::new() };
    JointSlot::ALL
        .into_iter()
        .filter(|slot| slot_frees(joint.kind, *slot) && !formula_driven(joint, *slot))
        .filter_map(|slot| {
            let axis = slot_axis(joint.kind, joint.slide, slot)?;
            let line = slot_line(ask.facts, joint, axis)?;
            let from = drive_now(ask, joint, slot)?;
            Some(HandSlot { slot, motion: axis.motion, line, from })
        })
        .collect()
}

/// The slot a drag leads and the value its drive started the drag at, in the units of the drive (deg for a turn, mm
/// for a travel).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrivenSlot {
    /// The slot.
    pub slot: JointSlot,
    /// Its drive when the drag began: the drive given, or the reading where none is given.
    pub from: f64,
}

/// THE SLOT A DRAG LEADS: of the freedoms a hand may move ([`hand_slots`]), the one that moves the grip most the way
/// the pointer moved from it (a travel along its axis, a turn round it), so a slide and a turn about one axis (a
/// cylindrical joint) are told apart by the move; with the value its drive starts from. `None` while the pointer has
/// not moved off the grip, or when no freedom a hand may move runs the way of the move.
#[must_use]
pub fn drag_slot(ask: &DragDriveAsk<'_>) -> Option<DrivenSlot> {
    let moved = ask.to - ask.grip;
    let length = moved.length();
    if length <= tol::SAME_POINT.mm {
        return None;
    }
    let mut best: Option<Led> = None;
    for free in hand_slots(&ask.hand()) {
        let Some(way) = slot_way(free.line, free.motion, ask.grip) else { continue };
        let share = moved.dot(way).abs() / length;
        if share > LEAST_SHARE && best.is_none_or(|led| share > led.share) {
            best = Some(Led { slot: DrivenSlot { slot: free.slot, from: free.from }, share });
        }
    }
    Some(best?.slot)
}

/// The way the grip goes when a slot moves, as a unit: along the axis for a travel, round it for a turn (square to the
/// axis and to the grip's offset from it). `None` for a turn gripped on its axis, which no move of the pointer turns.
fn slot_way(line: AxisLine, motion: RelationMotion, grip: Point3) -> Option<Vec3> {
    let dir = line.direction.get();
    match motion {
        RelationMotion::Travel => Some(dir),
        RelationMotion::Turn => {
            let round = dir.cross(grip - line.origin);
            let length = round.length();
            (length > tol::SAME_POINT.mm).then(|| round * (1.0 / length))
        }
    }
}

/// A slot with its drive and how much of the move runs the way it moves the grip.
#[derive(Clone, Copy)]
struct Led {
    slot: DrivenSlot,
    share: f64,
}

/// THE DRIVE A DRAG GIVES the slot it leads, with the pointer where it is: the drive it started at moved by the
/// pointer's travel along the slot's axis, or turned by the angle the pointer went round the axis from the grip, that
/// amount snapped as the drag snaps ([`DragSnap::amount`]: whole steps of the grid or of a turn from where the drag
/// began, as the old gizmo of a joint snapped it), held within the slot's limits (a drive is clamped to them, while
/// dragged as in the solve). `None` for a joint gone, a slot its kind does not move, or an axis not placed yet.
#[must_use]
pub fn dragged_drive(ask: &DragDriveAsk<'_>, driven: DrivenSlot) -> Option<f64> {
    let joint = ask.view.joint(ask.joint)?;
    let axis = slot_axis(joint.kind, joint.slide, driven.slot)?;
    let line = slot_line(ask.facts, joint, axis)?;
    let dir = line.direction.get();
    let by = match axis.motion {
        RelationMotion::Travel => (ask.to - ask.grip).dot(dir),
        RelationMotion::Turn => turned(line, Swing { from: ask.grip, to: ask.to }),
    };
    let value = driven.from + ask.snap.amount(by, axis.motion);
    Some(drive_within(&ask.hand(), driven.slot, value))
}

/// THE DRIVE A HAND GIVES A SLOT, held within the slot's limits: `value` raised to the lower limit and lowered to the
/// upper one where they are set and read as numbers, as it is otherwise (and for a joint gone). What a drag of a part a
/// joint places ([`dragged_drive`]) and a handle of a freedom of its gizmo write, as the old program held a drive the
/// hand gave within the limits when it set it, so the drive stored is the one the joint stands at.
#[must_use]
pub fn drive_within(ask: &HandAsk<'_>, slot: JointSlot, value: f64) -> f64 {
    let Some(joint) = ask.view.joint(ask.joint) else { return value };
    let limits = &joint.slots.get(slot).limits;
    let limit = |set: bool, role| {
        if !set {
            return None;
        }
        ask.evaluation.number(&ValueKey::Joint(JointValue { joint: ask.joint, slot, role })).ok()
    };
    let low = limit(limits.min.is_some(), SlotRole::LimitMin).map_or(value, |min| value.max(min));
    limit(limits.max.is_some(), SlotRole::LimitMax).map_or(low, |max| low.min(max))
}

/// A point moved from one place to another.
#[derive(Clone, Copy)]
struct Swing {
    from: Point3,
    to: Point3,
}

/// The angle, deg, the point goes round the axis `line` from `swing.from` to reach `swing.to`, by the right hand about
/// its direction: both seen across the axis, the turn between them. Zero where either stands on the axis.
fn turned(line: AxisLine, swing: Swing) -> f64 {
    let Swing { from, to } = swing;
    let dir = line.direction.get();
    let across = |p: Point3| {
        let off = p - line.origin;
        off - dir * off.dot(dir)
    };
    let (a, b) = (across(from), across(to));
    if a.length() <= tol::SAME_POINT.mm || b.length() <= tol::SAME_POINT.mm {
        return 0.0;
    }
    a.turn_about(b, line.direction).to_degrees()
}

/// The drive a slot holds now: the number of the drive given, else the reading of the last solve in the units of the
/// drive. `None` when neither is known.
fn drive_now(ask: &HandAsk<'_>, joint: &JointRec, slot: JointSlot) -> Option<f64> {
    if joint.slots.get(slot).drive.is_some() {
        let key = ValueKey::Joint(JointValue { joint: ask.joint, slot, role: SlotRole::Drive });
        return ask.evaluation.number(&key).ok();
    }
    reading_in_units(ask.facts, joint.kind, RelationSlot { joint: ask.joint, slot })
}

/// THE READING OF A SLOT in the units of its values, deg for a turn and mm for a travel, as the last assembly solve
/// left it: [`DerivedFacts::slot_reading`] answers a turn in radians, and a drive, a limit and the number a panel
/// shows beside them are degrees. What a drag starts from where no drive is given and what the panel of joints and
/// the joint tool read a slot by. `None` for a slot a joint of `kind` does not move, or nothing solved.
#[must_use]
pub fn reading_in_units(facts: &dyn DerivedFacts, kind: JointKind, slot: RelationSlot) -> Option<f64> {
    let reading = facts.slot_reading(slot)?;
    Some(match slot_motion(kind, slot.slot)? {
        RelationMotion::Turn => Angle::radians(reading).to_degrees(),
        RelationMotion::Travel => reading,
    })
}

/// Whether a formula drives the slot: a drive given as a formula that is not a plain number.
fn formula_driven(joint: &JointRec, slot: JointSlot) -> bool {
    joint.slots.get(slot).drive.as_ref().is_some_and(|drive| !drive.input().is_plain_number())
}

/// The axis of a slot in the world: through the origin of the connector the slot is measured in, along its X, Y or
/// main axis, as the last rebuild and solve left the connector. `None` while the connector is not placed.
pub(super) fn slot_line(facts: &dyn DerivedFacts, joint: &JointRec, axis: SlotAxis) -> Option<AxisLine> {
    let frame = match axis.of {
        JointEnd::First => sided(facts.connector_frame(joint.first)?, side_in_effect(joint, facts)),
        JointEnd::Second => facts.connector_frame(joint.second)?,
    };
    let direction = match axis.axis {
        Axis3::X => frame.x,
        Axis3::Y => frame.y,
        Axis3::Z => frame.normal(),
    };
    Some(AxisLine { origin: frame.origin, direction })
}

/// The first frame of a joint laid by the side it stands on, as the solve lays it before it measures a slot: a facing
/// turned is a half turn about X (Y and the main axis reversed), a roll turned a half turn about Z (X and Y reversed).
/// Reported behaviour: on a joint standing turned the handle of a slider pointed one way and the part went the other.
fn sided(frame: Frame3, side: SideChoice) -> Frame3 {
    let facing = side.facing == SideFacing::Turned;
    let roll = side.roll == SideRoll::HalfTurn;
    let x = if roll { frame.x.reversed() } else { frame.x };
    let y = if facing == roll { frame.y } else { frame.y.reversed() };
    Frame3 { origin: frame.origin, x, y }
}
