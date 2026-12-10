//! A ROW OF THE TREE CARRIED AND DROPPED.
//!
//! A row is taken by holding the button and moving: a click still selects and a double click still opens, the drag
//! begins only past the toolkit's threshold. While it is carried the row is drawn under the pointer, the row under the
//! pointer shows where it would land - a line between rows at its edges, the row itself lit in its middle - and the
//! list scrolls by itself when the pointer stands at its top or bottom edge, so a target beyond the window is reached.
//! Let go, the drop becomes the one request the operations name for it ([`qymcad_ops::drop_request`]): one step of the
//! history, or nothing when it changes nothing. Esc while carrying gives the carry up, and the person is told.
//!
//! The zone of a drop is by height on the target row: the top quarter before it, the bottom quarter after it, the
//! wide middle into it. The middle is the wide band: it is the gesture made most and the hardest to aim at.

use qymcad_doc::{AnyId, DocView, ItemRef, Name};
use qymcad_notice::Notice;
use qymcad_ops::{DropZone, TreeDrop};
use qymcad_phrase::{Phrase, Tone, key};
use qymcad_select::Selection;

use crate::ask::Ask;

/// The share of a row's height at its top and at its bottom that stands before and after it.
const EDGE_SHARE: f32 = 0.25;
/// How near the top or the bottom of the list the pointer stands for the list to scroll, points: 24, as released.
const SCROLL_EDGE: f32 = 24.0;
/// How far the list scrolls in a frame while the pointer stands at its edge, points.
const SCROLL_STEP: f32 = 8.0;
/// The thickness of the line a drop between rows is shown by, points.
const LINE_WIDTH: f32 = 2.0;

/// A row drawn this frame, where it stands and what it says.
pub(super) struct Laid {
    /// The record of the row.
    pub(super) id: AnyId,
    /// Where it stands.
    pub(super) rect: egui::Rect,
    /// The words of the row.
    pub(super) name: String,
}

/// THE CARRY: the row taken, and where it would land now.
#[derive(Default)]
pub(super) struct Carry {
    taken: Option<AnyId>,
    aim: Option<Aim>,
    dropped: Option<Let>,
}

/// The rows let go on a row, kept until the panel asks for the drop.
struct Let {
    moving: Vec<AnyId>,
    aim: Aim,
}

/// Where a carried row would land.
#[derive(Clone, Copy)]
struct Aim {
    target: AnyId,
    zone: DropZone,
}

/// The zone of a drop at `y` on a row standing in `rect`.
fn zone_at(rect: egui::Rect, y: f32) -> DropZone {
    let share = ((y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
    if share < EDGE_SHARE {
        DropZone::Before
    } else if share > 1.0 - EDGE_SHARE {
        DropZone::After
    } else {
        DropZone::Onto
    }
}

impl Carry {
    /// A row whose drag began is taken; only a component, a node of the timeline and a sketch are carried.
    pub(super) fn started(&mut self, response: &egui::Response, id: AnyId) {
        if response.drag_started() && matches!(id, AnyId::Component(_) | AnyId::Node(_) | AnyId::Sketch(_)) {
            self.taken = Some(id);
            self.aim = None;
        }
    }

    /// THE CARRY FOLLOWED, inside the list: the aim under the pointer drawn, the list scrolled at its edges, the row
    /// drawn under the pointer; let go, the drop is kept for [`Carry::dropped`]; Esc gives it up.
    pub(super) fn follow(&mut self, ui: &mut egui::Ui, laid: &[Laid], selection: &Selection, asks: &mut Vec<Ask>) {
        let Some(taken) = self.taken else { return };
        if ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.taken = None;
            self.aim = None;
            asks.push(Ask::Say(Notice { tone: Tone::Info, phrase: Phrase::new(key!("tree-drag-cancelled")) }));
            return;
        }
        let pointer = ui.ctx().pointer_interact_pos();
        self.aim = pointer.and_then(|at| {
            laid.iter()
                .find(|row| row.rect.y_range().contains(at.y))
                .map(|row| Aim { target: row.id, zone: zone_at(row.rect, at.y) })
        });
        if let Some(aim) = self.aim
            && let Some(row) = laid.iter().find(|row| row.id == aim.target)
        {
            let stroke = egui::Stroke::new(LINE_WIDTH, ui.visuals().selection.stroke.color);
            let brush = ui.painter();
            let _shape = match aim.zone {
                DropZone::Before => brush.line_segment([row.rect.left_top(), row.rect.right_top()], stroke),
                DropZone::After => brush.line_segment([row.rect.left_bottom(), row.rect.right_bottom()], stroke),
                DropZone::Onto => brush.rect_filled(row.rect, 2.0, ui.visuals().selection.bg_fill.gamma_multiply(0.4)),
            };
        }
        if let Some(at) = pointer {
            let list = ui.clip_rect();
            // only over the list itself: a pointer carried out over the view beside it scrolls nothing, as released
            let over = at.x >= list.left() && at.x <= list.right();
            if over && at.y > list.bottom() - SCROLL_EDGE {
                ui.scroll_with_delta(egui::vec2(0.0, -SCROLL_STEP));
                ui.ctx().request_repaint();
            } else if over && at.y < list.top() + SCROLL_EDGE {
                ui.scroll_with_delta(egui::vec2(0.0, SCROLL_STEP));
                ui.ctx().request_repaint();
            }
            if let Some(row) = laid.iter().find(|row| row.id == taken) {
                let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("tree-carried-row"));
                let font = egui::TextStyle::Button.resolve(ui.style());
                let _carried = ui.ctx().layer_painter(layer).text(
                    at + egui::vec2(12.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    &row.name,
                    font,
                    ui.visuals().text_color(),
                );
            }
        }
        if ui.input(|input| input.pointer.any_released()) {
            self.taken = None;
            if let Some(aim) = self.aim.take() {
                let picked = selection.contains(&qymcad_select::Picked::whole(ItemRef::Record(taken)));
                let moving = if picked {
                    selection
                        .items()
                        .iter()
                        .filter_map(|item| if let ItemRef::Record(id) = item.item { Some(id) } else { None })
                        .collect()
                } else {
                    vec![taken]
                };
                self.dropped = Some(Let { moving, aim });
            }
        }
    }

    /// The request of the drop made this frame, once. A subassembly it makes is named as the released window named
    /// every such subassembly ("Subassembly").
    pub(super) fn dropped(&mut self, doc: DocView<'_>, words: &qymcad_words::Words) -> Option<Ask> {
        let Let { moving, aim } = self.dropped.take()?;
        let group_name = Name::Given(words.say_key(key!("tree-group-name")));
        let drop = TreeDrop { moving, target: aim.target, zone: aim.zone, group_name };
        qymcad_ops::drop_request(doc, &drop).map(Ask::Operation)
    }
}
