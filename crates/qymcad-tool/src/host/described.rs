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
    // how many the description found: it stands for a set only where the set takes every one of them
    let found = fill.items.len();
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
        Some(current) if others => {
            into_the_set(held, &fill.slot, InTheSet { values, current, most, query: fill.query.clone(), found });
        }
        Some(_) | None => {
            // the description stands for the slot only where it takes every value the description found
            let slot = match &fill.query {
                Some(query) if values.len() == found => SlotFill::described(values, query.clone()),
                Some(_) | None => SlotFill::of(values),
            };
            let _was = held.state.slots.insert(fill.slot.clone(), slot);
            drop_item(held, &fill.slot, None);
        }
    }
    refresh::refresh(host, view)
}

/// The values found for one set of a slot, the set, the most the slot takes, and the description they were found by.
struct InTheSet {
    values: Vec<SlotValue>,
    current: u32,
    most: usize,
    query: Option<qymcad_doc::TopoQuery>,
    /// How many values the description found, before the kinds and the count the slot takes.
    found: usize,
}

/// THE VALUES FOUND PUT INTO THE SET `current` OF A SLOT THAT HOLDS OTHER SETS: the values of that set taken out one by
/// one from the last, each with its own numbers (`drop_item` at its place, as the button that takes a value out does),
/// so the numbers of the values of the other sets stay with them and a number given by set stays with its set; the
/// values found then stand after them as picks of that set, each once - one standing in another set moves into this
/// one - and no more than the slot takes. The description they were found by stands for that set
/// ([`SlotFill::describe_set`]), so the operation records the set by it; a set a value found moved out of lets its own
/// description go, the others keep theirs.
fn into_the_set(held: &mut super::HeldTool, slot: &crate::SlotKey, found: InTheSet) {
    let InTheSet { values, current, most, query, found } = found;
    let kept = descriptions_kept(&held.state, slot, current, &values);
    empty_the_set(held, slot, current);
    let mut all = held.state.values(slot).to_vec();
    for value in &values {
        if all.len() < most && !all.contains(value) {
            all.push(*value);
        }
    }
    let mut fill = SlotFill::of(all.clone());
    for one in kept {
        fill.describe_set(one.set, one.query);
    }
    // the description stands for the set only where it holds every value the description found
    let whole = values.len() == found && values.iter().all(|value| all.contains(value));
    if let Some(query) = query
        && whole
    {
        fill.describe_set(current, query);
    }
    let _was = held.state.slots.insert(slot.clone(), fill);
    if let Some(sets) = held.state.sets.get_mut(slot) {
        sets.forget_gone(&all);
        for value in values.into_iter().filter(|value| all.contains(value)) {
            sets.put(value, current);
        }
    }
}

/// The descriptions of the sets of `slot` that stay as `values` go into the set `current`: every one but that set's
/// and those of the sets a value found moves out of.
fn descriptions_kept(
    state: &crate::ToolState,
    slot: &crate::SlotKey,
    current: u32,
    values: &[SlotValue],
) -> Vec<crate::SetDescription> {
    let moved_from: Vec<u32> = state.sets.get(slot).map_or_else(Vec::new, |sets| {
        let now = state.values(slot);
        values.iter().filter(|value| now.contains(value)).map(|value| sets.set_of(value)).collect()
    });
    state.slots.get(slot).map_or_else(Vec::new, |fill| {
        fill.sets_described()
            .iter()
            .filter(|one| one.set != current && !moved_from.contains(&one.set))
            .cloned()
            .collect()
    })
}

/// The values of the set `current` of `slot` taken out one by one from the last, each with its own numbers.
fn empty_the_set(held: &mut super::HeldTool, slot: &crate::SlotKey, current: u32) {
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
            let _out = fill.values_in_set_mut(current).remove(at);
        }
        drop_item(held, slot, Some(at));
    }
}
