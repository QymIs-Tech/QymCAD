//! The tool in hand: the one place that holds it, and the one stage machine that drives it. The one job owned here:
//! every event of a tool - a pick, a keystroke in a field, a mode chosen, Enter, Esc, a preview answered, Apply
//! answered - goes through [`ToolHost::step`], which answers the effects the frame performs. Nothing else holds a tool
//! in hand, so two tools are never in hand together, and nothing of a tool lives in widget memory.
//!
//! The host never writes the document: it hands a request to the session ([`HostEffect::Apply`]) and a preview job to
//! the preview service ([`HostEffect::Preview`]), and reads their answers back as events. A field asks the operation
//! on every keystroke through [`OpDoor::check`], the same check Apply runs, so a value refused at Apply is refused
//! in the field first.

mod after;
mod aim;
mod cancel;
mod choice;
mod described;
mod event;
mod follow;
mod gesture;
mod given;
mod handle;
mod items;
mod refresh;
mod request;
mod step;
pub(crate) mod take;
mod view;

pub use event::*;
pub use gesture::{GestureJob, GestureShow, GestureStage};
pub use request::{Origin, StartKind, TakeRequest};
pub use take::GrabStart;
pub use view::{DraggedHandle, HeldAs, Standing, ToolView, UndoAtBox, switch_lit};

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::fmt;
use std::sync::Arc;

use qymcad_doc::{AnyId, DocView, Evaluation, Id, Refusal, SketchRec};
use qymcad_math::{Angle, Length};
use qymcad_notice::Notice;
use qymcad_ops::{ClipDoor, ContextPath, DerivedFacts, DragSteps, OpDoor, OpRequest, Preview, TrialProbe};
use qymcad_phrase::{PluginId, Said};
use qymcad_pick::Wants;
use qymcad_select::{Selection, SelectionChange};
use qymcad_settings::{SettingValue, SnappingSettings, Switched};
use qymcad_threads::Numbers;

use crate::said::{self, HostSaid};
use crate::{
    Animates, Derived, FieldKey, FileWanted, Follow, FontDoor, GrabBy, InputRef, PathSwitches, Preset, Product,
    Remembered, ReopenTarget, RowKind, SectionRequest, SettingRef, ShownWords, SlotKey, Tool, ToolId, ToolRead,
    ToolSpec, ToolState, ViewRequest, Wanted,
};

/// Every tool the registry holds, by id.
#[derive(Clone, Default)]
pub struct ToolTable {
    tools: BTreeMap<ToolId, Arc<dyn Tool>>,
}

/// Tools registered twice under one id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuplicateTools {
    /// The ids registered more than once.
    pub tools: Vec<ToolId>,
}

impl Said for DuplicateTools {
    fn phrase(&self) -> qymcad_phrase::Phrase {
        qymcad_phrase::Phrase::new(qymcad_phrase::key!("tool-registered-twice"))
            .with("count", qymcad_phrase::Arg::count(self.tools.len()))
    }

    fn tone(&self) -> qymcad_phrase::Tone {
        qymcad_phrase::Tone::Error
    }
}

impl ToolTable {
    /// The table of these tools.
    ///
    /// # Errors
    ///
    /// [`DuplicateTools`] when two tools carry one id.
    pub fn of(tools: Vec<Arc<dyn Tool>>) -> Result<ToolTable, DuplicateTools> {
        let mut table = ToolTable::default();
        let mut twice = Vec::new();
        for tool in tools {
            match table.tools.entry(tool.spec().id.clone()) {
                Entry::Occupied(held) => twice.push(held.key().clone()),
                Entry::Vacant(free) => {
                    free.insert(tool);
                }
            }
        }
        if twice.is_empty() { Ok(table) } else { Err(DuplicateTools { tools: twice }) }
    }

    /// The tool `id`.
    #[must_use]
    pub fn get(&self, id: &ToolId) -> Option<&Arc<dyn Tool>> {
        self.tools.get(id)
    }

    /// Every tool, by id.
    pub fn iter(&self) -> impl Iterator<Item = &Arc<dyn Tool>> {
        self.tools.values()
    }

    /// How many tools the table holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.tools.len()
    }

    /// Whether the table holds no tool.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }
}

impl fmt::Debug for ToolTable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_list().entries(self.tools.keys()).finish()
    }
}

/// What the tools read of the settings: the values of the workbenches' settings (the numbers the defaults of fields
/// name among them), what each tool kept from its last use and the steps a drag snaps to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToolSettings {
    /// The value of every row of a workbench's settings, as it stands.
    pub values: BTreeMap<SettingRef, SettingValue>,
    /// What each tool that remembers kept.
    pub kept: BTreeMap<ToolId, Remembered>,
    /// The snap section of the settings: the steps of the grid and of a turn a handle and a drag snap to.
    pub snap: SnappingSettings,
    /// How the person reads numbers: the decimals a number dragged into a field is rounded to.
    pub numbers: qymcad_value::NumberStyle,
}

impl ToolSettings {
    /// The value of the workbench's setting `at`, as it stands; `None` for a row no workbench declares.
    #[must_use]
    pub fn setting(&self, at: &SettingRef) -> Option<&SettingValue> {
        self.values.get(at)
    }

    /// The number of the setting `at`, when it is a number.
    #[must_use]
    pub fn setting_number(&self, at: &SettingRef) -> Option<f64> {
        let SettingValue::Number(number) = self.setting(at)? else { return None };
        Some(*number)
    }

    /// Whether the switch `at` is on, when it is a switch.
    #[must_use]
    pub fn setting_switch(&self, at: &SettingRef) -> Option<Switched> {
        let SettingValue::Switch(switched) = self.setting(at)? else { return None };
        Some(*switched)
    }

    /// The value of the setting named `name` of whichever workbench declares it, for a setting one workbench declares
    /// and the program reads for every one (a sketch hidden after its first operation, in a part and in an assembly
    /// alike); `None` while no workbench declares it.
    #[must_use]
    pub fn declared(&self, name: &str) -> Option<&SettingValue> {
        self.values.iter().find(|(at, _)| at.name.as_str() == name).map(|(_, value)| value)
    }

    /// The code of the variant the choice `at` holds, when it is a choice.
    #[must_use]
    pub fn setting_choice(&self, at: &SettingRef) -> Option<&str> {
        let SettingValue::Choice(code) = self.setting(at)? else { return None };
        Some(code.as_str())
    }

    /// The steps a drag snaps to, as the snap section holds them.
    #[must_use]
    pub fn drag_steps(&self) -> DragSteps {
        DragSteps { grid: Length::mm(self.snap.grid.0), turn: Angle::degrees(self.snap.turn.0) }
    }
}

/// The check of a request on an add-on's own section, as the session answers it from the section the document holds
/// and the add-on's operation.
pub trait SectionDoor {
    /// Why `request` may not run, or `None` when it may.
    fn check(&self, request: &SectionRequest) -> Option<Refusal>;
}

/// The section door of a program with no add-on that keeps a section: every request on a section is refused.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoSections;

impl SectionDoor for NoSections {
    fn check(&self, _request: &SectionRequest) -> Option<Refusal> {
        Some(said::refusal(&HostSaid::NoSection))
    }
}

/// What the host reads to answer an event: the document as it stands and the numbers of its values (a formula of a
/// field of the tool's own reads the names of them), the selection, the settings of tools, the door that checks a
/// request, the door that checks a section request, the component path worked in and the sketch open, and what the
/// hooks of the tool read besides: the facts of the derived geometry, the trials, the clipboard, the switches of the
/// path bar, the fonts, the words.
#[derive(Clone, Copy)]
pub struct HostView<'a> {
    /// The document, at the revision the event happened on.
    pub doc: DocView<'a>,
    /// The selection.
    pub selection: &'a Selection,
    /// The settings of tools.
    pub settings: &'a ToolSettings,
    /// The check of a request: the operation's own.
    pub ops: &'a dyn OpDoor,
    /// The check of a section request: the add-on operation's own.
    pub sections: &'a dyn SectionDoor,
    /// The number of every value of the document at the revision the event happened on (`DocState.evaluation`).
    pub evaluation: &'a Evaluation,
    /// The component path worked in.
    pub path: &'a ContextPath,
    /// The sketch open for editing.
    pub sketch: Option<Id<SketchRec>>,
    /// The facts of the derived geometry, read against the document as it stands.
    pub facts: &'a dyn DerivedFacts,
    /// The clipboard.
    pub clip: &'a dyn ClipDoor,
    /// The switches of the path bar.
    pub switches: &'a PathSwitches,
    /// The faces a text can be written with.
    pub fonts: &'a dyn FontDoor,
    /// The trials of the kernel and the solver, as the session gives them to the checks.
    pub probe: &'a dyn TrialProbe,
    /// The words the person reads a phrase as.
    pub words: &'a dyn ShownWords,
}

impl<'a> HostView<'a> {
    /// What the hooks of the tool read.
    #[must_use]
    pub fn read(&self) -> ToolRead<'a> {
        ToolRead {
            doc: self.doc,
            path: self.path,
            sketch: self.sketch,
            facts: self.facts,
            clip: self.clip,
            switches: self.switches,
            evaluation: self.evaluation,
            fonts: self.fonts,
            probe: self.probe,
            words: self.words,
            settings: self.settings,
        }
    }
}

/// A ticket of one preview job, numbered by the ticket rule of `qymcad-threads`: an answer carrying a ticket other
/// than the one awaited is dropped ([`qymcad_threads::heard`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PreviewTicket {
    /// The number, rising.
    pub number: u64,
}

/// A ticket of one Apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ApplyTicket {
    /// The number, rising.
    pub number: u64,
}

/// Where the tool in hand stands. Derived by the host from the draft and the answers of the doors; never set by a
/// widget.
#[derive(Clone, Debug, PartialEq)]
pub enum Stage {
    /// Something is missing: Enter refuses with the words of what is wanted, in tone Refusal, and keeps the tool.
    Waiting {
        /// What.
        wanted: Wanted,
    },
    /// The draft is complete and the check passed; its preview is being worked out. Enter applies a light preview's
    /// draft ([`crate::PreviewKind::OfOperation`]): Apply waits for the check, never for the preview. A tool whose
    /// preview is a trial build ([`crate::PreviewKind::Trial`]) waits for the body's answer: Enter says it is being
    /// checked and applies nothing.
    Checking {
        /// The preview awaited.
        ticket: PreviewTicket,
    },
    /// The draft is complete, checked and, where the tool previews, shown.
    Ready {
        /// The preview shown, when there is one.
        preview: Option<PreviewTicket>,
    },
    /// The check said no: Apply is off, the words stand at the field, slot or mode they name.
    Refused {
        /// Why.
        refusal: Refusal,
        /// Where it lands in the tool.
        at: InputRef,
    },
    /// The request is with the session.
    Applying {
        /// The Apply awaited.
        ticket: ApplyTicket,
    },
}

/// Whether a field of the tool holds the keyboard. Apart from the stage: a field holds the keyboard whatever the
/// draft's state, and Enter in a field applies like Enter anywhere.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Keyboard {
    /// No field: keys go to the frame.
    Free,
    /// This field: the first Esc gives the keyboard up and leaves the tool in hand.
    InField(FieldKey),
}

/// What the frame performs for the host. The host itself performs nothing.
#[derive(Clone, Debug, PartialEq)]
pub enum HostEffect {
    /// Work out a preview: the job goes to the preview service, its answer comes back as [`ToolEvent::Previewed`].
    Preview(PreviewJob),
    /// Apply a request: it goes to the session's one door, one undo step; the answer comes back as
    /// [`ToolEvent::Applied`].
    Apply(ApplyJob),
    /// Change the view (a section, a flat view borrowed and returned).
    View(ViewRequest),
    /// Change the selection (what an Apply made is selected).
    Select(SelectionChange),
    /// Tell the person, on the board: only for what outlives the tool (it was put down, nothing changed).
    Say(Notice),
    /// Tell the person what the step the tool applied came to ([`crate::Derived::said_made`] with the name of the
    /// record made, else [`crate::Derived::said_done`]): the words take the place of the document's own word of the
    /// step on the status line ("Moved", not "Done: Move"; "Done: Extrusion 3", not "Done: Extrusion"), as the released
    /// sketch and the released command said them.
    SayStep(Notice),
    /// The tool was put down.
    PutDown(PutDownWhy),
    /// Take back the step that made these records in the take of the tool put down, and forget it, when it is still
    /// the last step ([`crate::TakesBack::MadeStep`]).
    TakeBack(Vec<AnyId>),
    /// Keep these modes and fields for the tool's next take.
    Remember(Remembered),
    /// Ask the person for a file: the chooser opens, and the file chosen comes back as [`ToolEvent::FileChosen`].
    ChooseFile(FileWanted),
    /// Put a copy or a cut on the clipboard: the frame hands it to the session's clipboard door. No step: the
    /// document changes when a paste lands.
    Clip(Box<qymcad_ops::ClipRequest>),
    /// A step of the gesture a tool whose preview is [`crate::PreviewKind::Gesture`] lays its draft in: the frame
    /// hands it to the session's gesture door.
    Gesture(GestureJob),
    /// Reopen a record by the tool that made it, in place of the tool in hand, which handed it over
    /// ([`crate::HitAnswer::HandOver`]): the frame finds that tool in the registry and takes it there.
    Reopen(Reopening),
}

/// A record to reopen by its own tool, and how it is taken there.
#[derive(Clone, Debug, PartialEq)]
pub struct Reopening {
    /// The record.
    pub target: ReopenTarget,
    /// How the reopened tool is taken: as a double click on the record takes it, so its box let go puts it down.
    pub origin: Origin,
}

/// A preview job.
#[derive(Clone, Debug, PartialEq)]
pub struct PreviewJob {
    /// Its ticket.
    pub ticket: PreviewTicket,
    /// The request to preview. A preview answered [`Preview::Pending`] is asked again by the service, not by the host.
    pub request: OpRequest,
}

/// An Apply.
#[derive(Clone, Debug, PartialEq)]
pub struct ApplyJob {
    /// Its ticket.
    pub ticket: ApplyTicket,
    /// What is applied.
    pub request: ApplyRequest,
}

/// What an Apply hands to the session.
#[derive(Clone, Debug, PartialEq)]
pub enum ApplyRequest {
    /// A request of the document.
    Operation(OpRequest),
    /// A request of an add-on's own section: the frame turns it into the document's request
    /// ([`crate::section_request`]).
    Section(SectionRequest),
}

/// Why a tool was put down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PutDownWhy {
    /// After an Apply, as its spec says.
    Applied,
    /// Esc with nothing left to step back.
    Cancelled,
    /// The button the bar ends with: Close, or Cancel with no box standing.
    Closed,
    /// Cancel of a box whose tool goes with it, saying nothing ([`crate::BoxCancel::PutDown`]).
    Dismissed,
    /// Another tool was taken.
    Replaced,
    /// The button or the key of the tool in hand pressed again.
    PressedAgain,
    /// The person left the workbench the tool belongs to.
    WorkbenchLeft,
    /// The plugin that owns the tool faulted.
    PluginFaulted,
    /// The registry no longer holds the tool (its add-on was switched off).
    Withdrawn,
    /// The record the tool edits, or the pick a click on a body took the tool on, went from the document by another
    /// door while it was open.
    RecordGone,
}

/// What became of a take.
#[derive(Clone, Debug, PartialEq)]
pub struct TakeAnswer {
    /// The effects to perform (the tool held before put down, the first preview).
    pub effects: Vec<HostEffect>,
    /// Why the tool was not taken, when it was not; the words are among the effects too.
    pub refused: Option<Refusal>,
}

/// Whether the gate of the tool lets Apply through: derived from the stage, never stored.
#[derive(Clone, Debug, PartialEq)]
pub enum Gate {
    /// Apply goes.
    Open,
    /// Something is missing; the words of what.
    Waiting(Notice),
    /// The trial build of the value runs ([`crate::PreviewKind::Trial`]): Apply waits for the body's answer and Enter
    /// says so. A light preview being worked out is [`Gate::Open`].
    Checking,
    /// Refused; Apply is off.
    Refused(Refusal),
    /// The request is with the session.
    Applying,
}

/// The buttons a bar ends with now ([`ToolView::ends`]): [`crate::Ends::ByBox`] resolved by whether a box stands.
pub(crate) fn ends_now(spec: &ToolSpec, state: &ToolState, derived: &Derived) -> crate::Ends {
    match spec.ends {
        crate::Ends::ByBox => match boxed(spec, state, derived) {
            Boxed::Open => crate::Ends::ApplyCancel,
            Boxed::Closed => crate::Ends::Close,
        },
        ends @ (crate::Ends::ApplyCancel | crate::Ends::Close | crate::Ends::Nothing) => ends,
    }
}

/// Whether the box of a tool stands: a drawing tool's once it edits the shape it drew or reopened, any other tool's
/// while it shows a field.
pub(crate) fn boxed(spec: &ToolSpec, state: &ToolState, derived: &Derived) -> Boxed {
    let stands = match spec.flow {
        crate::Flow::Drawing(_) => state.editing.kind() == crate::EditingKind::Existing,
        crate::Flow::Command | crate::Flow::Action | crate::Flow::Drag => {
            !shown_fields(spec, state, derived).is_empty()
        }
    };
    if stands { Boxed::Open } else { Boxed::Closed }
}

/// Whether the keyboard is still owed to the first field a box shows ([`crate::BoxKeyboard::FirstFieldOnce`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeyboardOwed {
    /// Owed: it goes to the first field the box shows.
    Owed,
    /// Given, let go, or never owed.
    Paid,
}

/// Whether the box of the tool in hand stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Boxed {
    /// It stands.
    Open,
    /// None stands.
    Closed,
}

/// Whether words of `tone` answering an event are said on the status line rather than on the plate.
fn on_the_line(tone: qymcad_phrase::Tone) -> bool {
    match tone {
        qymcad_phrase::Tone::Refusal | qymcad_phrase::Tone::Error | qymcad_phrase::Tone::Done => true,
        qymcad_phrase::Tone::Info | qymcad_phrase::Tone::Warning => false,
    }
}

/// THE ASK OF A SLOT FOR THIS TAKE: the words the tool gave the slot while it holds nothing
/// ([`crate::usual::slot_asks`]: "Pick the mirror plane for Part 2"), else the ask of its spec. The one rule the bar,
/// the gate, Enter and a finishing pick say what a slot waits for by.
pub(crate) fn ask_of(slot: &crate::SlotSpec, state: &ToolState, derived: &Derived) -> qymcad_phrase::Phrase {
    let own = derived.words_of(&crate::OptionOf::Slot(slot.key.clone())).filter(|_| state.values(&slot.key).is_empty());
    own.map_or_else(|| qymcad_phrase::Phrase::of_key(slot.ask.clone()), |words| words.word)
}

/// The words of what a tool waits for: the slot's ask for this take ([`ask_of`]), or the field's caption in the words
/// "type a value".
pub(crate) fn wanted_notice(wanted: &Wanted, spec: &ToolSpec, state: &ToolState, derived: &Derived) -> Notice {
    match wanted {
        Wanted::Slot(slot) => match spec.slot(slot) {
            Some(slot) => Notice { tone: qymcad_phrase::Tone::Refusal, phrase: ask_of(slot, state, derived) },
            None => said::notice(&HostSaid::UnknownKey { key: slot.as_str().to_owned() }),
        },
        Wanted::Field(field) => match spec.field(field) {
            Some(field) => said::notice(&HostSaid::WantsValue { caption: derived.field_words(field) }),
            None => said::notice(&HostSaid::UnknownKey { key: field.as_str().to_owned() }),
        },
    }
}

/// The fields shown.
pub(crate) fn shown_fields<'s>(spec: &'s ToolSpec, state: &ToolState, derived: &Derived) -> Vec<&'s crate::FieldSpec> {
    spec.fields.iter().filter(|f| f.shown.holds(state) && !derived.hidden.contains(&f.key)).collect()
}

/// What the pick of the tool in hand aims at: the wish the picker filters by (empty places among its kinds), the tree
/// rows taken.
#[derive(Clone, Copy, Debug)]
pub struct Aiming<'a> {
    /// The slot aimed at.
    pub slot: &'a SlotKey,
    /// The kinds of the view it takes.
    pub wants: &'a Wants,
    /// The kinds of tree rows it takes.
    pub rows: &'a [RowKind],
}

impl HeldTool {
    /// What the frame draws the tool from.
    fn view(&self, held_as: HeldAs) -> ToolView<'_> {
        ToolView {
            spec: self.tool.spec(),
            state: &self.state,
            stage: &self.stage,
            keyboard: &self.keyboard,
            derived: &self.derived,
            follow: &self.follow,
            told: &self.told,
            preview: self.preview.as_ref(),
            ghost: self.ghost.as_ref(),
            legs: self.legs.as_ref(),
            pointed_row: self.pointed_row.as_ref(),
            draft: self.product.as_ref().and_then(Product::request),
            preset: self.preset.as_ref(),
            held_as,
            dragged: self.dragging.as_ref().map(handle::HandleDrag::held),
            steps_back: !matches!(self.tool.back(&self.state), crate::Back::Nothing),
        }
    }

    /// Whether the first Esc lets the tool go, as its view says ([`ToolView::lets_go_at_esc`]).
    fn lets_go_at_esc(&self) -> bool {
        self.view(HeldAs::InHand).lets_go_at_esc()
    }

    /// Whether it holds a record reopened for editing and its spec leaves what follows Apply to the host (any
    /// [`crate::AfterApply`] but `Continue`). A tool that goes on by its own [`Tool::after`] - a drawing tool, whose
    /// box of a shape just laid edits that shape, the joint, the ruler, the section of the view - says itself what its
    /// Esc and its Apply do with a record it holds.
    fn reopened(&self) -> bool {
        view::reopened(self.tool.spec(), &self.state)
    }
}

/// The tool in hand, as the host holds it.
struct HeldTool {
    tool: Arc<dyn Tool>,
    preset: Option<Preset>,
    origin: Origin,
    state: ToolState,
    stage: Stage,
    keyboard: Keyboard,
    /// The keyboard owed to the first field the box shows, for a tool that takes it once
    /// ([`crate::BoxKeyboard::FirstFieldOnce`]).
    first_field: KeyboardOwed,
    derived: Derived,
    follow: Follow,
    told: Vec<Notice>,
    preview: Option<Preview>,
    /// The ghost of a rounding the kernel refused, while that refusal stands.
    ghost: Option<qymcad_ops::Ghost>,
    /// The arrows of the first legs of the chamfer previewed, built or refused by the kernel.
    legs: Option<qymcad_ops::LegArrows>,
    /// The row of one value of a per-item field the pointer stands on in the box.
    pointed_row: Option<crate::ItemField>,
    product: Option<Product>,
    previewed: Option<OpRequest>,
    shown_view: Option<ShownView>,
    chain: Chain,
    dragging: Option<handle::HandleDrag>,
    gesturing: gesture::Gesturing,
    in_drag: gesture::InDrag,
    boxed: Boxed,
    /// Whether the last move of the head was a step of the tool's own ([`refresh::picks_gone`]).
    own_step: refresh::OwnStep,
    /// The picks and the choices the handles were last laid for ([`refresh::LaidFor`]).
    laid_for: refresh::LaidFor,
}

/// A view the tool in hand changed, and why.
#[derive(Clone, Copy, PartialEq)]
struct ShownView {
    request: ViewRequest,
    by: ShownBy,
}

/// Why a view is shown for the tool in hand.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ShownBy {
    /// It is what the tool makes (a section): it stays after the tool applied it.
    Product,
    /// The tool borrows it while it is in hand (the sheet flat while regions are picked): it is returned when the
    /// tool is put down, however.
    Borrowed,
}

/// Whether a drawing chain goes on after the step being applied.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Chain {
    /// As the spec says.
    Goes,
    /// A double click ended it: the tool starts again, fresh, once the step lands.
    Ends,
}

/// The host of the one tool in hand.
pub struct ToolHost {
    held: Option<HeldTool>,
    /// A tool of the view whose view Enter left on (a section): out of hand, its bar and box standing until it is
    /// closed, its command pressed again, or another view of its kind taken.
    standing: Option<HeldTool>,
    tools: Arc<ToolTable>,
    /// The numbers of the preview and Apply jobs asked: one numbering, so no two jobs share a ticket.
    numbers: Numbers,
}

impl ToolHost {
    /// A host with nothing in hand, over the tools of the registry.
    #[must_use]
    pub fn new(tools: Arc<ToolTable>) -> ToolHost {
        ToolHost { held: None, standing: None, tools, numbers: Numbers::new() }
    }

    /// The tool in hand, as the frame draws it.
    #[must_use]
    pub fn held(&self) -> Option<ToolView<'_>> {
        self.held.as_ref().map(|held| held.view(HeldAs::InHand))
    }

    /// Whether the tool in hand is told every frame of the view; [`Animates::Still`] while nothing is in hand. The
    /// window asks the next frame and sends the frame to the tool by it.
    #[must_use]
    pub fn animates(&self) -> Animates {
        self.held().map_or(Animates::Still, |held| held.derived.animates)
    }

    /// Where Undo stands for the tool in hand ([`ToolView::undo_at_box`]); past every box while nothing is in hand.
    #[must_use]
    pub fn undo_at_box(&self) -> UndoAtBox {
        self.held().map_or(UndoAtBox::Past, |held| held.undo_at_box())
    }

    /// The tool of the view left on after Enter, as the frame draws its bar and box while nothing is in hand.
    #[must_use]
    pub fn standing(&self) -> Option<ToolView<'_>> {
        self.standing.as_ref().map(|standing| standing.view(HeldAs::LeftOn))
    }

    /// The view left on after Enter is put away: its command pressed again with nothing of it in hand. Answers the
    /// words its tool says when pressed again ([`crate::Derived::said_pressed_again`]).
    pub(crate) fn put_away_standing(&mut self) -> Option<Notice> {
        self.standing.take().and_then(|standing| standing.derived.said_pressed_again)
    }

    /// The request the tool in hand would apply now: its draft complete and checked, a change of the document. What
    /// the view lays where it will stand before Apply ([`crate::ViewOver::drafted`]).
    #[must_use]
    pub fn drafted(&self) -> Option<&OpRequest> {
        let held = self.held.as_ref()?;
        // a draft laid in an open gesture stands in the revision the view shows: drawn again as a mark it stood twice
        if held.gesturing == gesture::Gesturing::Open {
            return None;
        }
        held.product.as_ref()?.request()
    }

    /// The id of the tool in hand.
    #[must_use]
    pub fn held_tool(&self) -> Option<&ToolId> {
        self.held.as_ref().map(|held| &held.tool.spec().id)
    }

    /// Where the tool in hand was taken; its state keeps the same ([`ToolState::origin`]).
    #[must_use]
    pub fn held_origin(&self) -> Option<&Origin> {
        self.held.as_ref().map(|held| &held.origin)
    }

    /// Whether `tool` is in hand with `preset`: what lights a command row, and what makes its second press put the
    /// tool down.
    #[must_use]
    pub fn holds(&self, tool: &ToolId, preset: Option<&Preset>) -> bool {
        // A preset is held while the modes and switches it sets stand so in hand, read as the bar reads them
        // ([`ToolView::chosen`], [`ToolView::lit`]), not by the row the tool was taken from: the kind of a constraint
        // changed on its bar lights the button of that kind, the tool started again after its step keeps its button
        // lit, and the bare row is lit while the preset the tool was taken with no longer stands. Reported behaviour:
        // the button of a constraint in hand was not lit.
        self.held.as_ref().is_some_and(|held| {
            let view = held.view(HeldAs::InHand);
            let chosen =
                |group: &crate::ModeKey| view.spec.modes.iter().find(|g| g.key == *group).map(|g| view.chosen(g));
            let stands = |preset: &Preset| {
                preset.modes.iter().all(|mode| chosen(&mode.group) == Some(&mode.choice))
                    && preset.switches.iter().all(|switch| view.lit(&switch.key) == switch.is)
            };
            held.tool.spec().id == *tool
                && match preset {
                    Some(preset) => stands(preset),
                    None => held.preset.as_ref().is_none_or(|taken| !stands(taken)),
                }
        })
    }

    /// Takes a tool: the one in hand is put down first; the selection made before is taken by the slots that want
    /// it; the stage is worked out at once.
    pub fn take(&mut self, request: TakeRequest, view: &HostView<'_>) -> TakeAnswer {
        take::take(self, request, view)
    }

    /// One event of the tool in hand. With nothing in hand an event of the bar or the box of a view left on goes to
    /// that view's tool (its Flip, its numbers, its Close); any other event does nothing.
    pub fn step(&mut self, event: ToolEvent, view: &HostView<'_>) -> Vec<HostEffect> {
        if self.held.is_none() && event.is_of_bar_or_box() && self.standing.is_some() {
            self.held = self.standing.take();
            let mut effects = step::step(self, event, view);
            effects.extend(self.said_on_the_line());
            // still out of hand: closed it is gone; applied again it parked itself
            if let Some(held) = self.held.take() {
                self.standing = Some(held);
            }
            return effects;
        }
        let mut effects = step::step(self, event, view);
        effects.extend(self.said_on_the_line());
        effects
    }

    /// THE REFUSALS AND ERRORS AN EVENT WAS ANSWERED WITH, taken off the plate and said on the status line, once: the
    /// plate tells what the tool is doing, the line what came of what the person did, so the same words never stand in
    /// both places.
    fn said_on_the_line(&mut self) -> Vec<HostEffect> {
        let Some(held) = self.held.as_mut() else {
            return Vec::new();
        };
        let told = std::mem::take(&mut held.told);
        let mut aloud = Vec::new();
        for notice in told {
            if on_the_line(notice.tone) {
                aloud.push(HostEffect::Say(notice));
            } else {
                held.told.push(notice);
            }
        }
        aloud
    }

    /// Puts the tool in hand down: the view it asked for returned unless it was applied, what it keeps remembered.
    pub fn put_down(&mut self, why: PutDownWhy) -> Vec<HostEffect> {
        take::put_down(self, why)
    }

    /// The tool in hand put down without a word when the record it edits is no longer in the head of the history -
    /// deleted by another door (the cross of its row, the tree) or taken away by undo while the tool was open - as the
    /// released editing of a joint was left when its joint went (`edit = None`); else its picks let go with words when
    /// one of them is gone, or the tool put down when a click on a body took it ([`refresh::picks_gone`]). The head,
    /// not the revision shown: a gesture of the tool's own may lay its record anew while it is open.
    pub fn let_go_gone(&mut self, view: &HostView<'_>) -> Vec<HostEffect> {
        let doc = view.read().doc;
        let gone =
            self.held.as_ref().and_then(|held| held.state.editing.record()).is_some_and(|record| !doc.holds(record));
        if gone { self.put_down(PutDownWhy::RecordGone) } else { refresh::picks_gone(self, view) }
    }

    /// The tools of a new registry (an add-on switched on or off): a tool in hand the new table does not hold is put
    /// down.
    pub fn replace_tools(&mut self, tools: Arc<ToolTable>) -> Vec<HostEffect> {
        let gone = self.held_tool().is_some_and(|id| tools.get(id).is_none());
        self.tools = tools;
        if gone { self.put_down(PutDownWhy::Withdrawn) } else { Vec::new() }
    }
}
