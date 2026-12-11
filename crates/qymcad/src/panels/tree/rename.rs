//! A ROW OF THE TREE RENAMED IN PLACE: the field stands where the row's name stood, on the record the program names
//! ([`crate::program::Hand::renaming`], set by F2 and by the row's menu through one door).
//!
//! The field opens on the name the row shows. The same record named again (F2 pressed a second time, the menu item
//! used while the field is open) keeps what is typed; another record starts afresh on that record's name. Enter or a
//! click elsewhere writes the name, trimmed, through the document's one edit door as one step - a name left empty or
//! unchanged writes nothing - and Esc gives the rename up.

use qymcad_doc::{AnyId, BodyRef, DocView, ItemRef, Name};

use crate::ask::{Ask, RenameAsk};
use crate::program::{Program, World};

/// WHAT F2 OR THE MENU'S RENAME OPENS THE FIELD ON: the last item selected - a body in its row, a record by the row
/// that stands for it (a datum's row stands for the node that made it); nothing for nothing selected, for a record no
/// row renames, and for the root, which is the document itself, named by the word of the interface.
pub(crate) fn renamed_of(world: &World) -> Option<ItemRef> {
    let read = world.session.read();
    let last = read.selection().items().last().map(|picked| picked.item)?;
    let id = match last {
        ItemRef::Body(body) => return Some(ItemRef::Body(body)),
        // what a workbench lays has no row of the tree to rename
        ItemRef::Laid(_) => return None,
        ItemRef::Record(id) => id,
    };
    let id = if renamable(id) { id } else { row_record(world, id).unwrap_or(id) };
    (renamable(id) && id != AnyId::Component(read.doc().root())).then_some(ItemRef::Record(id))
}

/// The record the row of the tree picking `id` stands for, by the tree's own rows: a datum's row stands for the node
/// that made it. `None` when no row of the context picks it.
fn row_record(world: &World, id: AnyId) -> Option<AnyId> {
    let seen = super::seen::seen_now(world);
    seen.rows
        .iter()
        .find(|row| row.row.shows == qymcad_tree::Shows::Record && row.row.picked.item == ItemRef::Record(id))
        .map(|row| row.row.id)
}

/// Whether a record has a name a row of the tree can be renamed to.
fn renamable(id: AnyId) -> bool {
    matches!(id, AnyId::Component(_) | AnyId::Node(_) | AnyId::Sketch(_))
}

/// The width of the field, points: a name of a part or a node fits, the row stays one line.
const FIELD_WIDTH: f32 = 170.0;

/// What the field is drawn with: the document, and the words it is told by.
pub(super) struct Drawn<'a> {
    /// The document the name is written into.
    pub(super) doc: DocView<'a>,
    /// The words of the field: the command that opens it.
    pub(super) caption: &'a str,
    /// How the window names a record: what the name typed is told apart from the names beside it by.
    pub(super) names: &'a qymcad_ops::ShownName<'a>,
}

/// THE FIELD OF A ROW BEING RENAMED: the record, what is typed, and whether it was given the keyboard yet.
#[derive(Default)]
pub(super) struct RenameField {
    open: Option<Open>,
}

/// A field open on a record or a body.
struct Open {
    id: ItemRef,
    typed: String,
    shown: String,
    focus: Focus,
}

/// Whether the field still has to take the keyboard.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Focus {
    /// It takes it at its first drawing.
    Wanted,
    /// It took it.
    Taken,
}

impl RenameField {
    /// Follow the record the program names: a new one opens the field on its shown name, the same one keeps what is
    /// typed, none closes the field.
    pub(super) fn follow(&mut self, program: &Program) {
        match program.hand.renaming {
            None => self.open = None,
            Some(id) if self.open.as_ref().is_some_and(|open| open.id == id) => {}
            Some(id) => {
                let name = match id {
                    ItemRef::Record(record) => super::seen::record_name(&program.world, record),
                    ItemRef::Body(body) => super::seen::body_name(&program.world, body),
                    // never renamed ([`renamed_of`]): no field opens on it
                    ItemRef::Laid(_) => {
                        self.open = None;
                        return;
                    }
                };
                let shown = program.world.words.name(&name);
                self.open = Some(Open { id, typed: shown.clone(), shown, focus: Focus::Wanted });
            }
        }
    }

    /// Whether the field stands on the row of `id`.
    pub(super) fn stands_on(&self, id: AnyId) -> bool {
        self.open.as_ref().is_some_and(|open| open.id == ItemRef::Record(id))
    }

    /// Whether the field stands on the row of `body`.
    pub(super) fn stands_on_body(&self, body: BodyRef) -> bool {
        self.open.as_ref().is_some_and(|open| open.id == ItemRef::Body(body))
    }

    /// THE FIELD, drawn in the row; what it ends with is asked.
    pub(super) fn draw(&mut self, ui: &mut egui::Ui, view: &Drawn<'_>, asks: &mut Vec<Ask>) {
        let Some(open) = self.open.as_mut() else { return };
        let response = ui.add(
            egui::TextEdit::singleline(&mut open.typed)
                .id(egui::Id::new("tree-rename-field"))
                .desired_width(FIELD_WIDTH),
        );
        // The field is told by the words of the command that opened it, so it is found as what it is.
        response.widget_info(|| {
            let mut info = egui::WidgetInfo::text_edit(true, open.typed.as_str(), open.typed.as_str(), "");
            info.label = Some(view.caption.to_owned());
            info
        });
        let doc = view.doc;
        if open.focus == Focus::Wanted {
            response.request_focus();
            open.focus = Focus::Taken;
            return;
        }
        if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            asks.push(Ask::Rename(RenameAsk::End));
            return;
        }
        if response.lost_focus() {
            asks.extend(
                typed_rename(
                    doc,
                    &Typed {
                        item: open.id,
                        name: qymcad_ui::TypedName { text: &open.typed, shown: &open.shown },
                        names: view.names,
                    },
                )
                .map(Ask::Operation),
            );
            asks.push(Ask::Rename(RenameAsk::End));
        }
    }
}

/// A name typed for a record or a body, in place of the name it showed.
pub(crate) struct Typed<'a> {
    /// What is named.
    pub(crate) item: ItemRef,
    /// What was typed, and the name shown before.
    pub(crate) name: qymcad_ui::TypedName<'a>,
    /// How the window names a record: what the name typed is told apart from the names beside it by.
    pub(crate) names: &'a qymcad_ops::ShownName<'a>,
}

/// THE RENAME A NAME TYPED ASKS, in a row of the tree or the field of a card: none when it is empty or the name shown,
/// else the one rename of what is named ([`qymcad_ops::rename_item_request`]).
pub(crate) fn typed_rename(doc: DocView<'_>, typed: &Typed<'_>) -> Option<qymcad_ops::OpRequest> {
    let name = typed.name.given()?;
    qymcad_ops::rename_item_request(doc, typed.item, Name::Given(name), typed.names)
}
