//! How far the drive of a joint's slot is swept when its motion is played, so the motion of a mechanism is seen rather
//! than worked out from numbers. The one job owned here is the range a play of a slot runs over; the play itself is a
//! held edit of the slot's drive ([`crate::ValueOp::SetValue`] of the drive's key inside a gesture), stepped through
//! this range and dropped at the end, so a play leaves no step behind.
//!
//! The ends come from where the solver takes them, the limits of the slot: both set, the sweep runs between them; a turn
//! with neither runs a whole turn, an angle having a natural end; a travel with a limit missing runs from where it
//! stands, or its lower limit, by the length of the driven part along the travel - how far it moves when moved by its
//! own size, so the motion is seen in proportion to the assembly instead of over a number made up.

use qymcad_doc::{ConnectorRec, DocView, Evaluation, Id, JointValue, RelationMotion, RelationSlot, SlotRole, ValueKey};
use qymcad_math::Vec3;

use super::dragged::slot_line;
use crate::{DerivedFacts, SlotAxis, slot_axis, slot_frees};

/// A whole turn, deg: the sweep of a turn with no limits.
const WHOLE_TURN_DEG: f64 = 360.0;

/// The shortest travel swept, mm: a driven part thinner than this along its travel gives no sweep to see.
const SHORTEST_TRAVEL_MM: f64 = 1e-6;

/// The slot whose drive is swept, and what its range is read from.
#[derive(Clone, Copy)]
pub struct SweepAsk<'a> {
    /// The document.
    pub view: DocView<'a>,
    /// Its values: the limits of the slot.
    pub evaluation: &'a Evaluation,
    /// The derived facts: where the slot stands now, the box of the driven part, the frame its travel runs along.
    pub facts: &'a dyn DerivedFacts,
    /// The joint and its slot.
    pub slot: RelationSlot,
}

/// The range a drive is swept over, in the units of the drive (deg for a turn, mm for a travel), from where the play
/// starts to where it turns back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DriveSweep {
    /// Where the play starts.
    pub from: f64,
    /// Where it turns back.
    pub to: f64,
}

/// THE RANGE A DRIVE IS SWEPT OVER when the motion of a slot is played (see the module documentation). `None` for a
/// joint gone, a slot its kind does not move or holds as a setting (every slot of a rigid joint), a travel whose
/// driven part is not built or not placed, or limits that leave no range.
#[must_use]
pub fn drive_sweep(ask: SweepAsk<'_>) -> Option<DriveSweep> {
    let RelationSlot { joint: id, slot } = ask.slot;
    let joint = ask.view.joint(id)?;
    if !slot_frees(joint.kind, slot) {
        return None;
    }
    let axis = slot_axis(joint.kind, joint.slide, slot)?;
    let limits = &joint.slots.get(slot).limits;
    let number = |role| ask.evaluation.number(&ValueKey::Joint(JointValue { joint: id, slot, role })).ok();
    let min = limits.min.as_ref().and_then(|_| number(SlotRole::LimitMin));
    let max = limits.max.as_ref().and_then(|_| number(SlotRole::LimitMax));
    if let (Some(from), Some(to)) = (min, max) {
        return (to > from).then_some(DriveSweep { from, to });
    }
    match axis.motion {
        RelationMotion::Turn => match (min, max) {
            (None, None) => Some(DriveSweep { from: 0.0, to: WHOLE_TURN_DEG }),
            (Some(_), _) | (None, Some(_)) => None,
        },
        RelationMotion::Travel => {
            let span = travel_span(ask, joint.second, axis)?;
            let now = ask.facts.slot_reading(ask.slot).unwrap_or(0.0);
            let from = min.unwrap_or(now);
            let to = max.unwrap_or(now + span);
            (to > from).then_some(DriveSweep { from, to })
        }
    }
}

/// The length of the part a joint drives along the travel of a slot: its box seen along the axis the travel runs
/// along in the world, so "the length of the part" and "where it moves" are read along one axis.
fn travel_span(ask: SweepAsk<'_>, second: Id<ConnectorRec>, axis: SlotAxis) -> Option<f64> {
    let joint = ask.view.joint(ask.slot.joint)?;
    let driven = ask.view.connector(second)?.owner;
    let direction: Vec3 = slot_line(ask.facts, joint, axis)?.direction.get();
    let size = ask.facts.part_box(driven)?.size();
    let span = (size.x * direction.x).abs() + (size.y * direction.y).abs() + (size.z * direction.z).abs();
    (span > SHORTEST_TRAVEL_MM).then_some(span)
}
