//! THE PROGRAM: one value owning every owner of the running program - the session, the registry of the workbenches,
//! the tool in hand, the plugins, the words, the settings, the home, the lifecycle - and nothing that one of them
//! owns. It is the read view the panels draw from ([`qymcad_shell::PanelView`]) and the host of the shell's frame
//! ([`frame`]); a request of the window is answered in one place ([`route`]); the tool in hand is driven and its
//! effects carried out in another ([`tool`]).
//!
//! It is split in two by what changes it: [`World`] holds the owners a request changes through their doors, [`Hand`]
//! the tool in hand and what the frame keeps between frames. A tool's host is handed a read view of the world while it
//! is changed itself, and the two halves let that be one borrow of each.

pub(crate) mod benches;
pub(crate) mod copying;
pub(crate) mod expand;
pub(crate) mod files;
pub(crate) mod frame;
pub(crate) mod held;
pub(crate) mod keys;
pub(crate) mod rescale;
pub(crate) mod route;
mod said;
pub(crate) mod seats;
pub(crate) mod tool;
pub(crate) mod tree;
pub(crate) mod unlink;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

use qymcad_diag::{FrameMeter, Lifecycle};
use qymcad_doc::{AnyId, DocRev, Id, SketchRec};
use qymcad_help::HelpIndex;
use qymcad_home::Os;
use qymcad_plugin_host::PluginHost;
use qymcad_scene::SectionPlane;
use qymcad_session::Session;
use qymcad_settings::SettingsStore;
use qymcad_shell::{PanelView, ShellRequest};
use qymcad_threads::ThreadPool;
use qymcad_tool::{
    BenchView, Lit, PathSwitchRef, PathSwitches, PreviewJob, Registry, ToolHost, ToolSettings, WorkbenchId,
};
use qymcad_words::Words;

use crate::doors::fonts::Fonts;
use crate::doors::os::SystemOs;
use crate::doors::plugin::{Mailbox, PluginWords};
use crate::look::Looks;
use crate::start::Drawing;

/// THE PROGRAM. The read view of every panel: a panel reaches it by `(view as &dyn Any).downcast_ref::<Program>()`
/// and changes it only by the requests it returns.
pub(crate) struct Program {
    /// The owners a request changes.
    pub(crate) world: World,
    /// The tool in hand and the frame's own memory.
    pub(crate) hand: Hand,
}

impl PanelView for Program {}

/// The document and the revision of its derived data the workbenches were asked at.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct WatchedAt {
    /// The key of the document.
    pub(crate) doc: qymcad_doc::DocKey,
    /// The revision of its derived data.
    pub(crate) rev: qymcad_rebuild::DerivedRev,
}

/// What the workbenches saw standing after a rebuild, and the revision it was asked at.
#[derive(Default)]
pub(crate) struct Watching {
    /// The document and the revision of its derived data last asked at: a revision number alone may come again with
    /// another document.
    pub(crate) at: Option<WatchedAt>,
    /// What stood then, under the workbench that saw it.
    pub(crate) standing: Vec<qymcad_tool::Owned<qymcad_tool::Watched>>,
}

/// THE OWNERS OF THE RUNNING PROGRAM.
pub(crate) struct World {
    /// The run: its journal, its lock, its end. Shared with the session, which writes the journal through it.
    pub(crate) lifecycle: Arc<Lifecycle>,
    /// The one pool of worker threads of the program.
    pub(crate) pool: ThreadPool,
    /// The settings and the machine's memory.
    pub(crate) store: SettingsStore,
    /// The catalogue the words are said from.
    pub(crate) catalogue: Arc<qymcad_words::Catalogue>,
    /// The language of the system the program started on: what the words follow while the settings follow the
    /// system, at the start and at every change of the language alike.
    pub(crate) locale: qymcad_words::SystemLocale,
    /// The words of the interface.
    pub(crate) words: Words,
    /// The help articles.
    pub(crate) help: HelpIndex,
    /// The colours, the icons and the schemes.
    pub(crate) looks: Looks,
    /// The fonts a tool writes with.
    pub(crate) fonts: Fonts,
    /// The person's shelf of resources a workbench reads.
    pub(crate) shelves: crate::doors::shelves::ResourceShelves,
    /// The open document and its doors.
    pub(crate) session: Session,
    /// The built-in workbenches, made once for the run: a registry built again takes the same ones.
    pub(crate) built_in: Vec<Arc<dyn qymcad_tool::Workbench>>,
    /// What every workbench contributes.
    pub(crate) registry: Registry,
    /// The plugins, when their engine started.
    pub(crate) plugins: Option<PluginHost>,
    /// Where the plugins' threads post what they ask the session.
    pub(crate) mailbox: Arc<Mailbox>,
    /// The words the plugins are said in.
    pub(crate) plugin_words: Arc<PluginWords>,
    /// The system: file chooser, messages, opening a file.
    pub(crate) os: Arc<dyn Os>,
    /// The program's own system door, when the system is the real one: it is told when the language changes.
    pub(crate) system: Option<Arc<SystemOs>>,
    /// What draws the 3D view this run.
    pub(crate) drawing: Drawing,
    /// The switches of the path bar as the person set them.
    pub(crate) switches: BTreeMap<PathSwitchRef, Lit>,
    /// The add-on chosen on the path bar to work in (the Machining), view state of the window: kept while the program
    /// runs, never saved, let go when the add-on is switched off.
    pub(crate) add_on: Option<WorkbenchId>,
    /// What the workbenches saw standing after the last rebuild, and the revision of the derived data they were asked
    /// at: each said once, when it first stood ([`qymcad_tool::Workbench::after_rebuild`]).
    pub(crate) watched: Watching,
    /// What the workbench worked in lays in the view this frame, made once at the start of the frame.
    pub(crate) laid: crate::laid::LaidNow,
    /// Whether the view waits to be framed on what the add-on entered lays.
    pub(crate) laid_fit: crate::laid::LaidFit,
    /// The copies of parts the add-on laid since it was entered: one laid again after a tick hid it is no part brought
    /// in, and moves no camera.
    pub(crate) laid_seen: std::collections::BTreeSet<crate::laid::SeenCopy>,
    /// The revision of the document as its whole plate was last looked at: a machine let go leaves it, one applied
    /// makes another.
    pub(crate) laid_whole_at: Option<DocRev>,
    /// The defaults and the memory of the tools.
    pub(crate) tool_settings: ToolSettings,
    /// The section of the view a tool asked for.
    pub(crate) section: Option<SectionPlane>,
    /// The named values of the document a formula field offers, worked out once per revision.
    pub(crate) named: crate::panels::named::NamedValues,
    /// The one memory of the tree of the context read.
    pub(crate) tree: crate::panels::tree::seen::TreeMemory,
    /// The check for a newer version.
    pub(crate) updates: crate::panels::updates::Updates,
}

/// THE TOOL IN HAND AND THE FRAME'S OWN MEMORY.
pub(crate) struct Hand {
    /// The one place a tool is held.
    pub(crate) tools: ToolHost,
    /// Whether the workbenches were built again since the window last registered their panels.
    pub(crate) benches: benches::BenchesNews,
    /// The previews the session answered "not yet": asked again every frame until answered.
    pub(crate) previews: Vec<PreviewJob>,
    /// What waits for the copies of heavy meshes to be written: asked again every frame until it is carried out.
    pub(crate) copying: copying::Copying,
    /// The file chooser open now, and what its path is for.
    pub(crate) choosing: Option<route::Choosing>,
    /// What the program asks the shell, applied by the window after the frame.
    pub(crate) shell_asks: Vec<ShellRequest>,
    /// The title of the window as last sent.
    pub(crate) title: Option<String>,
    /// The count of replacements of the document last seen ([`qymcad_session::SessionView::replaced`]): a count
    /// moved on since puts the tool in hand down.
    pub(crate) document: u64,
    /// The frames drawn, for the journal.
    pub(crate) meter: FrameMeter,
    /// Whether the program is ending, and how.
    pub(crate) closing: frame::Closing,
    /// The head revision the plugins were last told of.
    pub(crate) told_head: Option<DocRev>,
    /// The fingerprint of the look the toolkit was last given, with the interface scale.
    pub(crate) look_shown: Option<crate::look::Shown>,
    /// When the last frame began.
    pub(crate) last_frame: Instant,
    /// Where the pointer was last over the view, as the tool in hand was told.
    pub(crate) pointer: Option<qymcad_tool::Pick>,
    /// The toolkit the program draws in, for the requests answered after the drawing (close the window, a repaint).
    pub(crate) ctx: Option<egui::Context>,
    /// The watch that wakes the window when a signal of the system asks the end.
    pub(crate) end_watch: Option<qymcad_threads::ServiceHandle>,
    /// The record whose row of the tree is being renamed in place.
    pub(crate) renaming: Option<qymcad_doc::ItemRef>,
    /// The work plane waiting for the face it is offset from ([`crate::panels::plane_face`]).
    pub(crate) plane_face: Option<Id<qymcad_doc::PlaneRec>>,
    /// The field of words of the tool in hand the window of the fonts writes the face chosen into, while it is open.
    pub(crate) font_for: Option<qymcad_tool::FieldKey>,
    /// The records and bodies the question before a delete asks about, while it is open.
    pub(crate) deleting: Vec<qymcad_doc::ItemRef>,
    /// The move of a tied component held for the question "Unlink?", while it is open.
    pub(crate) unlinking: Option<unlink::Unlinking>,
    /// What is done only after a yes, held while its question is open.
    pub(crate) held: Option<held::Held>,
    /// The export whose detail the window of the details asks, while it is open.
    pub(crate) mesh_export: Option<crate::ask::ExportChoice>,
    /// The layout of the panels as the shell laid the last frame: the menu of panels reads which are shown.
    pub(crate) layout: qymcad_shell::Layout,
    /// How the start screen stands.
    pub(crate) start: StartScreenState,
    /// The article of the help last asked for from outside the help (the start screen's lesson, F1).
    pub(crate) article: Option<ArticleAsked>,
    /// The page of the settings last asked for by a door other than the settings' own (the menu's keyboard
    /// shortcuts open the settings on the keys).
    pub(crate) settings_page: Option<SettingsAsked>,
    /// The file of the document last put among the recent files.
    pub(crate) remembered: Option<std::path::PathBuf>,
    /// The expansion of a pick in work: the item last given to the tool in hand, or a seam waiting for its second face.
    pub(crate) expanding: Option<expand::Expanding>,
    /// The crash reports the start found unseen, newest first: the window that says the last run ended in an error
    /// shows them until it is closed, and only its closing marks them seen.
    pub(crate) crashes: Vec<qymcad_diag::CrashReport>,
    /// Whether the person asked to draw as usual from the next start.
    pub(crate) back_to_normal: BackToNormal,
    /// The record the item of a list under the pointer stands for, lit in the view.
    pub(crate) listed: Listed,
    /// The record a glyph of the view under the pointer stands for (a joint), as the frame before found it: the item of
    /// a list that stands for it is drawn lit, as the released list lit the row of the glyph the pointer was over.
    pub(crate) pointed: Option<AnyId>,
    /// The component last asked to be saved as a part of the library, with its picture: the window of the saving
    /// reads it.
    pub(crate) saving_part: Option<crate::panels::save_part::SavePartAsked>,
    /// The import last asked to be scaled again, while its window asks.
    pub(crate) rescaling: Option<rescale::Rescaling>,
    /// The step of "Select other" its keys asked last, for the view.
    pub(crate) other: OtherKeys,
}

/// THE STEPS OF "SELECT OTHER" ITS KEYS ASKED, numbered so the view takes each once.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct OtherKeys {
    /// The last asking.
    pub(crate) last: qymcad_viewport::OtherAsked,
}

impl OtherKeys {
    /// A step asked by a key.
    pub(crate) fn asked(&mut self, step: qymcad_viewport::OtherStep) {
        self.last = qymcad_viewport::OtherAsked { number: self.last.number.wrapping_add(1), step: Some(step) };
    }
}

/// THE RECORD AN ITEM OF A LIST UNDER THE POINTER STANDS FOR: gathered while the panels are drawn, shown by the view
/// from the frame after, so an item the pointer left lets it go.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Listed {
    /// What the view lights.
    shown: Option<AnyId>,
    /// What the panels of this frame found under the pointer.
    found: Option<AnyId>,
}

impl Listed {
    /// What the view lights.
    pub(crate) fn shown(&self) -> Option<AnyId> {
        self.shown
    }

    /// An item of a list under the pointer standing for `record`.
    pub(crate) fn found(&mut self, record: AnyId) {
        self.found = Some(record);
    }

    /// The frame drawn: what it found is what the view lights next; whether that changed, for a repaint.
    pub(crate) fn turn(&mut self) -> bool {
        let found = self.found.take();
        let changed = found != self.shown;
        self.shown = found;
        changed
    }
}

/// WHETHER THE NEXT START DRAWS AS USUAL after starts that stepped the graphics down, as the person asked in the
/// settings: asked once, the settings say so instead of offering the button again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BackToNormal {
    /// Not asked: the next start takes the step the ladder gives.
    NotAsked,
    /// Asked: the journal holds the first step for the next start to read back.
    Asked,
}

/// AN ARTICLE OF THE HELP ASKED FOR, numbered so the help tells a new asking of the same article from the old one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ArticleAsked {
    /// The article.
    pub(crate) article: qymcad_help::ArticleId,
    /// The how-many-th asking it is.
    pub(crate) number: u64,
}

/// A page of the settings asked for, and the how-many-th asking it is: the settings window follows each asking once,
/// and the person's clicks in its list after that.
pub(crate) struct SettingsAsked {
    /// The page.
    pub(crate) page: qymcad_settings::PageId,
    /// The group of the page, when only it is shown.
    pub(crate) group: Option<qymcad_phrase::Key>,
    /// The how-many-th asking it is.
    pub(crate) number: u64,
}

/// HOW THE START SCREEN STANDS: it comes up by itself on a blank document and goes as soon as the document holds
/// anything, never to come back by itself; asked for from the menu, it stands even over work until it is closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StartScreenState {
    /// Not shown.
    Closed,
    /// Shown by itself, while the document is blank.
    ByItself,
    /// Shown because the person asked for it.
    Asked,
}

impl Hand {
    /// The frame's memory at start, holding `tools`.
    pub(crate) fn new(tools: ToolHost) -> Hand {
        Hand {
            tools,
            benches: benches::BenchesNews::Kept,
            previews: Vec::new(),
            copying: copying::Copying::default(),
            choosing: None,
            shell_asks: Vec::new(),
            title: None,
            document: 0,
            meter: FrameMeter::default(),
            closing: frame::Closing::Open,
            told_head: None,
            look_shown: None,
            last_frame: Instant::now(),
            pointer: None,
            ctx: None,
            end_watch: None,
            renaming: None,
            plane_face: None,
            font_for: None,
            deleting: Vec::new(),
            unlinking: None,
            held: None,
            mesh_export: None,
            layout: qymcad_shell::Layout::default(),
            start: StartScreenState::Closed,
            article: None,
            settings_page: None,
            remembered: None,
            expanding: None,
            crashes: Vec::new(),
            back_to_normal: BackToNormal::NotAsked,
            listed: Listed::default(),
            pointed: None,
            saving_part: None,
            rescaling: None,
            other: OtherKeys::default(),
        }
    }
}

impl World {
    /// Hand `act` what the workbenches read of where the person stands, with `held` the records the tool in hand holds
    /// ([`tool::held_records`]).
    pub(crate) fn with_bench<R>(&self, held: &tool::Holding, act: impl FnOnce(&BenchView<'_>) -> R) -> R {
        tool::with_views(self, held, |_host, bench| act(bench))
    }

    /// WHETHER THE CAD IS WORKED IN: no add-on is chosen on the path bar. The tree of the document and the program's
    /// cards of the properties stand only then; an add-on worked in shows its own panels in their places.
    pub(crate) fn in_cad(&self) -> bool {
        self.add_on.is_none()
    }

    /// Whether the add-on `id` is switched on: the one test of an add-on that may be worked in.
    pub(crate) fn add_on_lit(&self, id: &WorkbenchId) -> bool {
        self.registry.add_ons().iter().any(|row| row.id == *id && row.lit == Lit::On)
    }

    /// The workbench worked in now: the first one that claims where the person stands.
    pub(crate) fn active_bench(&self) -> Option<WorkbenchId> {
        // a claim reads where the person stands, never what a tool holds
        self.with_bench(&tool::Holding::default(), |view| self.registry.active(view))
    }

    /// The sketch open for editing, as the session holds it - the one truth of it - while the document still holds it.
    pub(crate) fn sketch(&self) -> Option<Id<SketchRec>> {
        let read = self.session.read();
        read.sketch_scope().filter(|sketch| read.doc().sketch(*sketch).is_some())
    }

    /// The switches of the path bar, as a tool reads them.
    pub(crate) fn path_switches(&self) -> PathSwitches {
        PathSwitches::of(self.registry.path_switches(), &self.switches, &self.store)
    }
}

impl Program {
    /// The program read by a panel through the shell's view.
    pub(crate) fn of(view: &dyn PanelView) -> Option<&Program> {
        let any: &dyn std::any::Any = view;
        any.downcast_ref::<Program>()
    }
}
