//! THE VIEW UNDER THE PANELS: the middle place drawn over the whole window but the menu and the strips that never
//! stand over it (the line of messages), before the other strips are drawn over it. A strip seen through shows the
//! model under it, and what stands in a corner of the view stands in the part no strip covers.

use egui::{Id, Rect, Ui, UiBuilder};
use egui_phosphor::regular as ph;
use qymcad_settings::PanelKey;

use crate::ask::{ShellAsk, ShellRequest};
use crate::draw::{Drawer, DrawnOver, LaidOver, Placed};
use crate::layout::{LayoutMode, ShellChange};
use crate::place::{Edge, Hiding, Seen, Slot};

/// The side of the square a panel folds into, and of the button in its corner that folds it, points.
const FOLDED: f32 = 28.0;
/// The side of the button that folds a panel, points.
const FOLDER: f32 = 16.0;
/// The gap between the squares of panels folded at one edge, and between them and the edge, points.
const FOLD_GAP: f32 = 4.0;

impl<A: ShellAsk> Drawer<'_, A> {
    /// THE VIEW, under every strip still to be drawn: its room is what the menu and the pinned strips left, its clear
    /// part what the strips of the last frame left uncovered. While the layout is edited by hand the middle is drawn
    /// alone, as the dock wants it.
    pub(crate) fn under(&mut self, ui: &mut Ui) {
        if self.layout.mode() == LayoutMode::Editing {
            return;
        }
        let Some(key) = self.layout.keys_in(Slot::Centre).into_iter().find(|key| self.live(key)) else { return };
        let room = ui.available_rect_before_wrap();
        let clear = self.record.clear_of_overs(room);
        let mut child = ui.new_child(UiBuilder::new().max_rect(room));
        child.set_clip_rect(room);
        self.fill(&key, &mut child, Placed::Centre { clear });
        self.record.note(&key, room);
        self.record.under = Some(room);
    }

    /// Whether a panel folds: it names an icon to fold into and may be hidden.
    fn folds(&self, key: &PanelKey) -> bool {
        self.layout.registered(key).is_some_and(|place| place.icon.is_some() && place.hiding() == Hiding::Allowed)
    }

    /// THE BUTTON THAT FOLDS each panel drawn over the view this frame, in its lower corner on the side of the view, where
    /// a panel holds nothing (the end of a bar, under a tree): pressed, the panel folds into a square at its edge.
    pub(crate) fn fold_buttons(&mut self, ui: &Ui) {
        for DrawnOver { key, edge } in std::mem::take(&mut self.record.drawn_over) {
            let Some(rect) = self.record.laid(&key).filter(|_| self.folds(&key)) else { continue };
            let inset = FOLDER + FOLD_GAP;
            let at = match edge {
                Edge::Left | Edge::Top | Edge::Bottom => rect.right_bottom() - egui::vec2(inset, inset),
                Edge::Right => rect.left_bottom() + egui::vec2(FOLD_GAP, -inset),
            };
            let pressed = egui::Area::new(Id::new("shell-fold").with(&key))
                .order(egui::Order::Middle)
                .fixed_pos(at)
                .constrain(false)
                .show(ui.ctx(), |ui| {
                    let button = egui::Button::new(egui::RichText::new(ph::ARROWS_IN_SIMPLE).size(FOLDER * 0.7))
                        .min_size(egui::vec2(FOLDER, FOLDER))
                        .frame(false);
                    ui.add(button).on_hover_text((self.titles)(&key)).clicked()
                })
                .inner;
            if pressed {
                let change = ShellChange::Seen { key: key.clone(), seen: Seen::Folded };
                self.asks.push(A::from(ShellRequest::Layout(change)));
            }
        }
    }

    /// THE PANELS FOLDED, each a square with its icon at its edge of the view, one after another from the corner where
    /// the edge begins: pressed, the panel is shown again where it stood. The squares cover the view as the strips do.
    pub(crate) fn folded(&mut self, view: Rect, ui: &Ui) {
        // from the corners the strips of this frame leave clear, not under a bar at the top
        let view = self.record.clear_of_strips(view);
        for edge in Edge::ALL {
            let mut along = FOLD_GAP;
            let mut covered = Rect::NOTHING;
            for key in self.layout.strips(edge).into_iter().flat_map(|strip| strip.keys().cloned().collect::<Vec<_>>())
            {
                let folded = self.layout.place_of(&key).is_some_and(|place| place.seen == Seen::Folded);
                let Some(icon) = self.layout.registered(&key).and_then(|place| place.icon) else { continue };
                if !folded || !self.live(&key) {
                    continue;
                }
                let at = match edge {
                    Edge::Left => view.left_top() + egui::vec2(FOLD_GAP, along),
                    Edge::Right => view.right_top() + egui::vec2(-FOLDED - FOLD_GAP, along),
                    Edge::Top => view.left_top() + egui::vec2(along, FOLD_GAP),
                    Edge::Bottom => view.left_bottom() + egui::vec2(along, -FOLDED - FOLD_GAP),
                };
                along += FOLDED + FOLD_GAP;
                let shown = egui::Area::new(Id::new("shell-folded").with(&key))
                    .order(egui::Order::Middle)
                    .fixed_pos(at)
                    .constrain(false)
                    .show(ui.ctx(), |ui| {
                        let button = egui::Button::new(egui::RichText::new(icon).size(FOLDED * 0.6))
                            .min_size(egui::vec2(FOLDED, FOLDED));
                        ui.add(button).on_hover_text((self.titles)(&key)).clicked()
                    });
                covered = covered.union(shown.response.rect);
                if shown.inner {
                    let change = ShellChange::Seen { key: key.clone(), seen: Seen::Shown };
                    self.asks.push(A::from(ShellRequest::Layout(change)));
                }
            }
            if covered.is_positive() {
                self.record.strip_overs.push(LaidOver { edge, rect: covered });
            }
        }
    }
}
