//! The menu of the view a workbench lays out over what is selected ([`crate::Workbench::view_menu`]): its items in
//! order, each live or greyed by what is selected, the submenus, the lines across, and what choosing each does - a
//! command of the registry or a general action of the window, run as their keys run them, or the workbench's own
//! asks. The one job owned here: the program draws the menu a workbench declares and knows none of its items by name.

use qymcad_phrase::Phrase;
use qymcad_settings::hotkeys::ActionId;

use crate::{BenchAsk, CommandId};

/// The menu the right button opens over the view, as a workbench lays it out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewMenu {
    /// The items, top to bottom.
    pub items: Vec<MenuItem>,
}

/// One item of a menu of the view.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuItem {
    /// An item chosen by a click.
    Entry(MenuEntry),
    /// An item that opens a list of its own.
    Sub(SubMenu),
    /// A line across, between the parts of the menu.
    Line,
}

/// An item chosen by a click: its words, the line its tip shows, whether it can be chosen now, what it does.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuEntry {
    /// Its words.
    pub words: Phrase,
    /// The words its tip shows; none for an item whose words say it all.
    pub tip: Option<Phrase>,
    /// Whether it can be chosen now.
    pub live: Live,
    /// What choosing it does.
    pub does: MenuDoes,
}

/// Whether an item of a menu can be chosen now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Live {
    /// It can.
    Yes,
    /// It stands greyed: what is selected gives it nothing to work on.
    Greyed,
}

/// An item that opens a list of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct SubMenu {
    /// Its words.
    pub words: Phrase,
    /// The items of its list, top to bottom.
    pub items: Vec<MenuItem>,
}

/// What choosing an item of a menu of the view does.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuDoes {
    /// A command of the registry, run as its button runs it.
    Command(CommandId),
    /// A general action of the window (delete, select all), run as its key runs it.
    General(ActionId),
    /// The workbench's own asks, in order.
    Asks(Vec<BenchAsk>),
}
