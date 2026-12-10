//! One field of a tool in hand as it stands: its text as typed, what the text reads as, the name given with it and
//! where it came from. The one job owned here: hold a field's entry and tell whether the person gave its value.

use qymcad_doc::ValueInput;
use qymcad_value::{ExprError, Formula, Ident, Quantity, shown_per_stored};
use serde::{Deserialize, Serialize};

/// One field as it stands.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldEntry {
    /// The text as typed; kept while it does not read, so the person mends it rather than typing it again.
    pub text: String,
    /// What the text reads as.
    pub input: FieldInput,
    /// The name given with the value.
    pub name: NameEntry,
    /// Where the text came from.
    pub origin: FieldOrigin,
}

/// What the text of a field reads as.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum FieldInput {
    /// Nothing is typed: the field waits.
    Empty,
    /// A plain number or a formula.
    Parsed(ValueInput),
    /// The text is no formula.
    Unreadable(ExprError),
    /// The text of a field of words ([`crate::FieldValue::Words`]), taken as it is typed: never read as a formula.
    Words,
}

impl FieldInput {
    /// The value it reads as, when it reads as one.
    #[must_use]
    pub fn value(&self) -> Option<&ValueInput> {
        match self {
            FieldInput::Parsed(input) => Some(input),
            FieldInput::Empty | FieldInput::Unreadable(_) | FieldInput::Words => None,
        }
    }
}

/// The name given with a value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NameEntry {
    /// None.
    None,
    /// Typed in the name row; checked when the draft is checked.
    Typed {
        /// The text as typed.
        text: String,
    },
    /// The name the value holds in the document (a reopened field).
    Kept {
        /// The name.
        name: Ident,
    },
    /// The name the value holds in the document, emptied in the name row: the step takes it away.
    Cleared {
        /// The name taken away.
        name: Ident,
    },
}

/// Where the text of a field came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FieldOrigin {
    /// The default of the spec, or one the tool derived.
    Default,
    /// Typed by the person.
    Typed,
    /// Dragged by a handle.
    Dragged,
    /// Read from the record the tool reopened.
    Reopened,
    /// Kept from the tool's last use.
    Kept,
}

impl FieldOrigin {
    /// WHETHER THE PERSON GAVE THE VALUE: typed it or dragged it by a handle. A default, a value read back from the
    /// record reopened or one kept from the last use is no value of the person's, though they may type over it. THE one
    /// rule of "the person changed this field", for a box that lays only what was changed and a click elsewhere that
    /// must not throw a change away.
    #[must_use]
    pub fn given_by_person(self) -> bool {
        match self {
            FieldOrigin::Typed | FieldOrigin::Dragged => true,
            FieldOrigin::Default | FieldOrigin::Reopened | FieldOrigin::Kept => false,
        }
    }

    /// Whether the value is no more than a default: the spec's, or one the tool derived - what a derived default
    /// replaces.
    #[must_use]
    pub fn is_default(self) -> bool {
        match self {
            FieldOrigin::Default => true,
            FieldOrigin::Typed | FieldOrigin::Dragged | FieldOrigin::Reopened | FieldOrigin::Kept => false,
        }
    }

    /// Whether the text of the field stands as the person wrote it, never rewritten in the decimals shown: typed now,
    /// or kept from the tool's last use.
    #[must_use]
    pub fn keeps_its_text(self) -> bool {
        match self {
            FieldOrigin::Typed | FieldOrigin::Kept => true,
            FieldOrigin::Default | FieldOrigin::Dragged | FieldOrigin::Reopened => false,
        }
    }
}

impl FieldEntry {
    /// A field holding `text` as typed, read once: a plain number is a literal, anything else a formula
    /// ([`Formula::as_literal`] tells), empty text is a field that waits. A formula with a unit of another quantity
    /// than `quantity`, the quantity of the field where its spec says it, does not read: `1in` typed for an angle
    /// stands refused at the field, and nothing that reads the field (a handle, a preview) moves by 25.4 deg. A plain
    /// number is in the unit the field is shown in ([`shown_per_stored`]): `50` typed for a share is half of it, as
    /// `50%` is.
    #[must_use]
    pub fn typed(text: &str, origin: FieldOrigin, quantity: Option<Quantity>) -> FieldEntry {
        let input = match quantity {
            Some(quantity) => match read_shown(text, quantity) {
                FieldInput::Parsed(input) => match input.units_fit(quantity) {
                    Ok(()) => FieldInput::Parsed(input),
                    Err(error) => FieldInput::Unreadable(error),
                },
                read @ (FieldInput::Empty | FieldInput::Unreadable(_) | FieldInput::Words) => read,
            },
            None => read(text),
        };
        FieldEntry { text: text.to_owned(), input, name: NameEntry::None, origin }
    }

    /// A field holding `input`, with the text the input is written as: a formula as typed, a number in its canonical
    /// text ([`Formula::literal`]). A number that is not finite has no text and leaves the field waiting.
    #[must_use]
    pub fn of_input(input: &ValueInput, origin: FieldOrigin) -> FieldEntry {
        FieldEntry::of_input_shown(input, origin, None)
    }

    /// [`FieldEntry::of_input`] for a field of `quantity`: a number is written in the unit the field is shown in
    /// ([`shown_per_stored`]), so the share 0.5 reads `50` and typing that text back gives 0.5 again
    /// ([`FieldEntry::typed`]). `None` writes the number as it is stored.
    #[must_use]
    pub fn of_input_shown(input: &ValueInput, origin: FieldOrigin, quantity: Option<Quantity>) -> FieldEntry {
        let per = quantity.map_or(1.0, shown_per_stored);
        let text = match input {
            ValueInput::Literal(number) => Formula::literal(*number * per).map(|f| f.text().to_owned()),
            ValueInput::Formula(formula) => Some(formula.text().to_owned()),
        };
        match text {
            Some(text) => FieldEntry { text, input: FieldInput::Parsed(input.clone()), name: NameEntry::None, origin },
            None => FieldEntry { text: String::new(), input: FieldInput::Empty, name: NameEntry::None, origin },
        }
    }

    /// A field of words holding `text` as typed; empty text is a field that waits.
    #[must_use]
    pub fn words(text: &str, origin: FieldOrigin) -> FieldEntry {
        let input = if text.trim().is_empty() { FieldInput::Empty } else { FieldInput::Words };
        FieldEntry { text: text.to_owned(), input, name: NameEntry::None, origin }
    }

    /// The same field with a name.
    #[must_use]
    pub fn named(mut self, name: NameEntry) -> FieldEntry {
        self.name = name;
        self
    }
}

/// What `text` reads as.
fn read(text: &str) -> FieldInput {
    if text.trim().is_empty() {
        return FieldInput::Empty;
    }
    match ValueInput::of_text(text) {
        Ok(input) => FieldInput::Parsed(input),
        Err(error) => FieldInput::Unreadable(error),
    }
}

/// What `text` reads as in a field of `quantity` ([`ValueInput::of_shown_text`]).
fn read_shown(text: &str, quantity: Quantity) -> FieldInput {
    if text.trim().is_empty() {
        return FieldInput::Empty;
    }
    match ValueInput::of_shown_text(text, quantity) {
        Ok(input) => FieldInput::Parsed(input),
        Err(error) => FieldInput::Unreadable(error),
    }
}
