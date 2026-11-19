//! What the frame gives a field of words besides the person's typing: the words of an offer of the tool, as the
//! interface said them, and the path of a file chosen in a chooser the tool asked for. The one job owned here: both
//! land in the field the way typed words do, so the tool's hooks read one field whatever filled it.

use super::step::unknown;
use super::{FieldTyped, FileChosen, HeldTool, HostEffect, HostView, ToolHost, refresh};
use crate::{Apart, FieldEntry, FieldKey, FieldOrigin, FieldValue, FileWanted, NameEntry, usual};

/// Whether `field` is a field of words of the tool in hand.
fn is_words(held: &HeldTool, field: &FieldKey) -> bool {
    held.tool.spec().field(field).is_some_and(|f| f.value == FieldValue::Words)
}

/// The words of an offer, as said: they stand in the field while the person has typed nothing there (the field's
/// text comes from its default), and only for a field the tool offers words for; an offer to be told apart from the
/// names shown is numbered first ([`usual::name_apart`]). Words the field holds already change nothing.
pub(super) fn offer_said(host: &mut ToolHost, typed: FieldTyped, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_mut() else {
        return Vec::new();
    };
    if !is_words(held, &typed.field) {
        return unknown(held, typed.field.as_str());
    }
    let Some(apart) = held.derived.offers.iter().find(|offer| offer.field == typed.field).map(|offer| offer.apart)
    else {
        return Vec::new();
    };
    let text = match apart {
        Apart::AsSaid => typed.text,
        Apart::FromComponents => usual::name_apart(&view.read(), &typed.text),
    };
    let entry = held.state.entry(&typed.field);
    let same = entry.is_some_and(|e| e.text == text);
    if !held.state.untouched(&typed.field) || same {
        return Vec::new();
    }
    let name = entry.map_or(NameEntry::None, |e| e.name.clone());
    held.state.fields.insert(typed.field, FieldEntry::words(&text, FieldOrigin::Default).named(name));
    refresh::refresh(host, view)
}

/// A chooser asked for by a press: the file goes into a field of words, so a press naming any other field is a fault
/// of the tool, said as an unknown key.
pub(super) fn wants_file(held: &mut HeldTool, wanted: FileWanted) -> Vec<HostEffect> {
    if !is_words(held, &wanted.into) {
        return unknown(held, wanted.into.as_str());
    }
    vec![HostEffect::ChooseFile(wanted)]
}

/// A file chosen: its path goes into the field of words named, as typed.
pub(super) fn file_chosen(host: &mut ToolHost, chosen: FileChosen, view: &HostView<'_>) -> Vec<HostEffect> {
    let Some(held) = host.held.as_mut() else {
        return Vec::new();
    };
    if !is_words(held, &chosen.into) {
        return unknown(held, chosen.into.as_str());
    }
    let name = held.state.entry(&chosen.into).map_or(NameEntry::None, |e| e.name.clone());
    let text = chosen.path.to_string_lossy();
    held.state.fields.insert(chosen.into, FieldEntry::words(&text, FieldOrigin::Typed).named(name));
    refresh::refresh(host, view)
}
