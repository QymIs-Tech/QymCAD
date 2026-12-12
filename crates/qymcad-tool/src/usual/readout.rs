//! What a slot holds named on the bar of a tool: the words of a value, and a readout built from them.

use super::{
    AnyId, Arg, AxisRef, BasePlane, DocView, ItemRef, Phrase, Picked, PlaneRef, SlotKey, SlotValue, ToolState,
    TopoKind, display_name, key,
};

/// THE WORDS OF WHAT A SLOT HOLDS, as the bar of a tool names it in its readout.
/// `None` for a value no words name (a point of space or of the sheet, an edge as an axis).
#[must_use]
pub fn value_words(doc: &DocView<'_>, value: &SlotValue) -> Option<Arg> {
    let phrase = |key, name: &'static str, arg: Arg| Arg::Phrase(Box::new(Phrase::new(key).with(name, arg)));
    match value {
        SlotValue::Plane(PlaneRef::Base(plane)) => {
            let plane = match plane {
                BasePlane::Xy => "XY",
                BasePlane::Xz => "XZ",
                BasePlane::Yz => "YZ",
            };
            Some(phrase(key!("cmd-world-plane"), "plane", Arg::Text(plane.to_owned())))
        }
        SlotValue::Plane(PlaneRef::Datum(datum)) => {
            Some(phrase(key!("cmd-datum-named"), "name", display_name(doc, AnyId::Plane(*datum)).into()))
        }
        SlotValue::Axis(AxisRef::Datum(axis)) => Some(display_name(doc, AnyId::Axis(*axis)).into()),
        // a datum plane taken by its row is named as one taken in the view
        SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Plane(datum)), sub: None }) => {
            value_words(doc, &SlotValue::Plane(PlaneRef::Datum(*datum)))
        }
        SlotValue::Item(Picked { item: ItemRef::Record(record), sub: None }) => Some(display_name(doc, *record).into()),
        SlotValue::Item(Picked { item: _, sub: Some(face) }) if face.kind() == TopoKind::Face => {
            let part = doc.timeline().node(face.body()?.node)?.part;
            Some(phrase(key!("sk-on-body-face"), "name", display_name(doc, AnyId::Component(part)).into()))
        }
        SlotValue::Axis(AxisRef::Edge(_) | AxisRef::FaceAxis(_))
        | SlotValue::Item(_)
        | SlotValue::Space(_)
        | SlotValue::Sheet(_) => None,
    }
}

/// How a tool names what one of its slots holds on its bar: the slot, and the words of the readout with the name of
/// their argument.
pub struct SlotNaming {
    /// The slot.
    pub slot: SlotKey,
    /// The words of the readout (`cmd-plane-is`: "Plane: { $what }").
    pub words: qymcad_phrase::Key,
    /// The argument of the words the value held is named by.
    pub arg: &'static str,
}

/// THE WORDS A TOOL GIVES A SLOT on its bar for this take ([`crate::OptionOf::Slot`]), in place of the count of its
/// values: `word`, of any number of arguments ("Sketch: name - points: 4", "vertex picked"); `None` while the slot holds
/// nothing (the bar says what it asks). The one door a tool builds such words by, whoever names the value.
#[must_use]
pub fn slot_said(state: &ToolState, slot: &SlotKey, word: Phrase) -> Option<crate::OptionWords> {
    if state.values(slot).is_empty() {
        return None;
    }
    Some(crate::OptionWords { of: crate::OptionOf::Slot(slot.clone()), word, hint: None })
}

/// THE WORDS AN EMPTY SLOT ASKS IN for this take, in place of the ask of its spec: `word`, of any number of arguments
/// ("Pick the mirror plane for Part 2"); `None` while the slot holds something, whose words [`slot_said`] gives. Read
/// only while the slot is empty ([`crate::ToolView::ask`]).
#[must_use]
pub fn slot_asks(state: &ToolState, slot: &SlotKey, word: Phrase) -> Option<crate::OptionWords> {
    if !state.values(slot).is_empty() {
        return None;
    }
    Some(crate::OptionWords { of: crate::OptionOf::Slot(slot.clone()), word, hint: None })
}

/// THE WORDS OF A SLOT WHATEVER IT HOLDS: `word` as its readout while it holds something and as its ask while it is
/// empty - a count read from none ("Parts picked for the group: 0"), as the released bars counted their picks.
#[must_use]
pub fn slot_words(state: &ToolState, slot: &SlotKey, word: Phrase) -> Option<crate::OptionWords> {
    slot_said(state, slot, word.clone()).or_else(|| slot_asks(state, slot, word))
}

/// THE READOUT OF A SLOT NAMED: the words of `naming` with `what` the slot holds as their one argument, as the released
/// bar said "Plane: World XY" ([`slot_said`]); `None` while the slot holds nothing or `what` is unknown (the bar counts
/// what it holds). `what` comes from [`value_words`], or from the tool itself (a component by its name, a line of a
/// sketch as its centreline).
#[must_use]
pub fn slot_readout(state: &ToolState, naming: &SlotNaming, what: Option<Arg>) -> Option<crate::OptionWords> {
    slot_said(state, &naming.slot, Phrase::new(naming.words).with(naming.arg, what?))
}

/// The readout of a slot named by [`value_words`] of the first value it holds ([`slot_readout`]).
#[must_use]
pub fn named_readout(doc: &DocView<'_>, state: &ToolState, naming: &SlotNaming) -> Option<crate::OptionWords> {
    let held = state.values(&naming.slot).first().and_then(|value| value_words(doc, value));
    slot_readout(state, naming, held)
}
