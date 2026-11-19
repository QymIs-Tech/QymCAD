//! The card of a joint selected, in the view by its glyph or in the list: for every slot it holds a lock and, the
//! lock on, the value it is held at typed as a number or a formula into the one field of a stored value; the lock off,
//! where the solve left the slot, as the released list drew the slots of the joint picked (`joint_slot_drag`: a
//! readout while the freedom is free, a driver once one is set). The one job owned here: which values of the joint the
//! card shows, under what captions, and what its locks ask; the field, its digits (the settings' decimals) and the
//! request a commit makes are the program's one field of a value.

use qymcad_doc::{AnyId, ItemRef, JointRec, JointSlot, JointValue, RelationMotion, SlotRole, ValueInput, ValueKey};
use qymcad_ops::{AssemblyOp, Batch, BatchStep, OpRequest, SetValue, StepDoes, ValueOp, slot_holds, slot_motion};
use qymcad_phrase::{Arg, MessageKey, Phrase, key};
use qymcad_tool::{BenchAsk, BenchView, DeclaredCard, Lit, ReadoutRow, RowCode, ToggleRow, Toggled, UiRow, ValueRow};

use crate::all::joint::slot_caption;
use crate::common::{Solved, slot_reading, slot_words};

/// The first words of the code of the lock of a slot on the card; the slot's number follows.
const LOCK: &str = "joint-lock";

/// The card of `record` when it is a joint of the document.
pub(crate) fn card(record: AnyId, view: &BenchView<'_>) -> Option<DeclaredCard> {
    let AnyId::Joint(id) = record else { return None };
    let joint = view.doc.joints().get(id)?;
    let mut rows = Vec::new();
    for slot in JointSlot::ALL.into_iter().filter(|slot| slot_holds(joint.kind, *slot)) {
        let caption = MessageKey::Builtin(slot_caption(joint.kind, slot));
        let held = joint.slots.get(slot).drive.is_some();
        let Ok(code) = RowCode::new(&lock_code(slot)) else { continue };
        // the lock ticked by the value it holds, its words under the pointer; under it the value held, or the reading
        rows.push(UiRow::Toggle(ToggleRow {
            id: code,
            word: caption.clone(),
            is: if held { Lit::On } else { Lit::Off },
            hint: Some(MessageKey::Builtin(slot_words(slot).lock)),
        }));
        if held {
            rows.push(UiRow::Value(ValueRow { key: drive_key(joint, slot), caption }));
        } else if let Some(reads) = reading_said(view, joint, slot) {
            rows.push(UiRow::Readout(ReadoutRow { caption, reads }));
        }
    }
    Some(DeclaredCard { title: Phrase::new(key!("jt-joint-btn")), rows })
}

/// What a lock of the card asks: on, the slot held where the solve left it; off, the drive taken away and every part
/// written where the solve left it in the same step, as the lock of the joint's bar lets go ([`qymcad_ops::stay_where_solved`]).
/// `None` for a toggle of another row, with no joint selected alone, or locked where no solve has read the slot.
pub(crate) fn toggled(view: &BenchView<'_>, toggled: &Toggled) -> Option<BenchAsk> {
    let [picked] = view.selection.items() else { return None };
    let ItemRef::Record(AnyId::Joint(id)) = picked.item else { return None };
    let joint = view.doc.joints().get(id)?;
    let slot = JointSlot::ALL.into_iter().find(|slot| toggled.row.as_str() == lock_code(*slot))?;
    let key = drive_key(joint, slot);
    let request = match toggled.is {
        Lit::On => {
            let at = reading(view, joint, slot)?;
            OpRequest::Value(ValueOp::SetValue(SetValue { key, input: ValueInput::Literal(at) }))
        }
        Lit::Off => {
            let clear = OpRequest::Value(ValueOp::ClearValue(key));
            match qymcad_ops::stay_where_solved(view.doc, view.facts) {
                Some(pull) => OpRequest::Batch(Batch {
                    steps: vec![
                        BatchStep { at: None, does: StepDoes::Request(clear) },
                        BatchStep { at: None, does: StepDoes::Request(OpRequest::Assembly(AssemblyOp::Pull(pull))) },
                    ],
                }),
                None => clear,
            }
        }
    };
    Some(BenchAsk::Operation(request))
}

/// The code of the lock of `slot`.
fn lock_code(slot: JointSlot) -> String {
    format!("{LOCK}-{}", crate::common::slot_number(slot))
}

/// The key of the drive of `slot` of `joint`.
fn drive_key(joint: &JointRec, slot: JointSlot) -> ValueKey {
    ValueKey::Joint(JointValue { joint: joint.id, slot, role: SlotRole::Drive })
}

/// Where the last solve left `slot` of `joint`, in the units of its values.
fn reading(view: &BenchView<'_>, joint: &JointRec, slot: JointSlot) -> Option<f64> {
    slot_reading(Solved { facts: view.facts, evaluation: view.evaluation }, joint.id, slot, joint.kind)
}

/// The reading of a free slot in words: an angle in degrees for a turn, a length for a travel, in the person's
/// decimals.
fn reading_said(view: &BenchView<'_>, joint: &JointRec, slot: JointSlot) -> Option<Phrase> {
    let at = reading(view, joint, slot)?;
    Some(match slot_motion(joint.kind, slot)? {
        RelationMotion::Turn => Phrase::new(key!("j-reads-angle")).with("value", Arg::Angle(at)),
        RelationMotion::Travel => Phrase::new(key!("j-reads-length")).with("value", Arg::length(at)),
    })
}
