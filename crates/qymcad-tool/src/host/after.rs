//! What follows an applied step: the tool put down with what it made selected, started again, or led on by its own
//! hook, as its spec says.

use std::sync::Arc;

use qymcad_doc::{AnyId, ItemRef};
use qymcad_select::{Picked, SelectionChange, SelectionOp};

use super::{Chain, HostEffect, HostView, PutDownWhy, ToolHost, take};
use crate::{After, AfterApply, Made};
use qymcad_settings::Switched;

/// What of a step's records is left selected once the tool is put down: every record made, except the connectors a
/// joint or a mate made in the same step. Those are its anchors: the released program kept a joint's anchors inside
/// the joint and left the joint selected (`enter_joint_edit`: `Sel::Joint`), and a connector of a joint left selected
/// would be taken by the next joint tool as its first anchor and refused as one another joint holds.
fn selected_of(made: &Made) -> Vec<AnyId> {
    let anchors_of_a_joint = made.made.iter().any(|id| matches!(id, AnyId::Joint(_) | AnyId::Mate(_)));
    made.made.iter().copied().filter(|id| !(anchors_of_a_joint && matches!(id, AnyId::Connector(_)))).collect()
}

/// THE TOOL PUT DOWN AFTER ITS STEP, what the step made selected (nothing selected anew when it made nothing).
pub(super) fn put_down_selecting(host: &mut ToolHost, made: Vec<AnyId>) -> Vec<HostEffect> {
    let mut effects = Vec::new();
    if !made.is_empty() {
        let items = made.into_iter().map(|id| Picked::whole(ItemRef::Record(id))).collect();
        effects.push(HostEffect::Select(SelectionChange::of(SelectionOp::Replace, items)));
    }
    effects.extend(take::put_down(host, PutDownWhy::Applied));
    effects
}

/// THE TOOL PUT DOWN WITH THE SELECTION LET GO, for `why`: a step whose spec leaves nothing selected, a draft the
/// document holds already, the gizmo of a click given up by Esc.
pub(super) fn put_down_clearing(host: &mut ToolHost, why: PutDownWhy) -> Vec<HostEffect> {
    let mut effects = vec![HostEffect::Select(SelectionChange::of(SelectionOp::Clear, Vec::new()))];
    effects.extend(take::put_down(host, why));
    effects
}

/// The tool started again empty with the same modes, nothing left selected.
fn fresh_clearing(host: &mut ToolHost, view: &HostView<'_>) -> Vec<HostEffect> {
    let mut effects = vec![HostEffect::Select(SelectionChange::of(SelectionOp::Clear, Vec::new()))];
    effects.extend(take::fresh_again(host, view));
    effects
}

/// What follows an applied step, as the spec says.
pub(super) fn after_apply(host: &mut ToolHost, made: Option<&Made>, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_mut() else {
        return Vec::new();
    };
    // A RECORD REOPENED FOR EDITING IS PUT DOWN ONCE ITS CHANGE IS APPLIED, whatever a fresh take goes on with: a person
    // who double-clicked a dimension to change it took no tool, and the released box of a value left the hand as it
    // was. Reported behaviour: after a dimension was changed the dimension tool stood in hand, and the next click laid
    // a dimension.
    if held.reopened() {
        return put_down_selecting(host, made.map(selected_of).unwrap_or_default());
    }
    let tool = Arc::clone(&held.tool);
    let spec = tool.spec();
    let after = if held.chain == Chain::Ends { AfterApply::Fresh } else { spec.after_apply.clone() };
    held.chain = Chain::Goes;
    match after {
        AfterApply::PutDown => put_down_selecting(host, made.map(selected_of).unwrap_or_default()),
        AfterApply::PutDownEmpty => put_down_clearing(host, PutDownWhy::Applied),
        AfterApply::Fresh => take::fresh_again(host, view),
        AfterApply::FreshEmpty => fresh_clearing(host, view),
        AfterApply::AsTheSettingSays { setting } => {
            if view.settings.setting_switch(&setting) == Some(Switched::On) {
                fresh_clearing(host, view)
            } else {
                put_down_clearing(host, PutDownWhy::Applied)
            }
        }
        AfterApply::Continue => {
            let after = match made {
                Some(made) => tool.after(&held.state, made, &view.read()),
                None => After::Continue(Box::new(held.state.clone())),
            };
            match after {
                // a tool put down after its step selects what it made, as one put down by its spec does
                After::PutDown => put_down_selecting(host, made.map(selected_of).unwrap_or_default()),
                After::Continue(state) => take::restart(host, *state, view),
            }
        }
    }
}
