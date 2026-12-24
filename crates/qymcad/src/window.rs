//! THE WINDOW: the program and the shell it is drawn through, run as one frame of the toolkit at a time - by the
//! toolkit's own loop in the live program ([`run`]), by a check through the harness. The process starts here: the
//! home, the lifecycle of the run, the settings, the graphics chosen and handed to the toolkit; a start that cannot go
//! on is said by the system's own message and ends the run with its reason.

use std::cell::{Cell, RefCell};
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use qymcad_diag::{BuildStamp, Lifecycle};
use qymcad_gpu::{AfterLoss, Health};
use qymcad_home::{Home, Os};
use qymcad_notice::Notice;
use qymcad_phrase::{Said, Tone};
use qymcad_settings::{Settings, SettingsStore};
use qymcad_shell::{LayoutNews, Shell, ShellChange, ShellRequest};
use qymcad_words::{Catalogue, KeyStyle, SystemLocale, Words};

use crate::ask::Ask;
use crate::doors::os::SystemOs;
use crate::panels::ProgramPanels;
use crate::panels::bench::BenchPanels;
use crate::program::Program;
use crate::program::benches::BenchesNews;
use crate::program::frame::CLOSE_WAIT;
use crate::start::graphics::{WindowCard, Windowing};
use crate::start::{Canvas, FailedStart, PluginLoad, START_WINDOW, StartAsk, StartFailure, WindowKeeper};

/// THE DECLARED PANELS AND CARDS of the workbenches that are on, registered with the shell in place of the ones it
/// held, the places the person kept restored over them: one door for the start and for an add-on switched.
fn register_benches(shell: &mut Shell<Ask>, registry: &qymcad_tool::Registry, settings: &Settings) -> Vec<Notice> {
    let benches = BenchPanels::of(registry);
    shell.withdraw(&qymcad_shell::Contribution::id(&benches));
    let mut refused = Vec::new();
    if let Err(refusal) = shell.register(&benches) {
        refused.push(Notice::of(&refusal));
    }
    let saved = crate::program::benches::saved_layout(settings);
    if let Err(refusal) = shell.request(ShellRequest::Layout(ShellChange::Restore(saved))) {
        refused.push(Notice::of(&refusal));
    }
    refused
}

/// THE PROGRAM AND ITS SHELL: what one frame of the toolkit runs.
pub(crate) struct Frontend {
    shell: Shell<Ask>,
    program: Option<Program>,
}

impl Frontend {
    /// The shell registered with the program's own places, cards and dialogs and with what the workbenches declared,
    /// the layout the person kept restored over it; the fonts and the look installed in `ctx`.
    pub(crate) fn new(program: Program, canvas: Canvas, ctx: &egui::Context) -> Frontend {
        let mut shell: Shell<Ask> = Shell::new();
        let settings: &Settings = program.world.store.settings();
        let own = ProgramPanels::new(canvas, program.world.pool.budget());
        let mut refused = Vec::new();
        if let Err(refusal) = shell.register(&own) {
            refused.push(Notice::of(&refusal));
        }
        refused.extend(register_benches(&mut shell, &program.world.registry, settings));
        crate::look::install_fonts(ctx);
        program.world.fonts.drawn_by(ctx);
        let mut program = program;
        for notice in refused {
            program.say(notice, qymcad_notice::Source::Window);
        }
        Frontend { shell, program: Some(program) }
    }

    /// ONE FRAME into the toolkit's root `ui`: the shell's phases with the program as their host, then what the
    /// program asked the shell, and the layout kept when the person changed it.
    pub(crate) fn frame(&mut self, ui: &mut egui::Ui) {
        let Some(program) = self.program.as_mut() else { return };
        if program.hand.benches == BenchesNews::Changed {
            program.hand.benches = BenchesNews::Kept;
            for notice in register_benches(&mut self.shell, &program.world.registry, program.world.store.settings()) {
                program.say(notice, qymcad_notice::Source::Window);
            }
        }
        let bar = crate::panels::panels_as_set(&program.world.store.settings().layout);
        for request in bar.into_iter().chain(std::mem::take(&mut program.hand.shell_asks)) {
            if let Err(refusal) = self.shell.request(request) {
                program.say(Notice::of(&refusal), qymcad_notice::Source::Window);
            }
        }
        let report = self.shell.frame(ui, program);
        if program.hand.listed.turn() {
            ui.ctx().request_repaint();
        }
        program.hand.layout = self.shell.layout().clone();
        if report.layout == LayoutNews::Changed {
            program.keep_layout(&self.shell.layout().saved());
        }
    }

    /// The program, to read.
    pub(crate) fn program(&self) -> Option<&Program> {
        self.program.as_ref()
    }

    /// The program, to hand a request of the window to its one door.
    pub(crate) fn program_mut(&mut self) -> Option<&mut Program> {
        self.program.as_mut()
    }

    /// The shell, to read.
    pub(crate) fn shell(&self) -> &Shell<Ask> {
        &self.shell
    }

    /// THE PROGRAM ENDED WITH NO WINDOW TO ASK IN: the work not saved is autosaved as it stands, and the autosave stays
    /// to be offered at the next start, as when the system ends the run.
    fn end_unseen(&mut self) {
        if let Some(program) = self.program.as_mut() {
            program.kept_unseen();
        }
        self.end();
    }

    /// END THE PROGRAM; a second end does nothing.
    pub(crate) fn end(&mut self) {
        if let Some(program) = self.program.take() {
            program.end();
        }
    }
}

/// WHAT THE NEXT WINDOW OF THE RUN OPENS WITH.
enum Waits {
    /// The start of the program: no window opened yet.
    Start(Box<StartAsk>),
    /// The program going on in another window: the card of the one before was lost.
    Moved(Moved),
}

/// The program a window left when its card was lost.
struct Moved {
    frontend: Box<Frontend>,
    window: LostWindow,
}

/// A window whose card was lost.
#[derive(Clone)]
struct LostWindow {
    /// The context of the toolkit: what the person sees open, scrolled and typed is in it.
    ctx: egui::Context,
    place: WindowPlace,
}

/// Where a window stood.
#[derive(Clone, Copy, Debug, Default)]
struct WindowPlace {
    size: Option<egui::Vec2>,
    corner: Option<egui::Pos2>,
    spread: Spread,
}

/// Whether a window fills the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Spread {
    /// It is as large as the person made it, as far as the system tells.
    #[default]
    Own,
    /// It fills the screen.
    Maximised,
}

impl WindowPlace {
    /// Where the window of `ctx` stands, as far as the system tells.
    fn of(ctx: &egui::Context) -> WindowPlace {
        ctx.input(|input| {
            let window = input.viewport();
            WindowPlace {
                size: window.inner_rect.map(|rect| rect.size()),
                corner: window.outer_rect.map(|rect| rect.min),
                spread: if window.maximized == Some(true) { Spread::Maximised } else { Spread::Own },
            }
        })
    }

    /// `builder` of a window standing there.
    fn on(self, builder: egui::ViewportBuilder) -> egui::ViewportBuilder {
        let builder = self.size.into_iter().fold(builder, egui::ViewportBuilder::with_inner_size);
        let builder = self.corner.into_iter().fold(builder, egui::ViewportBuilder::with_position);
        match self.spread {
            Spread::Own => builder,
            Spread::Maximised => builder.with_maximized(true),
        }
    }
}

/// THE PROGRAM IN A WINDOW: its frames, and its end with the window - or, when the card of the window is lost, the
/// window closed and the program left for the next one.
struct Windowed {
    frontend: Option<Frontend>,
    /// Where the program is left for the next window.
    waits: Rc<RefCell<Option<Waits>>>,
    /// The window as it stood when its card was lost.
    lost: Option<LostWindow>,
}

impl eframe::App for Windowed {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let Some(program) = self.frontend.as_mut().and_then(Frontend::program_mut) else { return };
        if let Health::Lost(_) = WindowKeeper::health(ctx, &program.world.lifecycle) {
            if self.lost.is_none() {
                // the work is on the disk before the window is let go: opening another may end the process
                program.world.session.autosave_waited(CLOSE_WAIT);
                self.lost = Some(LostWindow { ctx: ctx.clone(), place: WindowPlace::of(ctx) });
            }
            // the program draws no frame here any more, so nothing of it asks about unsaved work or holds the window
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            ctx.request_repaint();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if let (Some(frontend), None) = (self.frontend.as_mut(), &self.lost) {
            frontend.frame(ui);
        }
    }

    fn on_exit(&mut self) {
        let Some(mut frontend) = self.frontend.take() else { return };
        // a program that was closing in the frame its card was lost has nothing more to show
        let closes = frontend.program().is_some_and(Program::closes_now);
        match self.lost.take().filter(|_| !closes) {
            Some(window) => {
                let moved = Moved { frontend: Box::new(frontend), window };
                *self.waits.borrow_mut() = Some(Waits::Moved(moved));
            }
            None => frontend.end(),
        }
    }
}

/// THE PROCESS from its start to its end.
pub(crate) fn run() -> ExitCode {
    let english = Words::new(
        Arc::new(Catalogue::embedded()),
        &qymcad_phrase::LanguageChoice::Chosen(qymcad_phrase::LanguageCode::english()),
        &SystemLocale::of_this_machine(),
        KeyStyle::native(),
    );
    let system = Arc::new(SystemOs::new(english));
    let home = match Home::of_this_user() {
        Ok(home) => home,
        Err(refusal) => {
            tell(system.as_ref(), &StartFailure::Home(refusal));
            return ExitCode::FAILURE;
        }
    };
    let started = Lifecycle::start(&home, BuildStamp::of_this_build());
    let opened = SettingsStore::open(home.clone());
    let locale = SystemLocale::of_this_machine();
    system.speak(
        Words::new(
            Arc::new(Catalogue::embedded()),
            &opened.store.settings().general.language,
            &locale,
            KeyStyle::native(),
        )
        .with_numbers(opened.store.settings().general.numbers),
    );
    let windowing = Rc::new(Windowing::of(&started.previous.events, &opened.store, &started.lifecycle));
    let failed: Rc<RefCell<Option<FailedStart>>> = Rc::new(RefCell::new(None));
    let os: Arc<dyn Os> = Arc::<SystemOs>::clone(&system);
    let waits = Rc::new(RefCell::new(Some(Waits::Start(Box::new(StartAsk {
        home,
        started,
        opened,
        os,
        system: Some(Arc::clone(&system)),
        locale,
        drawing: crate::start::Drawing::processor(),
        plugins: PluginLoad::PersonsFolder,
        copy: crate::panels::updates::ThisCopy::of_this_process(),
    })))));
    let ran = open_windows(&windowing, &waits, &failed);
    if let Some(FailedStart { failure, lifecycle }) = failed.borrow_mut().take() {
        let message = Notice { tone: failure.tone(), phrase: failure.phrase() };
        system.tell_until(&message, &|| signalled(lifecycle.as_ref()));
        crate::start::end_failed(lifecycle, &format!("{:?}", failure.phrase()));
        return ExitCode::FAILURE;
    }
    let left = waits.borrow_mut().take();
    match left {
        // The window never opened: the toolkit failed before the program was made.
        Some(Waits::Start(ask)) => {
            let reason = ran.err().map(|error| error.to_string()).unwrap_or_default();
            let lifecycle = ask.started.lifecycle;
            system.tell_until(&told(qymcad_phrase::key!("start-failed-other")), &|| signalled(Some(&lifecycle)));
            crate::start::end_failed(Some(lifecycle), &reason);
            ExitCode::FAILURE
        }
        // The card of the last window was lost, and none opened after it.
        Some(Waits::Moved(Moved { mut frontend, window: _ })) => {
            frontend.end_unseen();
            system.tell(told(qymcad_phrase::key!("window-card-lost")));
            ExitCode::FAILURE
        }
        None => ran.map_or(ExitCode::FAILURE, |()| ExitCode::SUCCESS),
    }
}

/// An error in the words of `key`, for the system's own message.
fn told(key: qymcad_phrase::Key) -> Notice {
    Notice { tone: Tone::Error, phrase: qymcad_phrase::Phrase::new(key) }
}

/// THE ICON OF THE WINDOW, the picture of the start page: with none given the toolkit puts its own on the task bar of
/// Windows and over the icon of the bundle in the Dock of macOS.
#[must_use]
pub fn window_icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(crate::panels::work::LOGO).unwrap_or_default()
}

/// THE WINDOWS OPENED, as many as it takes: a window that did not open on the adapter planned is opened again on the
/// next one in the same run, one whose card was lost is opened again where it stood, on the adapter the graphics of the
/// run say ([`qymcad_gpu::WindowChoice::lost`]): every turn but the first loss leaves one adapter out, so the turns
/// end. The toolkit keeps its loop of events between two windows. What the window that opens takes out of `waits` is a
/// start or the program the last one left; a start the program refused lands in `failed`. What is still in `waits` at
/// the end opened no window.
fn open_windows(
    windowing: &Rc<Windowing>,
    waits: &Rc<RefCell<Option<Waits>>>,
    failed: &Rc<RefCell<Option<FailedStart>>>,
) -> eframe::Result {
    loop {
        let before = match waits.borrow().as_ref() {
            Some(Waits::Moved(moved)) => Some(moved.window.clone()),
            Some(Waits::Start(_)) | None => None,
        };
        let since: Rc<Cell<Option<Instant>>> = Rc::default();
        let opening = Opening {
            windowing: Rc::clone(windowing),
            waits: Rc::clone(waits),
            failed: Rc::clone(failed),
            since: Rc::clone(&since),
        };
        let ran = eframe::run_native_ext(
            qymcad_home::APP_ID,
            window_options(windowing, before.as_ref().map(|window| window.place).unwrap_or_default()),
            before.map(|window| window.ctx),
            Box::new(move |creation| opening.shown_in(creation)),
        );
        if failed.borrow().is_some() || waits.borrow().is_none() {
            return ran;
        }
        let event = match (since.get(), &ran) {
            (Some(since), _) => match windowing.lost(since.elapsed()) {
                AfterLoss::AsBefore => continue,
                AfterLoss::WithoutIt(event) => Some(event),
                AfterLoss::Nowhere => None,
            },
            (None, Ok(())) => windowing.refuse("the window did not open"),
            (None, Err(error)) => windowing.refuse(&error.to_string()),
        };
        let Some(event) = event else { return ran };
        match waits.borrow().as_ref() {
            Some(Waits::Start(ask)) => ask.started.lifecycle.note(&event),
            Some(Waits::Moved(moved)) => {
                if let Some(program) = moved.frontend.program() {
                    program.world.lifecycle.note(&event);
                }
            }
            None => {}
        }
    }
}

/// What the toolkit opens a window with: the size of a start, or where the window before stood (`place`).
fn window_options(windowing: &Windowing, place: WindowPlace) -> eframe::NativeOptions {
    let start = egui::vec2(qymcad_math::single(START_WINDOW.x), qymcad_math::single(START_WINDOW.y));
    let builder = egui::ViewportBuilder::default().with_inner_size(start).with_icon(window_icon());
    let mut options = eframe::NativeOptions {
        viewport: place.on(builder),
        renderer: eframe::Renderer::Wgpu,
        persist_window: false,
        persistence_path: None,
        ..eframe::NativeOptions::default()
    };
    options.wgpu_options.wgpu_setup = windowing.setup();
    options
}

/// A window being opened: what the toolkit asks the program for once the window has its device.
struct Opening {
    windowing: Rc<Windowing>,
    waits: Rc<RefCell<Option<Waits>>>,
    failed: Rc<RefCell<Option<FailedStart>>>,
    /// When the window opened, told to the loop that opens them.
    since: Rc<Cell<Option<Instant>>>,
}

impl Opening {
    /// The program shown in the window of `creation`: started, or going on from the window before. The view of a
    /// program going on is drawn by the processor from its first frame: its renderer finds its device lost, as it does
    /// with a card lost under it alone.
    ///
    /// # Errors
    /// [`StartRefused`] where the program did not start; why is left in `failed`.
    fn shown_in(
        self,
        creation: &eframe::CreationContext<'_>,
    ) -> Result<Box<dyn eframe::App>, Box<dyn std::error::Error + Send + Sync>> {
        let waiting = self.waits.borrow_mut().take();
        let card = creation.wgpu_render_state.as_ref().map(WindowCard::of);
        let frontend = match waiting {
            None => return Err(Box::new(StartRefused { words: String::new() })),
            Some(Waits::Moved(Moved { mut frontend, window: _ })) => {
                if let Some(program) = frontend.program_mut() {
                    // the new window has no title yet
                    program.hand.title = None;
                }
                *frontend
            }
            Some(Waits::Start(mut ask)) => {
                let chosen = self.windowing.canvas(card.as_ref(), &ask.opened.store);
                ask.drawing = chosen.drawing;
                match Program::start(*ask) {
                    Ok(program) => Frontend::new(program, chosen.canvas, &creation.egui_ctx),
                    Err(failure) => {
                        let words = format!("{:?}", failure.failure.phrase());
                        *self.failed.borrow_mut() = Some(*failure);
                        return Err(Box::new(StartRefused { words }));
                    }
                }
            }
        };
        if let Some(card) = &card {
            WindowKeeper::keep(&creation.egui_ctx, &card.gpu);
        }
        self.since.set(Some(Instant::now()));
        Ok(Box::new(Windowed { frontend: Some(frontend), waits: self.waits, lost: None }))
    }
}

/// Whether a signal of the system asked the run to end.
fn signalled(lifecycle: Option<&Lifecycle>) -> bool {
    lifecycle.is_some_and(|lifecycle| lifecycle.end_asked() == qymcad_diag::EndAsked::BySignal)
}

/// THE START WITHOUT A WINDOW, for a check of the built program: every owner made as the window's start makes them -
/// home, run, settings, words, threads, the kernel and its self-test, the session, the plugins, the registry - then
/// ended. Nothing is shown: a failure is written to the run's journal and answered by the exit code, never by a box a
/// check's machine has nobody to close.
pub(crate) fn check_start() -> ExitCode {
    let Ok(home) = Home::of_this_user() else { return ExitCode::FAILURE };
    let started = Lifecycle::start(&home, BuildStamp::of_this_build());
    let opened = SettingsStore::open(home.clone());
    let os: Arc<dyn Os> = Arc::new(qymcad_home::Recording::new());
    let ask = StartAsk {
        home,
        started,
        opened,
        os,
        system: None,
        locale: SystemLocale::of_this_machine(),
        drawing: crate::start::Drawing::processor(),
        plugins: PluginLoad::PersonsFolder,
        copy: crate::panels::updates::ThisCopy::of_this_process(),
    };
    match Program::start(ask) {
        Ok(program) => {
            program.end();
            ExitCode::SUCCESS
        }
        Err(failed) => {
            let FailedStart { failure, lifecycle } = *failed;
            crate::start::end_failed(lifecycle, &format!("{:?}", failure.phrase()));
            ExitCode::FAILURE
        }
    }
}

/// Say why the program could not start, by the system's own message: there is no window to say it in.
fn tell(system: &SystemOs, failure: &StartFailure) {
    system.tell(Notice { tone: failure.tone(), phrase: failure.phrase() });
}

/// The toolkit's error of a start the program refused: the reason is said by the system's message, not by the toolkit.
#[derive(Debug)]
struct StartRefused {
    words: String,
}

impl std::fmt::Display for StartRefused {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.words)
    }
}

impl std::error::Error for StartRefused {}
