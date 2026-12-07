//! What the person sets in the box of the tool in hand besides its values: a mode chosen, a switch set, a one-shot
//! button pressed. The one job owned here: each lands in the tool's state as the spec allows, the tool's own hook
//! reading what it reads of it, and the stage is worked out again.

use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Phrase, Tone, key};

use super::handle::side_of;
use super::step::unknown;
use super::{HeldAs, HeldTool, HostEffect, HostView, ToolHost, given, refresh};
use crate::{ModeIs, ModeKey, PressAnswer, PressKey, SwitchIs};

/// The way after the one in force in the tool's group of ways, skipping those it cannot take now, round to the first;
/// none for a tool with no ways, with one it can take, or whose ways the bar does not show now (a rectangle reopened
/// keeps the way it was drawn in).
pub(super) fn next_way(held: &HeldTool) -> Option<ModeIs> {
    let group = held.derived.ways.as_ref()?;
    let modes = held.tool.spec().mode(group)?;
    if !modes.shown.holds(&held.state) {
        return None;
    }
    let now = held.view(HeldAs::InHand).chosen(modes).clone();
    let at = modes.choices.iter().position(|way| way.key == now).unwrap_or(0);
    let count = modes.choices.len();
    (1..count)
        .filter_map(|ahead| modes.choices.get((at + ahead) % count))
        .map(|way| ModeIs { group: group.clone(), choice: way.key.clone() })
        .find(|mode| !held.derived.unavailable.contains(mode))
}

/// The way of `group` in force, as the bar shows it.
pub(super) fn way_in_force(held: &HeldTool, group: &ModeKey) -> Option<ModeIs> {
    let view = held.view(HeldAs::InHand);
    let modes = view.spec.mode(group)?;
    Some(ModeIs { group: group.clone(), choice: view.chosen(modes).clone() })
}

/// The words the status line names the way of `group` in force with: the tool, then the way, as its bar shows them.
pub(super) fn way_said(held: &HeldTool, group: &ModeKey) -> Option<Notice> {
    let view = held.view(HeldAs::InHand);
    let modes = view.spec.mode(group)?;
    let way = view.choice_word(modes, view.chosen(modes))?;
    let tool = Phrase::of_key(view.spec.head.name.clone());
    let phrase = Phrase::new(key!("opt-way-in-force"))
        .with("tool", Arg::Phrase(Box::new(tool)))
        .with("way", Arg::Phrase(Box::new(way)));
    Some(Notice { tone: Tone::Info, phrase })
}

/// A mode chosen.
pub(super) fn chose(host: &mut ToolHost, mode: &ModeIs, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_mut() else {
        return Vec::new();
    };
    let known =
        held.tool.spec().mode(&mode.group).is_some_and(|group| group.choices.iter().any(|c| c.key == mode.choice));
    if !known {
        return unknown(held, mode.choice.as_str());
    }
    // a choice the tool cannot take now is drawn dimmed; told anyway (a key, a plugin), it changes nothing
    if held.derived.unavailable.contains(mode) {
        return Vec::new();
    }
    // a way of drawing chosen, the one in force too, starts the shape anew: the picks made under the way before go
    if held.derived.restarts_on.contains(&mode.group) {
        held.state.slots.clear();
    }
    // the choice in force before, the group's default while none was made: the tool hears a choice that changes it
    let was = held
        .state
        .choice(&mode.group)
        .cloned()
        .or_else(|| held.tool.spec().mode(&mode.group).map(|group| group.default.clone()));
    held.state.modes.insert(mode.group.clone(), mode.choice.clone());
    // a choice of the bar is the one the next take keeps; the key's own walk sets its way back after this
    held.bar_way = None;
    if was.as_ref() != Some(&mode.choice)
        && let Some(next) = held.tool.hooks().and_then(|hooks| hooks.chose(&held.state, mode, &view.read()))
    {
        held.state = next;
    }
    if held.derived.box_anew_on.contains(&mode.group) {
        refresh::box_anew(held);
    }
    refresh::refresh(host, view)
}

/// A switch set.
pub(super) fn switched(host: &mut ToolHost, switch: &SwitchIs, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_mut() else {
        return Vec::new();
    };
    if held.tool.spec().switch(&switch.key).is_none() {
        return unknown(held, switch.key.as_str());
    }
    let was = side_of(held, &switch.key);
    held.state.switches.insert(switch.key.clone(), switch.is);
    if was != switch.is
        && let Some(next) = held.tool.hooks().and_then(|hooks| hooks.switched(&held.state, switch, &view.read()))
    {
        held.state = next;
    }
    refresh::refresh(host, view)
}

/// A one-shot button pressed.
pub(super) fn pressed(host: &mut ToolHost, press: &PressKey, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_mut() else {
        return Vec::new();
    };
    if held.tool.spec().press(press).is_none() {
        return unknown(held, press.as_str());
    }
    match held.tool.pressed(&held.state, press, &view.read()) {
        PressAnswer::Replace(state) => held.state = *state,
        PressAnswer::ChooseFile(wanted) => return given::wants_file(held, wanted),
        PressAnswer::Refuse(refusal) => {
            held.told = vec![Notice::of(&refusal)];
            return Vec::new();
        }
        PressAnswer::Pass => return Vec::new(),
    }
    refresh::refresh(host, view)
}
