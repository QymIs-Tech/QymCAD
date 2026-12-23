//! The hooks of a tool. The one job owned here: say what a tool answers, as pure functions of its state, the event
//! and a read view of the document, so the host owns every fact of the tool in hand and a tool cannot write the
//! document, keep state of its own or decide Apply.
//!
//! The trait has no default bodies: the WASM adapter of the plugin host implements every method, and a method added
//! here fails that build until the plugin boundary gets it. The usual behaviours are free functions in
//! [`crate::usual`] a tool calls from its hooks.

use std::collections::BTreeMap;

use qymcad_doc::{
    AnyId, ComponentKind, ComponentRec, DocView, Evaluation, Id, OpName, Refusal, SketchPointRec, SketchRec,
    ValueFault, ValueInput, ValueKey,
};
use qymcad_math::{Plane, Point3, Unit3};
use qymcad_notice::Notice;
use qymcad_ops::{CheckCtx, ClipDoor, ClipRequest, ContextPath, DerivedFacts, DragSnap, OpRequest, TrialProbe};
use qymcad_phrase::Phrase;
use qymcad_raster::OverlayList;
use qymcad_select::Picked;
use qymcad_value::ExprError;

use crate::{
    FieldKey, FieldSet, FileWanted, FontDoor, FrameHooks, HandleKey, InputRef, Lit, ModeIs, ModeKey, OpCode, Origin,
    PathSwitchRef, PathSwitches, Pick, Preset, PressKey, Remembered, ReopenTarget, SaidHeld, SettingRef, ShownWords,
    SlotFill, SlotKey, SlotValue, SwitchIs, SwitchKey, ToolSpec, ToolState, WorkbenchId,
};

mod product;
pub use product::*;

/// Where the keyboard goes when the box of a tool comes up ([`Tool::keyboard_at_box`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxKeyboard {
    /// Where it was: a field takes it when it is clicked or reached by Tab.
    Stays,
    /// Into the first field of the box, its value selected, each time the box comes up (the box of every shape a
    /// drawing tool lays or reopens), or is made anew by a way chosen ([`Derived::box_anew_on`]).
    FirstField,
    /// Into the first field the box shows, its value selected, once per take and again when the tool goes on after its
    /// step: at once where the box stands at the take, after the pick a field waits for (the sizes of a hole at the
    /// face clicked). A view borrowed to pick on (the sheet laid flat for its contours) lets it go, as the released
    /// command box stood only over the model and the pick of contours dropped its focus (`enter_contour_pick`).
    FirstFieldOnce,
}

/// A tool: its spec and its hooks. Every hook reads; none writes. Hooks are called on events only, never per frame.
pub trait Tool: Send + Sync {
    /// The tool as data.
    fn spec(&self) -> &ToolSpec;

    /// The state the tool is taken with: the selection sorted into its slots, the command's preset, what it kept,
    /// the settings its defaults read. Most tools answer [`crate::usual::start_from_selection`].
    ///
    /// # Errors
    ///
    /// Why the tool cannot be taken here (a pattern with nothing to copy and nothing selectable); the tool is not
    /// taken and the refusal is said.
    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal>;

    /// What the tool does with a pick: the slot it fills, the state it moves to, or why it refuses the pick. Most
    /// tools answer [`crate::usual::fill_by_wants`].
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer;

    /// What a one-shot button of the bar does (flip, swap the reference face).
    fn pressed(&self, state: &ToolState, press: &PressKey, read: &ToolRead<'_>) -> PressAnswer;

    /// The hooks the frame asks with an answer by default ([`FrameHooks`]); `None`, as most tools answer: every
    /// default. A tool built over the hooks of its workbench hands those hooks, so a hook added to [`FrameHooks`]
    /// reaches every tool without a line in any of them.
    fn hooks(&self) -> Option<&dyn FrameHooks> {
        None
    }

    /// Where the keyboard goes when the box of the tool comes up: [`BoxKeyboard::Stays`], as most tools answer, leaves
    /// it where it was; [`BoxKeyboard::FirstField`] gives it to the first field of the box with its value selected, so
    /// the number typed next stands instead of it (the box of a shape just drawn or reopened);
    /// [`BoxKeyboard::FirstFieldOnce`] does so once per take, and again when the tool goes on after its step.
    fn keyboard_at_box(&self) -> BoxKeyboard {
        BoxKeyboard::Stays
    }

    /// The refusal a click of the view gets while the box of the tool stands holding a value it cannot take, said
    /// instead of taking the click; `None`, as most tools answer: the click is taken as any other. A drawing tool
    /// answers one, so a click does not leave the box with what is written in it and start the next shape.
    fn click_over_refused_box(&self) -> Option<Refusal> {
        None
    }

    /// What follows the pointer: a rubber band of a drawing tool, the corner under the cursor; and, where the pointer
    /// decides part of the state, the state it moves the tool to (the side of an offset or a corner, the place Enter
    /// lays an extension at, the trail of a fence dragged, a step of an animation). Called on the pointer resting or
    /// moving, on each step of a drag ([`crate::Gesture::DragStep`]) and on each frame while the tool animates
    /// ([`crate::Gesture::Frame`]).
    fn pointer(&self, state: &ToolState, at: &Pick, read: &ToolRead<'_>) -> Follow;

    /// What the tool works out from its state for drawing: derived defaults, fields hidden beyond the spec's
    /// conditions, words on the plate, handles, its inputs drawn.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived;

    /// The request the tool would apply now, or what it still waits for. The same builder makes the request of a
    /// fresh take and of a reopened record ([`crate::usual::feature_request`]): there is no second "update" path.
    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft;

    /// What Esc steps back: the last pick of a slot, a change of the tool's own record, or nothing (the tool is put
    /// down). Most tools answer [`crate::usual::release_every_pick`].
    fn back(&self, state: &ToolState) -> Back;

    /// What follows an applied step for a tool whose spec continues (a drawing chain goes on from its last point).
    fn after(&self, state: &ToolState, applied: &Made, read: &ToolRead<'_>) -> After;

    /// The state the tool is reopened with on a record it made: values, formulas and names read from the record,
    /// references into slots, choices into modes. Most tools start from [`crate::usual::reopen_from_values`].
    ///
    /// # Errors
    ///
    /// Why the record cannot be reopened (it is gone); the tool is not taken and the refusal is said.
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal>;

    /// The state a handle clicked and not dragged leaves the tool in: the number it drives asked alone, as the
    /// released gizmo opened one field for the arrow or the ring clicked; the edge an arrow of a first leg stands at
    /// flipped. `None`, as most tools answer: a click on a handle does nothing more than its drag.
    fn handle_clicked(&self, _state: &ToolState, _click: &crate::HandleClick) -> Option<ToolState> {
        None
    }
}

/// What the hooks of a tool read: the document at the revision of the event and the numbers of its values, the
/// component path worked in (a node is made in the part worked in), the sketch open, the facts of the derived
/// geometry, the trials of the kernel and the solver, the clipboard, the switches of the path bar, the fonts and the
/// words the person reads. Read views only: a hook has no way to write.
#[derive(Clone, Copy)]
pub struct ToolRead<'a> {
    /// The document.
    pub doc: DocView<'a>,
    /// The component path worked in.
    pub path: &'a ContextPath,
    /// The sketch open for editing.
    pub sketch: Option<Id<SketchRec>>,
    /// The facts of the derived geometry, the ones the check of an operation reads: where a face stands and which
    /// way it faces, the axis and span of a round face, the circle of a rim, the direction of an edge, whether a body
    /// is a solid, a sheet or a mesh and how heavy its mesh is, where a datum or a connector stands.
    pub facts: &'a dyn DerivedFacts,
    /// The clipboard: what it holds and the paste of it.
    pub clip: &'a dyn ClipDoor,
    /// The switches of the path bar, as the person set them.
    pub switches: &'a PathSwitches,
    /// The number of every value of the document, at the revision of the event: what a formula typed in a field reads
    /// its names from ([`ToolRead::number`]) and what a stored value stands at ([`ToolRead::stored`]).
    pub evaluation: &'a Evaluation,
    /// The faces a text can be written with.
    pub fonts: &'a dyn FontDoor,
    /// The person's shelf of resources: the controllers a setup writes its programs for.
    pub shelves: &'a dyn crate::ShelfDoor,
    /// The trials an operation's check asks for, as the session gives them: what a tool asks before Apply where the
    /// check would ask the same (the rank of the rows of a sketch with a dimension laid, which lays it as a reference
    /// when the others hold what it measures: [`qymcad_ops::dimension_laid_as`]).
    pub probe: &'a dyn TrialProbe,
    /// The words the person reads a phrase as: what a name offered is told apart from the names shown by
    /// ([`crate::usual::name_apart`]).
    pub words: &'a dyn ShownWords,
    /// The values of the workbenches' settings, as they stand: what a hook reads of its workbench's settings
    /// ([`crate::ToolSettings::setting`]), and the steps a drag the tool leads snaps by ([`ToolRead::drag_snap`]).
    pub settings: &'a crate::ToolSettings,
    /// How far the view of the sheet shown is turned ([`qymcad_view::SheetTurn::Square`] in 3D): what a mark drawn
    /// along the sketch's axes turns by on the screen ([`qymcad_pick::BadgeGlyph::as_seen`]).
    pub turn: qymcad_view::SheetTurn,
}

/// The code of the switch of the path bar a workbench declares to turn the snap of its drags on: a handle dragged and
/// a drag a tool leads snap to the steps of the grid and of a turn while the switch of the tool's own workbench is on.
pub const SNAP_SWITCH: &str = "snap";

/// The code of the switch of the path bar a workbench declares to design in context: while the switch of the
/// workbench worked in is on, the parts beside the component worked in are drawn as ghosts and their faces may be
/// referred to; while it is off the component worked in stands alone in the view.
pub const IN_CONTEXT_SWITCH: &str = "in-context";

/// The code of the switch of the path bar the sketch declares to put the bodies behind it aside: while it is off no
/// body is drawn behind the sketch open.
pub const SKETCH_BODIES_SWITCH: &str = "sketch-bodies";

/// The name of the setting a workbench declares to hide a sketch once an operation is made of it: while it is on, such
/// a sketch stands in the 3D view only while the person has ticked it shown, while it is open, while the tool in hand
/// works on it or while the operation made of it is reopened.
pub const HIDE_SKETCH_SETTING: &str = "hide-sketch-after-first";

impl<'a> ToolRead<'a> {
    /// What the check of an operation reads, from what the tool reads: the document, the path worked in, the facts and
    /// the trials - so what a tool works out before Apply starts from the revision the check would start from.
    #[must_use]
    pub fn checking(&self) -> CheckCtx<'a> {
        CheckCtx { view: self.doc, context: self.path, facts: self.facts, probe: self.probe }
    }

    /// The component worked in: the last of the path, the root at the root.
    #[must_use]
    pub fn component(&self) -> Id<ComponentRec> {
        qymcad_ops::component_worked_in(self.doc, self.path)
    }

    /// The part worked in, when the component worked in is a part.
    #[must_use]
    pub fn part(&self) -> Option<Id<ComponentRec>> {
        let component = self.component();
        (self.doc.component(component)?.kind == ComponentKind::Part).then_some(component)
    }

    /// WHERE THE COMPONENT WORKED IN STANDS IN THE WORLD, as it is seen ([`qymcad_ops::seen_world`]): the frame its
    /// base planes stand in and its records are kept in; the world's own at the top of the document or where it cannot
    /// be read. Reported behaviour: in a part moved in its assembly, the plane a datum tool would make was drawn where
    /// the world's base planes stand.
    #[must_use]
    pub fn worked_world(&self) -> qymcad_math::Placement {
        qymcad_ops::seen_world(self.doc, self.facts, AnyId::Component(self.component()))
            .unwrap_or(qymcad_math::Placement::IDENTITY)
    }

    /// The number `input` stands for: a literal as it is, a formula over the document's names (a handle standing at
    /// a length typed as a formula, a section cut at an offset typed so).
    ///
    /// # Errors
    ///
    /// The [`ExprError`] of a formula that has no number over the document's names.
    pub fn number(&self, input: &ValueInput) -> Result<f64, ExprError> {
        input.number(self.evaluation)
    }

    /// The number of the value stored under `key` as the document stands (a limit of a joint typed as a formula,
    /// read to say the joint stands at it).
    ///
    /// # Errors
    ///
    /// The value's [`ValueFault`]; [`ValueFault::Missing`] when the document holds no value under `key`.
    pub fn stored(&self, key: &ValueKey) -> Result<f64, ValueFault> {
        self.evaluation.number(key)
    }

    /// The state of the switch `key` of the path bar of the workbench `bench`; `None` when no workbench that is on
    /// declares it.
    #[must_use]
    pub fn switch(&self, bench: &WorkbenchId, key: &SwitchKey) -> Option<Lit> {
        self.switches.lit(&PathSwitchRef { bench: bench.clone(), key: key.clone() })
    }

    /// Whether a drag of a tool of the workbench `bench` snaps: to the steps the person set while the switch
    /// [`SNAP_SWITCH`] of that workbench is on, free while it is off or not declared.
    #[must_use]
    pub fn drag_snap(&self, bench: &WorkbenchId) -> DragSnap {
        let on = SwitchKey::new(SNAP_SWITCH).is_ok_and(|key| self.switch(bench, &key) == Some(Lit::On));
        if on { DragSnap::Stepped(self.settings.drag_steps()) } else { DragSnap::Free }
    }

    /// Whether a handle of a tool of the workbench `bench` dragged with `held` keys down snaps: as a drag snaps
    /// ([`ToolRead::drag_snap`]), and to the same steps while the command key is held with the switch off, as the
    /// released gizmos of a component and of a body stepped with Ctrl or Cmd held (`comp_giz.snap`, `body_giz.snap`).
    #[must_use]
    pub fn handle_snap(&self, bench: &WorkbenchId, held: qymcad_select::Modifiers) -> DragSnap {
        match held.command {
            qymcad_select::Command::Held => DragSnap::Stepped(self.settings.drag_steps()),
            qymcad_select::Command::Up => self.drag_snap(bench),
        }
    }
}

/// What a tool starts with.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolStart {
    /// What of the selection each slot takes, in the order selected.
    pub picks: BTreeMap<SlotKey, SlotFill>,
    /// What of the selection no slot takes: said on the plate, never silently dropped.
    pub left: Vec<Picked>,
    /// Where on the things the slots take the clicks that picked them stood, for those whose place means something (a
    /// line clicked at its middle).
    pub places: Vec<qymcad_select::PlacedPick>,
    /// The modes and switches the command presets.
    pub preset: Option<Preset>,
    /// What the tool kept from its last use, for a tool that remembers.
    pub kept: Option<Remembered>,
    /// The numbers of the settings its defaults read.
    pub settings: Vec<SettingNumber>,
    /// Where the person took the tool: a tool may start otherwise when reopened by a double click than when taken from
    /// a button. The same origin a plugin's tool is handed in its start.
    pub origin: Origin,
}

/// The number of a setting a default reads.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingNumber {
    /// The setting.
    pub setting: SettingRef,
    /// Its number.
    pub number: f64,
}

/// What a tool does with a pick.
#[derive(Clone, Debug, PartialEq)]
pub enum HitAnswer {
    /// The value goes into the slot: it replaces the value of a slot that takes one, and is added to a slot that
    /// takes more.
    Fill(SlotPut),
    /// The value goes out of the slot when it holds it, and in when it does not.
    Toggle(SlotPut),
    /// The tool moves to this state (a corner set paired, a chain started).
    Replace(Box<ToolState>),
    /// The tool moves to this state and the pick finishes it: its draft is applied as at its finish, whatever its flow
    /// (a click on the first node of a spline closes it and lays it). A draft that waits or is refused says why, as
    /// Enter does.
    Finish(Box<ToolState>),
    /// The pick is refused, and why: said on the plate; nothing changes. A refusal in the tone of information is said
    /// once on the status line instead, the pick taking nothing: a click of the text tool on a label that stands there
    /// already lays no second label and says so, where a refusal would name a fault of the
    /// person - the same words a reopen refused in that tone says (a plane given outright, released
    /// `msg-plane-manual`).
    Refuse(Refusal),
    /// The pick lands on a record another tool edits, and the tool in hand hands it over: the tool that made the
    /// record is taken on it in place of this one, and the words tell what to type there (the radius tool clicked by
    /// a polygon opens the box of the polygon). Boxed: a hand-over is many times the size of the other answers.
    HandOver(Box<HandOver>),
    /// The pick means nothing to the tool.
    Pass,
}

/// A record handed over by the tool in hand to the tool that made it ([`HitAnswer::HandOver`]).
#[derive(Clone, Debug, PartialEq)]
pub struct HandOver {
    /// The record, reopened by its own tool.
    pub target: ReopenTarget,
    /// The words said on the status line once the record is open.
    pub said: Notice,
}

/// A value put into a slot.
#[derive(Clone, Debug, PartialEq)]
pub struct SlotPut {
    /// The slot.
    pub slot: SlotKey,
    /// The value.
    pub value: SlotValue,
}

/// What a one-shot button does.
#[derive(Clone, Debug, PartialEq)]
pub enum PressAnswer {
    /// The tool moves to this state.
    Replace(Box<ToolState>),
    /// The person is asked for a file (a font from a file): the path chosen comes into the field of words named.
    ChooseFile(FileWanted),
    /// The press is refused, and why.
    Refuse(Refusal),
    /// The press changes nothing.
    Pass,
}

/// What follows the pointer.
#[derive(Clone, Debug)]
pub enum Follow {
    /// Nothing.
    Nothing,
    /// Drawn over the view, never part of the document.
    Ghost(OverlayList),
    /// The pointer moves the tool to a new state, and this follows it. The host puts the state in and works the stage
    /// out again (the preview follows the side of an offset); it keeps only the ghost to draw, so what the frame reads
    /// of the tool in hand is never this. While Apply runs the state stays and only the ghost is drawn. Boxed: a state
    /// is many times the size of a ghost.
    Moves(Box<Moved>),
}

/// The state the pointer moves a tool to, and what follows the pointer.
#[derive(Clone, Debug)]
pub struct Moved {
    /// The state.
    pub state: ToolState,
    /// What is drawn over the view.
    pub ghost: OverlayList,
}

impl Follow {
    /// What is drawn over the view: the ghost, whether or not the pointer moved the state.
    #[must_use]
    pub fn ghost(&self) -> Option<&OverlayList> {
        match self {
            Follow::Nothing => None,
            Follow::Ghost(ghost) => Some(ghost),
            Follow::Moves(moved) => Some(&moved.ghost),
        }
    }
}

/// What Undo is meant for while the box of a tool stands ([`Derived::box_undo`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BoxUndo {
    /// The text of the field holding the keyboard, else the document's last step; the box stays.
    #[default]
    Kept,
    /// What the box stands at, a shape just drawn or a dimension: the tool starts again, empty, and the document's last
    /// step is taken back when the box stood at a record of it, the key passing a field of the box.
    TakesTheBox,
}

/// What a tool put down by Esc or Cancel takes back of the document ([`Derived::takes_back`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TakesBack {
    /// Nothing: what it applied stays.
    #[default]
    Nothing,
    /// The step it made in this take, forgotten with no step to redo: a joint made at its second click and edited on
    /// is gone when the editing is cancelled, as the released joint was.
    MadeStep,
}

/// What Cancel of a tool's box at the geometry does ([`Derived::box_cancel`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BoxCancel {
    /// The step back Esc takes: the box closes, the tool stays in hand.
    #[default]
    StepBack,
    /// The tool is put down, saying nothing (the released box of the angle of a turn).
    PutDown,
    /// The tool is put down, saying it is cancelled (the released pattern, whose Cancel put it down at once while Esc
    /// stepped back).
    Cancelled,
}

/// What a tool works out from its state for drawing.
#[derive(Clone, Debug, Default)]
pub struct Derived {
    /// Defaults of the fields whose default is derived (a thread's length is the face's span).
    pub defaults: Vec<FieldSet>,
    /// Fields hidden beyond the spec's conditions.
    pub hidden: Vec<FieldKey>,
    /// Fields shown greyed with their numbers, which the tool does not use as it stands (the length of an extrusion
    /// through everything): not typed into, their handles not laid, and their values no part of what the tool makes.
    pub inactive: Vec<FieldKey>,
    /// Words on the plate (the geometry of a thread, the counts of a recognition).
    pub says: Vec<Notice>,
    /// Words said once on the status line as they first stand, never on the plate: a result the tool came to (the
    /// distance a measure took between its two clicks), what of the selection its start let go and why (a constraint
    /// the things selected do not take). The same words standing on through other events are not said again; words
    /// gone and come back are.
    pub said_once: Option<Notice>,
    /// Words said once on the status line when the draft the tool holds now is applied and makes a step: what the step
    /// came to (a pattern made or updated, a paste landed, what a delete took away), as the released sketch said it
    /// after its edit.
    pub said_done: Option<Notice>,
    /// Words said once on the status line in place of [`Derived::said_done`] when the step made a record: this key with
    /// the name of the first record it made as `what`, the name the record took in the step, which no hook reads
    /// before it ("Done: Extrusion 3", released `f-done-what`).
    pub said_made: Option<qymcad_phrase::Key>,
    /// Words said once on the status line when Enter applies a state that changes nothing, in place of the frame's
    /// "Nothing changed": a joint being edited says its editing is over, as the released Enter did at every door.
    pub said_unchanged: Option<Notice>,
    /// Words said once on the status line when Esc or Cancel puts the tool down holding this state: what was let go
    /// (a pattern, a copy waiting for its base point), as the released sketch said it.
    pub said_cancelled: Option<Notice>,
    /// Words said once on the status line when the button the bar ends with puts the tool down, in place of
    /// [`Derived::said_cancelled`]: the released editing tools said they were put down by Close ("The editing tool is
    /// put down") and nothing by Esc. `None`: the button says what Esc says.
    pub said_closed: Option<Notice>,
    /// Words said once on the status line when the command of the tool pressed again puts it down, or puts away the
    /// view it left on after Enter: the section says it is off. `None`, as most tools
    /// answer: a second press puts the tool down silently.
    pub said_pressed_again: Option<Notice>,
    /// What Cancel of the tool's box at the geometry does: by default the step back Esc takes, the box closed and the
    /// tool kept; the released turn's box put the tool down saying nothing.
    pub box_cancel: BoxCancel,
    /// What Undo is meant for while the tool's box stands: by default the field's text or the document's last step.
    pub box_undo: BoxUndo,
    /// Words said once on the status line in place of [`Derived::said_done`] when the step applied left what it
    /// carries short of where it was asked to go: a shape its constraints held.
    /// The host judges it against the document after the step, which no hook of the tool reads.
    pub said_held: Option<SaidHeld>,
    /// The groups of the bar whose choice, the one in force too, lets go of every pick the tool holds: a way of drawing
    /// a rectangle, an arc or a circle chosen starts the shape anew.
    pub restarts_on: Vec<ModeKey>,
    /// The groups of the bar whose choice, made while the box stands, makes the box come up anew: its fields made of
    /// the values of the way chosen and the keyboard given to it as [`Tool::keyboard_at_box`] says (the ways of a
    /// corner: released `corner.focus` set again at a way of rounding or of a chamfer chosen with the box open).
    pub box_anew_on: Vec<ModeKey>,
    /// The names of what the slots hold, for the titles of the box ([`crate::TitlePart`]): the part each anchor of a
    /// joint stands on.
    pub names: Vec<crate::SlotName>,
    /// What the tool put down by Esc or Cancel takes back of the document.
    pub takes_back: TakesBack,
    /// Where the handles stand.
    pub handles: Vec<HandlePlace>,
    /// The inputs drawn: picks lit, the plane taken, the axis.
    pub inputs: OverlayList,
    /// The view the tool borrows while it is in hand (the sheet shown flat while regions are picked): the host shows
    /// it while the tool asks for it and returns the view when it stops asking or is put down.
    pub borrows: Borrows,
    /// Words of the catalogue a field of words starts with (the name offered for a piece made a part): the interface
    /// says them in the person's language and hands them back ([`crate::ToolEvent::OfferSaid`]), and they stand in the
    /// field until the person types.
    pub offers: Vec<Offer>,
    /// Whether the tool is told every frame of the view ([`crate::Gesture::Frame`]): a drive of a joint played, a
    /// part pulled by the pointer.
    pub animates: Animates,
    /// The words a field of words is chosen among (the faces of the machine for the font of a text): the interface
    /// lists them under the field, narrowed by what is typed, and a choice is typed into the field.
    pub lists: Vec<WordsList>,
    /// The choices of a mode group given for this take in place of the spec's (the controllers of the shelf).
    pub choices: Vec<crate::LiveChoices>,
    /// What the preview shows: the draft, or a request that is shown and never applied (a freedom of a joint played
    /// while Enter writes the drive the bar holds).
    pub previews: Previews,
    /// The one-shot buttons drawn pressed in for this take: the pick of a contour while that contour is picked, as the
    /// released bar lit it (`selectable_label` with the pick active).
    pub lit: Vec<PressKey>,
    /// The one-shot buttons not offered this take though their spec shows them: the pick of a contour where the sketch
    /// has one contour to pick, as the released bar offered it past one candidate only.
    pub withheld: Vec<PressKey>,
    /// The values of a slot laid on the bar one by one in place of its readout: the sections of a loft.
    pub items: Vec<crate::SlotItem>,
    /// What the operation takes beyond what the slots hold, lit apart from the picks before Enter: the edges a blend
    /// reaches along the tangent chain of the edges picked.
    pub taken: Vec<Picked>,
    /// The points of the open sketch the tool moves under the pointer (a drag of sketch geometry): no targets of the
    /// snap of the sheet, so a point dragged does not snap to itself nor to the curves it carries, and while the tool
    /// moves some its drag is led to where the cursor snaps.
    pub moving: Vec<Id<SketchPointRec>>,
    /// Where the curve a drawing tool lays starts, once its first point is down: the snap of the sheet offers the place
    /// the curve would touch a curve near the pointer before the other snaps.
    pub drawing_from: Option<qymcad_math::Point2>,
    /// The first node of a spline being drawn, once a click back on it closes the spline: a vertex of the snap of the
    /// sheet, though no point of the sketch yet.
    pub closes_at: Option<qymcad_math::Point2>,
    /// Whether the cursor snaps while the tool is in hand: free with "no ties" lit on the bar of a drawing tool, where
    /// the released sketch snapped to nothing and showed no mark of a snap (`snap_world`).
    pub ties: qymcad_pick::Ties,
    /// The choices of the bar the tool cannot take with the state it holds (through everything while the extrusion
    /// adds): drawn dimmed, never hidden, so the group keeps its place, and a press of one changes nothing.
    pub unavailable: Vec<ModeIs>,
    /// Where a switch the person has not set stands, worked out from the picks: the flip of an extrusion lit by itself
    /// over a cut on a face of the part, as the released button showed the side in force. A switch the tool's state
    /// holds is the person's ([`crate::ToolView::lit`]).
    pub switches: Vec<SwitchIs>,
    /// The words an option of the bar shows for this take in place of its spec's, worked out from the document: the
    /// axes of a sketch named by the world axes they lie along, as the released revolution named them.
    pub words: Vec<OptionWords>,
    /// Words the bar shows after the readouts of its slots, of no option: a reading of the document or of what the tool
    /// found (the components grounded, the surfaces counted per kind), weak, in order, as the released bar showed such
    /// readouts beside its options.
    pub bar_says: Vec<Phrase>,
    /// The bodies or sketches drawn carried past where they stand while the tool is in hand
    /// ([`qymcad_scene::Carried`]): the body or the sketch its gizmo drags, moved as the hand moves with no rebuild
    /// until Enter. Empty for a tool that drags nothing.
    pub carried: Vec<qymcad_scene::Carried>,
    /// The bodies the tool lays in place of those of the workbench, or beside them ([`crate::LaidStands`]).
    pub lays: Option<crate::ToolLaid>,
    /// What is laid stands on and how the view stands over it while the tool shows this, in place of what its add-on
    /// asks ([`crate::BenchLaid::stand`]); `None` leaves both to the add-on. Read in an add-on alone.
    pub stand: Option<crate::Stand>,
    /// The track of one of its fields, drawn on the bar.
    pub track: Option<crate::Track>,
    /// What the colours of the bodies it lays mean, row by row on the plate under its words; empty for bodies whose
    /// colours say nothing.
    pub legend: Vec<crate::LegendRow>,
}

/// The words an option of the bar shows for this take, and what it says under the pointer.
#[derive(Clone, Debug, PartialEq)]
pub struct OptionWords {
    /// Which option.
    pub of: OptionOf,
    /// Its words.
    pub word: Phrase,
    /// What it says under the pointer.
    pub hint: Option<Phrase>,
}

/// An option of the bar, or a field of the box, a tool may name for a take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OptionOf {
    /// A choice of a mode group.
    Choice(ModeIs),
    /// A switch.
    Switch(SwitchKey),
    /// The words of a slot: what it holds named, in place of the count of its values ([`crate::ToolView::readout`]), or
    /// what it asks for while it holds nothing ([`crate::ToolView::ask`]).
    Slot(SlotKey),
    /// The caption of a field for this take, in place of its spec's ([`Derived::field_words`]): the number of a
    /// relation is a ratio or a travel per turn by the kind chosen.
    Field(FieldKey),
    /// The words of the reset of a slot, after its cross, and what it does under the pointer: the axis of a
    /// revolution set back to the two axes of its sketch, "X/Y", as the released bar named it.
    Reset(SlotKey),
    /// The words of a one-shot button for this take: the pick of a contour named by the contour held, "contour 2/3 -
    /// pick", as the released bar named it.
    Press(PressKey),
}

/// The words an option shows and what it says under the pointer.
#[derive(Clone, Debug, PartialEq)]
pub struct OptionShown {
    /// Its words.
    pub word: Phrase,
    /// What it says under the pointer.
    pub hint: Option<Phrase>,
}

impl Derived {
    /// THE WORDS OF A SWITCH as the bar shows them: the tool's for this take when it gave them, else the switch's own.
    #[must_use]
    pub fn switch_words(&self, switch: &crate::SwitchSpec) -> OptionShown {
        self.words_of(&OptionOf::Switch(switch.key.clone())).unwrap_or_else(|| OptionShown {
            word: Phrase::of_key(switch.word.clone()),
            hint: switch.hint.clone().map(Phrase::of_key),
        })
    }

    /// THE CAPTION OF A FIELD as the box, the words waiting for its value and a refusal at it show it: the tool's for
    /// this take when it gave one ([`OptionOf::Field`]), else the field's own. The one door a caption of a field is
    /// said by.
    #[must_use]
    pub fn field_words(&self, field: &crate::FieldSpec) -> Phrase {
        self.words_of(&OptionOf::Field(field.key.clone()))
            .map_or_else(|| Phrase::of_key(field.caption.clone()), |shown| shown.word)
    }

    /// THE WORDS OF A ONE-SHOT BUTTON as the bar shows them: the tool's for this take when it gave them, else the
    /// button's own.
    #[must_use]
    pub fn press_words(&self, press: &crate::PressSpec) -> OptionShown {
        self.words_of(&OptionOf::Press(press.key.clone())).unwrap_or_else(|| OptionShown {
            word: Phrase::of_key(press.word.clone()),
            hint: press.hint.clone().map(Phrase::of_key),
        })
    }

    /// The words the tool gave option `of`, when it gave any: what the bar or the box shows in place of its count.
    #[must_use]
    pub fn words_of(&self, of: &OptionOf) -> Option<OptionShown> {
        self.words
            .iter()
            .find(|words| words.of == *of)
            .map(|words| OptionShown { word: words.word.clone(), hint: words.hint.clone() })
    }
}

/// Words of the catalogue a field of words starts with.
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    /// The field of words.
    pub field: FieldKey,
    /// The words.
    pub words: Phrase,
    /// Whether the words, as said, are told apart from names already shown.
    pub apart: Apart,
}

/// Whether the words of an offer are told apart from names already shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Apart {
    /// They stand as said.
    #[default]
    AsSaid,
    /// They are numbered when a component of the document is shown by them already (the name of a part made from a
    /// piece): "Block piece (2)", the first number free ([`crate::usual::name_apart`]).
    FromComponents,
}

/// The words a field of words is chosen among.
#[derive(Clone, Debug, PartialEq)]
pub struct WordsList {
    /// The field of words.
    pub field: FieldKey,
    /// The names, in the order listed: the person's own data given as typed (the family names of the machine's fonts),
    /// or the names of records as shown (the parts of the document), a made one found by its English words too.
    pub items: Vec<qymcad_phrase::DisplayName>,
}

/// What the preview of the tool in hand shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Previews {
    /// The draft: what Enter applies.
    #[default]
    Draft,
    /// This request, checked and previewed in place of the draft and never applied: Enter applies the draft (a play of
    /// a freedom shows the mechanism moving through a gesture of the session while the bar keeps the drive typed).
    /// Boxed: a request is many times the size of the other choice.
    Request(Box<OpRequest>),
}

/// Whether a tool in hand is told every frame of the view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Animates {
    /// It is told of the pointer only when it moves.
    #[default]
    Still,
    /// It is told every frame, the pointer where it stands ([`crate::ToolEvent::Frame`]).
    EveryFrame,
}

/// Whether a tool in hand borrows the view.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Borrows {
    /// It does not.
    #[default]
    Nothing,
    /// It shows the view this way while it asks.
    View(ViewRequest),
}

/// Where a handle stands and points; the interface lays it out once and both draws and hits that layout.
#[derive(Clone, Debug, PartialEq)]
pub struct HandlePlace {
    /// The handle.
    pub handle: HandleKey,
    /// Where it stands, in the world.
    pub at: Point3,
    /// The way it points (the arrow) or the axis it turns about (the ring).
    pub dir: Unit3,
    /// How much of its field a millimetre or a degree dragged moves.
    pub rate: HandleRate,
    /// Which value of its slot it stands for, where it drives one per value ([`crate::Drives::EachItem`]).
    pub item: HandleItem,
}

/// WHICH VALUE OF A SLOT A HANDLE STANDS FOR: none (it drives its field), the value at `at` (it drives that value's
/// own number of a field given per item), or an edge of the body (it flips that edge).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandleItem {
    /// It drives its field whole.
    Whole,
    /// It drives the number of the value at `at`.
    Item {
        /// The place of the value in its slot.
        at: u32,
    },
    /// It stands at the edge `edge` of the body the tool works on: an arrow of a first leg laid from the preview
    /// ([`crate::Drives::FlipsLeg`]).
    Edge {
        /// The edge.
        edge: qymcad_doc::NameId,
    },
    /// It stands at the end of the edge `edge` its shares are counted from, the vertex `from`; clicked, they are
    /// counted from `to`, the vertex at its other end ([`crate::Drives::Clicked`]).
    EdgeEnd {
        /// The edge.
        edge: qymcad_doc::NameId,
        /// The vertex its shares are counted from now.
        from: qymcad_doc::NameId,
        /// The vertex at its other end.
        to: qymcad_doc::NameId,
    },
}

/// HOW MUCH OF ITS FIELD A HANDLE MOVES BY A DRAG: the amount dragged itself (mm along an arrow, deg about a ring), or
/// that amount times `per`, a field that is not a length - a share of an edge's length moved by an arrow along the
/// edge, `per` one over its length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HandleRate {
    /// The amount dragged.
    AsDragged,
    /// The amount dragged times `per`.
    Scaled {
        /// What one unit dragged moves the field by.
        per: f64,
    },
}

/// What Esc steps back inside a tool.
#[derive(Clone, Debug, PartialEq)]
pub enum Back {
    /// The last value of this slot is released.
    Released(SlotKey),
    /// The tool moves to this state (a chain ended, a corner set emptied).
    Replace(Box<ToolState>),
    /// The tool moves to this state and Esc finishes it there: its draft is applied as Enter applies it (a spline,
    /// which has no last click, laid on the nodes clicked so far). A draft that waits or is refused says why, as Enter
    /// does.
    Finish(Box<ToolState>),
    /// Nothing left to step back: the tool is put down.
    Nothing,
}

/// What follows an applied step for a tool that continues.
#[derive(Clone, Debug, PartialEq)]
pub enum After {
    /// The tool is put down.
    PutDown,
    /// The tool goes on in this state.
    Continue(Box<ToolState>),
}

/// What an applied step made: the records, for the selection and the next step of a chain, and the step's name.
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    /// The records made.
    pub made: Vec<AnyId>,
    /// The name of the undo step.
    pub step: OpName,
}
