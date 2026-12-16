//! THE CARRY OF A ROW OF A LIST: one door for every list whose rows are moved by dragging.
//!
//! A row is taken by holding the button and moving: a click still picks and a double click still opens, the carry
//! begins only past the toolkit's threshold. While it is carried its words follow the pointer, the row under the
//! pointer shows where it would land - a line between rows at its edges, the row itself lit in its middle where the
//! list takes a drop into a row - and the list scrolls by itself when the pointer stands at its top or bottom edge,
//! so a target beyond the window is reached. Let go, the carry answers the drop once; Esc gives it up, and a caller
//! with a voice says so. A carry whose list was not drawn when the button was let go (the window closed under it)
//! ends by itself. What the drop means (a request of the operations, a new order of a list) is the caller's.
//!
//! The zone of a drop is by height on the target row: the top quarter before it, the bottom quarter after it, the
//! wide middle into it. The middle is the wide band: it is the gesture made most and the hardest to aim at. A list
//! that takes no drop into a row splits the row in halves.

use qymcad_ops::DropZone;

/// The share of a row's height at its top and at its bottom that stands before and after it.
const EDGE_SHARE: f32 = 0.25;
/// How near the top or the bottom of the list the pointer stands for the list to scroll, points: a row and a half of
/// the 16-point rows of the lists.
const SCROLL_EDGE: f32 = 24.0;
/// How far the list scrolls in a frame while the pointer stands at its edge, points.
const SCROLL_STEP: f32 = 8.0;
/// The thickness of the line a drop between rows is shown by, points.
const LINE_WIDTH: f32 = 2.0;
/// How far right of the pointer the words of the carried row are drawn, points: clear of the cursor.
const WORDS_OFFSET: f32 = 12.0;
/// The rounding of the corners of a row lit as the aim, points.
const LIT_ROUNDING: f32 = 2.0;
/// How strongly the selection colour lights a row aimed into: under half, so its words stay read.
const LIT_STRENGTH: f32 = 0.4;

/// Where a list takes a carried row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drops {
    /// Between rows only: a new order (the buttons of a bar, the operations of a plan).
    Between,
    /// Between rows and into a row (the tree: a part into an assembly).
    BetweenAndInto,
    /// Nowhere in the list: a row is carried out of it ([`CarryNews::LetGoOutside`]).
    Outside,
}

/// A row drawn this frame: its key, where it stands.
#[derive(Clone, Debug)]
pub struct LaidRow<K> {
    /// The row.
    pub key: K,
    /// Where it stands.
    pub rect: egui::Rect,
}

/// Where a carried row would land: on the row `target`, in the zone `zone` of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aim<K> {
    /// The row aimed at.
    pub target: K,
    /// The zone of it.
    pub zone: DropZone,
}

/// A row let go: the row taken and where it landed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Landed<K> {
    /// The row taken.
    pub taken: K,
    /// Where it landed.
    pub aim: Aim<K>,
}

/// A row let go beside its list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LetGo<K> {
    /// The row taken.
    pub taken: K,
    /// Where the pointer let it go.
    pub at: egui::Pos2,
}

/// What the carry answered in a frame.
#[derive(Clone, Debug, PartialEq)]
pub enum CarryNews<K> {
    /// Nothing happened, or the carry goes on.
    Nothing,
    /// The row was let go on a row.
    Landed(Landed<K>),
    /// The row was let go beside the list.
    LetGoOutside(LetGo<K>),
    /// Esc gave the carry up: a caller with a voice says so in its own words.
    GivenUp,
}

/// THE CARRY, kept by the caller between frames.
#[derive(Clone, Debug, PartialEq)]
pub struct RowCarry<K> {
    taken: Option<K>,
    words: String,
    aim: Option<Aim<K>>,
}

impl<K: Clone + PartialEq> Default for RowCarry<K> {
    fn default() -> Self {
        RowCarry { taken: None, words: String::new(), aim: None }
    }
}

impl<K: Clone + PartialEq> RowCarry<K> {
    /// The row `key` whose response began a drag this frame is taken; `words` follow the pointer while it is carried
    /// (kept, so a row scrolled out of sight is still named).
    pub fn take(&mut self, response: &egui::Response, key: K, words: &str) {
        if response.drag_started() {
            self.taken = Some(key);
            words.clone_into(&mut self.words);
            self.aim = None;
        }
    }

    /// THE CARRY FOLLOWED over the rows laid this frame, called after they are drawn, inside the list's scrolled area:
    /// the aim under the pointer drawn, the list scrolled at its edges, the words under the pointer. Let go on a row,
    /// [`CarryNews::Landed`]; let go elsewhere, the carry ends with nothing; Esc, [`CarryNews::GivenUp`].
    pub fn follow(&mut self, ui: &mut egui::Ui, laid: &[LaidRow<K>], drops: Drops) -> CarryNews<K> {
        let Some(taken) = self.taken.clone() else { return CarryNews::Nothing };
        if ui.input(|input| !input.pointer.any_down() && !input.pointer.any_released()) {
            // let go in a frame this list was not drawn in: nothing is carried any more
            self.taken = None;
            self.aim = None;
            return CarryNews::Nothing;
        }
        if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.taken = None;
            self.aim = None;
            return CarryNews::GivenUp;
        }
        let pointer = ui.ctx().pointer_interact_pos();
        let list = ui.clip_rect();
        // only over the list itself: a row is not aimed at from beside it
        self.aim = pointer.filter(|at| list.x_range().contains(at.x)).and_then(|at| {
            let row = laid.iter().find(|row| row.rect.y_range().contains(at.y))?;
            Some(Aim { target: row.key.clone(), zone: zone_at(row.rect, at.y, drops)? })
        });
        if let Some(aim) = &self.aim
            && let Some(row) = laid.iter().find(|row| row.key == aim.target)
        {
            draw_aim(ui, row.rect, aim.zone);
        }
        if let Some(at) = pointer {
            scroll_at_edges(ui, at);
            let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("carried-row"));
            let font = egui::TextStyle::Button.resolve(ui.style());
            let _carried = ui.ctx().layer_painter(layer).text(
                at + egui::vec2(WORDS_OFFSET, 0.0),
                egui::Align2::LEFT_CENTER,
                &self.words,
                font,
                ui.visuals().text_color(),
            );
        }
        if ui.input(|input| input.pointer.any_released()) {
            self.taken = None;
            return self.let_go(taken, pointer.filter(|at| !list.contains(*at)));
        }
        CarryNews::Nothing
    }

    /// The row `taken` let go: on the row aimed at, else at `outside`, the pointer where it stands beside the list.
    fn let_go(&mut self, taken: K, outside: Option<egui::Pos2>) -> CarryNews<K> {
        match (self.aim.take(), outside) {
            (Some(aim), _) => CarryNews::Landed(Landed { taken, aim }),
            (None, Some(at)) => CarryNews::LetGoOutside(LetGo { taken, at }),
            (None, None) => CarryNews::Nothing,
        }
    }
}

/// The aim drawn on the row standing in `rect`: a line at its top or bottom, the row lit in its middle.
fn draw_aim(ui: &egui::Ui, rect: egui::Rect, zone: DropZone) {
    let stroke = egui::Stroke::new(LINE_WIDTH, ui.visuals().selection.stroke.color);
    let brush = ui.painter();
    let _shape = match zone {
        DropZone::Before => brush.line_segment([rect.left_top(), rect.right_top()], stroke),
        DropZone::After => brush.line_segment([rect.left_bottom(), rect.right_bottom()], stroke),
        DropZone::Onto => {
            brush.rect_filled(rect, LIT_ROUNDING, ui.visuals().selection.bg_fill.gamma_multiply(LIT_STRENGTH))
        }
    };
}

/// The list scrolled while the pointer at `at` stands at its top or bottom edge, only over the list itself: a
/// pointer carried out over the view beside it scrolls nothing.
fn scroll_at_edges(ui: &egui::Ui, at: egui::Pos2) {
    let list = ui.clip_rect();
    let over = at.x >= list.left() && at.x <= list.right();
    if over && at.y > list.bottom() - SCROLL_EDGE {
        ui.scroll_with_delta(egui::vec2(0.0, -SCROLL_STEP));
        ui.ctx().request_repaint();
    } else if over && at.y < list.top() + SCROLL_EDGE {
        ui.scroll_with_delta(egui::vec2(0.0, SCROLL_STEP));
        ui.ctx().request_repaint();
    }
}

/// The zone of a drop at `y` on a row standing in `rect`, as the list takes drops; none where it takes none.
#[must_use]
pub fn zone_at(rect: egui::Rect, y: f32, drops: Drops) -> Option<DropZone> {
    let share = ((y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
    match drops {
        Drops::Between if share < 0.5 => Some(DropZone::Before),
        Drops::Between => Some(DropZone::After),
        Drops::BetweenAndInto if share < EDGE_SHARE => Some(DropZone::Before),
        Drops::BetweenAndInto if share > 1.0 - EDGE_SHARE => Some(DropZone::After),
        Drops::BetweenAndInto => Some(DropZone::Onto),
        Drops::Outside => None,
    }
}
