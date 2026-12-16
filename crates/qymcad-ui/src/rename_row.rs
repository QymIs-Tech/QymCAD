//! THE NAME OF A ROW TYPED OVER IN PLACE: the field that stands where the name stood, in a row of the tree of the
//! document and in an item of a declared list alike. The one job owned here: what is typed, the keyboard taken once as
//! the field opens, and how the rename ends - Enter or a click elsewhere gives the name, Esc gives it up.

use egui::{Id, Key, TextEdit, Ui, WidgetInfo};

use crate::declared::TypedName;
use crate::field::Focus;

/// A name being typed over.
#[derive(Clone, Debug, PartialEq)]
pub struct RowRename {
    typed: String,
    shown: String,
    focus: Focus,
}

/// What the field of a name is laid with.
#[derive(Clone, Copy, Debug)]
pub struct RenameLook<'a> {
    /// What names the field among the widgets.
    pub id: Id,
    /// The words of the field: those of the command that opens it, so it is found as what it is.
    pub caption: &'a str,
    /// Its width, points.
    pub width: f32,
}

/// What a frame of the field answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RenameNews {
    /// It stands on.
    Typing,
    /// It is given up, or closed on a name left empty or as it was.
    Left,
    /// It is closed on this name ([`TypedName::given`]).
    Given(String),
}

impl RowRename {
    /// The field opened on the name `shown`.
    #[must_use]
    pub fn open(shown: String) -> RowRename {
        RowRename { typed: shown.clone(), shown, focus: Focus::Takes }
    }

    /// The field, drawn.
    pub fn draw(&mut self, ui: &mut Ui, look: &RenameLook<'_>) -> RenameNews {
        let response = ui.add(TextEdit::singleline(&mut self.typed).id(look.id).desired_width(look.width));
        response.widget_info(|| {
            let mut info = WidgetInfo::text_edit(true, self.typed.as_str(), self.typed.as_str(), "");
            info.label = Some(look.caption.to_owned());
            info
        });
        if self.focus == Focus::Takes {
            response.request_focus();
            self.focus = Focus::Waits;
            return RenameNews::Typing;
        }
        if ui.input(|input| input.key_pressed(Key::Escape)) {
            return RenameNews::Left;
        }
        if !response.lost_focus() {
            return RenameNews::Typing;
        }
        TypedName { text: &self.typed, shown: &self.shown }.given().map_or(RenameNews::Left, RenameNews::Given)
    }
}
