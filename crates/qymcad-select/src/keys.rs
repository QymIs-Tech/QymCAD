//! The one table from held modifier keys to a change of the selection, per kind of place.
//!
//! Four conventions used to live side by side: the tree took Shift for a range and Ctrl for a toggle, the 3D view
//! took Shift for adding, the sheet of a sketch took Shift for adding or taking away, a list of joints took either key
//! for adding. Here they are rows of one declared table,
//! [`SELECTION_KEYS`], and [`selection_op`] reads it; a place cannot pick its own rule.

use crate::SelectionOp;

/// The kind of place a click selects in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlaceKind {
    /// The tree of the document, or a list of an add-on whose items stand for its records: rows in an order, so a range
    /// has a meaning.
    Tree,
    /// The 3D view: no order between the things shown.
    Viewport,
    /// The sheet of the sketch open: no order either, and a thing selected clicked again with Shift leaves the
    /// selection.
    Sheet,
    /// A flat list of a panel (joints, mates): rows, but a run of them is not asked for.
    List,
}

impl PlaceKind {
    /// Every kind of place, for the tables that must cover them all.
    pub const ALL: [PlaceKind; 4] = [PlaceKind::Tree, PlaceKind::Viewport, PlaceKind::Sheet, PlaceKind::List];
}

/// Whether Shift is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shift {
    /// Not held.
    Up,
    /// Held.
    Held,
}

/// Whether the command key is held: Ctrl on Linux and Windows, Cmd on a Mac. The window maps its own key to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Command {
    /// Not held.
    Up,
    /// Held.
    Held,
}

/// The modifier keys held during a click, as far as the selection reads them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Modifiers {
    /// Shift.
    pub shift: Shift,
    /// Ctrl or Cmd.
    pub command: Command,
}

impl Modifiers {
    /// WHETHER SHIFT IS HELD SO A CLICK ADDS: to a set, or takes out of it; a click without it replaces the set. The
    /// one reading of "Shift adds" for every tool.
    #[must_use]
    pub fn adds(self) -> bool {
        self.shift == Shift::Held
    }

    /// No key held.
    pub const NONE: Modifiers = Modifiers { shift: Shift::Up, command: Command::Up };
    /// Shift alone.
    pub const SHIFT: Modifiers = Modifiers { shift: Shift::Held, command: Command::Up };
    /// The command key alone.
    pub const COMMAND: Modifiers = Modifiers { shift: Shift::Up, command: Command::Held };
    /// Both.
    pub const BOTH: Modifiers = Modifiers { shift: Shift::Held, command: Command::Held };
    /// Every combination, for the tables that must cover them all.
    pub const ALL: [Modifiers; 4] = [Modifiers::NONE, Modifiers::SHIFT, Modifiers::COMMAND, Modifiers::BOTH];
}

/// One row of [`SELECTION_KEYS`]: a click in `place` with `keys` held does `op`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeyRow {
    /// The kind of place.
    pub place: PlaceKind,
    /// The keys held.
    pub keys: Modifiers,
    /// What the click does to the selection.
    pub op: SelectionOp,
}

const fn key_row(place: PlaceKind, keys: Modifiers, op: SelectionOp) -> KeyRow {
    KeyRow { place, keys, op }
}

/// The table: every kind of place with every combination of keys, once.
///
/// - Tree: a plain click picks the row alone, Shift takes the run of rows from the anchor, the command key adds or
///   takes away one row. Shift wins when both are held, as it did in the tree.
/// - Viewport: Shift adds, the command key adds or takes away; with both held the click adds.
/// - Sheet: Shift adds or takes away; the command key alone is a plain click, as the released sketch read Shift alone.
/// - List: either key adds; a list has no toggle and no run.
pub const SELECTION_KEYS: [KeyRow; 16] = [
    key_row(PlaceKind::Tree, Modifiers::NONE, SelectionOp::Replace),
    key_row(PlaceKind::Tree, Modifiers::SHIFT, SelectionOp::Range),
    key_row(PlaceKind::Tree, Modifiers::COMMAND, SelectionOp::Toggle),
    key_row(PlaceKind::Tree, Modifiers::BOTH, SelectionOp::Range),
    key_row(PlaceKind::Viewport, Modifiers::NONE, SelectionOp::Replace),
    key_row(PlaceKind::Viewport, Modifiers::SHIFT, SelectionOp::Add),
    key_row(PlaceKind::Viewport, Modifiers::COMMAND, SelectionOp::Toggle),
    key_row(PlaceKind::Viewport, Modifiers::BOTH, SelectionOp::Add),
    key_row(PlaceKind::Sheet, Modifiers::NONE, SelectionOp::Replace),
    key_row(PlaceKind::Sheet, Modifiers::SHIFT, SelectionOp::Toggle),
    key_row(PlaceKind::Sheet, Modifiers::COMMAND, SelectionOp::Replace),
    key_row(PlaceKind::Sheet, Modifiers::BOTH, SelectionOp::Toggle),
    key_row(PlaceKind::List, Modifiers::NONE, SelectionOp::Replace),
    key_row(PlaceKind::List, Modifiers::SHIFT, SelectionOp::Add),
    key_row(PlaceKind::List, Modifiers::COMMAND, SelectionOp::Add),
    key_row(PlaceKind::List, Modifiers::BOTH, SelectionOp::Add),
];

/// What a click in `place` with `keys` held does to the selection, read from [`SELECTION_KEYS`]. A click on nothing
/// is a [`SelectionOp::Replace`] with no items, which empties the selection the same way [`SelectionOp::Clear`] does.
#[must_use]
pub fn selection_op(place: PlaceKind, keys: Modifiers) -> SelectionOp {
    SELECTION_KEYS.iter().find(|row| row.place == place && row.keys == keys).map_or(SelectionOp::Replace, |row| row.op)
}
