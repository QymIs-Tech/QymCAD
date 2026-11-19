//! The words of a notice on screen: its icon and words in the look of its tone ([`say`]), or the mark of its tone
//! alone where the words do not fit ([`tone_mark`]). The look comes from [`crate::look_of`]; no caller chooses it.
//! Information and a step done carry no icon and keep the colour of the place they are put in.

use egui::text::{LayoutJob, TextFormat};
use egui::{FontId, Response, TextStyle, Ui};
use egui_phosphor::regular as ph;
use qymcad_notice::Notice;
use qymcad_scheme::Palette;
use qymcad_words::Words;

use crate::look::{look_of, tone_colour_in};

/// How much room the words of a notice take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeSize {
    /// A line of its own in body text: the status line, a dialog.
    Line,
    /// Small text under a field or in a panel.
    Small,
}

/// The gap between the icon of a tone and the words after it, in points: the width of a space of body text, so the
/// icon reads as the first word of the line.
const ICON_GAP: f32 = 4.0;

/// Says a notice: the icon of its tone, then its words in the person's language, both in the colour of its tone (a
/// tone with no icon says its words alone, in the colour of the place). The words wrap to the width at hand. The
/// response carries the hover a caller adds.
pub fn say(ui: &mut Ui, notice: &Notice, size: NoticeSize, palette: &Palette, words: &Words) -> Response {
    let job = notice_job(ui, notice, size, palette, words);
    ui.add(egui::Label::new(job).wrap())
}

/// The narrowest room the words under a row are wrapped in: a few words a line, where the row leaves less.
const MIN_ROOM: f32 = 120.0;

/// Says a notice from where the cursor stands, past the room of the cell it stands in and wrapped within `room` points:
/// the words are painted over what follows, so the narrow column of a grid keeps its width (the line under a row of a
/// box at the geometry, as the released box said why a value was refused), and they keep within the box. Reported
/// behaviour: the refusal of a field ran past the right edge of the box. The response is the words' own, for their
/// hover.
pub(crate) fn say_beyond(
    ui: &mut Ui,
    notice: &Notice,
    size: NoticeSize,
    look: &crate::frame::BoxLook<'_>,
    room: f32,
) -> Response {
    let job = notice_job(ui, notice, size, look.palette, look.words);
    let galley = egui::WidgetText::from(job).into_galley(
        ui,
        Some(egui::TextWrapMode::Wrap),
        room.max(MIN_ROOM),
        TextStyle::Body,
    );
    let (cell, _) = ui.allocate_exact_size(egui::vec2(0.0, galley.size().y), egui::Sense::hover());
    let painted = egui::Rect::from_min_size(cell.min, galley.size());
    let text = galley.text().to_owned();
    ui.painter().galley(cell.min, galley, ui.visuals().text_color());
    let said = ui.interact(painted, ui.id().with(("said-beyond", cell.min.y.to_bits())), egui::Sense::hover());
    // a label to a screen reader, as the words a label lays are: painted by hand, they would be no widget at all
    said.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &text));
    said
}

/// The words of a notice laid out as [`say`] draws them - the icon of its tone, then its words, both in the colour of
/// its tone - for a place that lays the text itself: the line of messages, whose shell cuts a message to its room, and
/// a label that answers a click.
#[must_use]
pub fn notice_job(ui: &Ui, notice: &Notice, size: NoticeSize, palette: &Palette, words: &Words) -> LayoutJob {
    let look = look_of(notice.tone, palette);
    let font = font_of(ui, size);
    let format = TextFormat { font_id: font, color: tone_colour_in(notice.tone, palette, ui), ..TextFormat::default() };
    let mut job = LayoutJob::default();
    let gap = match look.icon {
        Some(icon) => {
            job.append(icon, 0.0, format.clone());
            ICON_GAP
        }
        None => 0.0,
    };
    job.append(&words.say(&notice.phrase), gap, format);
    job
}

/// The mark of a notice's tone alone, where its words do not fit (a narrow cell, the end of a field); the words are
/// the hover of the mark, so they are never lost. A tone said with no icon is marked by the information icon here, so
/// the mark is never an empty cell.
pub fn tone_mark(ui: &mut Ui, notice: &Notice, palette: &Palette, words: &Words) -> Response {
    let look = look_of(notice.tone, palette);
    let font = font_of(ui, NoticeSize::Line);
    let format = TextFormat { font_id: font, color: tone_colour_in(notice.tone, palette, ui), ..TextFormat::default() };
    let mut job = LayoutJob::default();
    job.append(look.icon.unwrap_or(ph::INFO), 0.0, format);
    let said = words.say(&notice.phrase);
    ui.add(egui::Label::new(job)).on_hover_text(said)
}

/// The font of a size of notice in the style of `ui`.
fn font_of(ui: &Ui, size: NoticeSize) -> FontId {
    let style = match size {
        NoticeSize::Line => TextStyle::Body,
        NoticeSize::Small => TextStyle::Small,
    };
    style.resolve(ui.style())
}
