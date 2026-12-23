//! WHERE A TOOL SPEAKS: one plate in the lower left corner of the view, each sentence in its tone, said through the
//! voice of the program ([`crate::say`]) - a value refused or a check running while it stands, the answer to the last
//! event (Enter refused, a pick that will not do), and what the tool derived to tell; under them the legend of the
//! colours it lays in the view.
//!
//! The plate lies over the view, not in the bar: the bar keeps its height, so the view does not move as the tool
//! speaks and goes quiet. Reported behaviour: three lines of words in the bar moved the view by 43 points.

use egui::{Align2, Area, Context, CornerRadius, Frame, Id, Order, Rect, Sense, Ui, vec2};
use qymcad_notice::Notice;
use qymcad_scheme::Palette;
use qymcad_tool::{Gate, LegendRow, ToolView};
use qymcad_words::Words;

use super::kept::HALF_POINT;
use super::{ToolFrameState, gate_words};
use crate::look::role_colour;
use crate::voice::{NoticeSize, say};

/// The gap between the plate and the corner of the view, in points.
const PLATE_GAP: f32 = 4.0;
/// The share of the width of the view the plate may take; it is never narrower than [`PLATE_MIN_WIDTH`].
const PLATE_SHARE: f32 = 0.6;
/// The narrowest plate, in points: a sentence of a refusal on one or two lines.
const PLATE_MIN_WIDTH: f32 = 240.0;

/// The side of the square of a colour in the legend, in points: a letter of the words beside it.
const SWATCH: f32 = 12.0;
/// How round its corners are, in points.
const SWATCH_ROUND: CornerRadius = CornerRadius::same(2);

/// What the plate is drawn with.
#[derive(Clone, Copy)]
pub struct PlateLook<'a> {
    /// The view the plate lies in the corner of.
    pub canvas: Rect,
    /// The id of the plate's area.
    pub id: Id,
    /// The words of the person's language.
    pub words: &'a Words,
    /// The colours of the scheme.
    pub palette: &'a Palette,
    /// The hint of the command row that took the tool, laid last, when its workbench gives its tools that hint
    /// ([`qymcad_tool::ToolHint::Row`]).
    pub hint: Option<&'a Notice>,
}

/// THE WORDS ON THE PLATE, in the order said: the gate's standing words (a refusal, a check running), the answer to the
/// last event, what the tool derived to say. A sentence said twice is said once. What the pick aims at is asked on the
/// bar ([`super::draw_bar`]), not here.
#[must_use]
pub fn plate_words(view: &ToolView<'_>) -> Vec<Notice> {
    let gate = view.gate();
    let standing = match &gate {
        Gate::Refused(_) | Gate::Checking => gate_words(&gate),
        Gate::Open | Gate::Waiting(_) | Gate::Applying => None,
    };
    let mut words: Vec<Notice> = Vec::new();
    for notice in standing.into_iter().chain(view.told.iter().cloned()).chain(view.derived.says.iter().cloned()) {
        if !words.contains(&notice) {
            words.push(notice);
        }
    }
    words
}

/// Lays the plate of the tool in hand in the lower left corner of the view, the hint of `look` last: the gate's
/// standing words lead, as the released plate laid them before the tool's own; nothing to say, nothing is laid. Where
/// it stands is kept in `state`: the boxes of the next frame keep off it.
pub fn draw_plate(ctx: &Context, view: &ToolView<'_>, look: &PlateLook<'_>, state: &mut ToolFrameState) {
    state.follow(view.spec);
    let mut words = plate_words(view);
    if let Some(hint) = look.hint.filter(|hint| !words.contains(hint)) {
        words.push(hint.clone());
    }
    if words.is_empty() && view.derived.legend.is_empty() {
        return stands_at(ctx, None, state);
    }
    let canvas = if look.canvas.is_finite() && look.canvas.is_positive() { look.canvas } else { ctx.content_rect() };
    let plate = Area::new(look.id)
        .pivot(Align2::LEFT_BOTTOM)
        .fixed_pos(canvas.left_bottom() + vec2(PLATE_GAP, -PLATE_GAP))
        .order(Order::Middle)
        .show(ctx, |ui| {
            Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_max_width((canvas.width() * PLATE_SHARE).max(PLATE_MIN_WIDTH));
                for notice in &words {
                    let _said = say(ui, notice, NoticeSize::Line, look.palette, look.words);
                }
                for row in &view.derived.legend {
                    legend_row(ui, row, look);
                }
            });
        });
    stands_at(ctx, Some(plate.response.rect), state);
}

/// A row of the legend: the square of its colour, then what it means.
fn legend_row(ui: &mut Ui, row: &LegendRow, look: &PlateLook<'_>) {
    ui.horizontal(|ui| {
        let (square, _) = ui.allocate_exact_size(vec2(SWATCH, SWATCH), Sense::hover());
        ui.painter().rect_filled(square, SWATCH_ROUND, role_colour(look.palette, row.colour));
        ui.label(look.words.say(&row.says));
    });
}

/// Keeps in `state` that the plate stands at `now`, nowhere for `None`; one that moved asks for the next frame at once,
/// so the boxes laid before it in this frame keep off where it stands.
fn stands_at(ctx: &Context, now: Option<Rect>, state: &mut ToolFrameState) {
    let same = match (state.plate, now) {
        (None, None) => true,
        (Some(was), Some(now)) => {
            was.expand(HALF_POINT).contains_rect(now) && now.expand(HALF_POINT).contains_rect(was)
        }
        (Some(_), None) | (None, Some(_)) => false,
    };
    if !same {
        state.plate = now;
        ctx.request_repaint();
    }
}
