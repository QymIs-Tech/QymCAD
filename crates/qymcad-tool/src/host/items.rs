//! The values of a slot changed from the bar: a press on the row of a value ([`crate::SlotItem`]) takes it out of its
//! slot or asks the tool for the pick of what it holds, and the reset of a slot empties it. The one job owned here:
//! what such a press does to the state of the tool in hand.

use super::step::{drop_item, unknown};
use super::{HostEffect, HostView, ToolHost, refresh};
use crate::{ItemDoes, ItemEvent, Reset, SlotKey};

/// The press `event` answered: the value at its place taken out, the rest of the slot kept in order; or the state the
/// tool moves to for the pick of what the value holds, nothing where the tool has no such pick.
pub(super) fn pressed(host: &mut ToolHost, event: &ItemEvent, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_mut() else { return Vec::new() };
    match event.does {
        ItemDoes::Out => {
            let its_set = held
                .state
                .values(&event.at.slot)
                .get(event.at.at)
                .and_then(|value| held.state.sets.get(&event.at.slot).map(|sets| sets.set_of(value)))
                .unwrap_or(0);
            let Some(fill) = held.state.slots.get_mut(&event.at.slot) else { return Vec::new() };
            if event.at.at >= fill.values().len() {
                return Vec::new();
            }
            let _out = fill.values_in_set_mut(its_set).remove(event.at.at);
            drop_item(held, &event.at.slot, Some(event.at.at));
        }
        ItemDoes::Pick => {
            let read = view.read();
            let next = held.tool.hooks().and_then(|hooks| hooks.item_picked(&held.state, &event.at, &read));
            let Some(next) = next else { return Vec::new() };
            held.state = next;
        }
    }
    refresh::refresh(host, view)
}

/// The reset of a slot: exactly that slot emptied.
pub(super) fn reset(host: &mut ToolHost, slot: &SlotKey, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_mut() else {
        return Vec::new();
    };
    match held.tool.spec().slot(slot).map(|s| s.reset) {
        Some(Reset::Offered) => {
            held.state.slots.remove(slot);
            drop_item(held, slot, None);
        }
        Some(Reset::Never) => return Vec::new(),
        None => return unknown(held, slot.as_str()),
    }
    refresh::refresh(host, view)
}
