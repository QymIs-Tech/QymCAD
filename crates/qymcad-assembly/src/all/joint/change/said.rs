//! The words of the plate of the joint tool and what its bar shows while nobody typed: the freedoms, a stop reached,
//! an end picked anew, the hold as Enter will write it, the fault of a reopened joint, a freedom playing, the names of
//! the parts of the two ends and the drives as the last solve left them. The one job owned here: what the bar of the
//! joint says of the joint as it stands.

use qymcad_doc::{AnyId, AssemblyRule, JointHold, JointRec, RelationSlot, ValueInput, display_name};
use qymcad_notice::Notice;
use qymcad_ops::{ConnectorPick, joint_freedom, slot_frees};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{Animates, Derived, FieldSet, Lit, Previews, SlotName, ToolRead, ToolState, usual};

use super::super::super::kit::{Plate, row_value, saying};
use super::super::Joint;
use super::super::play::Play;
use super::{Edit, Known, as_built, changed, end_tags, frame_of, pick, reading};
use crate::common::{Solved, at_stop as stop_reached};

/// Whether the reading of a slot stands at one of its limits ([`crate::common::at_stop`]).
fn at_stop(at: f64, slot: RelationSlot, read: &ToolRead<'_>) -> bool {
    stop_reached(Solved { facts: read.facts, evaluation: read.evaluation }, at, slot)
}

/// The words of the plate of the joint tool: the freedoms the kind chosen leaves; a freedom of the reopened joint
/// standing at a limit set for it; an axis picked for an end of it, an end of it anchored anew; the arrangement as it
/// stands asked (for a new joint, or taken on a reopened one) while a connector's place is not known yet, so Enter
/// would hold nothing; on a reopened joint, the hold taken or taken again, and the hold let go, as Enter will write
/// them. A freedom playing asks every frame.
pub(in super::super) fn plate(tool: &Joint, state: &ToolState, read: &ToolRead<'_>) -> Derived {
    let mut said = vec![Plate::Freedoms { count: joint_freedom(Joint::kind(state.choice(&tool.keys.kind))) }];
    match Joint::edited(state.editing, read) {
        Some(record) => said.extend(reopened_said(tool, state, record, read)),
        None => said.extend(new_unknown(tool, state, read)),
    }
    let mut derived = saying(&said);
    if let Some(fault) = fault_said(state, read) {
        derived.says.insert(0, fault);
    }
    if let Some(play) = Play::of(&state.memo) {
        derived.animates = Animates::EveryFrame;
        // the play is shown through the preview, a gesture of the session that lands nothing: the draft keeps the
        // drive the bar holds, so Enter writes the value chosen and the stop leaves the joint as it stood
        if let (Ok(inputs), Some(record)) = (usual::inputs(&tool.spec, state), Joint::edited(state.editing, read)) {
            let shown = changed(tool, &Edit { inputs, record, play: Some(play) }, read);
            derived.previews = Previews::Request(Box::new(shown));
        }
    }
    derived.names = part_names(tool, state, read);
    derived.defaults = drive_defaults(tool, state, read);
    derived
}

/// The words of a reopened joint: a freedom at a stop, an axis picked for an end, an end anchored anew, and the hold
/// as Enter will write it.
fn reopened_said(tool: &Joint, state: &ToolState, record: &JointRec, read: &ToolRead<'_>) -> Vec<Plate> {
    let mut said = Vec::new();
    let stopped = tool.keys.slots.iter().any(|one| {
        let slot = RelationSlot { joint: record.id, slot: one.slot };
        slot_frees(record.kind, one.slot)
            && reading(record.id, one.slot, record.kind, read).is_some_and(|at| at_stop(at, slot, read))
    });
    if stopped {
        said.push(Plate::AtStop);
    }
    // an axis picked for an end is said as the released axis pick said it, while the bar holds it
    if tool.keys.ends().iter().any(|end| !state.values(&end.axis).is_empty()) {
        said.push(Plate::AxisSet);
    }
    // an end picked anew is said as the released re-pick said it, while the bar holds it
    for end in end_tags(tool) {
        let connector = if end.slot == &tool.keys.first { record.first } else { record.second };
        let stored = row_value(AnyId::Connector(connector));
        if state.values(end.slot).first().is_some_and(|value| *value != stored) {
            said.push(Plate::AnchorReplaced { end: end.tag });
        }
    }
    said.extend(hold_said(tool, state, record, read));
    said
}

/// What the change of the hold of a reopened joint comes to at Enter, said while the bar holds it, as the released
/// switch said it at once (`set_joint_as_built`, `clear_joint_as_built`).
fn hold_said(tool: &Joint, state: &ToolState, record: &JointRec, read: &ToolRead<'_>) -> Option<Plate> {
    let built_now = matches!(record.hold, JointHold::AsBuilt { .. });
    let asked = state.lit(&tool.keys.as_built) == Lit::On && (!built_now || state.lit(&tool.keys.again) == Lit::On);
    let frame = |connector| read.facts.connector_frame(connector);
    let known = as_built(&Known { first: frame(record.first), second: frame(record.second) }).is_some();
    if asked && !known {
        Some(Plate::AsBuiltUnknown)
    } else if asked {
        Some(Plate::AsBuiltSet)
    } else if built_now && state.lit(&tool.keys.as_built) != Lit::On {
        Some(Plate::AsBuiltCleared)
    } else {
        None
    }
}

/// A new joint asked to hold as built while a connector's place is not known yet: Enter would hold nothing.
fn new_unknown(tool: &Joint, state: &ToolState, read: &ToolRead<'_>) -> Option<Plate> {
    if state.lit(&tool.keys.as_built) != Lit::On {
        return None;
    }
    let inputs = usual::inputs(&tool.spec, state).ok()?;
    let first = pick(tool, inputs, &tool.keys.first, read).ok()?;
    let second = pick(tool, inputs, &tool.keys.second, read).ok()?;
    as_built(&Known { first: frame_of(&first, read), second: frame_of(&second, read) })
        .is_none()
        .then_some(Plate::AsBuiltUnknown)
}

/// Why a reopened joint could not enter the solve, said first, in red, with what to do, as the released bar did from
/// the one source its row in the panel speaks from (`joint_faults`): the reason and what to do on one line, as the
/// released bar said them (`format!("{} {}", why, hint)`).
fn fault_said(state: &ToolState, read: &ToolRead<'_>) -> Option<Notice> {
    let record = Joint::edited(state.editing, read)?;
    let fault = crate::panel::fault_said(read.doc, read.facts, AssemblyRule::Joint(record.id))?;
    Some(match fault.hint {
        Some(hint) => Notice {
            tone: fault.notice.tone,
            phrase: Phrase::new(key!("j-fault-said"))
                .with("said", Arg::Phrase(Box::new(fault.notice.phrase)))
                .with("hint", Arg::Phrase(Box::new(hint))),
        },
        None => fault.notice,
    })
}

/// THE VALUE THE FIELD OF A DRIVE SHOWS while nobody typed into it: where the last solve left the slot of the reopened
/// joint, so the field follows a solve and a play as the released field followed them (`joint_slot_drag` read the
/// joint every frame), and the lock taken holds the part where it stands; 0 on a new joint and where no solve read it.
fn drive_defaults(tool: &Joint, state: &ToolState, read: &ToolRead<'_>) -> Vec<FieldSet> {
    let record = Joint::edited(state.editing, read);
    tool.keys
        .slots
        .iter()
        .map(|one| {
            let at = record.and_then(|record| reading(record.id, one.slot, record.kind, read));
            FieldSet { field: one.drive.clone(), input: ValueInput::Literal(at.unwrap_or(0.0)) }
        })
        .collect()
}

/// THE NAMES OF THE PARTS THE TWO ENDS STAND ON, for the titles of the sections of the box ("Part A: Bracket"): of a
/// reopened joint the owners of its connectors, of a new one the owners of what each anchor slot holds; an end not
/// picked yet is named by nothing.
fn part_names(tool: &Joint, state: &ToolState, read: &ToolRead<'_>) -> Vec<SlotName> {
    let edited = Joint::edited(state.editing, read);
    let inputs = usual::inputs(&tool.spec, state).ok();
    let owner_of = |connector| read.doc.connector(connector).map(|rec| rec.owner);
    let mut names = Vec::new();
    for slot in [&tool.keys.first, &tool.keys.second] {
        let owner = match (&edited, inputs) {
            (Some(record), _) if *slot == tool.keys.first => owner_of(record.first),
            (Some(record), _) => owner_of(record.second),
            (None, Some(inputs)) => match pick(tool, inputs, slot, read) {
                Ok(ConnectorPick::Existing(connector)) => owner_of(connector),
                Ok(ConnectorPick::New(new)) => Some(new.owner),
                Err(_) => None,
            },
            (None, None) => None,
        };
        if let Some(owner) = owner {
            names.push(SlotName { slot: slot.clone(), name: display_name(&read.doc, AnyId::Component(owner)) });
        }
    }
    names
}
