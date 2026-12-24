//! THE SIGN OF WORK IN THE BACKGROUND, as the released program painted it. A file opened, brought in or written holds
//! the whole window: a cover over it and a card in its middle with the logo, the name of the program, a spinner, what
//! runs and how long it has gone (so a wait does not look like a hang); an import can be left - a file cannot be
//! stopped half-read, so its reading goes on and what it reads is let go when it lands. A rebuild past 300 ms lays a
//! faint veil and a spinner of dots over the view, nothing held; a long one dims the panels round the view and holds
//! them, its card at the bottom of the view saying what runs and how far it has come.

use qymcad_ui::glyph_words;
use std::time::{Duration, Instant};

use qymcad_jobs::{JobKind, Presence, RunningView, StopState, Stoppable};
use qymcad_phrase::key;

use crate::ask::{Ask, WorkAsk};
use crate::program::Program;
use qymcad_shell::{ModalChange, ModalWait};

/// How dark the veil over the view of a quiet rebuild is, out of 255, as released: faint, the part goes slightly grey.
const VEIL_ALPHA: u8 = 44;
/// How dark the dimming over the panels of a loud rebuild is, out of 255, as released.
const DIM_ALPHA: u8 = 120;
/// The room round the pieces of the card of a loud rebuild, points, as released.
const CARD_PAD: f32 = 16.0;
/// The height the spinner of the card takes, points: its ring of 13 and its dots, as released.
const CARD_SPINNER: f32 = 34.0;
/// The gap between the pieces of the card, points, as released.
const CARD_GAP: f32 = 8.0;
/// The narrowest the card of a loud rebuild is, points, as released.
const CARD_MIN_WIDTH: f32 = 280.0;
/// The button of the card, points, as released.
const CARD_BUTTON: egui::Vec2 = egui::vec2(150.0, 28.0);
/// How far over the bottom of the view the card of a loud rebuild stands, points, as released: at the bottom, so the
/// model it was kept in sight for is not covered.
const CARD_OVER_BOTTOM: f32 = 16.0;
/// How much narrower than the window the words of the card wrap, and the narrowest and widest they wrap at, points,
/// as released.
const WRAP_MARGIN: f32 = 96.0;
const WRAP_NARROWEST: f32 = 200.0;
const WRAP_WIDEST: f32 = 520.0;
/// The gap between the title of the card and how far it has come, points: three quarters of [`CARD_GAP`].
const CARD_GAP_SMALL: f32 = 6.0;
/// The rounding of the corners of the card and its border, points, as released.
const CARD_ROUND: f32 = 10.0;
const CARD_BORDER: f32 = 1.0;
/// The size of the title of the card, points, as released.
const TITLE_SIZE: f32 = 15.0;
/// The logo on the card, the program's icon of 256 x 256 points.
pub(crate) const LOGO: &[u8] =
    include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/icons/linux/256x256.png"));
/// The width of the card, points, as released.
const CARD_WIDTH: f32 = 300.0;
/// The side of the logo on the card, points, as released.
const LOGO_SIDE: f32 = 64.0;
/// The side of the spinner on the card, points, as released.
const SPINNER_SIDE: f32 = 22.0;
/// The size of the words of the card, points, as released.
const WORDS_SIZE: f32 = 13.0;

/// What the card asked, done through the session's doors.
pub(crate) fn answer(world: &mut crate::program::World, ask: WorkAsk) {
    match ask {
        WorkAsk::DropRead(job) => {
            let _left = world.session.drop_read(job);
        }
        WorkAsk::StopRebuild => {
            let _stopped = world.session.stop_rebuild();
        }
    }
}

/// THE SIGN OF A REBUILD over the view `view`, drawn by the panel of the view, as the released program showed it. A
/// quiet rebuild: past [`qymcad_ui::SIGN_AFTER`] the part goes slightly grey and a spinner of dots turns in the middle
/// of the view, paint and nothing held. A loud one (a thread in it, or half the timeline): from its first frame the
/// panels round the view take no input - the view stays live, to look about while it runs - and once the sign is up
/// they are dimmed and a card at the bottom of the view says what runs, how far it has come, and holds the way to
/// stop it. A sign once up stays [`qymcad_ui::SIGN_HOLDS`] and through the next rebuild of a run of edits. A rebuild
/// asked to stop holds nothing and offers no stop again: its edit was taken back at the press, and the kernel ends its
/// step behind the quiet veil. Reported behaviour: Cancel of a rebuild could be pressed again and again, and the window
/// stood for minutes.
pub(crate) fn over_view(ui: &mut egui::Ui, program: &Program, view: egui::Rect) -> Vec<Ask> {
    let words = &program.world.words;
    let running = program.world.session.read().running();
    let job = running.iter().find(|job| job.kind == JobKind::Rebuild && job.presence != Presence::Unseen);
    let in_flight = job.map(|job| qymcad_ui::RebuildRunning { started: job.started, look: look_of(words, job) });
    let ctx = ui.ctx().clone();
    if job.is_some_and(loud) {
        held_round(&ctx, view);
    }
    let Some(sign) = qymcad_ui::rebuild_sign_now(&ctx, in_flight.as_ref()) else { return Vec::new() };
    let palette = &program.world.looks.palette;
    let tinted = |role: qymcad_scheme::Role, alpha: u8| {
        let [r, g, b, _] = qymcad_ui::colour(palette.colour(role)).to_array();
        egui::Color32::from_rgba_unmultiplied(r, g, b, alpha)
    };
    match sign.look {
        qymcad_ui::SignLook::Quiet => {
            // over the overlays of the view too, as the released veil stood on the foreground
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("rebuild_veil")));
            painter.with_clip_rect(view).rect_filled(view, 0.0, tinted(qymcad_scheme::Role::Scrim, VEIL_ALPHA));
            qymcad_ui::spinner_at(&painter, view.center(), qymcad_ui::QUIET_RING);
            Vec::new()
        }
        qymcad_ui::SignLook::Loud { title, progress } => {
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("rebuild_dim")));
            for strip in strips_round(&ctx, view) {
                painter.rect_filled(strip.rect, 0.0, tinted(qymcad_scheme::Role::Scrim, DIM_ALPHA));
            }
            let stoppable = job.is_some_and(|job| job.stoppable == Stoppable::Yes);
            let cancel =
                stoppable.then(|| glyph_words(egui_phosphor::regular::X, &words.say_key(key!("io-rebuild-cancel"))));
            let card = Card { title, progress, cancel };
            loud_card(&ctx, &painter, palette, &card, view)
        }
    }
}

/// How a rebuild running looks to its sign: quiet, or loud with its words and how far it has come.
fn look_of(words: &qymcad_words::Words, job: &RunningView) -> qymcad_ui::SignLook {
    if !loud(job) {
        return qymcad_ui::SignLook::Quiet;
    }
    // from the first frame, "0 of 0" before the first node is reported, as the released card read
    let phrase = qymcad_phrase::Phrase::new(key!("io-rebuild-progress"))
        .with("done", qymcad_phrase::Arg::count(job.progress.done))
        .with("total", qymcad_phrase::Arg::count(job.progress.total));
    qymcad_ui::SignLook::Loud { title: words.say(&job.label), progress: words.say(&phrase) }
}

/// Whether a rebuild running holds the panels round the view and shows its card: loud, and not asked to stop.
fn loud(job: &RunningView) -> bool {
    job.presence == Presence::Loud && job.stop == StopState::NotAsked
}

/// A side of the view a strip of the window stands at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Side {
    Above,
    Below,
    Left,
    Right,
}

/// A strip of the window beside the view: the side it stands at and where it lies.
struct Strip {
    side: Side,
    rect: egui::Rect,
}

/// The four strips of the window round `hole`: above, below, left and right of it; a strip of no area left out.
fn strips_round(ctx: &egui::Context, hole: egui::Rect) -> Vec<Strip> {
    let screen = ctx.content_rect();
    [
        Strip { side: Side::Above, rect: egui::Rect::from_min_max(screen.min, egui::pos2(screen.max.x, hole.min.y)) },
        Strip { side: Side::Below, rect: egui::Rect::from_min_max(egui::pos2(screen.min.x, hole.max.y), screen.max) },
        Strip {
            side: Side::Left,
            rect: egui::Rect::from_min_max(egui::pos2(screen.min.x, hole.min.y), egui::pos2(hole.min.x, hole.max.y)),
        },
        Strip {
            side: Side::Right,
            rect: egui::Rect::from_min_max(egui::pos2(hole.max.x, hole.min.y), egui::pos2(screen.max.x, hole.max.y)),
        },
    ]
    .into_iter()
    .filter(|strip| strip.rect.is_positive())
    .collect()
}

/// THE PANELS ROUND THE VIEW HELD from input while a loud rebuild runs, as released: a layer over each strip round
/// the view takes every click and drag, so nothing changes the document a rebuild is deriving; the view itself stays
/// live, since looking about changes nothing.
///
/// Each layer is keyed by its side and sized to its strip from its first frame: a layer shown the first time without
/// a size is laid at the toolkit's own size (600 x 400) and moved inside the window. Reported behaviour: on a window of
/// 1280 x 800 the strip right of the view stands over 680 .. 970 of the view and takes the press of the next frame
/// from the tool in hand.
fn held_round(ctx: &egui::Context, view: egui::Rect) {
    for strip in strips_round(ctx, view) {
        let _held = egui::Area::new(egui::Id::new("rebuild_held").with(strip.side))
            .order(egui::Order::Foreground)
            .fixed_pos(strip.rect.min)
            .default_size(strip.rect.size())
            .constrain(false)
            .interactable(true)
            .show(ctx, |ui| ui.allocate_response(strip.rect.size(), egui::Sense::click_and_drag()));
    }
}

/// What the card of a loud rebuild holds.
struct Card {
    title: String,
    progress: String,
    /// The words of the button that stops the rebuild; none once it cannot be stopped or its stop is asked.
    cancel: Option<String>,
}

/// THE CARD OF A LOUD REBUILD at the bottom of `view`, as released: sized to its words (wrapped on a narrow window),
/// its spinner, its title, how far it has come, and the button that stops it standing over the hold of the panels.
fn loud_card(
    ctx: &egui::Context,
    painter: &egui::Painter,
    palette: &qymcad_scheme::Palette,
    card: &Card,
    view: egui::Rect,
) -> Vec<Ask> {
    let colour = |role| qymcad_ui::colour(palette.colour(role));
    let wrap = (ctx.content_rect().width() - WRAP_MARGIN).clamp(WRAP_NARROWEST, WRAP_WIDEST);
    let strong = colour(qymcad_scheme::Role::TextStrong);
    let dim = colour(qymcad_scheme::Role::TextDim);
    let title = painter.layout(card.title.clone(), egui::FontId::proportional(TITLE_SIZE), strong, wrap);
    let progress = painter.layout(card.progress.clone(), egui::FontId::proportional(WORDS_SIZE), dim, wrap);
    let mut inner = egui::vec2(
        title.size().x.max(progress.size().x),
        CARD_SPINNER + CARD_GAP + title.size().y + CARD_GAP_SMALL + progress.size().y,
    );
    if card.cancel.is_some() {
        inner.x = inner.x.max(CARD_BUTTON.x);
        inner.y += CARD_GAP + CARD_BUTTON.y;
    }
    let size = egui::vec2((inner.x + CARD_PAD * 2.0).max(CARD_MIN_WIDTH), inner.y + CARD_PAD * 2.0);
    let place = egui::pos2(view.center().x, view.max.y - size.y / 2.0 - CARD_OVER_BOTTOM);
    let rect = egui::Rect::from_center_size(place, size);
    painter.rect_filled(rect, CARD_ROUND, colour(qymcad_scheme::Role::PanelBg));
    painter.rect_stroke(
        rect,
        CARD_ROUND,
        egui::Stroke::new(CARD_BORDER, colour(qymcad_scheme::Role::PanelBorder)),
        egui::StrokeKind::Middle,
    );
    let middle = rect.center().x;
    let mut y = rect.min.y + CARD_PAD;
    qymcad_ui::spinner_at(painter, egui::pos2(middle, y + CARD_SPINNER / 2.0), qymcad_ui::CARD_RING);
    y += CARD_SPINNER + CARD_GAP;
    let title_height = title.size().y;
    painter.galley(egui::pos2(middle - title.size().x / 2.0, y), title, strong);
    y += title_height;
    y += CARD_GAP_SMALL;
    let progress_height = progress.size().y;
    painter.galley(egui::pos2(middle - progress.size().x / 2.0, y), progress, dim);
    y += progress_height;
    let mut asks = Vec::new();
    if let Some(cancel) = &card.cancel {
        y += CARD_GAP;
        let at = egui::pos2(middle - CARD_BUTTON.x / 2.0, y);
        // over the hold of the panels, so the press reaches the button and not the hold
        let _button = egui::Area::new(egui::Id::new("rebuild_cancel")).order(egui::Order::Tooltip).fixed_pos(at).show(
            ctx,
            |ui| {
                if ui.add_sized(CARD_BUTTON, egui::Button::new(cancel.as_str())).clicked() {
                    asks.push(Ask::Work(WorkAsk::StopRebuild));
                }
            },
        );
    }
    asks
}

/// WHETHER THE WHOLE WINDOW IS HELD UNDER THE CARD this frame: while the splash of the start stands, while a job of
/// the barrier kind runs (a document read, a file brought in or written), and while the card of the save a leaving
/// waits for stands ([`qymcad_ui::SAVE_WAIT`]).
pub(crate) fn window_held(
    ctx: &egui::Context,
    tick: &qymcad_session::Tick,
    session: &qymcad_session::Session,
) -> ModalChange {
    let starting = qymcad_ui::start_splash_up(ctx);
    let barrier = tick.running.iter().any(|job| job.presence == Presence::Barrier);
    let saving = qymcad_ui::save_wait_now(ctx, session.read().save_waited_for().map(|job| job.started));
    if starting || barrier || saving { ModalChange::Begin(ModalWait::Work) } else { ModalChange::End(ModalWait::Work) }
}

/// THE CARD OF WORK THE PERSON WAITS FOR, drawn on the shell's hold of the window (`ModalWait::Work`), as the released
/// splash of a load or an import (`draw_import_card`): the cover of the window, then the card in its middle - the
/// logo, the name, a spinner, the words of each job held, how long a file read has gone, and the way out of an import;
/// with no job held, the words of the start or of the save a leaving waits for. While the window closes: that it does,
/// for how long, and every job still running.
pub(crate) fn splash(ui: &mut egui::Ui, program: &Program) -> Vec<Ask> {
    let world = &program.world;
    let words = &world.words;
    let cover = qymcad_ui::colour(world.looks.palette.colour(qymcad_scheme::Role::SplashBg));
    let screen = ui.ctx().content_rect();
    // on the layer of the card and before it, so the card stands over its cover
    ui.painter().with_clip_rect(screen).rect_filled(screen, 0.0, cover);
    let closing = program.closing_since();
    let running = match closing {
        Some(_) => world.session.read().running_all(),
        None => world.session.read().running(),
    };
    let held: Vec<&RunningView> =
        running.iter().filter(|job| closing.is_some() || job.presence == Presence::Barrier).collect();
    let logo = super::picture::png_texture(ui.ctx(), "app-logo", LOGO, egui::TextureOptions::LINEAR);
    let dim_colour = qymcad_ui::colour(world.looks.palette.colour(qymcad_scheme::Role::TextDim));
    let dim = |text: String| egui::RichText::new(text).size(WORDS_SIZE).color(dim_colour);
    let mut asks = Vec::new();
    let _card = egui::Frame::popup(ui.style()).show(ui, |ui| {
        ui.set_width(CARD_WIDTH);
        ui.vertical_centered(|ui| {
            ui.add_space(10.0);
            if let Some(logo) = &logo {
                let _logo = ui
                    .add(egui::Image::new(egui::load::SizedTexture::new(logo.id(), egui::vec2(LOGO_SIDE, LOGO_SIDE))));
            }
            ui.add_space(8.0);
            let strong = qymcad_ui::colour(world.looks.palette.colour(qymcad_scheme::Role::TextStrong));
            let _name = ui.heading(egui::RichText::new(words.say_key(key!("app-name"))).color(strong));
            ui.add_space(10.0);
            let _spinner = ui.add(egui::Spinner::new().size(SPINNER_SIDE));
            ui.add_space(8.0);
            if let Some(since) = closing {
                let _words =
                    ui.label(egui::RichText::new(words.say_key(key!("io-closing"))).size(WORDS_SIZE).color(strong));
                let runs = Instant::now().saturating_duration_since(since);
                let _time = ui.label(dim(qymcad_value::clock_digits(runs)).monospace());
            }
            // with no job held: the words of the start while it stands, else of the save a leaving waits for
            if held.is_empty() && closing.is_none() {
                let starting = qymcad_ui::start_splash_up(ui.ctx());
                let key = if starting { key!("io-starting") } else { key!("io-saving") };
                let _words = ui.label(dim(words.say_key(key)));
            }
            for job in &held {
                let _words = ui.label(dim(words.say(&job.label)));
                // the window closes: what runs is only named
                if closing.is_some() {
                    continue;
                }
                if matches!(job.kind, JobKind::Load | JobKind::Import) {
                    // minutes and seconds, as the released card counted a long import
                    let runs = Instant::now().saturating_duration_since(job.started);
                    let _time = ui.label(dim(qymcad_value::clock_digits(runs)).monospace());
                }
                // the way out of a file read, as the released card offered it for a project opened too
                if qymcad_session::lets_go(job.kind) {
                    ui.add_space(6.0);
                    if ui.button(words.say_key(key!("io-cancel-import"))).clicked() {
                        asks.push(Ask::Work(WorkAsk::DropRead(job.id)));
                    }
                }
            }
            ui.add_space(6.0);
        });
    });
    // the clock on the card moves on
    ui.ctx().request_repaint_after(Duration::from_millis(250));
    asks
}

#[cfg(test)]
mod tests;
