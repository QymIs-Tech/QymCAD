//! THE WINDOW: the program and the shell it is drawn through, run as one frame of the toolkit at a time - by the
//! toolkit's own loop in the live program ([`run`]), by a check through the harness. The process starts here: the
//! home, the lifecycle of the run, the settings, the graphics chosen and handed to the toolkit; a start that cannot go
//! on is said by the system's own message and ends the run with its reason.

use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;

use qymcad_diag::{BuildStamp, Lifecycle};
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
use crate::start::graphics::Windowing;
use crate::start::{Canvas, FailedStart, PluginLoad, START_WINDOW, StartAsk, StartFailure};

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

    /// END THE PROGRAM; a second end does nothing.
    pub(crate) fn end(&mut self) {
        if let Some(program) = self.program.take() {
            program.end();
        }
    }
}

impl eframe::App for Frontend {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.frame(ui);
    }

    fn on_exit(&mut self) {
        self.end();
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
    let pending = Rc::new(RefCell::new(Some(StartAsk {
        home,
        started,
        opened,
        os,
        system: Some(Arc::clone(&system)),
        locale,
        drawing: crate::start::Drawing::processor(),
        plugins: PluginLoad::PersonsFolder,
        copy: crate::panels::updates::ThisCopy::of_this_process(),
    })));
    let ran = open_window(&windowing, &pending, &failed);
    if let Some(FailedStart { failure, lifecycle }) = failed.borrow_mut().take() {
        let message = Notice { tone: failure.tone(), phrase: failure.phrase() };
        system.tell_until(&message, &|| signalled(lifecycle.as_ref()));
        crate::start::end_failed(lifecycle, &format!("{:?}", failure.phrase()));
        return ExitCode::FAILURE;
    }
    // The window never opened: the toolkit failed before the program was made.
    if let Some(ask) = pending.borrow_mut().take() {
        let reason = ran.err().map(|error| error.to_string()).unwrap_or_default();
        let lifecycle = ask.started.lifecycle;
        let message =
            Notice { tone: Tone::Error, phrase: qymcad_phrase::Phrase::new(qymcad_phrase::key!("start-failed-other")) };
        system.tell_until(&message, &|| signalled(Some(&lifecycle)));
        crate::start::end_failed(Some(lifecycle), &reason);
        return ExitCode::FAILURE;
    }
    match ran {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

/// THE ICON OF THE WINDOW, the picture of the start page: with none given the toolkit puts its own on the task bar of
/// Windows and over the icon of the bundle in the Dock of macOS.
#[must_use]
pub fn window_icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(crate::panels::work::LOGO).unwrap_or_default()
}

/// THE WINDOW OPENED, as many times as it takes: a window that did not open on the adapter planned is opened again on
/// the next one in the same run - the toolkit keeps its loop of events between two windows - each turn leaving one
/// adapter out, so the turns end. The start asked of `pending` is taken by the window that opens; a start the program
/// refused lands in `failed`.
fn open_window(
    windowing: &Rc<Windowing>,
    pending: &Rc<RefCell<Option<StartAsk>>>,
    failed: &Rc<RefCell<Option<FailedStart>>>,
) -> eframe::Result {
    loop {
        let mut options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([qymcad_math::single(START_WINDOW.x), qymcad_math::single(START_WINDOW.y)])
                .with_icon(window_icon()),
            renderer: eframe::Renderer::Wgpu,
            persist_window: false,
            persistence_path: None,
            ..eframe::NativeOptions::default()
        };
        options.wgpu_options.wgpu_setup = windowing.setup();
        let failed_in = Rc::clone(failed);
        let pending_in = Rc::clone(pending);
        let windowing_in = Rc::clone(windowing);
        let ran = eframe::run_native(
            qymcad_home::APP_ID,
            options,
            Box::new(move |creation| {
                let Some(mut ask) = pending_in.borrow_mut().take() else {
                    return Err(Box::new(StartRefused { words: String::new() }));
                };
                let chosen = windowing_in.canvas(creation.wgpu_render_state.as_ref(), &ask.opened.store);
                ask.drawing = chosen.drawing;
                match Program::start(ask) {
                    Ok(program) => Ok(Box::new(Frontend::new(program, chosen.canvas, &creation.egui_ctx))),
                    Err(failure) => {
                        let words = format!("{:?}", failure.failure.phrase());
                        *failed_in.borrow_mut() = Some(*failure);
                        Err(Box::new(StartRefused { words }))
                    }
                }
            }),
        );
        let not_opened = ran.is_err() && failed.borrow().is_none() && pending.borrow().is_some();
        if !not_opened {
            return ran;
        }
        let reason = ran.as_ref().err().map(ToString::to_string).unwrap_or_default();
        let Some(event) = windowing.refuse(&reason) else { return ran };
        if let Some(ask) = pending.borrow().as_ref() {
            ask.started.lifecycle.note(&event);
        }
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
