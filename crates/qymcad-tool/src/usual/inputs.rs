//! The inputs of a tool once what it waits for is in: what a `request` hook builds its request from, and the first
//! slot or field still wanted.

use super::{
    ChoiceKey, Editing, FieldDefault, FieldKey, FieldOrigin, FieldSpec, FieldValue, Ident, Lit, ModeKey, NameEntry,
    SlotKey, SlotValue, SwitchKey, ToolSpec, ToolState, Value, ValueInput, Wanted,
};

/// The inputs of a tool once every shown required slot is filled and every shown field reads: what a `request` hook
/// builds its request from.
#[derive(Clone, Copy, Debug)]
pub struct Inputs<'a> {
    state: &'a ToolState,
}

/// The inputs of `state`, or what it still waits for: the first shown required slot that is empty, in the spec's
/// order, then the first shown field that is empty or does not read (a field of words: that is empty; a number of
/// each value: whose own number of a value does not read).
///
/// # Errors
///
/// The [`Wanted`] slot or field.
pub fn inputs<'a>(spec: &ToolSpec, state: &'a ToolState) -> Result<Inputs<'a>, Wanted> {
    let waiting = spec.slots.iter().find(|slot| {
        slot.need == crate::Need::Required && slot.shown.holds(state) && state.values(&slot.key).is_empty()
    });
    if let Some(slot) = waiting {
        return Err(Wanted::Slot(slot.key.clone()));
    }
    let reads = |field: &FieldSpec| match field.value {
        FieldValue::Words => state.words(&field.key).is_some(),
        FieldValue::Op(_) | FieldValue::Own(_) => state.input(&field.key).is_some(),
        FieldValue::PerItem(_) => {
            state.input(&field.key).is_some()
                && state.per_item.iter().filter(|(at, _)| at.field == field.key).all(|(_, e)| e.input.value().is_some())
        }
    };
    let unread = spec.fields.iter().find(|field| field.shown.holds(state) && !reads(field));
    if let Some(field) = unread {
        return Err(Wanted::Field(field.key.clone()));
    }
    Ok(Inputs { state })
}

/// The first field shown that the person emptied, or typed into what comes to no number: Enter waits for it, as the
/// number the tool offers there is not the one the person asked for. A field given back to the tool by being emptied
/// ([`FieldDefault::Offered`]) is read as that.
#[must_use]
pub fn unread(spec: &ToolSpec, state: &ToolState, read: &crate::ToolRead<'_>) -> Option<Wanted> {
    let left = |field: &&FieldSpec| {
        field.value != FieldValue::Words
            && field.shown.holds(state)
            && !state.untouched(&field.key)
            && !(field.default == FieldDefault::Offered && state.entry(&field.key).is_some_and(super::is_waiting))
            && super::field_number(state, &field.key, read).is_none()
    };
    spec.fields.iter().find(left).map(|field| Wanted::Field(field.key.clone()))
}

impl<'a> Inputs<'a> {
    /// The value of a field, as the record stores it.
    #[must_use]
    pub fn value(&self, field: &FieldKey) -> Option<Value> {
        self.state.input(field).cloned().map(Value::typed)
    }

    /// What a field holds as typed.
    #[must_use]
    pub fn input(&self, field: &FieldKey) -> Option<&ValueInput> {
        self.state.input(field)
    }

    /// Where the text of a field came from: typed, dragged by a handle, the default. A tool that holds a dragged value
    /// within a range lets a typed one go to the check, which refuses it in words.
    #[must_use]
    pub fn origin(&self, field: &FieldKey) -> Option<FieldOrigin> {
        self.state.entry(field).map(|entry| entry.origin)
    }

    /// The value of the field of the value at `item` of its slot, as the record stores it: its own, else its
    /// field's.
    #[must_use]
    pub fn item_value(&self, field: &FieldKey, item: u32) -> Option<Value> {
        self.state.item_input(field, item).cloned().map(Value::typed)
    }

    /// The text of a field of words.
    #[must_use]
    pub fn words(&self, field: &FieldKey) -> Option<&str> {
        self.state.words(field)
    }

    /// The name given with a field, when one is given and reads as a name.
    #[must_use]
    pub fn name(&self, field: &FieldKey) -> Option<Ident> {
        match &self.state.entry(field)?.name {
            NameEntry::None | NameEntry::Cleared { .. } => None,
            NameEntry::Typed { text } => Ident::new(text).ok(),
            NameEntry::Kept { name } => Some(name.clone()),
        }
    }

    /// The whole state the inputs are read from: what a tool's own check reads besides the values (a rim picked, the
    /// choices of its bar) by the same doors its plate reads them through.
    #[must_use]
    pub fn state(&self) -> &'a ToolState {
        self.state
    }

    /// The values `slot` holds.
    #[must_use]
    pub fn items(&self, slot: &SlotKey) -> &[SlotValue] {
        self.state.values(slot)
    }

    /// The description the values of `slot` were found by, while they stand as the menu of a pick gave them.
    #[must_use]
    pub fn described(&self, slot: &SlotKey) -> Option<&qymcad_doc::TopoQuery> {
        self.state.slots.get(slot).and_then(crate::SlotFill::query)
    }

    /// The choice of a mode group.
    #[must_use]
    pub fn choice(&self, mode: &ModeKey) -> Option<&ChoiceKey> {
        self.state.choice(mode)
    }

    /// The state of a switch.
    #[must_use]
    pub fn lit(&self, switch: &SwitchKey) -> Lit {
        self.state.lit(switch)
    }

    /// What the tool edits.
    #[must_use]
    pub fn editing(&self) -> Editing {
        self.state.editing
    }

    /// The tool's own record (a freedom playing, the point a body was grabbed at).
    #[must_use]
    pub fn memo(&self) -> &crate::Memo {
        &self.state.memo
    }
}
