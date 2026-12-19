//! The declared rows of a window that works on a text: the text edited, words read line by line, the parts of a window
//! beside each other, a button and buttons on one line - and the key a window a workbench declared is opened by. The
//! one job owned here: these rows as data, drawn by the interface as every declared row is.

use std::sync::Arc;

use qymcad_phrase::MessageKey;

use crate::{CodeError, CommandId, DialogKey, IconRef, PanelCode, RowCode, UiRow, WorkbenchId};

/// THE KEY THE WINDOW `panel` OF THE WORKBENCH `bench` IS OPENED BY ([`crate::BenchAsk::Dialog`]): the one spelling,
/// read by the workbench that asks for its window and by the program that holds it ([`crate::PanelSlot::Window`]).
///
/// # Errors
///
/// The two codes together are no code: longer than a code is.
pub fn window_key(bench: &WorkbenchId, panel: &PanelCode) -> Result<DialogKey, CodeError> {
    DialogKey::new(&format!("{bench}-{}", panel.as_str()))
}

/// A text of many lines edited in place, its lines numbered, given at every key that changes it
/// ([`crate::UiEvent::TextGiven`]); it takes the height its container has left and scrolls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextRow {
    /// The row, as its event names it.
    pub id: RowCode,
    /// What the text is of: another thing named here is another text, with an undo of its own.
    pub of: String,
    /// The text held.
    pub text: Arc<str>,
    /// The line marked as at fault, from 1.
    pub fault: Option<usize>,
}

/// Words read line by line in letters of one width, their lines numbered, not changed: a file that is only read, a
/// program written. The lines in sight can be selected and copied. It takes the height its container has left and
/// scrolls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeRow {
    /// The row, as its place is kept by.
    pub id: RowCode,
    /// The lines, without their ends.
    pub lines: Arc<[String]>,
}

/// Parts beside each other, each as high as its container has left: the last row of what holds them.
#[derive(Clone, Debug, PartialEq)]
pub struct ColumnsRow {
    /// The row, as its place is kept by.
    pub id: RowCode,
    /// The parts, left to right.
    pub columns: Vec<Column>,
}

/// One of the parts beside each other.
#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    /// Its share of the width among the shares of the others.
    pub share: std::num::NonZeroU8,
    /// Its rows, top to bottom.
    pub rows: Vec<UiRow>,
    /// How its rows stand in its height.
    pub height: ColumnHeight,
}

/// How the rows of a column stand in its height.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColumnHeight {
    /// They scroll where they stand taller than the column: a card of many fields, its last ones reached.
    Scrolled,
    /// One of them takes the height left and scrolls itself: a list of many items, laid only where they are in sight,
    /// or a text.
    Held,
}

impl Column {
    /// A share `of` the width, for a table of shares known beforehand; one for none.
    #[must_use]
    pub const fn share(of: u8) -> std::num::NonZeroU8 {
        match std::num::NonZeroU8::new(of) {
            Some(share) => share,
            None => std::num::NonZeroU8::MIN,
        }
    }
}

/// Buttons on one line, going on to the next where the width ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ButtonsRow {
    /// The buttons.
    pub buttons: Vec<ButtonRow>,
}

/// A text given in a text row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextGiven {
    /// The row.
    pub row: RowCode,
    /// What the text is of, as the row named it.
    pub of: String,
    /// The text.
    pub text: String,
}

/// A button.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ButtonRow {
    /// Its word.
    pub word: MessageKey,
    /// Its icon.
    pub icon: Option<IconRef>,
    /// What it does.
    pub does: ButtonDoes,
    /// What it says under the pointer.
    pub hint: Option<MessageKey>,
    /// Whether it may be pressed now.
    pub can: ButtonCan,
}

/// Whether a button may be pressed now: one that may not stands greyed in its place and says why under the pointer,
/// so a bar of buttons keeps its order whatever is chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ButtonCan {
    /// It may.
    Pressable,
    /// It may not, for the reason said.
    Closed {
        /// Why.
        why: MessageKey,
    },
}

/// What a button does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ButtonDoes {
    /// Runs a command, through the one door of commands.
    Command(CommandId),
    /// Sends an event to its workbench.
    Event(RowCode),
}
