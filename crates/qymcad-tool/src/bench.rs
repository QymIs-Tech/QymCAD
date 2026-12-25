//! A workbench: an interface plus what that interface calls. The one job owned here: say what a workbench is to the
//! program - its id, whether it is part of the CAD or an add-on with a switch, its head, what it registers, when it
//! is the one worked in, what its actions, cards and panels answer, and the section of the document an add-on keeps.
//!
//! A workbench receives read views and answers values; it never holds `&mut` anything of the program. The trait has
//! no default bodies, for the same reason as [`crate::Tool`]: the plugin adapter implements every method.

use std::sync::Arc;

use qymcad_doc::{
    AnyId, BodyRef, DocKey, DocView, Evaluation, Id, Refusal, Section, SectionChange, SketchRec, Visibility,
};
use qymcad_help::SectionId;
use qymcad_notice::Notice;
use qymcad_ops::{ContextPath, DerivedFacts, OpRequest, ShapeCopy, ShapeOf, SketchFreedom, TrialProbe};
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

    /// WHAT THE PERSON IS WARNED OF BEFORE THE WORKBENCH IS TRUSTED (an add-on in development whose programs move a real
    /// machine): said as a warning at the top of its page of the settings and in "About the program", there whether the
    /// add-on is on or off. `None` by default.
    fn caution(&self) -> Option<MessageKey> {
        None
    }

    /// Registers everything it contributes. Not called for an add-on switched off, so such an add-on has no word,
    /// command, key, help section, settings row, icon or card on screen; its name beside its switch and its caution
    /// ([`Workbench::caution`]) are read without it.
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

    /// THE NAME OF THE RECORD `item` OF ITS OWN as its row shows it ([`BenchLaid::records`]), to be typed over in the
    /// row; `None` by default and for a record the person does not name.
    fn laid_name(&self, _item: qymcad_doc::LaidRef, _view: &BenchView<'_>) -> Option<qymcad_phrase::Phrase> {
        None
    }

    /// WHAT A NAME TYPED OVER THAT OF A RECORD OF ITS OWN ASKS ([`Workbench::laid_name`]).
    fn laid_renamed(&self, _named: &LaidNamed, _view: &BenchView<'_>) -> Option<BenchAsk> {
        None
    }

    /// WHAT THE GENERAL DELETE ASKS of the records of its own selected, asked while it is the add-on worked in: nothing
    /// of the CAD is deleted then.
    fn laid_deleted(&self, _view: &BenchView<'_>) -> Vec<BenchAsk> {
        Vec::new()
    }

    /// WHY ITS COMMAND `command` HAS NOTHING TO WORK ON as `view` stands (an operation of a machining with no setup
    /// made): its button stands faded and says it, and the command run is refused with the same words. `None` by
    /// default: what a row needs of the document it says by [`crate::Needs`]. A workbench of a plugin has no way to
    /// answer it.
    fn lacks(&self, _command: &qymcad_value::Code, _view: &BenchView<'_>) -> Option<Refusal> {
        None
    }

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

    /// HOW MANY RECORDS ITS SECTION `section` HOLDS, by its own reading of its bytes (the parts, setups and operations
    /// of a machining): what the checks of a tool measure a change of the section by, beside its side files, as a
    /// record of an add-on may keep no side file. None by default, and for bytes it does not read.
    fn section_records(&self, _section: &Section) -> u32 {
        0
    }

    /// WHAT STANDS AFTER A REBUILD LANDED that the person is to be told: a part an add-on copied changed in the CAD.
    /// Asked once for every revision of the derived data; the program says each one when it first stands and hands them
    /// back to the workbench in [`BenchView::standing`]. `shapes` copies a body, or a plate cut by a sketch, as the
    /// kernel saves it, for a comparison the recipe alone cannot settle. None by default.
    fn after_rebuild(&self, _view: &BenchView<'_>, _shapes: &dyn crate::ShapeDoor) -> Vec<Watched> {
        Vec::new()
    }

    /// WHAT IT ASKS AS THE PERSON COMES TO WORK IN IT on the path bar, `view` standing in it already: the machine a
    /// machining starts from, asked before the work can go on. Nothing by default.
    fn entered(&self, _view: &BenchView<'_>) -> Vec<BenchAsk> {
        Vec::new()
    }

    /// WHAT IT ASKS ONCE WHAT IT WAITED FOR STANDS, asked at every frame of every workbench switched on, whichever the
    /// person works in: a file the person asked for while the pictures it holds were still being drawn, written as
    /// they stand. It answers nothing until then, and nothing again after. Nothing by default.
    fn ready(&self, _view: &BenchView<'_>) -> Vec<BenchAsk> {
        Vec::new()
    }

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

    /// WHAT IT LAYS IN THE VIEW beside the bodies of the CAD while the person stands where `view` says: the copies of
    /// parts a machining keeps, by their side files, and a plate under them. The program draws each side file through
    /// the kernel once, lays the plate under what was drawn, and knows no workbench by name. Nothing by default.
    fn laid(&self, _view: &BenchView<'_>) -> BenchLaid {
        BenchLaid::default()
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

    /// WHAT THE STATUS LINE SHOWS BESIDE WHAT WAS SAID while the workbench is worked in where `view` says, in the
    /// colour of its role (the Sketch's: the degrees of freedom of the sketch open and where it stands). None by
    /// default.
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
    /// What a drag carries of the open sketch with nothing written yet: what is laid over the curves carried stands
    /// on them where they are drawn.
    pub carried: Option<&'a qymcad_ops::CarriedSketch>,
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
    /// How many times the document was replaced by another since the program started: a workbench that keeps something
    /// of a document beside it - what is ticked in a window - tells by it that the document is another.
    pub document: u64,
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
    /// The person's shelf of resources: the controllers a program is written for.
    pub shelves: &'a dyn crate::ShelfDoor,
    /// The switches of the path bar, as the person set them.
    pub switches: &'a PathSwitches,
    /// The selection.
    pub selection: &'a Selection,
    /// The records the tool in hand holds in its slots ([`crate::ToolState::records_held`]); empty with nothing in
    /// hand.
    pub held: &'a [AnyId],
    /// The record the tool in hand reopened for editing ([`crate::Editing::record`]): a dimension whose box stands at
    /// the geometry, read by a list that shows its row in words while the box holds it.
    pub editing: Option<AnyId>,
    /// The record of an add-on's section the tool in hand reopened ([`crate::Editing::AddOn`]): a setup of a machining
    /// changed, which the add-on lays as the tool's preview shows it, not as it stood.
    pub reopened: Option<qymcad_doc::LaidRef>,
    /// The component path worked in.
    pub context: &'a ContextPath,
    /// The sketch open for editing.
    pub sketch: Option<Id<SketchRec>>,
    /// The add-on the person chose on the path bar.
    pub add_on: Option<&'a WorkbenchId>,
    /// The tool in hand, if any: a workbench shows what its tool needs while it is in hand.
    pub in_hand: Option<&'a crate::ToolId>,
    /// Whose bodies stand in the view: those the workbench lays, or those its tool in hand lays in their place.
    pub laid_by: crate::LaidBy,
    /// The record the bodies the tool in hand lays are of ([`crate::ToolLaid::of`]): the setup a simulation plays,
    /// whose marks stand over them whichever setup is the active one.
    pub laid_of: Option<qymcad_doc::LaidRef>,
    /// What stood after the last rebuild ([`Workbench::after_rebuild`]), each under the workbench that saw it.
    pub standing: &'a [crate::Owned<Watched>],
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
    /// The words the person reads, in the language chosen ([`qymcad_phrase::ShownWords`]): what a name typed on a
    /// card is compared with, and what the names a workbench writes into a file are said in.
    pub words: &'a dyn qymcad_phrase::ShownWords,
    /// The ticks of the sketches, read when asked: what a list of sketches of an add-on shows on its rows.
    pub eyes: &'a dyn SketchEyes,
    /// The file the document is kept in; none before it is first saved. What a workbench writes beside the project
    /// (the folder of its programs, kept relative to it) is found from here.
    pub file: Option<&'a std::path::Path>,
    /// The pictures of what a workbench lays, drawn by the program ([`BenchView::picture`]).
    pub pictures: &'a dyn crate::LaidPictures,
}

/// What a workbench lays in the view ([`Workbench::laid`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BenchLaid {
    /// The exact shapes it keeps, each drawn where it stands.
    pub shapes: Vec<LaidShape>,
    /// Bodies of no side file, each a mesh drawn where it stands: the clamps of a machining.
    pub bodies: Vec<qymcad_scene::LaidBody>,
    /// What they stand on and how the view stands over it, when it asks so.
    pub stand: Option<Stand>,
    /// The records of its section an item of a list selects ([`crate::ItemExtras::selects`]), whether a body of them is
    /// in the view or not: an operation, a setup, a copy unticked. One gone from here and from the view leaves the
    /// selection.
    pub records: Vec<qymcad_doc::LaidRef>,
    /// The sketches asked beside the shapes ([`qymcad_scene::LookAsk::Beside`]) that stand elsewhere in the CAD, each
    /// carried onto the shape of its part: seen there and picked there.
    pub carried: Vec<qymcad_scene::Carried>,
}

/// WHAT IS LAID STANDS ON THIS PLATE, SEEN SO: the plate and the frame the 3D view is seated in over it, one value, so
/// the plate stays where it stands on the screen while what lies on it is moved, turned and turned over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    /// The frame the view is seated in, in the world: its Z stands up on the screen and its floor is the floor of the
    /// view - parts turned over on their table are seen as they lie there.
    pub frame: qymcad_math::Placement,
    /// The plate what is laid lies on.
    pub plate: qymcad_scene::LaidPlate,
    /// Whether anything is there to lie on it.
    pub holds: PlateHolds,
}

/// WHETHER ANYTHING IS THERE TO LIE ON A PLATE, drawn or not: a part hidden by its tick is there still, so the view
/// tells a plate the last part left from one whose parts are all hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlateHolds {
    /// Nothing: the plate stands bare.
    Nothing,
    /// Something, shown or hidden.
    Parts,
}

/// THE TICKS OF THE VIEW as the person set them: whether a sketch stands in the view at rest, hidden by the person or,
/// not ticked by them, by the operation made of it ([`qymcad_scene::SketchTicks`]); how the person ticked any item, a
/// record of an add-on too, by the one door of the ticks (`BenchAsk::HandShow`).
pub trait SketchEyes {
    /// Whether `sketch` is ticked shown.
    fn ticked(&self, sketch: Id<SketchRec>) -> Visibility;

    /// How the person ticked `item`; `None` where they never did.
    fn hand_ticked(&self, item: &qymcad_doc::ItemRef) -> Option<Visibility>;
}

/// A name typed for a record of an add-on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaidNamed {
    /// The record.
    pub item: qymcad_doc::LaidRef,
    /// What was typed.
    pub name: String,
}

/// An exact shape a workbench keeps in a side file of its section, laid in the view.
#[derive(Clone, Debug, PartialEq)]
pub struct LaidShape {
    /// The item it is.
    pub item: qymcad_doc::LaidRef,
    /// The shape, as the kernel saved it.
    pub shape: qymcad_doc::SideFile,
    /// Where it stands in the world.
    pub world: qymcad_math::Placement,
    /// How it looks.
    pub look: qymcad_scene::LaidLook,
}

/// A condition a workbench sees standing after a rebuild: its words, said once when it first stands, and a number the
/// workbench keeps for itself to the next rebuild (what it compared already, so it need not compare again).
#[derive(Clone, Debug, PartialEq)]
pub struct Watched {
    /// What it is about, as the workbench names it in its rows (the item of a part in a list).
    pub about: crate::RowCode,
    /// What it says; none for a thing kept quietly.
    pub notice: Option<Notice>,
    /// The number the workbench keeps of it; none for none.
    pub kept: Option<qymcad_math::Bits128>,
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
    /// Show or hide an item by its tick, as the tick of its row in the tree does: view state of the document, no step.
    HandShow(qymcad_scene::HandShown),
    /// Set a switch a workbench declares, as its chip on the path bar sets it: the toggle of a panel that stands for
    /// it.
    Switch(SwitchSet),
    /// Delete records after the program's one question: what goes and what is built on it, by name. A button of a
    /// card never deletes past it - whether a person was asked must not depend on which door they took.
    Delete(Vec<AnyId>),
    /// Write files the workbench made (the programs of a machining) into a folder it names: the export's job and
    /// words, no chooser.
    WriteInto(WriteInto),
    /// Ask the person for a folder; the folder chosen comes back to the workbench as [`crate::UiEvent::FolderChosen`]
    /// for the row that asked.
    ChooseFolder(FolderAsk),
    /// Show a folder in the system's file manager, made first when it is not there.
    ShowFolder(std::path::PathBuf),
    /// Change the person's folder of resources: the shelf a workbench reads ([`crate::ShelfDoor`]) holds the change on
    /// the next frame.
    Shelf(ShelfAsk),
}

/// FILES A WORKBENCH MADE, written into a folder it names, each under the name it is offered under.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WriteInto {
    /// The files, in the order they are written.
    pub files: Vec<BenchFile>,
    /// The folder; made when it is not there.
    pub folder: std::path::PathBuf,
    /// What is done with a file of the same name there.
    pub replace: Replace,
}

/// What a write does with a file of the same name in its folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Replace {
    /// One question first, for all of them, counting those there.
    Asked,
    /// Replaced at once: the workbench showed each of them as out of date - its own bytes of before - before the press.
    Shown,
    /// One question first, naming the files the workbench found changed outside the program: their bytes are not those
    /// it wrote there last. They may be kept and the rest written.
    Changed {
        /// Their names in the folder, with their extensions.
        names: Vec<String>,
    },
}

/// A FOLDER ASKED OF THE PERSON for a row of a workbench's panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderAsk {
    /// The workbench the answer goes back to.
    pub bench: WorkbenchId,
    /// The row that asked.
    pub row: crate::RowCode,
    /// Where the chooser opens; where the last export went when none.
    pub start: Option<std::path::PathBuf>,
}

/// A CHANGE OF THE PERSON'S FOLDER OF RESOURCES: a built-in one is never changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShelfAsk {
    /// Write a file of the person's: over their file of the id the bytes hold, or a new one for an id nobody has.
    Save(ShelfFile),
    /// Remove a file of the person's.
    Remove(ShelfRef),
    /// Bring a file of the kind into the person's folder, chosen in the system's chooser: one of the id of a file of
    /// theirs is refused, never written over.
    Import(qymcad_home::ResourceKind),
}

/// A file of the person's to write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShelfFile {
    /// The kind of the resource.
    pub kind: qymcad_home::ResourceKind,
    /// Its bytes, its id inside them.
    pub bytes: Vec<u8>,
}

/// A resource of the shelf named.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ShelfRef {
    /// Its kind.
    pub kind: qymcad_home::ResourceKind,
    /// Its id.
    pub id: qymcad_home::ResourceId,
}

/// BYTES A WORKBENCH WRITES INTO A FILE, offered under a name and an extension.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BenchFile {
    /// The name the file is offered under.
    pub stem: qymcad_home::FileStem,
    /// The extension of the file, without its dot (`nc`).
    pub extension: String,
    /// What the file is, as the words say it ("G-code program"): the name of its filter and what is said once
    /// written.
    pub kind: qymcad_phrase::Key,
    /// The bytes.
    pub bytes: Vec<u8>,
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
    /// Choose this choice of a group of the bar of the tool in hand, as a click on it does
    /// ([`crate::ToolEvent::Chose`]): a window that lists what the group offers.
    Choose(crate::ModeIs),
}

/// The section of the document a workbench keeps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SectionUse {
    /// None.
    None,
    /// Its own, under this code: the file `workbenches/<code>.ron` of the bundle and its side files. The add-on reads
    /// and writes its bytes itself, in its operations; the document keeps them byte for byte.
    Own(SectionCode),
}

/// What a section operation is run against: the document, what its rebuild found, and the copies of the shapes it
/// asked for ([`SectionOp::copies_of`]) - none while a tool's draft is only checked.
#[derive(Clone, Copy)]
pub struct SectionCtx<'a> {
    /// The document as it stands.
    pub doc: DocView<'a>,
    /// What its rebuild found.
    pub facts: &'a dyn DerivedFacts,
    /// The number of every value of the document: the height of a text of a sketch an operation reads.
    pub evaluation: &'a Evaluation,
    /// The copies of the shapes the request picks, when the operation needs them and it is applied.
    pub copies: &'a [ShapeCopy],
    /// The person's shelf of resources: a cutter of a library an operation copies into its section.
    pub shelves: &'a dyn crate::ShelfDoor,
}

/// An operation an add-on defines on its own section: the check and the write, pure, as an operation of the
/// document is. The add-on reads its bytes itself.
pub trait SectionOp: Send + Sync {
    /// Its code and the name of its undo step.
    fn head(&self) -> SectionOpHead;

    /// The shapes whose copies `request` needs when it is applied, as the kernel saves them: none for an operation
    /// that keeps no copy of a shape.
    fn copies_of(&self, _request: &SectionRequest, _ctx: &SectionCtx<'_>) -> Vec<ShapeOf> {
        Vec::new()
    }

    /// The bodies whose copies `request` reads drawn when it is applied ([`DerivedFacts::body_drawn`]): the program
    /// draws them before it runs. None for an operation that reads no copy it is about to take.
    fn drawn_of(&self, _request: &SectionRequest, _ctx: &SectionCtx<'_>) -> Vec<BodyRef> {
        Vec::new()
    }

    /// Why `request` may not run on `section`, or `None` when it may.
    fn check(&self, request: &SectionRequest, section: &Section, ctx: &SectionCtx<'_>) -> Option<Refusal>;

    /// What `request` makes of `section`.
    ///
    /// # Errors
    ///
    /// The refusal of the check; nothing changes.
    fn apply(
        &self,
        request: &SectionRequest,
        section: &Section,
        ctx: &SectionCtx<'_>,
    ) -> Result<SectionChange, Refusal>;
}

/// The code of a section operation and the name of its undo step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionOpHead {
    /// The code.
    pub op: OpCode,
    /// The name of its undo step.
    pub name: MessageKey,
}
