//! The turn of a section of the view: "Flip" shows the other half, the plane standing where it stood. The one job owned
//! here: which way a section is turned, kept in its tool's own record, and the state a press of "Flip" leaves - the
//! section of every workbench turns the same way, as the released one did (`section_flip`).

use qymcad_doc::ValueInput;

use crate::{FieldEntry, FieldKey, FieldOrigin, Memo, NameEntry, ToolRead, ToolState, usual};

/// Which way a section is turned: as laid off its base, or over. Kept in the tool's own record, one byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turned {
    /// The half the base's side points to is hidden.
    AsLaid,
    /// The other half.
    Over,
}

impl Turned {
    /// The byte of the tool's record that holds a section turned over.
    const OVER: u8 = 1;

    /// The turn a tool's record holds.
    #[must_use]
    pub fn of(memo: &Memo) -> Turned {
        if memo.bytes().first() == Some(&Turned::OVER) { Turned::Over } else { Turned::AsLaid }
    }

    /// The record of this turn.
    #[must_use]
    pub fn memo(self) -> Memo {
        match self {
            Turned::AsLaid => Memo::empty(),
            Turned::Over => Memo::of(vec![Turned::OVER]),
        }
    }

    /// The other way.
    #[must_use]
    pub fn other(self) -> Turned {
        match self {
            Turned::AsLaid => Turned::Over,
            Turned::Over => Turned::AsLaid,
        }
    }
}

/// The state "Flip" leaves: the section turned the other way and its offset with it, so the plane stays where it
/// stood and hides the other half, the offset field reading the number turned, its name kept.
#[must_use]
pub fn turned_over(state: &ToolState, offset: &FieldKey, read: &ToolRead<'_>) -> ToolState {
    let mut next = state.clone();
    next.memo = Turned::of(&state.memo).other().memo();
    if let Some(number) = usual::field_number(state, offset, read) {
        let name = state.entry(offset).map_or(NameEntry::None, |entry| entry.name.clone());
        let turned = FieldEntry::of_input(&ValueInput::Literal(-number), FieldOrigin::Typed).named(name);
        next.fields.insert(offset.clone(), turned);
    }
    next
}
