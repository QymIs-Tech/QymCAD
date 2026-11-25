//! The contract of a tool: what the harness checks of every tool, built-in or plugin, through real frames. The one
//! job owned here: a contract holds only what the spec cannot say (the fixture, where to click, the typical values
//! and what they make, the refusals expected), and the points to check are generated from the spec and the contract
//! together ([`contract_points`]), so a point is never skipped because it was "not described yet".
//!
//! - `outcome`: what a tool leaves behind, as the harness measures it.
//! - `points`: the points generated from a spec and its contract, and what a contract lacks against its spec.
//! - `values`: the numbers of a field's range a point types and the bad texts it must refuse, from the field's spec.

use std::time::Duration;

use qymcad_doc::{FeatureCode, FeatureField, RefusalCode};
use qymcad_math::{Point2, Point3};
use qymcad_phrase::{MessageKey, PluginId};
use qymcad_value::Ident;

mod outcome;
mod points;
mod values;

pub use outcome::*;
pub use points::*;
pub use values::*;

use crate::{FieldKey, FixtureCode, GrabBy, ItemField, ModeIs, PressKey, SlotKey, SwitchIs, ToolId};

/// The contract of one tool.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolContract {
    /// The tool.
    pub tool: ToolId,
    /// How the tool comes into hand: by its command, or by a press of the view with nothing in hand.
    pub taken: TakenBy,
    /// The document it starts from.
    pub fixture: FixtureRef,
    /// Other documents it is used on, each with its own clicks and what the ordinary values make there (a tool of a
    /// mesh on a document of a mesh, a tool of edges on a round body).
    pub fixtures: Vec<FixtureCase>,
    /// The ordinary clicks, in the order of the slots.
    pub picks: Vec<Aim>,
    /// Clicks the tool must refuse, with the cause, or clicks on nothing it must leave as a miss
    /// ([`RefusalKind::Missed`]): not empty for a tool with slots.
    pub wrong: Vec<WrongAim>,
    /// A typical value of each field and what it makes.
    pub typical: Vec<FieldCase>,
    /// Numbers given to one value of a slot apart ([`crate::FieldValue::PerItem`]: the radius of one corner) and what
    /// each makes.
    pub items: Vec<ItemCase>,
    /// Runs of clicks and what the tool holds or makes after each run (a third click of a measure starts a new
    /// measurement, a click on a thing held lets it go).
    pub sequences: Vec<SequenceCase>,
    /// Values typed on the record the ordinary result made, reopened, and what each makes of it (a joint's drive set
    /// once the joint stands).
    pub reopened: Vec<FieldCase>,
    /// Texts of a field of words (a text tool's words) and what becomes of them.
    pub words: Vec<WordsCase>,
    /// What each mode makes of the ordinary clicks and values.
    pub modes: Vec<ModeCase>,
    /// What each switch set makes of the ordinary clicks and values.
    pub switches: Vec<SwitchCase>,
    /// What the ordinary clicks and values make.
    pub result: Outcome,
    /// The kind of node an Apply puts in the timeline.
    pub node: Option<FeatureCode>,
    /// The name of the undo step of an Apply.
    pub undo: Option<MessageKey>,
    /// How many undo steps one Apply makes: one for a tool that changes the document.
    pub undo_steps: u32,
    /// A value the kernel refuses, with the cause.
    pub kernel_refusal: Option<RefusalCase>,
    /// A change upstream (a dimension of the sketch the node reads) and what follows.
    pub upstream: Option<Upstream>,
    /// A node downstream that follows a change of this one.
    pub dependency: Option<Dependency>,
    /// The contexts the tool works in (a part in an assembly, a sub-assembly, after another tool) and what it does
    /// there: not empty for a tool that changes the document.
    pub contexts: Vec<ContextCase>,
    /// What the ordinary use makes on a sketch holding one curve of each kind: one case for every kind, for a tool
    /// whose slot takes the curves of a sketch.
    pub curves: Vec<CurveCase>,
    /// How long Apply and one frame may take.
    pub budget: Budget,
    /// Points that do not apply to the tool, each with its reason.
    pub skips: Vec<Skip>,
}

/// How a tool comes into hand.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TakenBy {
    /// By its command: its button, its key, its name in the search of the commands.
    Command,
    /// By a press of the view with nothing in hand, on the first of the ordinary picks: the press is the tool's first
    /// pick. A click takes the tool there (the gizmo of a part of an assembly clicked); a drag is pressed there,
    /// carried through the next picks with the button held, and let go at the last, which is its Apply (a point of a
    /// sketch dragged, the label of a dimension). The registry holds the press ([`crate::BodyGrab`]); no command row
    /// takes such a tool.
    Grab(GrabBy),
    /// By a press of the view as [`TakenBy::Grab`], made with Shift held through it: a part of an assembly is led by
    /// Shift and a left drag on it, as in the released program (`MouseNav::take_a_part`); a plain drag turns the view.
    ShiftGrab(GrabBy),
    /// By the button of a panel of its workbench showing these words (the connector made on its own, by the button
    /// of the panel of joints, as released); no command row takes it.
    Panel(MessageKey),
    /// By the double click on the row of the last node of this kind the fixture holds; no command row and no press
    /// takes it.
    Reopen(FeatureCode),
}

impl TakenBy {
    /// Whether the tool is taken by a drag of the view, its button held through its whole use.
    #[must_use]
    pub fn drags(&self) -> bool {
        matches!(self, TakenBy::Grab(GrabBy::Drag) | TakenBy::ShiftGrab(GrabBy::Drag))
    }

    /// Whether the take fills the tool's slots by itself: a press of the view is its first pick, a reopen reads them
    /// from the node, so the tool never stands with nothing picked.
    #[must_use]
    pub fn fills(&self) -> bool {
        matches!(self, TakenBy::Grab(_) | TakenBy::ShiftGrab(_) | TakenBy::Reopen(_))
    }
}

/// The document a contract starts from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FixtureRef {
    /// A fixture of the harness by its code.
    Builtin(FixtureCode),
    /// A document of a plugin's archive (`fixtures/<code>.qcad`).
    Plugin(PluginFixture),
}

/// Another document a tool is used on.
#[derive(Clone, Debug, PartialEq)]
pub struct FixtureCase {
    /// The document.
    pub fixture: FixtureRef,
    /// The clicks there, in the order of the slots.
    pub picks: Vec<Aim>,
    /// What the clicks and the ordinary values make there, or why they are refused.
    pub outcome: ModeOutcome,
    /// The mode chosen before the clicks: a tool of several kinds (the constraints of a sketch) checked on the document
    /// each kind takes; `None` keeps the tool's own.
    pub mode: Option<ModeIs>,
}

/// A number given to one value of a slot apart, and what it makes.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemCase {
    /// The field and the place of the value in its slot.
    pub at: ItemField,
    /// The choice of the bar set before the value is typed: a field a mode offers is reached so.
    pub mode: Option<ModeIs>,
    /// The switch set before the value is typed, after the mode: a field a switch offers is reached so.
    pub switch: Option<SwitchIs>,
    /// The number.
    pub typical: f64,
    /// What it makes, the other values keeping the number of their field.
    pub outcome: Outcome,
}

/// A run of clicks on the fixture, from a fresh take, and what follows it.
#[derive(Clone, Debug, PartialEq)]
pub struct SequenceCase {
    /// The document the clicks are made on, where it is not the contract's own.
    pub fixture: Option<FixtureRef>,
    /// The choice of the bar set after the take, before the clicks: a button or slot a mode offers is reached so.
    pub mode: Option<ModeIs>,
    /// The clicks, in order.
    pub clicks: Vec<Aim>,
    /// What follows them.
    pub outcome: SequenceOutcome,
}

/// What follows a run of clicks.
#[derive(Clone, Debug, PartialEq)]
pub enum SequenceOutcome {
    /// The slots hold this many values each (a slot not named holds none).
    Holds(Vec<SlotHeld>),
    /// The tool lights this many edges as the ones it will take before Enter (`Derived::taken`): the tangent chain a
    /// blend reaches along, the set a rule names.
    Takes {
        /// How many.
        count: u32,
    },
    /// Applied, it makes this.
    Builds(Outcome),
    /// The last click is refused with this cause.
    Refuses(RefusalKind),
}

/// How many values a slot holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotHeld {
    /// The slot.
    pub slot: SlotKey,
    /// How many.
    pub count: u32,
}

/// A document of a plugin's archive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginFixture {
    /// The plugin.
    pub plugin: PluginId,
    /// The fixture's code.
    pub code: FixtureCode,
}

/// Where a contract clicks: through a point of a face, an edge or a vertex, a point of the sheet, a point of space, a
/// datum axis or a datum point, a tree row by its words or by the name of its record, a one-shot button of the tool's
/// bar.
#[derive(Clone, Debug, PartialEq)]
pub enum Aim {
    /// The face seen through this point of the world.
    Face(Point3),
    /// The edge nearest this point of the world.
    Edge(Point3),
    /// The vertex at this point of the world.
    Vertex(Point3),
    /// This point of the sheet of the open sketch.
    Sheet(Point2),
    /// The curve of the open sketch nearest this point of the sheet, clicked at its place nearest the point: a curve
    /// whose points a contract cannot write exactly (a spline through its nodes) is clicked on its line.
    OnCurve(Point2),
    /// This point of space.
    Space(Point3),
    /// The datum axis drawn through this point of the world: a click on the axis, not on a body behind it.
    DatumAxis(Point3),
    /// The datum point standing at this point of the world, drawn over everything as its dot is.
    DatumPoint(Point3),
    /// The tree row showing these words.
    Row(MessageKey),
    /// The tree row of the record named so (a part the fixture names, a joint the result made).
    Named(String),
    /// The one-shot button of the tool's bar (swap the reference face, flip).
    Press(PressKey),
}

/// A click the tool must refuse, or a click on nothing it must leave as a miss.
#[derive(Clone, Debug, PartialEq)]
pub struct WrongAim {
    /// Where.
    pub aim: Aim,
    /// The cause expected, or [`RefusalKind::Missed`] for a click on nothing.
    pub refused: RefusalKind,
}

/// The cause of a refusal as a contract expects it: by its family, or by its words for a cause put as a phrase.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RefusalKind {
    /// A typed value refused.
    Value,
    /// The structure of the document.
    Structure,
    /// The kernel.
    Kernel,
    /// An invariant of the document.
    Broken,
    /// A cause put as a phrase, by its key.
    Said(MessageKey),
    /// A click on nothing: no fault, so no refusal of a pick is said - at most the tool's own words of a miss - and
    /// nothing changes. Reported behaviour: after a click on the empty view the status line said in red that the tool
    /// did not take what was clicked.
    Missed,
}

impl RefusalKind {
    /// The refusal of a pick no slot takes, as a contract expects it: the words of [`crate::usual::pick_not_taken`].
    #[must_use]
    pub fn pick_not_taken() -> RefusalKind {
        RefusalKind::Said(crate::said::notice(&crate::said::HostSaid::PickNotTaken).phrase.key)
    }
}

impl RefusalKind {
    /// The kind of a refusal's cause.
    #[must_use]
    pub fn of(cause: &RefusalCode) -> RefusalKind {
        match cause {
            RefusalCode::Value(_) => RefusalKind::Value,
            RefusalCode::Structure(_) => RefusalKind::Structure,
            RefusalCode::Kernel(_) => RefusalKind::Kernel,
            RefusalCode::Broken { .. } => RefusalKind::Broken,
            RefusalCode::Said(said) => RefusalKind::Said(said.phrase.key.clone()),
        }
    }

    /// EVERY KIND A REFUSAL'S CAUSE IS READ AS: its family ([`RefusalKind::of`]), and for a refusal of the kernel its
    /// reason by its own key as well - the kernel's words stand inside the name of the operation it stopped, and a
    /// contract expects the reason.
    #[must_use]
    pub fn every_of(cause: &RefusalCode) -> Vec<RefusalKind> {
        let reason = match cause {
            RefusalCode::Kernel(kernel) => Some(RefusalKind::Said(qymcad_phrase::Said::phrase(&kernel.reason).key)),
            RefusalCode::Value(_) | RefusalCode::Structure(_) | RefusalCode::Broken { .. } | RefusalCode::Said(_) => {
                None
            }
        };
        std::iter::once(RefusalKind::of(cause)).chain(reason).collect()
    }
}

/// A typical value of a field and what it makes.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldCase {
    /// The field.
    pub field: FieldKey,
    /// The value.
    pub typical: f64,
    /// What it makes.
    pub outcome: Outcome,
}

/// A text of a field of words and what becomes of it.
#[derive(Clone, Debug, PartialEq)]
pub struct WordsCase {
    /// The field.
    pub field: FieldKey,
    /// The text.
    pub text: String,
    /// What becomes of it.
    pub outcome: WordsOutcome,
}

/// What becomes of a text.
#[derive(Clone, Debug, PartialEq)]
pub enum WordsOutcome {
    /// It is taken and makes this.
    Takes(Outcome),
    /// It is refused with this cause.
    Refused(RefusalKind),
}

/// A mode and what it makes.
#[derive(Clone, Debug, PartialEq)]
pub struct ModeCase {
    /// The mode.
    pub mode: ModeIs,
    /// What it makes.
    pub outcome: ModeOutcome,
}

/// A switch set and what it makes.
#[derive(Clone, Debug, PartialEq)]
pub struct SwitchCase {
    /// The switch and the state it is set to.
    pub switch: SwitchIs,
    /// The choice of the bar set before the switch: a switch a mode offers is reached so.
    pub mode: Option<ModeIs>,
    /// What it makes.
    pub outcome: ModeOutcome,
}

/// What a mode makes of the ordinary clicks and values.
#[derive(Clone, Debug, PartialEq)]
pub enum ModeOutcome {
    /// It builds this.
    Builds(Outcome),
    /// It refuses with this cause.
    Refuses(RefusalKind),
    /// It cannot be chosen with the ordinary modes: drawn dimmed, a press leaves the choice in force, and the ordinary
    /// clicks and values build the ordinary result.
    Unavailable,
}

/// A value the kernel must refuse.
#[derive(Clone, Debug, PartialEq)]
pub struct RefusalCase {
    /// The field.
    pub field: FieldKey,
    /// The value.
    pub value: f64,
    /// The cause.
    pub refused: RefusalKind,
}

/// A change upstream of the node and what the node makes after it.
#[derive(Clone, Debug, PartialEq)]
pub struct Upstream {
    /// What changes.
    pub change: UpstreamChange,
    /// What the node makes after it.
    pub outcome: Outcome,
}

/// What changes upstream.
#[derive(Clone, Debug, PartialEq)]
pub enum UpstreamChange {
    /// A global parameter takes this number.
    Parameter {
        /// The parameter.
        name: Ident,
        /// The number.
        to: f64,
    },
    /// The first dimension of the sketch the node reads takes this number.
    SketchDimension {
        /// The number.
        to: f64,
    },
    /// The nearest node of this kind before the node, reopened, takes this number in this field (a move of the mesh a
    /// recognition reads, the length of the extrude a fillet stands on).
    Node {
        /// The kind of node.
        kind: FeatureCode,
        /// Its field.
        field: FeatureField,
        /// The number.
        to: f64,
    },
}

/// A node downstream that follows a change of this one: the node is laid after the ordinary result, this node is
/// changed by its first reopened case ([`ToolContract::reopened`]), or by its first typical case when it has none,
/// and the node downstream makes what is said.
#[derive(Clone, Debug, PartialEq)]
pub struct Dependency {
    /// The kind of the node downstream.
    pub follows: FeatureCode,
    /// How the node downstream is laid: the tool, its clicks and its values. `None` lays it by the ordinary clicks
    /// and values of the contract of the tool that reopens its kind.
    pub laid: Option<Downstream>,
    /// What it makes after the change.
    pub outcome: Outcome,
}

/// How a node downstream is laid: a tool of the registry taken after the ordinary Apply, its clicks and its values.
#[derive(Clone, Debug, PartialEq)]
pub struct Downstream {
    /// The tool.
    pub tool: ToolId,
    /// Its clicks, in the order of its slots.
    pub picks: Vec<Aim>,
    /// Its values; a field not named keeps its default.
    pub values: Vec<TypedNumber>,
}

/// A number typed into a field.
#[derive(Clone, Debug, PartialEq)]
pub struct TypedNumber {
    /// The field.
    pub field: FieldKey,
    /// The number.
    pub value: f64,
}

/// A context a tool is used in.
#[derive(Clone, Debug, PartialEq)]
pub struct ContextCase {
    /// The context.
    pub context: ContextKind,
    /// What the tool does there.
    pub outcome: ModeOutcome,
}

/// A context of work: where the contract's fixture is built, or what was done before the tool was taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ContextKind {
    /// The part of the fixture, at the root.
    RootPart,
    /// The fixture built inside a part of an assembly, stepped into: the part's work done in a part of an assembly.
    PartInAssembly,
    /// The fixture built inside a sub-assembly of an assembly, stepped into: an assembly's work done one level down.
    Subassembly,
    /// The fixture as it is, with another tool of the workbench taken, given its ordinary clicks and put down first.
    AfterTool,
}

/// What the ordinary use makes on a sketch holding one curve of a kind.
#[derive(Clone, Debug, PartialEq)]
pub struct CurveCase {
    /// The kind of curve the sketch holds.
    pub curve: CurveKind,
    /// The clicks there, in the order of the slots.
    pub picks: Vec<Aim>,
    /// What the clicks and the ordinary values make, or why they are refused.
    pub outcome: ModeOutcome,
}

/// A kind of curve of a sketch, each with the one sketch of the harness that holds it on XY, open: a line from (-20, 0)
/// to (20, 0); a quarter arc of radius 20 about the origin from (20, 0) to (0, 20); a circle of radius 10 about the
/// origin; an ellipse about the origin with its major radius 20 along X and its minor 10; a spline through (-20, 0),
/// (-10, 10), (10, -10), (20, 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CurveKind {
    /// A line.
    Line,
    /// An arc.
    Arc,
    /// A circle.
    Circle,
    /// An ellipse.
    Ellipse,
    /// A spline.
    Spline,
}

impl CurveKind {
    /// Every kind.
    pub const ALL: [CurveKind; 5] =
        [CurveKind::Line, CurveKind::Arc, CurveKind::Circle, CurveKind::Ellipse, CurveKind::Spline];
}

/// A door a tool is taken by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EntryDoor {
    /// The button of its command on the bar of its workbench.
    Button,
    /// The key of its command.
    Key,
    /// Its command found by its name in the search of the commands.
    Search,
    /// A double click on the row of a node it made.
    Reopen,
    /// Its command chosen from the menu of its workbench on the menu bar.
    Menu,
    /// Its command chosen from the menu a right click opens on a row of the tree of a kind it is placed over.
    RowMenu,
    /// Its command chosen from the menu a right click opens in the view over the first of the ordinary picks.
    CanvasMenu,
}

impl EntryDoor {
    /// Every door.
    pub const ALL: [EntryDoor; 7] = [
        EntryDoor::Button,
        EntryDoor::Key,
        EntryDoor::Search,
        EntryDoor::Reopen,
        EntryDoor::Menu,
        EntryDoor::RowMenu,
        EntryDoor::CanvasMenu,
    ];
}

/// How long Apply and one frame may take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget {
    /// Apply.
    pub apply: Duration,
    /// One frame.
    pub frame: Duration,
}

/// A point that does not apply to the tool, with its reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Skip {
    /// The point.
    pub point: ContractPoint,
    /// Why.
    pub why: SkipWhy,
}

/// Why a point does not apply. "Not described yet" is not among them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SkipWhy {
    /// The tool has no slot.
    NoSlots,
    /// The command of the tool has no key bound: found when the point runs, never given by a contract.
    NoKey,
    /// The command of the tool has no button on screen: found when the point runs, never given by a contract.
    NoButton,
    /// Its command stands in no menu of the menu bar.
    NoMenu,
    /// The tool has no field.
    NoFields,
    /// The tool puts no node and reopens nothing.
    NoNode,
    /// The tool puts a node no command reopens: the node reads what it was made of, and what made it is edited
    /// instead (a piece made a part, as released).
    NotReopened,
    /// The tool makes no undo step.
    NoUndo,
    /// The tool changes the view or nothing.
    ViewOnly,
    /// The tool shows its inputs, not a preview of what it makes.
    InputsOnly,
    /// No slot of the tool takes the selection.
    NothingTakenBefore,
    /// No value of the tool is refused by the kernel.
    NoKernelWork,
    /// The ordinary clicks pick nothing of the document (points of empty space, buttons of the bar), so nothing
    /// upstream is read: its numbers follow parameters, which [`ContractPoint::ByParameter`] checks.
    NothingUpstream,
    /// Given at [`ContractPoint::Upstream`]: what the tool works was brought from a file (the mesh of an import), and
    /// no tool changes anything before it - its scale is set in the properties, its part moved by its component.
    BroughtFromFile,
    /// Given at [`ContractPoint::ValidValues`]: a field hidden on a fresh take has its typical value checked in the
    /// mode or switch case that shows it. Taken field by field, for the fields hidden on a fresh take.
    HiddenByDefault,
    /// The field holds words, not a number: its texts are checked by the contract's words cases.
    Words,
    /// Given at [`ContractPoint::CurveKinds`]: the tool lays what the clipboard holds and is taken only while it holds
    /// something, which no sketch of one curve does.
    NeedsClipboard,
    /// The tool is taken by a press of the view, by a button of a panel or by reopening a node ([`TakenBy::Grab`],
    /// [`TakenBy::Panel`], [`TakenBy::Reopen`]), not by a command: no button of the bar, key or search takes it, and a
    /// tool only reopened has no click of its own to refuse. Found from the contract, never given by it.
    TakenByGrab,
    /// The tool is taken by a drag ([`TakenBy::Grab`] of [`crate::GrabBy::Drag`]): the button is held through its
    /// whole use, so no menu is reached while it is held, nothing is waited for once it is pressed, and Esc gives the
    /// whole drag up, which [`ContractPoint::Cancel`] checks. Found from the contract, never given by it.
    DragHeld,
    /// Given at [`ContractPoint::WrongPicks`]: every slot of the tool takes a click anywhere on the sheet of the open
    /// sketch, on a curve, a point, a dimension or empty, as the released drawing tools and the measure took it - or is
    /// filled from what is selected at the take, as the released move, copy, rotate and circular pattern took every
    /// click once what they work on was selected - or passes a click on nothing over in silence and names a corner by
    /// any curve or point, as the released corner tools did - or every slot takes a place of the 3D view, as the
    /// released primitives took a click on empty space as the place to stand on - so no click of the view is refused;
    /// the contract then names no wrong click.
    TakesEveryClick,
    /// Given at [`ContractPoint::Picks`]: the ordinary click is taken but stands refused in words until a value is
    /// typed, as the released command said at the click (a plane taken from a face of the body at the offset 0 lies on
    /// the body and cuts nothing: "The plane is picked but does not cut the body"); the click is checked taken by the
    /// points that type the ordinary values.
    RefusedUntilValue,
    /// Given at [`ContractPoint::BarStays`]: what the tool makes is listed in the panel beside the view, and the panel
    /// widens to hold its longest row, as the released panel of joints did (at 1280 x 800, two hinges and a gear
    /// relation made through its tool: the panel's left edge, the view's right, went 972.5 -> 940.8). Taken for the
    /// view after Apply alone, and only narrowed from its right: the view stands still while the tool is in hand.
    ListWidensPanel,
    /// Given at [`ContractPoint::WrongPicks`]: every slot is filled from a list and the view takes nothing, so a click
    /// of the view is told in the tone of information, not refused, as the released relation told that its joints are
    /// picked in the list; the probe of the tool checks the words.
    ToldNotRefused,
    /// Given at [`ContractPoint::Preview`]: the fields of the tool are tolerances (the widest gap a stitch sews shut):
    /// a second value sews the same sheets, so the preview rightly stays; what it shows is checked against what Apply
    /// builds by [`ContractPoint::PreviewIsResult`].
    TolerancesOnly,
}

impl SkipWhy {
    /// Whether the reason excuses a part of its point, which still runs ([`SkipWhy::HiddenByDefault`] field by field,
    /// [`SkipWhy::ListWidensPanel`] the view after Apply), rather than the whole point.
    #[must_use]
    pub fn in_part(self) -> bool {
        matches!(self, SkipWhy::HiddenByDefault | SkipWhy::ListWidensPanel)
    }
}

/// The points of a tool's contract.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ContractPoint {
    /// Every door takes it.
    Entry,
    /// Its bar shows.
    Bar,
    /// The ordinary picks are taken.
    Picks,
    /// Wrong picks are refused in words.
    WrongPicks,
    /// Typical values build.
    ValidValues,
    /// Values outside the spec are refused at the field.
    InvalidValues,
    /// A preview shows.
    Preview,
    /// The preview is what Apply makes.
    PreviewIsResult,
    /// Apply works.
    Apply,
    /// The Apply button of the bar does what Enter does.
    ApplyByButton,
    /// Cancel works.
    Cancel,
    /// The Cancel (or Close) button of the bar puts the tool down as Esc does, leaving no trace.
    CancelByButton,
    /// Cancel leaves the document key as at the take.
    CancelLeavesNoTrace,
    /// What it makes is as the contract says.
    Result,
    /// One undo step, named.
    Undo,
    /// What it made survives save and open.
    SaveOpen,
    /// A double click reopens it.
    Reopen,
    /// Reopen and Apply unchanged gives the same record.
    ReopenRoundTrip,
    /// A value typed on the reopened record makes what the contract says.
    ReopenedValues,
    /// It follows a change upstream.
    Upstream,
    /// What reads it follows a change of it.
    Dependency,
    /// What it stands on deleted alone leaves it red with the cause, and undo brings it back built.
    BaseGone,
    /// A field takes a parameter's name.
    ByParameter,
    /// It works in each of its contexts.
    Contexts,
    /// The kernel's refusal is said.
    KernelRefusal,
    /// It keeps within its budget.
    Budget,
    /// F1 opens its article.
    Help,
    /// What was selected before is taken.
    TakenBefore,
    /// Every number stands at the geometry, none in the bar.
    AtGeometry,
    /// Tab goes round the fields.
    Tab,
    /// Esc steps back, then cancels.
    EscSteps,
    /// Enter with something missing says what and keeps the tool.
    EnterWaits,
    /// The bar and the canvas do not move when it is taken or put down.
    BarStays,
    /// A formula stays a formula.
    FormulaKept,
    /// Every field is reachable and judged.
    EveryField,
    /// The key does what the button does.
    KeyEqualsButton,
    /// A change of language keeps the box and its text.
    LanguageKeepsBox,
    /// Taking another tool puts it down without trace.
    Exclusive,
    /// A number given to one value of a slot makes what the contract says.
    ItemValues,
    /// A run of clicks leaves what the contract says.
    Sequence,
    /// The tool works on another document as the contract says.
    OtherFixture,
    /// A mode group walked from one choice to another and back leaves the tool as the first choice left it.
    ModeWalk,
    /// The ordinary use on a sketch of one curve of a kind makes what the contract says.
    CurveKinds,
}

/// One point to check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckPoint {
    /// The point.
    pub point: ContractPoint,
    /// What of the tool it is about.
    pub about: About,
    /// Whether it is run.
    pub check: Check,
}

/// What of a tool a point is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum About {
    /// The tool as a whole.
    Tool,
    /// A field.
    Field(FieldKey),
    /// A slot.
    Slot(SlotKey),
    /// A mode.
    Mode(ModeIs),
    /// A switch set.
    Switch(SwitchIs),
    /// The field of one value of a slot.
    Item(ItemField),
    /// A case of the contract by its place in its list (a run of clicks, another document), first at zero.
    Case(CaseNumber),
    /// A context of work.
    Context(ContextKind),
    /// A door the tool is taken by.
    Door(EntryDoor),
    /// A kind of curve the tool is used on.
    Curve(CurveKind),
}

/// The place of a case in its list of the contract, first at zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CaseNumber {
    /// The place.
    pub number: u32,
}

/// Whether a point is run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    /// It is run.
    Run,
    /// It does not apply, for this reason.
    Skipped(SkipWhy),
}
