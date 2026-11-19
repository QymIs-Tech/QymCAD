//! THE LINE OF MESSAGES: its badges first, at the right end, then the message in what is left, cut short with an
//! ellipsis when it does not fit.
//!
//! Reported behaviour: a long message pushed the fault badges and the readout off the end of the line, so the badge
//! that opens the faults was unreachable exactly when there was most to read. Here the badges take their room before
//! the message is laid, and the message can only be elided, never push.

use egui::{Align, Layout, Rect, Response, Ui, WidgetText};

/// WHAT THE LINE LAID: the message (clickable, to open what it is about), the room the badges took, and what the
/// badges returned.
pub struct StatusLine<R> {
    /// The message, as laid; hover shows the whole text when it was cut short.
    pub message: Response,
    /// The room the badges took, at the right end of the line.
    pub badges: Rect,
    /// What the badges returned.
    pub inner: R,
}

/// LAY THE LINE OF MESSAGES into `ui`, one row as wide as the container: `badges` laid first from the right end
/// leftward (the first added stands rightmost), then `message` in the room left of them, elided to fit.
pub fn status_line<R>(ui: &mut Ui, message: WidgetText, badges: impl FnOnce(&mut Ui) -> R) -> StatusLine<R> {
    status_line_beside(ui, LineWords { message, beside: None }, badges)
}

/// THE WORDS OF THE LINE: the message, and what stands right after it behind a separator (the freedom of the sketch
/// open), never elided.
pub struct LineWords {
    /// What was said, elided when the room is short.
    pub message: WidgetText,
    /// What follows it.
    pub beside: Option<WidgetText>,
}

/// LAY THE LINE OF MESSAGES as [`status_line`] does, with the words `beside` the message standing right after it
/// behind a separator: the message takes the room the badges and they leave.
pub fn status_line_beside<R>(ui: &mut Ui, words: LineWords, badges: impl FnOnce(&mut Ui) -> R) -> StatusLine<R> {
    let row = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
        let laid = ui.scope(badges);
        // the toolkit shows the whole text on hover when it elided it
        let said = ui
            .with_layout(Layout::left_to_right(Align::Center), |ui| {
                let beside = words.beside.map(|text| {
                    text.into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body)
                });
                // the separator takes its own width and an item spacing on each side, after the gap of a slot
                let room = beside.as_ref().map_or(0.0, |galley| {
                    galley.size().x + ui.spacing().item_spacing.x * 4.0 + ui.spacing().interact_size.y
                });
                let message = egui::vec2((ui.available_width() - room).max(0.0), row.y);
                let said = ui
                    .allocate_ui_with_layout(message, Layout::left_to_right(Align::Center), |ui| {
                        ui.add(egui::Label::new(words.message).truncate().sense(egui::Sense::click()))
                    })
                    .inner;
                if let Some(galley) = beside {
                    // the words beside stand 30 points after the message, as the released line put them (measured on
                    // the released window: the message 8.0 - 126.2, the freedom from 156.2): one item spacing of an
                    // empty slot of its own between the message and the separator, which the toolkit spaced like any
                    // item; without it they stood 22 points after
                    ui.add_space(ui.spacing().item_spacing.x);
                    ui.separator();
                    ui.label(galley);
                }
                said
            })
            .inner;
        StatusLine { message: said, badges: laid.response.rect, inner: laid.inner }
    })
    .inner
}
