//! A workbench: an interface plus what that interface calls. The one job owned here: say what a workbench is to the
//! program - its id, whether it is part of the CAD or an add-on with a switch, its head, what it registers, when it
//! is the one worked in, what its actions, cards and panels answer, and the section of the document an add-on keeps.
//!
//! A workbench receives read views and answers values; it never holds `&mut` anything of the program. The trait has
//! no default bodies, for the same reason as [`crate::Tool`]: the plugin adapter implements every method.

use std::fmt;
use std::sync::Arc;

use qymcad_doc::{AnyId, DocKey, DocView, Evaluation, Id, Refusal, SketchRec};
use qymcad_help::SectionId;
use qymcad_notice::Notice;
use qymcad_ops::{ContextPath, DerivedFacts, OpRequest, SketchFreedom, TrialProbe};
use qymcad_phrase::MessageKey;
use qymcad_pick::{Hit, HitLayout, Hover};
use qymcad_raster::DrawLayout;
use qymcad_select::{Selection, SelectionChange};
use qymcad_view::Sheet;

use crate::{
    ActionCode, CardKey, DeclaredCard, DeclaredPanel, DialogKey, IconRef, Lit, OpCode, PanelCode, PathSwitches,
    PressKey, RegisterRefusal, Registrar, ReopenTarget, SectionCode, SectionRequest, TakeRequest, UiEvent, WorkbenchId,
};

/// A workbench.
pub trait Workbench: Send + Sync {
    /// Its id.
    fn id(&self) -> WorkbenchId;

    /// Whether it is part of the CAD (always on) or an add-on (switched in the settings).
    fn kind(&self) -> BenchKind;

    /// Its name, icon and help section.
    fn head(&self) -> BenchHead;

    /// Registers everything it contributes. Not called for an add-on switched off, so such an add-on has no word,
    /// command, key, help section, settings row, icon or card on screen.
    ///
    /// # Errors
    ///
    /// Why the workbench cannot register; the registry lists the refusal and the program goes on without it.
    fn register(&self, reg: &mut Registrar) -> Result<(), RegisterRefusal>;

    /// Whether it is the workbench worked in, in the context the person is in.
    fn claims(&self, context: &BenchView<'_>) -> Claim;

    /// Runs one of its actions (new part, insert, interference), run from `origin` (a button, a key): a tool the action
    /// takes is taken from there.
    fn act(&self, action: &ActionCode, view: &BenchView<'_>, origin: &crate::Origin) -> ActOutcome;

    /// The content of one of its cards.
    fn card(&self, card: &CardKey, view: &BenchView<'_>) -> DeclaredCard;

    /// The content of one of its panels.
    fn panel(&self, panel: &PanelCode, view: &BenchView<'_>) -> DeclaredPanel;

    /// THE CARD OF A RECORD OF ITS OWN PICKED WHILE IT IS NOT WORKED IN (a sketch picked in the tree, not open), its
    /// rows' events coming back to [`Workbench::ui_event`]; `None` where it has none and the program's card of the
    /// record stands. None by default.
    fn record_card(&self, _record: AnyId, _view: &BenchView<'_>) -> Option<DeclaredCard> {
        None
    }

    /// What the person did in a declared row of its cards or panels.
    fn ui_event(&self, event: &UiEvent, view: &BenchView<'_>) -> ActOutcome;

    /// The section of the document it keeps: none for a CAD workbench, whose data is the document itself.
    fn section(&self) -> SectionUse;

    /// The looks it asks the scene to lay on bodies while the person stands where `view` says (the bodies of a clash
    /// painted in the colour of a clash while its switch is on). The program adds them to the looks of every frame and
    /// knows no switch of a workbench by name. None by default.
    fn looks(&self, _view: &BenchView<'_>) -> Vec<qymcad_scene::ItemLook> {
        Vec::new()
    }

    /// How a tool waiting for a face takes one while the person stands where `view` says, `key` whether the key of
    /// seeing through is held: through the near faces, the bodies drawn see-through, when the workbench's setting asks
    /// it, else the nearest face seen from its front. Front by default.
    fn faces_seen(&self, _view: &BenchView<'_>, _key: KeyHeld) -> qymcad_pick::space::FacesSeen {
        qymcad_pick::space::FacesSeen::Front
    }

    /// Whether the helper geometry stands in the view while the person stands where `view` says: the sketches and the
    /// datums of the parts, each hidden by a switch of the workbench (the contours and the datums of an assembly's
    /// parts), else shown; what is open and what a tool takes always. Shown by default.
    fn outlines(&self, _view: &BenchView<'_>) -> qymcad_scene::HelperOutlines {
        qymcad_scene::HelperOutlines::default()
    }

    /// The layouts it lays over the view while the person stands where `view` says, over what `over` says: each one
    /// value the picker hits and the painters draw (the badges of the constraints of the open sketch). The program
    /// lays them every frame beside the handles of the tool in hand and knows none of them by name. None by default.
    fn layouts(&self, _view: &BenchView<'_>, _over: &ViewOver<'_>) -> Vec<Arc<dyn ViewLayout>> {
        Vec::new()
    }

    /// What the bar of the tool in hand says while nothing is in hand and the workbench is worked in: the Sketch's
    /// bar names the selection and says what a click does. Nothing by default: the bar stands empty.
    fn rest_bar(&self) -> Option<RestBar> {
        None
    }

    /// What every bar of the workbench tells beside its ends. Nothing by default.
    fn bar_tells(&self) -> BarTells {
        BarTells::Nothing
    }

    /// The menu the right button opens over the view while the workbench is worked in where `view` says, laid out
    /// over what is selected (the Sketch's: delete, construction, the curves lying here, the dimensions and the
    /// constraints of what is selected, select all). `None` by default: the program's own menu of the view, the
    /// commands placed on the canvas and the insert.
    fn view_menu(&self, _view: &BenchView<'_>) -> Option<crate::ViewMenu> {
        None
    }

    /// WHETHER A BARE PRESS OF THE LEFT BUTTON ON `hit`, nothing in hand, takes it to drag while the workbench is
    /// worked in where `view` says; a press on a thing not taken moves the view (the Sketch's: a curve not selected
    /// and a point a drag does not lead are not taken, and their press moves the sheet). Everything by default.
    fn press_takes(&self, _hit: &Hit, _view: &BenchView<'_>) -> bool {
        true
    }

    /// THE WORDS OF A CLICK THAT SELECTS, nothing in hand: what the status line says of `change`, the selection a
    /// click on `hit` makes while the workbench is worked in where `view` says (the Sketch's: a text, a note, a
    /// constraint selected, a line picked at its middle). None by default.
    fn picked_said(&self, _hit: &Hit, _change: &SelectionChange, _view: &BenchView<'_>) -> Option<Notice> {
        None
    }

    /// WHOSE WORDS STAND ON THE PLATE AS THE HINT OF A TOOL IN HAND: by default the hint of the command row that took
    /// it, last on the plate; the Sketch's tools say their own hints ([`crate::Derived::says`]), the words the
    /// released status line held for each of them.
    fn tool_hint(&self) -> ToolHint {
        ToolHint::Row
    }

    /// WHAT THE STATUS LINE SHOWS BESIDE WHAT WAS SAID while the workbench is worked in where `view` says, in the colour
    /// of its role (the Sketch's: the degrees of freedom of the sketch open and where it stands). None by default.
    fn status_words(&self, _view: &BenchView<'_>) -> Option<crate::TintedRow> {
        None
    }

    /// HOW DEFINED THE POINTS OF THE SKETCH OPEN ARE while the workbench is worked in where `view` says: the points a
    /// motion still moves and whether the constraints argue, what the view colours the points by (the Sketch's, from
    /// the one reading it keeps of the sketch open). None by default.
    fn open_freedom(&self, _view: &BenchView<'_>) -> Option<OpenFreedom> {
        None
    }
}

/// Whether the key of seeing through the faces is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyHeld {
    /// It is held.
    Held,
    /// It is not.
    Free,
}

/// The freedom of the sketch open, as its solve answered it ([`Workbench::open_freedom`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenFreedom {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// Its freedom.
    pub freedom: SketchFreedom,
    /// Which of its points stand in the view at rest, as the settings of the sketch ask.
    pub shown: PointsShown,
    /// The points the constraints that argue tie: drawn red and always shown, the other points by their freedom.
    pub arguing: std::collections::BTreeSet<Id<qymcad_doc::SketchPointRec>>,
}

/// WHICH POINTS OF THE OPEN SKETCH THE VIEW DRAWS AT REST: the setting "Show the points of the geometry".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointsShown {
    /// Every point.
    Every,
    /// A point standing alone always; a point of a curve (its ends, centre, middle) only while the curve is under the
    /// pointer or selected; a point a constraint that argues ties always ([`OpenFreedom::arguing`]).
    OfCurvesLit,
}

/// Whose words stand on the plate as the hint of a tool in hand ([`Workbench::tool_hint`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolHint {
    /// The hint of the command row that took the tool, last on the plate, after the gate's standing words.
    Row,
    /// The tool's own words only.
    Own,
}

/// The bar of a workbench with nothing in hand: the head it names and the words of what a click does, weak after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RestBar {
    /// The name of the head.
    pub name: MessageKey,
    /// The icon of the head.
    pub icon: IconRef,
    /// What a click does.
    pub hint: MessageKey,
}

/// What the bars of a workbench tell beside their ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarTells {
    /// Nothing.
    Nothing,
    /// How many things are selected.
    Selection,
}

/// A layout laid over the view: hit by the one picker ([`HitLayout`]) and drawn by the painters ([`DrawLayout`]) from
/// the same value, so what is drawn is what is hit.
pub trait ViewLayout: HitLayout + DrawLayout {}

impl<T: HitLayout + DrawLayout> ViewLayout for T {}

/// What the layouts of a workbench are laid over in a frame.
#[derive(Clone, Copy)]
pub struct ViewOver<'a> {
    /// The flat sheet of the open sketch, when the view shows one.
    pub sheet: Option<&'a Sheet>,
    /// The camera of the 3D view, when the view shows the space.
    pub space: Option<&'a qymcad_view::Camera>,
    /// What the pointer was over in the frame before.
    pub hover: &'a Hover,
    /// The trials of the session: a solve asked of a sketch as it stands.
    pub probe: &'a dyn TrialProbe,
    /// The request the tool in hand would apply now, its draft complete and checked ([`crate::ToolHost::drafted`]):
    /// a workbench lays what it would make where it will stand (a dimension being placed, the label of one dragged),
    /// as it lays what the document holds. `None` with nothing in hand or a draft not ready.
    pub drafted: Option<&'a OpRequest>,
    /// The record the item of a list under the pointer stands for, lit in the view as the pointer over it lights it
    /// (the released row of a constraint lit its badge, its points and its lines).
    pub listed: Option<AnyId>,
}

/// Whether a workbench is part of the CAD or an add-on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BenchKind {
    /// Part of the CAD: always on, no switch, no section of its own (Sketch, Part, Assembly).
    Cad,
    /// An add-on: a switch in the settings, its own section of the document.
    AddOn(AddOnSwitch),
}

/// The switch of an add-on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AddOnSwitch {
    /// Its state before the person sets it.
    pub default: Lit,
}

/// The name, icon and help section of a workbench.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BenchHead {
    /// Its name.
    pub name: MessageKey,
    /// Its icon.
    pub icon: IconRef,
    /// Its section of the help.
    pub help: SectionId,
}

/// Whether a workbench is the one worked in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Claim {
    /// It is: the first workbench, in the program's order, that claims the context is the active one.
    Active,
    /// It could be (offered on the path bar).
    Available,
    /// It is not.
    No,
}

/// What a workbench reads: the document and the numbers of its values, the facts of the derived data, the selection,
/// the component path worked in, the open sketch, the add-on chosen on the path bar and the switches of the path bar.
/// Read views only: a card or a panel says what the last solve left (a joint at its stop, arguing with the others,
/// the freedoms of the part it drives, the clashes of the assembly) from the same facts a tool reads.
#[derive(Clone, Copy)]
pub struct BenchView<'a> {
    /// The document.
    pub doc: DocView<'a>,
    /// The key of the document as it stands (`DocState::key`, a frame's own key in a held gesture): equal keys hold
    /// equal content, so a workbench remembers what it read of the document by it.
    pub key: DocKey,
    /// The key of the committed head: `key` itself at rest, the revision a held gesture lays its frames over while one
    /// is held. What is too costly to read again on every frame of a drag (the freedom of a sketch) stays as read of
    /// it until the gesture ends: a sketch is coloured again once the action is over.
    pub head: DocKey,
    /// The number of every value of the document (`DocState.evaluation`): a limit typed as a formula read as the
    /// number a reading is compared with.
    pub evaluation: &'a Evaluation,
    /// The facts of the derived data, read against the document as it stands (`SessionView::facts`).
    pub facts: &'a dyn DerivedFacts,
    /// The switches of the path bar, as the person set them.
    pub switches: &'a PathSwitches,
    /// The selection.
    pub selection: &'a Selection,
    /// The records the tool in hand holds in its slots ([`crate::ToolState::records_held`]); empty with nothing in hand.
    pub held: &'a [AnyId],
    /// The record the tool in hand reopened for editing ([`crate::Editing::record`]): a dimension whose box stands at
    /// the geometry, read by a list that shows its row in words while the box holds it.
    pub editing: Option<AnyId>,
    /// The component path worked in.
    pub context: &'a ContextPath,
    /// The sketch open for editing.
    pub sketch: Option<Id<SketchRec>>,
    /// The add-on the person chose on the path bar.
    pub add_on: Option<&'a WorkbenchId>,
    /// The trials of the session: a solve asked of a sketch as it stands (the freedom its panel tells).
    pub probe: &'a dyn TrialProbe,
    /// The reach of a pick at the zoom the view stands at: how long a distance of the screen is on the model (the
    /// stitch of a sketch's panel makes one the points 10 points of the screen apart).
    pub zoom: crate::GrabReach,
    /// How the person reads numbers: what a caption drawn by the workbench measures its room by.
    pub numbers: qymcad_value::NumberStyle,
    /// The values of the workbenches' settings, as they stand: what a workbench reads of its own to draw (the
    /// numbers of the points of a sketch, the words of a dimension's label).
    pub settings: &'a crate::ToolSettings,
    /// How the window names a record it shows, in the person's words ([`qymcad_ops::ShownName`]): what a name typed
    /// at a card is told apart from the names beside it by.
    pub names: &'a qymcad_ops::ShownName<'a>,
}

/// What an action or a row event of a workbench asks the program to do.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ActOutcome {
    /// The asks, in order.
    pub asks: Vec<BenchAsk>,
}

/// One ask of a workbench.
#[derive(Clone, Debug, PartialEq)]
pub enum BenchAsk {
    /// A change of the document: through the session's one door, one undo step.
    Operation(OpRequest),
    /// A change of the document, one undo step, and what follows what it made ([`AfterMade`]): selected, as a tool put
    /// down after its step selects what it made, or entered.
    Make(MakeAsk),
    /// A change of the add-on's own section: one undo step too.
    Section(SectionRequest),
    /// Something about the tool in hand.
    Tool(ToolRequest),
    /// Tell the person.
    Say(Notice),
    /// Open a dialog.
    Dialog(DialogKey),
    /// Ask the person for a file; the file chosen comes back to the action.
    ChooseFile(FileAsk),
    /// A record a list of the workbench names, clicked: a pick of its row for the tool in hand (a slot that takes rows
    /// of its kind takes it, as the released relation took a joint clicked in the list), or, with nothing in hand, the
    /// record selected.
    Pick(AnyId),
    /// Open a sketch for editing, as a double click on its row in the tree opens it.
    OpenSketch(Id<SketchRec>),
    /// Set a switch a workbench declares, as its chip on the path bar sets it: the toggle of a panel that stands for it.
    Switch(SwitchSet),
    /// Delete records after the program's one question: what goes and what is built on it, by name. A button of a
    /// card never deletes past it - whether a person was asked must not depend on which door they took.
    Delete(Vec<AnyId>),
}

/// A switch set from a panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwitchSet {
    /// The switch.
    pub switch: crate::PathSwitchRef,
    /// Its state now.
    pub lit: Lit,
}

/// A change of the document asked with what follows what it made.
#[derive(Clone, Debug, PartialEq)]
pub struct MakeAsk {
    /// The change.
    pub request: OpRequest,
    /// What follows what it made.
    pub then: AfterMade,
}

/// What follows what a change asked by a workbench made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterMade {
    /// It is selected.
    Selected,
    /// The component it made is entered, as the released "New part" and "New subassembly" stepped into what they made
    /// (`EnterComponent`): the person works in it next.
    Entered,
}

/// A file asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileAsk {
    /// The action the file chosen goes back to.
    pub action: ActionCode,
    /// The codes of the formats offered, as the format table names them.
    pub formats: Vec<crate::Code>,
}

/// A request about the tool in hand, from anywhere outside the frame (the tree, the properties, a glyph, a menu).
#[derive(Clone, Debug, PartialEq)]
pub enum ToolRequest {
    /// Take a tool.
    Take(TakeRequest),
    /// Reopen the tool that edits this record: the one reopen door.
    Reopen(ReopenTarget),
    /// Put the tool in hand down.
    PutDown,
    /// Press this one-shot button of the tool in hand, as its button on the bar does ([`crate::ToolEvent::Pressed`]).
    Press(PressKey),
}

/// The section of the document a workbench keeps.
pub enum SectionUse {
    /// None.
    None,
    /// Its own, read and written by this codec.
    Own(Box<dyn SectionCodec>),
}

impl fmt::Debug for SectionUse {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SectionUse::None => formatter.write_str("None"),
            SectionUse::Own(codec) => write!(formatter, "Own({})", codec.code()),
        }
    }
}

/// The reader and writer of an add-on's section of the document: the file `workbenches/<code>.ron` of the bundle.
pub trait SectionCodec: Send + Sync {
    /// The section's code.
    fn code(&self) -> SectionCode;

    /// The section read from its bytes. Empty bytes are the section of a document that holds none yet: the codec
    /// reads them as its empty section.
    ///
    /// # Errors
    ///
    /// Why the bytes are no section of this add-on; the document opens with the section kept as read.
    fn read(&self, bytes: &[u8]) -> Result<SectionData, Refusal>;

    /// The bytes of the section.
    fn write(&self, data: &SectionData) -> Vec<u8>;
}

/// The value of an add-on's section, as its codec reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct SectionData {
    value: ron::Value,
}

impl SectionData {
    /// A section holding `value`.
    #[must_use]
    pub fn new(value: ron::Value) -> SectionData {
        SectionData { value }
    }

    /// What it holds.
    #[must_use]
    pub fn value(&self) -> &ron::Value {
        &self.value
    }
}

/// The bytes of a section as read from the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionBytes {
    bytes: Vec<u8>,
}

impl SectionBytes {
    /// These bytes.
    #[must_use]
    pub fn new(bytes: Vec<u8>) -> SectionBytes {
        SectionBytes { bytes }
    }

    /// The bytes.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// A section of the document as the program holds it.
#[derive(Clone, Debug, PartialEq)]
pub enum SectionState {
    /// Read by the add-on's codec.
    Loaded(SectionData),
    /// The add-on is off or absent: the bytes are kept as read and written back unchanged.
    Kept(SectionBytes),
}

impl SectionState {
    /// The section of `bytes`: read by the codec of an add-on that is on, kept as read when there is none.
    ///
    /// # Errors
    ///
    /// The codec's refusal.
    pub fn open(bytes: Vec<u8>, codec: Option<&dyn SectionCodec>) -> Result<SectionState, Refusal> {
        match codec {
            Some(codec) => codec.read(&bytes).map(SectionState::Loaded),
            None => Ok(SectionState::Kept(SectionBytes::new(bytes))),
        }
    }

    /// The bytes to save: a kept section byte for byte as read, a loaded one as its codec writes it.
    #[must_use]
    pub fn bytes(&self, codec: &dyn SectionCodec) -> Vec<u8> {
        match self {
            SectionState::Loaded(data) => codec.write(data),
            SectionState::Kept(kept) => kept.bytes().to_vec(),
        }
    }
}

/// An operation an add-on defines on its own section: the check and the write, pure, as an operation of the
/// document is.
pub trait SectionOp: Send + Sync {
    /// Its code and the name of its undo step.
    fn head(&self) -> SectionOpHead;

    /// Why `request` may not run on `section`, or `None` when it may.
    fn check(&self, request: &SectionRequest, section: &SectionData, doc: &DocView<'_>) -> Option<Refusal>;

    /// The section after `request`.
    ///
    /// # Errors
    ///
    /// The refusal of the check; nothing changes.
    fn apply(&self, request: &SectionRequest, section: &SectionData, doc: &DocView<'_>)
    -> Result<SectionData, Refusal>;
}

/// The code of a section operation and the name of its undo step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionOpHead {
    /// The code.
    pub op: OpCode,
    /// The name of its undo step.
    pub name: MessageKey,
}
