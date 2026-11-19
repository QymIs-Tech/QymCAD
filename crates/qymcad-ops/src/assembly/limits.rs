//! THE LIMITS A JOINT STANDS AT: the slots whose reading, as the last solve left it, is one of the limits the
//! document gives the slot. The panel of joints marks such a joint, and puts a slot to its limit by a drive of the
//! limit's number; the one rule here is read by every place that shows it, so none decides apart from the solve.

use qymcad_doc::{Evaluation, JointRec, JointSlot, JointValue, RelationSlot, SlotRole, ValueKey};
use qymcad_math::tol;

use super::dragged::reading_in_units;
use crate::{DerivedFacts, slot_frees};

/// Which end of a slot's range.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LimitEnd {
    /// The least value.
    Lower,
    /// The greatest value.
    Upper,
}

/// A slot of a joint standing at one of its limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LimitReached {
    /// The slot.
    pub slot: JointSlot,
    /// The end it stands at.
    pub end: LimitEnd,
}

/// Every slot of `joint` standing at one of its limits: the reading in the units of its values (deg for a turn, mm
/// for a travel) within the solver's residual of the limit's number. The solve clamps a drive to its limits and
/// places the slot on the limit itself, so a slot held there reads it to the residual; a slot nothing solved reads
/// nothing and stands at no limit.
#[must_use]
pub fn limits_reached(evaluation: &Evaluation, facts: &dyn DerivedFacts, joint: &JointRec) -> Vec<LimitReached> {
    let mut reached = Vec::new();
    for slot in JointSlot::ALL.into_iter().filter(|slot| slot_frees(joint.kind, *slot)) {
        let Some(now) = reading_in_units(facts, joint.kind, RelationSlot { joint: joint.id, slot }) else { continue };
        let limits = &joint.slots.get(slot).limits;
        for end in [LimitEnd::Lower, LimitEnd::Upper] {
            let role = match end {
                LimitEnd::Lower => SlotRole::LimitMin,
                LimitEnd::Upper => SlotRole::LimitMax,
            };
            let given = match end {
                LimitEnd::Lower => limits.min.is_some(),
                LimitEnd::Upper => limits.max.is_some(),
            };
            let key = ValueKey::Joint(JointValue { joint: joint.id, slot, role });
            if given && evaluation.number(&key).is_ok_and(|limit| (now - limit).abs() <= tol::ASM_RESIDUAL.mm) {
                reached.push(LimitReached { slot, end });
            }
        }
    }
    reached
}
