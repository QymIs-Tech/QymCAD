//! THE ROWS THE PARTS OF THE WINDOW OF THE LIBRARIES SHARE: an item of a list, a list under its title, a button with
//! its words. The one job owned here: these rows made one way for every part.

use qymcad_phrase::{Key, Phrase};
use qymcad_tool::kit::builtin;
use qymcad_tool::{
    ButtonDoes, ButtonRow, ButtonsRow, Fold, GroupRow, ItemDelete, ItemExtras, ItemLit, ListCarry, ListItem, ListRow,
    RowCode, UiRow,
};

/// Lit when `one` is the one chosen.
pub(crate) fn lit_for<T: PartialEq>(one: &T, chosen: Option<&T>) -> ItemLit {
    if chosen == Some(one) { ItemLit::Lit } else { ItemLit::Plain }
}

/// An item of a list: picked, with no icon and no button.
pub(crate) fn plain(id: RowCode, text: Phrase) -> ListItem {
    ListItem {
        id,
        text,
        icon: None,
        about: None,
        delete: ItemDelete::Kept,
        lit: ItemLit::Plain,
        extras: ItemExtras::default(),
    }
}

/// A list of `items`, not searched and not carried.
pub(crate) fn list_of(id: &RowCode, items: Vec<ListItem>) -> ListRow {
    ListRow { id: id.clone(), items, picks: Vec::new(), carry: ListCarry::Fixed, search: None, heads: None }
}

/// A list under its title, folded by it.
pub(crate) fn group(title: Key, list: ListRow) -> UiRow {
    UiRow::Group(GroupRow {
        id: list.id.clone(),
        title: Phrase::new(title),
        fold: Fold::Open,
        rows: vec![UiRow::List(list)],
    })
}

/// What a button says and tells under the pointer.
pub(crate) struct Face {
    /// Its word.
    pub(crate) word: Key,
    /// What it tells.
    pub(crate) hint: Key,
}

/// A button that sends the event `code` to the workbench.
pub(crate) fn button(code: &RowCode, face: &Face) -> ButtonRow {
    ButtonRow {
        word: builtin(face.word),
        icon: None,
        does: ButtonDoes::Event(code.clone()),
        hint: Some(builtin(face.hint)),
        can: qymcad_tool::ButtonCan::Pressable,
    }
}

/// Buttons on one line.
pub(crate) fn buttons(buttons: Vec<ButtonRow>) -> UiRow {
    UiRow::Buttons(ButtonsRow { buttons })
}
