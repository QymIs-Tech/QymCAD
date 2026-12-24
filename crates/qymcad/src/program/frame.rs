//! THE PROGRAM'S PART OF A FRAME, as the shell runs it in its fixed phases ([`FrameHost`]): the prologue (the look,
//! the title, the end asked by the system or the window, the session's tick, the plugins' letters and late answers,
//! the file chooser's answer, the previews not yet answered, the frame of an animating tool), the keys, the read view,
//! the frame of a bar, the card of a wait, the requests of the frame answered in order, and the commit.

use std::sync::Arc;
use std::time::{Duration, Instant};

use qymcad_diag::{EndAsked, EndedBy, Lifecycle};
use qymcad_notice::{Notice, Source};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_plugin_host::{Arrival, ViewContext};
use qymcad_session::{CloseIntent, CloseOutcome, DEBOUNCE, Dialog, Dirty, DocName, Tick, UnsavedAnswer, Unwritten};
use qymcad_shell::{DialogId, FrameHost, FrameReport, KeysTo, ModalChange, ModalWait, PanelView, ShellRequest};
use qymcad_threads::{Paused, ServiceHandle, ServiceName, service};
use qymcad_ui::tool_keys;

use super::{Program, keys};
use crate::ask::{Ask, ToolAsk};
use crate::panels::dialogs;

/// The margin of the bar of the command at its ends, points.
const BAR_MARGIN_ALONG: i8 = 8;
/// The margin of the bar of the command above and below its row, points.
const BAR_MARGIN_ACROSS: i8 = 3;

/// How long the end of the program waits for the jobs still running, the stoppable ones asked to stop: long enough for
/// a kernel call to reach its next check, short enough that a closed window does not seem to hang.
pub(crate) const CLOSE_WAIT: Duration = Duration::from_secs(5);
/// How long the frame that is asked to close waits for the work still running before the window shows its card: the
/// removal of an autosave ends within it, and a frame of it is not noticed.
const LEAST_WAIT: Duration = Duration::from_millis(100);
/// How long the window stands closing for work that writes no file: a read, a rebuild or a question gives nothing the
/// person still wants, so it is asked to stop and left. A file being written is waited for to its end.
const MOST_WAIT: Duration = Duration::from_millis(500);

/// How often the watch of the system's signals looks whether one asked the end: a window idle between events draws no
/// frame, and the end asked by a signal is read in a frame. 200 ms is below what a person notices after `kill`.
const SIGNAL_LOOK: Duration = Duration::from_millis(200);

/// THE WATCH OF THE END ASKED BY A SIGNAL: a service that asks the toolkit for a frame once a signal asked the end, so
/// a window idle between events still closes. None when the system refused the thread: the end is then read at the
/// next frame the person causes.
fn watch_for_signal(lifecycle: &Arc<Lifecycle>, ctx: &egui::Context) -> Option<ServiceHandle> {
    let lifecycle = Arc::clone(lifecycle);
    let ctx = ctx.clone();
    service(ServiceName::new("end-watch"), move |stop| {
        while stop.pause(SIGNAL_LOOK) == Paused::Elapsed {
            if lifecycle.end_asked() == EndAsked::BySignal {
                ctx.request_repaint();
                return;
            }
        }
    })
    .ok()
}

/// WHETHER THE PROGRAM IS ENDING.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Closing {
    /// It runs.
    Open,
    /// The window asked to close and the person is asked about unsaved work.
    Asking,
    /// Nothing is asked any more, and work still runs: the window stands under its card until the work has ended
    /// ([`LEAST_WAIT`], [`MOST_WAIT`]), then the run ends with `how`.
    Finishing {
        /// How the run ends.
        how: EndedBy,
        /// Since when the window stands closing.
        since: Instant,
        /// Since when no file is being written: the rest is given up [`MOST_WAIT`] after it.
        unwritten: Instant,
    },
    /// It ends, the window closes, the run ends with `how`.
    Ending(EndedBy),
}

/// Whether the person acted in this frame: a button of the pointer or a key pressed. What the program said for the
/// action before leaves the status line ([`qymcad_notice::NoticeBoard::new_event`]), so a step's own words are not
/// outweighed by what an earlier action said ("Done: Line" of the line drawn before a move hid its "Moved"); a pointer
/// moved or a key let go is no action.
fn person_acted(ctx: &egui::Context) -> bool {
    ctx.input(|input| {
        input.events.iter().any(|event| {
            matches!(event, egui::Event::PointerButton { pressed: true, .. } | egui::Event::Key { pressed: true, .. })
        })
    })
}

impl FrameHost<Ask> for Program {
    fn prologue(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let since = now.saturating_duration_since(self.hand.last_frame);
        self.hand.last_frame = now;
        if self.hand.ctx.is_none() {
            self.world.mailbox.wake_with(ctx);
            self.hand.end_watch = watch_for_signal(&self.world.lifecycle, ctx);
        }
        self.hand.ctx = Some(ctx.clone());
        if person_acted(ctx) {
            self.world.session.new_event();
        }
        self.show_look(ctx);
        if self.world.looks.themes_reread(self.world.session.read().home(), self.world.store.settings(), ctx) {
            ctx.request_repaint();
        }
        self.shelf_reread();
        self.end_if_asked(ctx);
        let tick = self.world.session.tick(now);
        if tick.landed > 0 {
            let worked_out = self.with_host(qymcad_tool::ToolHost::landed);
            self.carry_out(worked_out);
        }
        super::tool::watch_rebuilds(&mut self.world);
        let held = super::tool::held_records(&self.hand.tools);
        let in_hand = self.hand.tools.held();
        let lays = in_hand.as_ref().and_then(|tool| tool.derived.lays.as_ref());
        let stand = in_hand.as_ref().and_then(|tool| tool.derived.stand);
        let laid = crate::laid::laid_now(&self.world, &crate::laid::InHand { held: &held, lays, stand });
        crate::laid::lay(&mut self.world, laid);
        crate::laid::let_go_unlaid(&mut self.world);
        if self.world.laid.drawing() {
            ctx.request_repaint();
        }
        if crate::laid::fit_due(&self.world) {
            // every shape of the add-on drawn: the view framed on them, once, where the 3D view is shown
            self.world.laid_fit = crate::laid::LaidFit::Done;
            if self.space_framed() {
                self.answer(Ask::Fit);
            }
            ctx.request_repaint();
        }
        self.left_document();
        self.world.updates.frame(&mut self.world.store);
        self.keep_title(ctx);
        self.remember_file();
        self.serve_plugins();
        self.bench_ready();
        self.poll_chooser();
        self.open_wanted_chooser();
        self.retry_previews();
        self.retry_copying();
        self.tick_tool(since);
        crate::panels::plane_face::forget_when_over(self);
        self.open_session_dialogs();
        self.show_space_for_a_drawing();
        self.keep_awake(ctx, &tick);
        self.follow_turn(ctx, tick.view);
        if let Some(event) = self.hand.meter.tick() {
            self.world.lifecycle.note(&event);
            // the first frame drawn: the adapter that drew is the one the next start tries first
            if event == qymcad_diag::JournalEvent::FirstFrame
                && let Some(refusal) = self.world.drawing.keep_drew(&mut self.world.store)
            {
                self.say(Notice::of(&refusal), Source::Window);
            }
        }
    }

    fn input(&mut self, ctx: &egui::Context, keys: &KeysTo) -> Vec<Ask> {
        match keys {
            KeysTo::TopModal(_) => Vec::new(),
            KeysTo::Program(last) => {
                let mut asks = crate::panels::font_window::esc_taken(ctx, self);
                let focus = keys::focus_of_frame(ctx, *last);
                asks.extend(crate::panels::bench::esc_taken(ctx, self, focus));
                if let Some(view) = self.hand.tools.held() {
                    let events = tool_keys(ctx, &view, focus);
                    asks.extend(events.into_iter().map(|event| Ask::Tool(ToolAsk::Event(event))));
                }
                asks.extend(keys::asks_of_keys(ctx, self, focus));
                asks
            }
        }
    }

    fn view(&self) -> &dyn PanelView {
        self
    }

    /// The frame of the bar of the command in hand: the colour of the scheme's bars, so the strip under the path bar
    /// reads as the place a tool lays its options in whether one is in hand or not, as the released program drew it;
    /// eight points of margin at its ends and three above and below.
    fn bar_frame(&self, _style: &egui::Style) -> egui::Frame {
        let fill = qymcad_ui::colour(self.world.looks.palette.colour(qymcad_scheme::Role::ToolbarBg));
        egui::Frame::NONE.fill(fill).inner_margin(egui::Margin::symmetric(BAR_MARGIN_ALONG, BAR_MARGIN_ACROSS))
    }

    fn panel_title(&self, key: &qymcad_settings::PanelKey) -> String {
        crate::panels::file_menu::panel_name(self, key)
    }

    fn modal_surface(&mut self, ui: &mut egui::Ui, wait: &ModalWait) -> Vec<Ask> {
        match wait {
            ModalWait::FileChooser => {
                let _ = egui::Frame::popup(ui.style()).show(ui, egui::Ui::spinner);
            }
            ModalWait::Work => return crate::panels::work::splash(ui, self),
            // The reference of the keys waits for a press: what to press is said, not spun.
            ModalWait::KeyCapture { .. } => {
                let words = &self.world.words;
                let _ = egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.strong(words.say_key(key!("hotkeys-press")));
                    ui.label(words.say_key(key!("hotkeys-waiting")));
                });
            }
        }
        Vec::new()
    }

    fn apply(&mut self, asks: Vec<Ask>, report: &FrameReport) {
        for refusal in &report.refusals {
            self.say(Notice::of(refusal), Source::Window);
        }
        for ask in asks {
            self.answer(ask);
        }
    }

    fn commit(&mut self, _report: &FrameReport) {
        // a value an add-on asked derived and a trial asked during this frame start at the next tick: that frame is
        // asked for
        let read = self.world.session.read();
        if (read.derived_waits() || read.trial_starts_next())
            && let Some(ctx) = &self.hand.ctx
        {
            ctx.request_repaint();
        }
        let head = self.world.session.read().head().rev;
        if self.hand.told_head != Some(head) {
            self.hand.told_head = Some(head);
            // the head moved after every ask of the frame: a tool whose record the step took away is put down
            let gone = self.with_host(qymcad_tool::ToolHost::let_go_gone);
            self.carry_out(gone);
            if let Some(host) = &self.world.plugins {
                host.document_changed(head);
            }
        }
    }
}

impl Program {
    /// THE NEXT FRAME ASKED FOR while something waits on a frame to go on, as the session's tick asks: the toolkit
    /// draws only on input, so a job that runs, a job that landed, a preview waiting for the pause of its trial
    /// ([`DEBOUNCE`], 250 ms) and a tool told every frame would otherwise wait for the pointer to move. A job of the
    /// barrier kind (a load, an import, an export) holds the whole window while it runs, its card over it.
    fn keep_awake(&mut self, ctx: &egui::Context, tick: &Tick) {
        let animates = self.hand.tools.animates() == qymcad_tool::Animates::EveryFrame;
        let copying = !self.hand.copying.is_empty();
        if tick.landed > 0 || !tick.running.is_empty() || animates || copying {
            ctx.request_repaint();
        } else if !self.hand.previews.is_empty() {
            ctx.request_repaint_after(DEBOUNCE);
        }
        let held = match self.closing_since() {
            Some(_) => ModalChange::Begin(ModalWait::Work),
            None => crate::panels::work::window_held(ctx, tick, &self.world.session),
        };
        self.hand.shell_asks.push(ShellRequest::Modal(held));
    }

    /// What the card of work in the background asked.
    pub(crate) fn work(&mut self, ask: crate::ask::WorkAsk) {
        crate::panels::work::answer(&mut self.world, ask);
    }

    /// A TURN OF THE VIEW followed: a frame more while it turns (one begun this frame too), the scene framed when it
    /// arrives at a standard view - unless a tool has borrowed the view meanwhile, whose sheet the scene does not
    /// frame.
    fn follow_turn(&mut self, ctx: &egui::Context, view: qymcad_view::Repaint) {
        let turning = self.world.session.read().view().turning.is_some();
        let framed = self.space_framed();
        match view {
            qymcad_view::Repaint::FitWanted if framed => {
                self.answer(Ask::Fit);
                ctx.request_repaint();
            }
            qymcad_view::Repaint::Needed | qymcad_view::Repaint::FitWanted => ctx.request_repaint(),
            qymcad_view::Repaint::Idle if turning => ctx.request_repaint(),
            qymcad_view::Repaint::Idle => {}
        }
    }

    /// Whether a fit frames the 3D view: it is shown, and no tool has borrowed the view, whose sheet the scene does
    /// not frame.
    fn space_framed(&self) -> bool {
        let read = self.world.session.read();
        let shown = read.view();
        let lent = shown.kept.iter().any(|kept| kept.reason == qymcad_view::KeepReason::FlatTool);
        matches!(shown.view, qymcad_view::View::Space(_)) && !lent
    }

    /// GIVE THE TOOLKIT THE LOOK when the scheme or the interface scale changed since it was last given.
    fn show_look(&mut self, ctx: &egui::Context) {
        let settings = self.world.store.settings();
        let shown = self.world.looks.shown(settings);
        if self.hand.look_shown != Some(shown) {
            crate::look::show(ctx, &self.world.looks, settings);
            self.hand.look_shown = Some(shown);
        }
    }

    /// THE TITLE OF THE WINDOW: the program and the stem of the document's file, marked while it holds work not
    /// saved; a document never saved shows the program alone until it holds work. Sent only when it changes: a title
    /// sent every frame is sixty messages a second, and some window managers flicker on it.
    fn keep_title(&mut self, ctx: &egui::Context) {
        let title = self.world.session.read().title();
        let words = &self.world.words;
        let app = Arg::Text(words.say_key(key!("app-name")));
        let titled = |document: String| {
            let key = match title.dirty {
                Dirty::Changed => key!("window-title-changed"),
                Dirty::Clean => key!("window-title"),
            };
            words.say(&Phrase::new(key).with("app", app.clone()).with("document", Arg::Text(document)))
        };
        let shown = match (&title.name, title.dirty) {
            (DocName::File(stem), _) => titled(stem.clone()),
            (DocName::Unnamed, Dirty::Changed) => titled(words.say_key(key!("title-unsaved-document"))),
            (DocName::Unnamed, Dirty::Clean) => words.say_key(key!("app-name")),
        };
        if self.hand.title.as_ref() != Some(&shown) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(shown.clone()));
            self.hand.title = Some(shown);
        }
    }

    /// THE END ASKED: by the system's signal (no question, the autosave kept), or by the window (the person is asked
    /// about unsaved work first).
    ///
    /// The work still running is waited for from frame to frame, never inside one: the window goes on drawing, its card
    /// saying what it waits for. Reported behaviour: an import let go and the window closed at once, it stood still for
    /// so long that the system offered to kill the program.
    fn end_if_asked(&mut self, ctx: &egui::Context) {
        if let Closing::Finishing { how, .. } = self.hand.closing {
            if ctx.input(|input| input.viewport().close_requested()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
            self.finish(ctx, how);
            return;
        }
        if self.world.lifecycle.end_asked() == EndAsked::BySignal && !matches!(self.hand.closing, Closing::Ending(_)) {
            self.close_by(ctx, CloseIntent::Signal);
            return;
        }
        if !ctx.input(|input| input.viewport().close_requested()) {
            return;
        }
        if matches!(self.hand.closing, Closing::Ending(_)) {
            return;
        }
        self.close_by(ctx, CloseIntent::Quit);
    }

    /// The session closed by `intent`: the end at once when nothing runs any more, the question about unsaved work, or
    /// the wait for the work still running.
    fn close_by(&mut self, ctx: &egui::Context, intent: CloseIntent) {
        let how = match intent {
            CloseIntent::Quit => EndedBy::Closed,
            CloseIntent::Signal => EndedBy::Signal,
        };
        match self.world.session.close(intent, LEAST_WAIT) {
            CloseOutcome::Closed => self.end_now(ctx, how),
            CloseOutcome::Waiting(_) => {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                if !matches!(self.hand.closing, Closing::Finishing { .. }) {
                    let now = Instant::now();
                    self.hand.closing = Closing::Finishing { how, since: now, unwritten: now };
                }
                ctx.request_repaint();
            }
            CloseOutcome::Asking(_) => {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.hand.closing = Closing::Asking;
                self.hand.shell_asks.push(ShellRequest::Open(DialogId::new(dialogs::UNSAVED)));
            }
        }
    }

    /// A frame of the wait for the work still running: a file being written is waited for to its end; then the session
    /// is closed again, so what the write left unsaved - it was refused, or the document changed after it began - is
    /// asked about before anything is given up; the work that writes no file of the person is given up past
    /// [`MOST_WAIT`], each named in the journal of the run.
    fn finish(&mut self, ctx: &egui::Context, how: EndedBy) {
        ctx.request_repaint();
        if self.world.session.read().unwritten() == Unwritten::Files {
            if let Closing::Finishing { unwritten, .. } = &mut self.hand.closing {
                *unwritten = Instant::now();
            }
            return;
        }
        let intent = if how == EndedBy::Signal { CloseIntent::Signal } else { CloseIntent::Quit };
        self.close_by(ctx, intent);
        let Closing::Finishing { unwritten, .. } = self.hand.closing else { return };
        let left = self.world.session.read().running_all();
        if unwritten.elapsed() < MOST_WAIT || self.world.session.read().unwritten() == Unwritten::Files {
            return;
        }
        for job in left {
            let phrase = Phrase::new(key!("io-not-waited")).with("what", Arg::Phrase(Box::new(job.label)));
            self.say(Notice { tone: qymcad_phrase::Tone::Info, phrase }, Source::Program);
        }
        self.end_now(ctx, how);
    }

    /// The window closes in this frame, the run ends with `how`.
    fn end_now(&mut self, ctx: &egui::Context, how: EndedBy) {
        self.hand.closing = Closing::Ending(how);
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// Whether the window closes in this frame: nothing is asked or waited for any more.
    pub(crate) fn closes_now(&self) -> bool {
        matches!(self.hand.closing, Closing::Ending(_))
    }

    /// THE PROGRAM IS TO END WITH NO WINDOW LEFT TO ASK IN, as when the system ends it: the work still running is
    /// waited for, and what is not saved is autosaved as it then stands; [`Program::end`] waits for the write.
    pub(crate) fn kept_unseen(&mut self) {
        let _closed = self.world.session.close(CloseIntent::Signal, CLOSE_WAIT);
        self.world.session.autosave_now();
        let now = Instant::now();
        self.hand.closing = Closing::Finishing { how: EndedBy::Signal, since: now, unwritten: now };
    }

    /// Since when the window stands closing, waiting for the work still running.
    pub(crate) fn closing_since(&self) -> Option<Instant> {
        match self.hand.closing {
            Closing::Finishing { since, .. } => Some(since),
            Closing::Open | Closing::Asking | Closing::Ending(_) => None,
        }
    }

    /// After the answer about unsaved work: a close that waited for it is asked again, or given up when cancelled.
    pub(crate) fn after_unsaved(&mut self, answer: UnsavedAnswer) {
        if self.hand.closing != Closing::Asking {
            return;
        }
        if answer == UnsavedAnswer::Cancel {
            self.hand.closing = Closing::Open;
        } else if let Some(ctx) = &self.hand.ctx {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// THE PLUGINS: their letters answered, what they said put on the board, their late answers carried out.
    fn serve_plugins(&mut self) {
        let read = self.world.session.read();
        let context = ViewContext {
            selection: read.selection().items().to_vec(),
            path: read.context().clone(),
            sketch: self.world.sketch(),
        };
        self.world.mailbox.serve(&mut self.world.session, context);
        let Some(host) = &self.world.plugins else { return };
        let said = host.take_said();
        let arrived = host.take_arrived();
        for one in said {
            self.say(one.notice, Source::Program);
        }
        for one in arrived {
            match one.brings {
                Arrival::Refresh => {
                    if let Some(ctx) = &self.hand.ctx {
                        ctx.request_repaint();
                    }
                }
                Arrival::Asks(asks) => self.bench_asks(asks),
            }
        }
    }

    /// WHAT EVERY ADD-ON ASKS ONCE WHAT IT WAITED FOR STANDS ([`qymcad_tool::Workbench::ready`]): a file asked while
    /// its pictures were drawn, written as they stand - whichever workbench is worked in meanwhile. Reported behaviour:
    /// a setup sheet asked and left for the CAD waited until the Machining was chosen again.
    fn bench_ready(&mut self) {
        let held = super::tool::held_records(&self.hand.tools);
        let world = &self.world;
        let asks: Vec<qymcad_tool::BenchAsk> =
            world.with_bench(&held, |view| world.registry.benches().flat_map(|bench| bench.ready(view)).collect());
        if !asks.is_empty() {
            self.bench_asks(asks);
        }
    }

    /// A DRAWING BROUGHT IN WAITING FOR ITS PLANE WHILE A SKETCH IS OPEN is placed in 3D: the 3D view the sketch put
    /// aside comes in front of its sheet, where the base planes, the datums and the faces are clicked;
    /// the sheet in front holds no plane, and a click there would land nothing.
    fn show_space_for_a_drawing(&mut self) {
        let flat = matches!(self.world.session.read().view().view, qymcad_view::View::Flat(_));
        if flat && crate::panels::seat::waits(self) {
            let _lent = self.world.session.lend_view(qymcad_session::ViewLoan::Space);
        }
    }

    /// THE DIALOGS THE SESSION RAISED - the question about unsaved work, the offer of an autosave - opened in the
    /// shell.
    fn open_session_dialogs(&mut self) {
        let wanted: Vec<&'static str> = self
            .world
            .session
            .read()
            .dialogs()
            .iter()
            .map(|dialog| match dialog {
                Dialog::Unsaved(_) => dialogs::UNSAVED,
                Dialog::Recovery(_) => dialogs::RECOVERY,
                Dialog::SeatLost(_) => dialogs::SEAT_LOST,
            })
            .collect();
        let mut wanted = wanted;
        if self
            .world
            .session
            .read()
            .pending()
            .is_some_and(|pending| matches!(pending.question(), qymcad_session::PendingQuestion::Scale(_)))
        {
            wanted.push(crate::panels::landing::IMPORT_SCALE);
        }
        for id in wanted {
            let request = ShellRequest::Open(DialogId::new(id));
            if !self.hand.shell_asks.contains(&request) {
                self.hand.shell_asks.push(request);
            }
        }
    }

    /// END THE PROGRAM after its window closed: the session waits for its jobs, the plugins and the threads stop,
    /// and the run ends with how it ended.
    pub(crate) fn end(self) {
        let Program { world, hand } = self;
        let closing = hand.closing;
        let how = match closing {
            Closing::Ending(how) | Closing::Finishing { how, .. } => how,
            Closing::Open | Closing::Asking => EndedBy::Closed,
        };
        // The watch of the signals holds the lifecycle: it is stopped before the run ends.
        drop(hand);
        let crate::program::World { mut session, plugins, pool, lifecycle, mailbox, .. } = world;
        // a window gone while it still waited leaves the waiting to the end: a file being written is not cut off
        let cut_short = !matches!(closing, Closing::Ending(_));
        if cut_short {
            let intent = if how == EndedBy::Signal { CloseIntent::Signal } else { CloseIntent::Quit };
            let _closed = session.close(intent, CLOSE_WAIT);
        }
        drop(plugins);
        drop(mailbox);
        drop(session);
        // the jobs were waited for already, or are left: what still runs ends with the process; a window gone with
        // unsaved work asked about waited for none of them
        let _closed = pool.close(if cut_short { CLOSE_WAIT } else { LEAST_WAIT });
        if let Ok(lifecycle) = Arc::try_unwrap(lifecycle) {
            lifecycle.end(how);
        }
    }
}
