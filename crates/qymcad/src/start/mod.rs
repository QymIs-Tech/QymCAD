//! THE START OF THE PROGRAM: every owner made once, in the order their inputs need - the lifecycle of the run is
//! already going and the settings are already read when the program is made (the graphics needed both before the
//! window opened); then the words, the help, the thread pool, the kernel and its self-test, the session, the plugins,
//! the registry of the workbenches, the tool host, the look and the fonts.
//!
//! What the start learnt that the person should know - a settings file that could not be read and its defaults used,
//! a crash of the last run, a step down of the graphics, a plugin refused - is said on the board of the session. A
//! start that cannot go on (the kernel refused its self-test, the threads could not start) answers a
//! [`StartFailure`] in words, and the lifecycle comes back with it so the run ends with the reason in its journal.

pub(crate) mod graphics;
mod window_keeper;
mod window_texture;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

use qymcad_diag::{BuildStamp, CrashReport, Lifecycle, RunJournals, Started};
use qymcad_doc::{Producer, Refusal};
use qymcad_help::HelpIndex;
use qymcad_home::{Home, Os};
use qymcad_jobs::RunMode;
use qymcad_kernel_port::{DiagnosticSink, KernelFactory};
use qymcad_math::Point3;
use qymcad_notice::{Notice, Source};
use qymcad_occt::{OcctFactory, StartRefusal};
use qymcad_phrase::{Arg, Phrase, Said, Tone};
use qymcad_plugin_host::{Doors, Grants, LoadAsk, NoNet, PluginHost, PluginLimits, plugin_folder};
use qymcad_session::{FileRequest, Session, SessionStart};
use qymcad_settings::{BuildRun, KernelThreads, Opened, RanAs, Settings, StartScreen, StartWith};
use qymcad_shell::{DialogId, ShellRequest};
use qymcad_threads::{StartRefused, ThreadCount, ThreadPool};
use qymcad_tool::{RegistryError, ToolHost};
use qymcad_view::{
    Camera, Orbit, Scale, SceneExtent, ScreenPoint, ScreenRect, ScreenVec, StandardView, View, orbit_of, projection_of,
};
use qymcad_words::{Catalogue, KeyStyle, SystemLocale, Words};

use crate::doors::fonts::Fonts;
use crate::doors::os::SystemOs;
use crate::doors::plugin::{Mailbox, PluginDocs, PluginJournal, PluginWords};
use crate::look::Looks;
use crate::program::{Hand, Program, World};
use crate::registry;

pub(crate) use graphics::{Canvas, CardCanvas, Drawing, DrawnBy};
pub use window_keeper::WindowKeeper;
pub use window_texture::WindowTexture;

/// The scale the 3D view starts at, points a millimetre: a part of 100 mm stands a third of the height of a window of
/// 800 points. The view is fitted to the model as soon as it holds one.
const START_SCALE: f64 = 2.5;

/// The size of the window the program starts in, points: what the window opens at before it is laid out.
pub(crate) const START_WINDOW: ScreenVec = ScreenVec { x: 1280.0, y: 800.0 };

/// Whether the plugins of the person's folder are loaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PluginLoad {
    /// Every plugin of the person's plugin folder.
    PersonsFolder,
    /// None: a check that is not about plugins.
    Nothing,
}

/// WHY THE PROGRAM COULD NOT START, in words.
#[derive(Clone, Debug, PartialEq)]
pub enum StartFailure {
    /// The home of the person's files could not be found.
    Home(qymcad_home::Refusal),
    /// The pool of worker threads could not start.
    Threads(StartRefused),
    /// The kernel refused its self-test: it would fail silently, so no document is opened.
    Kernel(StartRefusal),
    /// A built-in workbench could not be made.
    Workbench(Notice),
    /// The built-in workbenches could not be registered.
    Registry {
        /// What the registry refused.
        errors: Vec<RegistryError>,
    },
    /// The session could not make its first document.
    Session(Refusal),
}

impl Said for StartFailure {
    fn phrase(&self) -> Phrase {
        match self {
            StartFailure::Home(refusal) => refusal.phrase(),
            StartFailure::Threads(refused) => refused.phrase(),
            StartFailure::Kernel(refused) => refused.phrase(),
            StartFailure::Workbench(cause) => cause.phrase.clone(),
            StartFailure::Registry { errors } => {
                errors.first().map_or_else(|| Phrase::new(qymcad_phrase::key!("start-failed-other")), Said::phrase)
            }
            StartFailure::Session(refusal) => refusal.phrase(),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            StartFailure::Home(_)
            | StartFailure::Threads(_)
            | StartFailure::Kernel(_)
            | StartFailure::Workbench(_)
            | StartFailure::Registry { .. }
            | StartFailure::Session(_) => Tone::Error,
        }
    }
}

/// WHAT THE PROGRAM IS STARTED FROM.
pub(crate) struct StartAsk {
    /// Where the person's files are.
    pub(crate) home: Home,
    /// The run, started before the window.
    pub(crate) started: Started,
    /// The settings, read before the window.
    pub(crate) opened: Opened,
    /// The system: the real one, or a check's recording.
    pub(crate) os: Arc<dyn Os>,
    /// The program's own system door, when the system is the real one.
    pub(crate) system: Option<Arc<SystemOs>>,
    /// The language of the system, when the settings follow it.
    pub(crate) locale: SystemLocale,
    /// What draws the 3D view.
    pub(crate) drawing: Drawing,
    /// Whether the plugins are loaded.
    pub(crate) plugins: PluginLoad,
    /// What this copy of the program is, for the check of updates.
    pub(crate) copy: crate::panels::updates::ThisCopy,
}

/// A start that could not go on: why, and the run to end with it.
pub(crate) struct FailedStart {
    /// Why.
    pub(crate) failure: StartFailure,
    /// The run, to end with the reason; none only when something still held it.
    pub(crate) lifecycle: Option<Lifecycle>,
}

impl Program {
    /// START THE PROGRAM from `ask`.
    ///
    /// # Errors
    /// [`FailedStart`]: why the program could not start, with the run to end.
    pub(crate) fn start(ask: StartAsk) -> Result<Program, Box<FailedStart>> {
        let lifecycle = Arc::new(ask.started.lifecycle);
        let shared = Arc::clone(&lifecycle);
        let rest = Rest {
            home: ask.home,
            run: ask.started.run,
            refused: ask.started.refused,
            opened: ask.opened,
            os: ask.os,
            system: ask.system,
            locale: ask.locale,
            drawing: ask.drawing,
            plugins: ask.plugins,
            copy: ask.copy,
        };
        assemble(shared, rest)
            .map_err(|failure| Box::new(FailedStart { failure, lifecycle: Arc::try_unwrap(lifecycle).ok() }))
    }
}

/// What the start reads besides the lifecycle.
struct Rest {
    home: Home,
    run: qymcad_home::RunId,
    refused: Vec<qymcad_home::Refusal>,
    opened: Opened,
    os: Arc<dyn Os>,
    system: Option<Arc<SystemOs>>,
    locale: SystemLocale,
    drawing: Drawing,
    plugins: PluginLoad,
    copy: crate::panels::updates::ThisCopy,
}

/// Every owner made, in order. Its locals are gone when it fails, so the lifecycle it was lent comes back whole.
fn assemble(lifecycle: Arc<Lifecycle>, rest: Rest) -> Result<Program, StartFailure> {
    let Opened { mut store, notes } = rest.opened;
    let settings = store.settings().clone();
    let catalogue = Arc::new(Catalogue::embedded());
    let words = Words::new(Arc::clone(&catalogue), &settings.general.language, &rest.locale, KeyStyle::native())
        .with_numbers(settings.general.numbers);
    lifecycle.language(words.language().clone());
    let mut said: Vec<Notice> = rest.refused.iter().map(|refusal| Notice::of(refusal)).collect();
    said.extend(notes.into_iter().map(|phrase| Notice { tone: Tone::Warning, phrase }));
    said.extend(rest.drawing.told());
    let pool = ThreadPool::start(threads_of(&settings)).map_err(StartFailure::Threads)?;
    let budget = pool.budget();
    let kernels: Arc<dyn KernelFactory> =
        Arc::new(OcctFactory::start(&budget, &DiagnosticSink::silent()).map_err(StartFailure::Kernel)?);
    let mut session = Session::new(SessionStart {
        run: rest.run,
        home: rest.home.clone(),
        general: settings.general.clone(),
        kernels,
        threads: budget.clone(),
        mode: RunMode::Threads { budget: budget.clone() },
        view: start_view(&settings),
        journal: Box::new(Arc::clone(&lifecycle)),
        diagnostics: DiagnosticSink::silent(),
        producer: Producer { build: BuildStamp::of_this_build().line() },
        now: Instant::now(),
        runs: Arc::new(RunJournals::of(&rest.home)),
    })
    .map_err(StartFailure::Session)?;
    // the unit last chosen for each format whose files name none, as the machine kept it between runs
    session.import_units_known(qymcad_session::ImportUnits::from_codes(&store.machine().import_units));
    let help = HelpIndex::embedded();
    let mailbox = Arc::new(Mailbox::new(&session, budget));
    let plugin_words = Arc::new(PluginWords::new(words.clone()));
    let plugins = match rest.plugins {
        PluginLoad::PersonsFolder => load_plugins(&rest.home, &mailbox, &plugin_words, &mut said),
        PluginLoad::Nothing => None,
    };
    let built_in = registry::built_in()?;
    let benches = registry::Benches { own: &built_in, plugins: plugins.as_ref() };
    let registry = registry::build(benches, &store.settings().add_ons, &words, &help, &mut said)?;
    let plugins_speak = !registry.words().is_empty();
    let catalogue = if plugins_speak { Arc::new(registry::catalogue_with_plugins(&registry)) } else { catalogue };
    let words = if plugins_speak {
        let words = Words::new(Arc::clone(&catalogue), &settings.general.language, &rest.locale, KeyStyle::native())
            .with_numbers(settings.general.numbers);
        plugin_words.speak(words.clone());
        words
    } else {
        words
    };
    said.extend(registry::settings_rows(&mut store, &registry));
    let tool_settings = registry::tool_defaults(&store, &registry);
    let tools = ToolHost::new(registry.tools());
    let looks = Looks::of(&rest.home, store.settings());
    said.extend(looks.told());
    let fonts = Fonts::of(&rest.home, &pool.budget());
    let shelves = crate::doors::shelves::ResourceShelves::of(&rest.home, looks.waker());
    said.extend(shelves.told());
    let mut program = Program {
        world: World {
            lifecycle,
            pool,
            store,
            catalogue,
            locale: rest.locale,
            words,
            help,
            looks,
            fonts,
            shelves,
            session,
            built_in,
            registry,
            plugins,
            mailbox,
            plugin_words,
            os: rest.os,
            system: rest.system,
            drawing: rest.drawing,
            switches: BTreeMap::new(),
            add_on: None,
            watched: crate::program::Watching::default(),
            laid: crate::laid::LaidNow::default(),
            laid_fit: crate::laid::LaidFit::Done,
            laid_seen: std::collections::BTreeSet::new(),
            laid_whole_at: None,
            tool_settings,
            section: None,
            named: crate::panels::named::NamedValues::default(),
            tree: crate::panels::tree::seen::TreeMemory::default(),
            updates: crate::panels::updates::Updates::new(&rest.copy),
        },
        hand: Hand::new(tools),
    };
    for notice in said {
        program.world.session.say(notice, Source::Program);
    }
    program.open_what_the_settings_name(&settings);
    Ok(program)
}

/// The worker threads the settings ask for.
fn threads_of(settings: &Settings) -> ThreadCount {
    match settings.general.kernel_threads {
        KernelThreads::AllButOne => ThreadCount::all_but_one(),
        KernelThreads::Exactly(count) => ThreadCount::new(usize::try_from(count).unwrap_or(usize::MAX)),
    }
}

/// THE PLUGINS of the person's plugin folder in `home`, their calls ending at the mailbox and the words; an engine
/// that could not start is said and leaves the program without plugins.
fn load_plugins(
    home: &Home,
    mailbox: &Arc<Mailbox>,
    words: &Arc<PluginWords>,
    said: &mut Vec<Notice>,
) -> Option<PluginHost> {
    let grants = Grants::default();
    let words_door: Arc<dyn qymcad_plugin_host::WordsDoor> = Arc::<PluginWords>::clone(words);
    let ask = LoadAsk {
        folders: vec![plugin_folder(home)],
        grants: &grants,
        limits: PluginLimits::FACTORY,
        doors: Doors {
            docs: Arc::new(PluginDocs::new(Arc::clone(mailbox))),
            words: words_door,
            net: Arc::new(NoNet),
            journal: Arc::new(PluginJournal),
        },
    };
    match PluginHost::load(&ask) {
        Ok(host) => Some(host),
        Err(refused) => {
            said.push(Notice::of(&refused));
            None
        }
    }
}

impl Program {
    /// THE FIRST DOCUMENT: an autosave of a run that died is offered back; the last project is opened when the
    /// settings ask for it and it is still there - but not by the first start of another build, which says so and
    /// starts empty, the project left in the recent files: a project the version before left can hang the start of
    /// this one. The build this start runs as is remembered on the machine; the start screen comes up when the
    /// settings ask for it.
    fn open_what_the_settings_name(&mut self, settings: &Settings) {
        self.tell_of_crashes();
        let build = BuildStamp::of_this_build().line();
        let run = self.world.store.machine().build_run(&build);
        let session = &mut self.world.session;
        let _looked = session.file(FileRequest::LookForRecovery);
        if settings.general.start_with == StartWith::LastProject
            && let Some(last) = self.world.store.machine().recent.files().first()
            && last.is_file()
        {
            if run == BuildRun::Same {
                let _opening = session.file(FileRequest::Open(last.clone()));
            } else {
                let name = last.file_name().map_or_else(|| last.display().to_string(), |n| n.to_string_lossy().into());
                let phrase = Phrase::new(qymcad_phrase::key!("start-new-version-empty")).with("name", Arg::Text(name));
                session.say(Notice { tone: Tone::Info, phrase }, Source::Program);
            }
        }
        let _saved = self.world.store.remember(|machine| machine.ran_as = RanAs::Build { line: build });
        // The start screen greets a blank slate; a project opening above makes it go by itself once it lands.
        if settings.general.start_screen == StartScreen::Shown {
            self.hand.start = crate::program::StartScreenState::ByItself;
            self.hand.shell_asks.push(ShellRequest::Open(DialogId::new(crate::panels::dialogs::START)));
        }
    }
}

impl Program {
    /// THE REPORTS OF RUNS THAT ENDED IN AN ERROR, said once: the window over everything names every report not shown
    /// yet, and closing it marks them seen (renamed, not deleted, so they can still be attached). Marked only on
    /// closing: a run that ends before the window is closed has not shown them, and the next start says them again.
    /// All of them in one window: one report a start made two crashes two starts and two windows, and a window that
    /// comes back every start is closed without being read.
    fn tell_of_crashes(&mut self) {
        let home = self.world.session.read().home().clone();
        self.hand.crashes = CrashReport::unseen(&home);
        if !self.hand.crashes.is_empty() {
            self.hand.shell_asks.push(ShellRequest::Open(DialogId::new(crate::panels::dialogs::CRASH)));
        }
    }
}

/// THE RUN OF A START THAT FAILED ENDS with a report of its reason written (the next start shows it) and the reason in
/// its journal. Reported behaviour: a machine with no graphics driver blinked and closed and left nothing in the crash
/// folder - the framework hands a failed start back as an error, never a panic, so no hook wrote it.
pub(crate) fn end_failed(lifecycle: Option<Lifecycle>, reason: &str) {
    if let Some(lifecycle) = lifecycle {
        // A report that cannot be written leaves the reason in the journal, which the report would have carried.
        if lifecycle.report(qymcad_diag::CrashCause::FailedStart { reason: reason.to_owned() }).is_err() {
            lifecycle.note(&qymcad_diag::JournalEvent::FailedStart { reason: reason.to_owned() });
        }
        lifecycle.end(qymcad_diag::EndedBy::FailedStart);
    }
}

/// THE VIEW THE PROGRAM STARTS WITH: the model seen from the corner of the home view, at the origin, by the lens the
/// settings name, over the window it opens in.
fn start_view(settings: &Settings) -> View {
    let scale = Scale::px_per_mm(START_SCALE);
    let orbit: Orbit = orbit_of(StandardView::Home);
    View::Space(Camera {
        frame: qymcad_math::Placement::IDENTITY,
        orbit,
        target: Point3::ORIGIN,
        scale,
        framed_at: scale,
        projection: projection_of(&settings.viewport),
        viewport: ScreenRect::at(ScreenPoint { x: 0.0, y: 0.0 }, START_WINDOW),
        scene: SceneExtent::Unmeasured,
    })
}

#[cfg(test)]
mod tests;
