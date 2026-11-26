//! The elements an expansion of a pick found, given to a slot ([`super::ToolEvent::Described`]). The one job owned
//! here: they replace what the set picked into held, the other sets of the slot kept with their values, each taken
//! only when the slot takes its kind, as many as the slot takes, so a slot of one takes the first and a slot of a few
//! its first few.

use qymcad_doc::TopoKind;
use qymcad_pick::WantKind;

use super::step::{drop_item, unknown};
use super::{DescribedFill, HostEffect, HostView, ToolHost, refresh};
use crate::{SlotFill, SlotValue, Takes};

/// The slot filled with the elements found.
pub(super) fn filled(host: &mut ToolHost, fill: DescribedFill, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_mut() else {
        return Vec::new();
    };
    let Some(slot) = held.tool.spec().slot(&fill.slot) else {
        return unknown(held, fill.slot.as_str());
    };
    let most = match slot.takes {
        Takes::One => 1,
        Takes::Many { max: Some(most) } | Takes::Exactly { count: most } => usize::try_from(most).unwrap_or(usize::MAX),
        Takes::Many { max: None } => usize::MAX,
    };
    let wants = slot.wants.clone();
    let values: Vec<SlotValue> = fill
        .items
        .into_iter()
        .filter(|picked| {
            picked.sub.is_some_and(|sub| match sub.kind() {
                TopoKind::Face => wants.takes(WantKind::Face),
                TopoKind::Edge => wants.takes(WantKind::Edge),
                TopoKind::Vertex => wants.takes(WantKind::AnyVertex),
            })
        })
        .take(most)
        .map(SlotValue::Item)
        .collect();
    if values.is_empty() {
        return Vec::new();
    }
    // the values of the other sets stay in theirs: the menu fills the set picked into, as a click does. Reported
    // behaviour: a seam taken from the menu into a second set let the first set and its radius go
    let current = held.state.sets.get(&fill.slot).map(crate::SlotSets::current);
    let others = current.is_some_and(|current| {
        held.state
            .sets
            .get(&fill.slot)
            .is_some_and(|sets| held.state.values(&fill.slot).iter().any(|value| sets.set_of(value) != current))
    });
    match current {
        Some(current) if others => into_the_set(held, &fill.slot, InTheSet { values, current, most }),
        Some(_) | None => {
            let slot = match &fill.query {
                Some(query) => SlotFill::described(values, query.clone()),
                None => SlotFill::of(values),
            };
            let _was = held.state.slots.insert(fill.slot.clone(), slot);
            drop_item(held, &fill.slot, None);
        }
    }
    refresh::refresh(host, view)
}

/// The values found for one set of a slot, the set, and the most the slot takes.
struct InTheSet {
    values: Vec<SlotValue>,
    current: u32,
    most: usize,
}

/// THE VALUES FOUND PUT INTO THE SET `current` OF A SLOT THAT HOLDS OTHER SETS: the values of that set taken out one by
/// one from the last, each with its own numbers (`drop_item` at its place, as the button that takes a value out does),
/// so the numbers of the values of the other sets stay with them and a number given by set stays with its set; the
/// values found then stand after them as picks of that set, each once - one standing in another set moves into this
/// one - and no more than the slot takes. A description stands for the whole slot, not for one set of it.
fn into_the_set(held: &mut super::HeldTool, slot: &crate::SlotKey, found: InTheSet) {
    let InTheSet { values, current, most } = found;
    let now = held.state.values(slot).to_vec();
    let places: Vec<usize> = match held.state.sets.get(slot) {
        Some(sets) => {
            (0..now.len()).filter(|at| now.get(*at).is_some_and(|value| sets.set_of(value) == current)).collect()
        }
        None => Vec::new(),
    };
    for at in places.into_iter().rev() {
        if let Some(fill) = held.state.slots.get_mut(slot)
            && at < fill.values().len()
        {
            let _out = fill.values_mut().remove(at);
        }
        drop_item(held, slot, Some(at));
    }
    let mut all = held.state.values(slot).to_vec();
    for value in &values {
        if all.len() < most && !all.contains(value) {
            all.push(*value);
        }
    }
    let _was = held.state.slots.insert(slot.clone(), SlotFill::of(all.clone()));
    if let Some(sets) = held.state.sets.get_mut(slot) {
        sets.forget_gone(&all);
        for value in values.into_iter().filter(|value| all.contains(value)) {
            sets.put(value, current);
        }
    }
}
