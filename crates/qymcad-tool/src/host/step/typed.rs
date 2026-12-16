//! A value typed into a field of the tool, at an item of a list of fields, or a name typed into a name row.

use super::{
    FieldEntry, FieldNamed, FieldOrigin, FieldTyped, FieldValue, HostEffect, HostSaid, HostView, ItemTyped, Keyboard,
    NameEntry, PerItemField, Product, ToolHost, refresh, said, unknown, usual,
};
use crate::Tracked;
use qymcad_doc::ValueInput;

/// THE VALUE THE FIELD `field` OF THE TOOL IN HAND TAKES as it stands: its quantity (a length, an angle, a count) and
/// its range - what a number typed into it is read as, and what a number dragged into it is rounded and held to.
/// `None` for a field of words or one the tool does not declare.
pub(in crate::host) fn value_spec_of(
    held: &super::HeldTool,
    field: &crate::FieldKey,
    view: &HostView<'_>,
) -> Option<qymcad_value::ValueSpec> {
    let spec = held.tool.spec().field(field)?;
    let draft = held.product.as_ref().and_then(Product::request);
    usual::field_value_spec(spec, draft, &held.state.editing, &view.doc)
}

/// The quantity of the field `field` ([`value_spec_of`]).
fn quantity_of(held: &super::HeldTool, field: &crate::FieldKey, view: &HostView<'_>) -> Option<qymcad_value::Quantity> {
    value_spec_of(held, field, view).map(|spec| spec.quantity)
}

/// Text typed into a field: read once, the name row kept, the keyboard in the field.
pub(super) fn typed_in(host: &mut ToolHost, typed: FieldTyped, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_mut() else {
        return Vec::new();
    };
    if held.tool.spec().field(&typed.field).is_none() {
        return unknown(held, typed.field.as_str());
    }
    // a field the tool does not use as it stands is not typed into: it stands greyed
    if held.derived.inactive.contains(&typed.field) {
        return Vec::new();
    }
    let name = held.state.entry(&typed.field).map_or(NameEntry::None, |e| e.name.clone());
    let spec = held.tool.spec().field(&typed.field);
    let words = spec.is_some_and(|f| f.value == FieldValue::Words);
    let entry = if words {
        FieldEntry::words(&typed.text, FieldOrigin::Typed)
    } else {
        FieldEntry::typed(&typed.text, FieldOrigin::Typed, quantity_of(held, &typed.field, view))
    };
    held.state.fields.insert(typed.field.clone(), entry.named(name));
    follows_the_value(held, &typed.field);
    held.keyboard = Keyboard::InField(typed.field);
    refresh::refresh(host, view)
}

/// What follows a value the person gave the field `field`: the state the tool moves to by it.
fn follows_the_value(held: &mut super::HeldTool, field: &crate::FieldKey) {
    if let Some(next) = held.tool.hooks().and_then(|hooks| hooks.typed(&held.state, field)) {
        held.state = next;
    }
}

/// A place of the track taken: its number put into the field of the track, held between its two ends; nothing for a
/// tool that shows no track of that field.
pub(super) fn tracked_to(host: &mut ToolHost, tracked: Tracked, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_mut() else { return Vec::new() };
    let Some(track) = held.derived.track.as_ref().filter(|track| track.field == tracked.field) else {
        return Vec::new();
    };
    let Tracked { field, at } = tracked;
    let at = ValueInput::Literal(at.min(track.most).max(0.0));
    let quantity = quantity_of(held, &field, view);
    let name = held.state.entry(&field).map_or(NameEntry::None, |e| e.name.clone());
    let entry = FieldEntry::of_input_shown(&at, FieldOrigin::Dragged, quantity).named(name);
    held.state.fields.insert(field.clone(), entry);
    follows_the_value(held, &field);
    refresh::refresh(host, view)
}

/// Text typed into the field of one value of a slot: read once; empty text gives the value back its field's number.
pub(super) fn typed_at(host: &mut ToolHost, typed: ItemTyped, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_mut() else {
        return Vec::new();
    };
    let field = &typed.at.field;
    let quantity = quantity_of(held, field, view);
    let per = match held.tool.spec().field(field).map(|f| &f.value) {
        Some(FieldValue::PerItem(per)) => per.clone(),
        Some(FieldValue::Op(_) | FieldValue::Own(_) | FieldValue::Words) | None => {
            return unknown(held, field.as_str());
        }
    };
    let PerItemField { slot, value: _, grouping } = per;
    // the first set is the field itself: its row, the bar and the arrows drive one number
    if grouping == crate::Grouping::BySet && typed.at.item == 0 {
        return typed_in(host, FieldTyped { field: typed.at.field, text: typed.text }, view);
    }
    let values = held.state.values(&slot).to_vec();
    // a value's own number names a value held; a set's number names a set standing, the new one empty among them
    let held_here = match grouping {
        crate::Grouping::Each => usize::try_from(typed.at.item).is_ok_and(|item| item < values.len()),
        crate::Grouping::BySet => {
            held.state.sets.get(&slot).cloned().unwrap_or_default().standing(&values).contains(&typed.at.item)
        }
    };
    if !held_here {
        held.told = vec![said::notice(&HostSaid::NoSuchItem { count: values.len() })];
        return Vec::new();
    }
    if typed.text.trim().is_empty() {
        held.state.per_item.remove(&typed.at);
    } else {
        held.state.per_item.insert(typed.at, FieldEntry::typed(&typed.text, FieldOrigin::Typed, quantity));
    }
    refresh::refresh(host, view)
}

/// Text typed into the name row of a field; empty takes the name away: the name the document holds for the field's
/// value, when it holds one, goes with the step ([`NameEntry::Cleared`]), as the released name row took it away.
pub(super) fn named_in(host: &mut ToolHost, named: FieldNamed, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_mut() else {
        return Vec::new();
    };
    let doc = view.doc;
    let op = held.tool.spec().fields.iter().find(|field| field.key == named.field).and_then(|field| field.value.op());
    let key = op.and_then(|op| usual::value_key(op, &held.state.editing, &doc));
    let held_name = key.and_then(|key| doc.names().name_of(&key).cloned());
    let Some(entry) = held.state.fields.get_mut(&named.field) else {
        return unknown(held, named.field.as_str());
    };
    entry.name = if named.text.trim().is_empty() {
        held_name.map_or(NameEntry::None, |name| NameEntry::Cleared { name })
    } else {
        NameEntry::Typed { text: named.text }
    };
    refresh::refresh(host, view)
}
