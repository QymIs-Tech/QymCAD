//! THE REQUEST TYPE OF THE PROGRAM: what a panel, a dialog, a key or the 3D view asks the program, answered after the
//! drawing of the frame in one place ([`crate::program`]'s apply phase). The one job owned here: name every request
//! that crosses from the window into the program, so nothing of the window writes the program directly.
//!
//! `Ask::Operation` is the only path to the document; every other request is session state (selection, view,
//! context), the tool in hand, a file, a setting or the shell.

use std::path::PathBuf;

use qymcad_notice::Notice;
use qymcad_ops::{ClipRequest, OpRequest};
use qymcad_select::SelectionChange;
use qymcad_session::{ContextChange, FileRequest, PendingAnswer, SketchScopeChange, UnsavedAnswer};
use qymcad_shell::{Route, ShellAsk, ShellRequest};
use qymcad_tool::{BenchAsk, CommandId, Lit, Origin, PathSwitchRef, ToolEvent, ToolRequest, UiEvent, WorkbenchId};
use qymcad_ui::SettingsAsk;
use qymcad_view::CameraChange;

/// A REQUEST OF THE WINDOW TO THE PROGRAM. Its payloads are named; a panel returns them and never acts itself.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// A request of the shell itself: a dialog opened or closed, the layout changed, the input held.
    Shell(ShellRequest),
    /// A change of the document, through the session's one edit door.
    Operation(OpRequest),
    /// A command of the registry run from a door (a button, a menu, a key, the search).
    Command(CommandAsk),
    /// The tool in hand: taken, reopened, put down, pressed, or told an event of its frame.
    Tool(ToolAsk),
    /// What a declared panel or card of a workbench answered.
    Bench(BenchEvent),
    /// What an item a workbench laid in the menu of the view asks, in order.
    BenchAsks(Vec<BenchAsk>),
    /// The selection changed.
    Select(SelectionChange),
    /// An item of a list of an add-on clicked: the record it stands for joins the selection as the keys held say.
    SelectItem(qymcad_ui::ItemSelected),
    /// An item shown or hidden by its tick in the tree: view state of the document, never a step.
    HandShow(qymcad_scene::HandShown),
    /// The camera moved.
    View(CameraChange),
    /// The view framed round the whole scene.
    Fit,
    /// "3D orbit" of the View menu: on, the 3D view shown in front of the sheet of a sketch open; off, the sheet again.
    Orbit3d(Lit),
    /// The active context moved.
    Navigate(ContextChange),
    /// A sketch opened or left.
    Sketch(SketchScopeChange),
    /// A step of the history.
    History(HistoryMove),
    /// Every node of the document built again from nothing, as the next rebuild.
    RebuildEverything,
    /// A file of the document: new, open, save, import, a file chooser asked for.
    File(FileAsk),
    /// The answer to the question about unsaved work.
    Unsaved(UnsavedAnswer),
    /// A setting changed or a section reset.
    Settings(SettingsAsk),
    /// The look edited on its pages of the settings: a colour scheme, the icon themes read again.
    Look(LookAsk),
    /// A switch of the path bar flipped.
    Switch(SwitchAsk),
    /// The add-on chosen on the path bar to work in, or none to work in the CAD again.
    AddOn(Option<WorkbenchId>),
    /// The item of a list under the pointer, standing for this record.
    Listed(qymcad_doc::AnyId),
    /// The detail of a mesh file asked before its file is chosen: the window of the details opened for this export.
    MeshDetail(ExportChoice),
    /// A copy or a cut to the clipboard.
    Clip(ClipRequest),
    /// What the clipboard holds, pasted into what is open.
    Paste,
    /// What the window of the fonts asks: a face for the field of the tool that opened it, or the system's chooser.
    Font(FontAsk),
    /// A row of the tree renamed in place: the field opened on the selected row, or closed.
    Rename(RenameAsk),
    /// A work plane waits for the face it is offset from, or stops waiting.
    PlaneFace(PlaneFaceAsk),
    /// What is selected deleted, after the person said yes.
    Delete(DeleteAsk),
    /// The answer to the question before a tied component is moved by hand.
    Unlink(YesNo),
    /// The answer to the question before what is held for a yes: files replaced, a file of the person's own deleted.
    Held(HeldAnswer),
    /// The answer to the question about sketches whose support a step took away.
    SeatLost(SeatLostAsk),
    /// Everything of what is open selected: the geometry of the open sketch, else every row of the tree.
    SelectAll,
    /// The keyboard given to the search of the commands.
    FocusSearch,
    /// A file of the recent list opened; a file gone from the disk is said and leaves the list.
    OpenRecent(PathBuf),
    /// The recent list emptied.
    ClearRecent,
    /// The start screen closed: it does not come back by itself.
    CloseStart,
    /// The window of the crashes closed: every report it named is marked seen.
    CrashesSeen,
    /// The window of the check for a newer version closed: what a check by hand found leaves the line.
    UpdatesSeen,
    /// Draw as usual from the next start, after starts that stepped the graphics down.
    GraphicsBackToNormal,
    /// An item of the expansion of a pick chosen in the menu of the view: the tool in hand told what it describes.
    Expand(ExpandAsk),
    /// Words for the person.
    Say(Notice),
    /// The card that drew the view is lost and the processor draws it from now on; the words of it.
    CardLost(Notice),
    /// The answer to a file read and waiting to land: its scale, or dropped.
    Landing(PendingAnswer),
    /// A scale tried for a file waiting to land: the view shows the model at it, no step.
    TryLanding(PendingAnswer),
    /// A window of the program opened.
    Open(Opening),
    /// "Select other": a step to the face behind or before under the pointer.
    SelectOther(qymcad_viewport::OtherStep),
    /// What the card of work in the background asked: an import left, the rebuild stopped.
    Work(WorkAsk),
    /// An import scaled again: its window opened, a factor tried, kept or left.
    Rescale(RescaleAsk),
    /// A component saved as a part of the library: the window that asks its name, category and tags opened.
    SavePart(qymcad_doc::Id<qymcad_doc::ComponentRec>),
    /// The record a glyph of the view under the pointer stands for, as the frame found it; `None` over no glyph.
    Pointed(Option<qymcad_doc::AnyId>),
    /// A window of the program opened when it is closed, closed when it is open, as the released Windows menu toggled
    /// the settings and the library.
    Toggle(Opening),
    /// The program asked to end.
    Quit,
}

/// What the pages of the look ask beyond a changed setting.
#[derive(Clone, Debug, PartialEq)]
pub enum LookAsk {
    /// A colour scheme chosen, copied, edited, written, renamed or deleted.
    Scheme(qymcad_ui::SchemeEdit),
    /// What is asked of the icon themes.
    Icons(IconsAsk),
}

/// What is asked of the icon themes from the page of the look.
#[derive(Clone, Debug, PartialEq)]
pub enum IconsAsk {
    /// The icon themes read again from the disk.
    Reload,
    /// A folder icon theme cleaned or packed.
    Folder(Box<qymcad_ui::FolderAsk>),
}

/// A command run from one of its doors.
#[derive(Clone, Debug, PartialEq)]
pub struct CommandAsk {
    /// The command.
    pub command: CommandId,
    /// The door it was run from.
    pub origin: Origin,
}

/// What the tool in hand is asked.
#[derive(Clone, Debug, PartialEq)]
pub enum ToolAsk {
    /// A request of the tool host: take, reopen, put down, press.
    Request {
        /// The request.
        request: ToolRequest,
        /// The door it came from.
        origin: Origin,
    },
    /// An event of the frame of the tool: a pick, a keystroke in a field, Enter, Esc.
    Event(ToolEvent),
}

/// What a declared panel or card of a workbench answered, with the workbench that declared it.
#[derive(Clone, Debug, PartialEq)]
pub struct BenchEvent {
    /// The workbench whose panel or card it was.
    pub bench: WorkbenchId,
    /// What the person did on it.
    pub event: UiEvent,
}

/// A step of the history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryMove {
    /// Undo the last step.
    Undo,
    /// Redo the step undone last.
    Redo,
}

/// A file request of the window.
#[derive(Clone, Debug, PartialEq)]
pub enum FileAsk {
    /// A request of the session's files service as it stands.
    Request(FileRequest),
    /// A path the person must choose first, through the system's file chooser.
    Choose(ChooseFor),
}

/// What a path is chosen for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChooseFor {
    /// A document to open.
    Open,
    /// The path the document is saved under.
    SaveAs,
    /// A file to bring into the document.
    Import,
    /// A file what is chosen is written into, in this format.
    Export(ExportChoice),
    /// A template a new document starts from.
    Template,
    /// The file the whole settings record is written into.
    ProfileExport,
    /// A settings record written by another run, taken all at once.
    ProfileImport,
}

/// AN EXPORT ASKED FOR: what is written and the format of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportChoice {
    /// What is written.
    pub of: ExportOf,
    /// The format.
    pub format: qymcad_io::FormatId,
    /// How finely a mesh file holds the bodies; the mesh the view shows until the person chooses a detail.
    pub detail: qymcad_session::MeshDetail,
}

/// What an export writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportOf {
    /// The bodies of the whole document.
    Everything,
    /// The bodies of one component, from the menu of its row.
    Component(qymcad_doc::Id<qymcad_doc::ComponentRec>),
    /// The drawing of one sketch, from the menu of its row.
    Sketch(qymcad_doc::Id<qymcad_doc::SketchRec>),
}

/// A switch of the path bar flipped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwitchAsk {
    /// The switch.
    pub switch: PathSwitchRef,
    /// Whether it is lit now.
    pub lit: Lit,
}

/// An item of the expansion of a pick chosen: what it is, what it is reckoned from, the slot it fills.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpandAsk {
    /// The item.
    pub item: qymcad_tool::Expansion,
    /// The face or the edge clicked.
    pub on: qymcad_select::SubRef,
    /// The slot of the tool in hand it fills.
    pub into: qymcad_tool::SlotKey,
}

/// The wait of a work plane for the face it is offset from, picked in the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaneFaceAsk {
    /// The plane waits; the line of messages asks for a face.
    Wait(qymcad_doc::Id<qymcad_doc::PlaneRec>),
    /// The waiting is over: the face was taken.
    Drop,
    /// The person gave the waiting up: it is over, and said so.
    GiveUp,
}

/// The rename of a row of the tree in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenameAsk {
    /// The field opens on the selected row's name; on the row already being renamed it keeps what is typed.
    Start,
    /// The field closes: its name was written, or the rename was given up.
    End,
}

/// The delete of what is selected: asked first, then done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeleteAsk {
    /// The question is put: what would be deleted, and whether what reads it goes too.
    Ask,
    /// The person said yes: deleted alone, what reads it left red with its reason.
    Alone,
    /// The person said yes, with everything that reads it.
    WithDependents,
    /// The person said no.
    Cancel,
}

/// The answer to the question before what is held for a yes ([`crate::program::held`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeldAnswer {
    /// Do it: every file written, the file deleted.
    Yes,
    /// The files changed outside the program kept as they are, the rest written.
    KeepChanged,
    /// Leave everything as it is.
    No,
}

/// The answer to a question of two answers ([`crate::panels::question`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum YesNo {
    /// Do it.
    Yes,
    /// Leave everything as it is.
    No,
}

/// The answer to the question about sketches whose support a step took away ([`crate::program::seats`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeatLostAsk {
    /// A datum plane laid where each stands, and each seated on it.
    Plane,
    /// Each left where it stands, marked.
    Leave,
    /// Its support picked again.
    Repick,
}

/// A window of the program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opening {
    /// The settings.
    Settings,
    /// The help, at its contents.
    Help,
    /// The help, at one article.
    Article(qymcad_help::ArticleId),
    /// The reference of the keys: every action the program answers, with its key.
    Hotkeys,
    /// The start screen, asked for by the person.
    Start,
    /// The ways to support the author.
    Support,
    /// The question of the name the document is saved under as a template.
    SaveTemplate,
    /// A web page, shown by the system's browser.
    Page(String),
    /// What the program is and which build runs.
    About,
    /// The folder a file lies in, shown by the system.
    Folder(PathBuf),
    /// The person's folder of a kind of resource (the colour schemes, the icon themes), made where it is missing and
    /// shown by the system.
    Resources(qymcad_home::ResourceKind),
    /// The properties of the document.
    DocProps,
    /// The parts library.
    Library,
    /// The parameters of the document and its named values.
    Params,
    /// The errors and warnings of the document.
    Faults,
    /// The report of a problem.
    Report,
    /// The check for a newer version, asked by hand, and its window.
    Updates,
    /// The window of the check for a newer version, as the line's note opens it.
    UpdatesShown,
}

/// What the window of the fonts asks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FontAsk {
    /// The face named by these words, into the field of the tool that opened the window.
    Face(String),
    /// The system's chooser of a font file, for that field.
    FromFile,
    /// The window left with nothing chosen: by Esc or its cross.
    Left,
}

impl From<ShellRequest> for Ask {
    fn from(request: ShellRequest) -> Ask {
        Ask::Shell(request)
    }
}

impl ShellAsk for Ask {
    fn route(self) -> Route<Ask> {
        match self {
            Ask::Shell(request) => Route::Shell(request),
            Ask::Operation(_)
            | Ask::Command(_)
            | Ask::Tool(_)
            | Ask::Bench(_)
            | Ask::BenchAsks(_)
            | Ask::Select(_)
            | Ask::SelectItem(_)
            | Ask::HandShow(_)
            | Ask::View(_)
            | Ask::Fit
            | Ask::Orbit3d(_)
            | Ask::Navigate(_)
            | Ask::Sketch(_)
            | Ask::History(_)
            | Ask::RebuildEverything
            | Ask::File(_)
            | Ask::Unsaved(_)
            | Ask::Landing(_)
            | Ask::TryLanding(_)
            | Ask::Settings(_)
            | Ask::Look(_)
            | Ask::Switch(_)
            | Ask::AddOn(_)
            | Ask::Listed(_)
            | Ask::MeshDetail(_)
            | Ask::Clip(_)
            | Ask::Paste
            | Ask::Font(_)
            | Ask::Rename(_)
            | Ask::PlaneFace(_)
            | Ask::Delete(_)
            | Ask::Unlink(_)
            | Ask::Held(_)
            | Ask::SeatLost(_)
            | Ask::SelectAll
            | Ask::FocusSearch
            | Ask::OpenRecent(_)
            | Ask::ClearRecent
            | Ask::CloseStart
            | Ask::CrashesSeen
            | Ask::UpdatesSeen
            | Ask::GraphicsBackToNormal
            | Ask::CardLost(_)
            | Ask::Expand(_)
            | Ask::Say(_)
            | Ask::Open(_)
            | Ask::Toggle(_)
            | Ask::Pointed(_)
            | Ask::SavePart(_)
            | Ask::Rescale(_)
            | Ask::Work(_)
            | Ask::SelectOther(_)
            | Ask::Quit => Route::Program(self),
        }
    }
}

/// What the window of an import scaled again asks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RescaleAsk {
    /// Open the window on the import this node reads.
    Open(qymcad_doc::Id<qymcad_doc::Node>),
    /// Show the model at this factor, a try that is no step.
    Try(f64),
    /// Keep this factor, one step of undo.
    Keep(f64),
    /// Leave the import as it was.
    Leave,
}

/// What the card of work in the background asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkAsk {
    /// Leave the file read as this job, brought in or opening: what it reads is let go when it lands, the document
    /// shown kept.
    DropRead(qymcad_jobs::JobId),
    /// Stop the rebuild: the model is shown as it was.
    StopRebuild,
}
