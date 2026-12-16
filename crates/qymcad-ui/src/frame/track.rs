//! THE TRACK OF THE TOOL IN HAND on its bar ([`qymcad_tool::Track`]): a line from zero to the far end, filled up to
//! where the number stands, with a mark for every place that matters in the colour of its tone. The one job owned here:
//! the track drawn, and the place pressed or dragged to told as a number; a press beside a mark takes the mark.

use egui::{CornerRadius, Pos2, Rangef, Rect, Sense, Stroke, Ui, Vec2, WidgetInfo};
use qymcad_scheme::{Palette, Role};
use qymcad_tool::{ToolEvent, Track, TrackMark, Tracked};
use qymcad_words::Words;

use crate::look::{role_colour, tone_colour_in};

/// The least width of a track, points: a point of it is twelve seconds in a work of an hour.
const LEAST_WIDTH: f32 = 320.0;
/// The height a track takes of the row, points: that of a button.
const HEIGHT: f32 = 20.0;
/// The thickness of its line, points.
const LINE: f32 = 4.0;
/// The radius of the knob, points.
const KNOB: f32 = 7.0;
/// How near to a mark a press takes the mark, points.
const MARK_REACH: f32 = 5.0;
/// The width of a mark, points.
const MARK: f32 = 2.5;

/// Draws `track` into the row and answers where it was pressed or dragged to.
pub(super) fn draw_track(ui: &mut Ui, track: &Track, words: &Words, palette: &Palette) -> Vec<ToolEvent> {
    let width = ui.available_size_before_wrap().x.max(LEAST_WIDTH);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, HEIGHT), Sense::click_and_drag());
    let line = Line { from: rect.left() + KNOB, to: rect.right() - KNOB, most: track.most };
    let middle = rect.center().y;
    let bar = |from: f32, to: f32| {
        Rect::from_x_y_ranges(Rangef::new(from, to), Rangef::new(middle - LINE / 2.0, middle + LINE / 2.0))
    };
    let painter = ui.painter_at(rect);
    let round = CornerRadius::same(2);
    let stands = line.place(track.at);
    painter.rect_filled(bar(line.from, line.to), round, ui.visuals().widgets.inactive.bg_fill);
    painter.rect_filled(bar(line.from, stands), round, role_colour(palette, Role::UiAccent));
    for mark in &track.marks {
        let colour = tone_colour_in(mark.said.tone, palette, ui);
        painter.vline(line.place(mark.at), rect.y_range().shrink(1.0), Stroke::new(MARK, colour));
    }
    let knob = ui.style().interact(&response);
    painter.circle(Pos2::new(stands, middle), KNOB, knob.bg_fill, knob.fg_stroke);
    let held = response.interact_pointer_pos();
    let moved = held.filter(|_| response.clicked() || response.dragged()).map(|place| {
        // a press beside a mark goes to it; a drag passes over the marks
        let near = line.mark_near(track, place.x).filter(|_| response.clicked());
        ToolEvent::Tracked(Tracked {
            field: track.field.clone(),
            at: near.map_or_else(|| line.number(place.x), |mark| mark.at),
        })
    });
    let near = response.hover_pos().and_then(|place| line.mark_near(track, place.x));
    let said = near.map_or_else(|| track.hint.clone(), |mark| mark.said.phrase.clone());
    let words = words.say(&said);
    response.widget_info(|| WidgetInfo::slider(true, track.at, words.as_str()));
    let _hint = response.on_hover_text(words.as_str());
    moved.into_iter().collect()
}

/// The line of a track on the screen.
struct Line {
    /// Where zero stands, points.
    from: f32,
    /// Where the far end stands, points.
    to: f32,
    /// The number at the far end.
    most: f64,
}

impl Line {
    /// Where the number `at` stands.
    fn place(&self, at: f64) -> f32 {
        let share = if self.most > 0.0 { (at / self.most).clamp(0.0, 1.0) } else { 0.0 };
        self.from + (self.to - self.from) * qymcad_math::single(share)
    }

    /// The number at the place `x`, held to the line.
    fn number(&self, x: f32) -> f64 {
        let share = ((x - self.from) / (self.to - self.from)).clamp(0.0, 1.0);
        f64::from(share) * self.most
    }

    /// The mark nearest to the place `x`, within the reach of a press.
    fn mark_near<'a>(&self, track: &'a Track, x: f32) -> Option<&'a TrackMark> {
        let off = |mark: &TrackMark| (self.place(mark.at) - x).abs();
        track.marks.iter().filter(|mark| off(mark) <= MARK_REACH).min_by(|a, b| off(a).total_cmp(&off(b)))
    }
}
