//! THE STRIP OF TABS of a window that shows one part at a time: each tab a box rounded at its top, the one shown
//! filled as the body of the window and open into it, the others sunk behind a line along the foot of the strip. The
//! one job owned here: drawing the strip and telling which tab was clicked.

use egui::{CornerRadius, Rect, RichText, Sense, Stroke, StrokeKind, Ui, WidgetInfo, WidgetText, WidgetType, vec2};

/// How far the words of a tab stand in from its sides and from its top and foot, points.
const PADDING: egui::Vec2 = vec2(12.0, 5.0);
/// How round the top corners of a tab are, points.
const ROUND: u8 = 4;
/// The gap between two tabs, points: their edges told apart, the strip still read as one.
const GAP: f32 = 2.0;

/// A tab of the strip: its words and whether it is the one shown.
pub(crate) struct Tab<'a> {
    /// The words on it.
    pub(crate) words: &'a str,
    /// Whether its part is the one shown.
    pub(crate) shown: Shown,
}

/// Whether a tab's part is the one shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shown {
    /// It is: the tab stands open into the body.
    Yes,
    /// Another is.
    No,
}

/// THE STRIP OF `tabs` drawn on its own line; the place among them of the tab clicked when it is not the one shown.
pub(crate) fn tab_strip(ui: &mut Ui, tabs: &[Tab<'_>]) -> Option<usize> {
    let visuals = ui.visuals().clone();
    let edge = visuals.widgets.noninteractive.bg_stroke;
    let mut clicked = None;
    let mut open = None;
    let row = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        for (place, tab) in tabs.iter().enumerate() {
            let here = tab.shown == Shown::Yes;
            let text =
                WidgetText::from(if here { RichText::new(tab.words).strong() } else { RichText::new(tab.words) });
            let galley = text.into_galley(ui, None, f32::INFINITY, egui::TextStyle::Button);
            let size = galley.size() + PADDING * 2.0;
            let (rect, response) = ui.allocate_exact_size(size, Sense::click());
            response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, here, tab.words));
            let fill = if here {
                visuals.panel_fill
            } else if response.hovered() {
                visuals.widgets.hovered.weak_bg_fill
            } else {
                visuals.faint_bg_color
            };
            let round = CornerRadius { nw: ROUND, ne: ROUND, sw: 0, se: 0 };
            ui.painter().rect_filled(rect, round, fill);
            ui.painter().rect_stroke(rect, round, edge, StrokeKind::Inside);
            let ink = if here { visuals.strong_text_color() } else { visuals.weak_text_color() };
            ui.painter().galley(rect.min + PADDING, galley, ink);
            if here {
                open = Some(rect);
            }
            if response.clicked() && !here {
                clicked = Some(place);
            }
        }
    });
    foot_line(ui, &FootLine { strip: row.response.rect, open, stroke: edge });
    clicked
}

/// The line along the foot of a strip, broken under the tab shown.
struct FootLine {
    /// Where the strip stands.
    strip: Rect,
    /// Where the tab shown stands, the line broken under it.
    open: Option<Rect>,
    /// How the line is drawn.
    stroke: Stroke,
}

/// The line `foot` drawn across the whole width the strip stands in.
fn foot_line(ui: &Ui, foot: &FootLine) {
    let y = foot.strip.max.y;
    let from = ui.max_rect().min.x;
    let to = ui.max_rect().max.x;
    let painter = ui.painter();
    match foot.open {
        Some(open) => {
            painter.hline(from..=open.min.x, y, foot.stroke);
            painter.hline(open.max.x..=to, y, foot.stroke);
        }
        None => {
            painter.hline(from..=to, y, foot.stroke);
        }
    }
}
