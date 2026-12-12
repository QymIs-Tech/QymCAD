//! A tool as data: its head, its flow, its modes, switches and presses, its pick slots, its value fields, its handles,
//! how it ends, what it makes, what it reopens and what it remembers. The one job owned here: say everything about a
//! tool that is not a function of its state, so the frame draws the bar, the box, the plate and the handles from it
//! alone, and the contract of the tool is generated from it.
//!
//! A range of a value is never written here for a field the operation stores: [`FieldValue::Op`] names the field of
//! the operation, whose declaration in the operations crate is the one place of its range. Only a tool whose product
//! is not an operation (a section, a measure) declares a range of its own ([`FieldValue::Own`]). A field of words (a
//! text, a name) has no range ([`FieldValue::Words`]); a number given to each value of a slot apart (the radius of
//! each corner) is declared once, for every value ([`FieldValue::PerItem`]).

use qymcad_doc::{
    CompPatternField, ConnectorField, DatumNumber, DimensionKind, FeatureCode, FeatureField, JointSlot, SketchItemKind,
    SlotRole,
};
use qymcad_ops::{JointNumber, PlacementField, SketchSize, ValueField};
use qymcad_phrase::MessageKey;
use qymcad_pick::Wants;
use qymcad_value::ValueSpec;
use serde::{Deserialize, Serialize};

use crate::{
    ArticleRef, BoxPlace, ChoiceKey, Code, FactKey, FieldKey, HandleKey, HandleSpec, IconRef, MateReopen, ModeKey,
    PressKey, PrimitiveKind, RowKind, SketchReopen, SlotKey, SwitchKey, ToolId, WorkbenchId,
};

mod product;

pub use product::*;

/// A tool, as data.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolSpec {
    /// Which tool.
    pub id: ToolId,
    /// Its name, icon and help article.
    pub head: ToolHead,
    /// How it is driven.
    pub flow: Flow,
    /// The groups of exclusive modes on its bar.
    pub modes: Vec<ModeGroup>,
    /// The switches on its bar.
    pub switches: Vec<SwitchSpec>,
    /// The one-shot buttons on its bar.
    pub presses: Vec<PressSpec>,
    /// What it picks, in the order it asks for them.
    pub slots: Vec<SlotSpec>,
    /// The values it takes, in the order of its box.
    pub fields: Vec<FieldSpec>,
    /// The handles at the geometry, each driving its fields.
    pub handles: Vec<HandleSpec>,
    /// The buttons that end it.
    pub ends: Ends,
    /// What follows Apply.
    pub after_apply: AfterApply,
    /// What it makes.
    pub product: ProductKind,
    /// The kinds of record it reopens; each kind is reopened by exactly one tool of the registry.
    pub reopens: Vec<Reopens>,
    /// What it keeps for its next take.
    pub remembers: Remember,
    /// Where its box of fields stands.
    pub box_place: BoxPlace,
    /// What its preview shows.
    pub preview: PreviewKind,
    /// How its box is laid out; the default lays every field a row of its own.
    pub layout: crate::BoxLayout,
}

/// The name, icon and help article of a tool.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolHead {
    /// The name on the bar's head and in the undo step.
    pub name: MessageKey,
    /// The icon.
    pub icon: IconRef,
    /// The article F1 opens while the tool is in hand.
    pub help: ArticleRef,
}

/// How a tool is driven.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    /// Slots and fields; Enter applies.
    Command,
    /// Clicks lay geometry.
    Drawing(Drawing),
    /// Applies as soon as its required slots are filled and the check passes (a constraint, a delete).
    Action,
    /// A drag applies on release: of a handle (the gizmo), or of what the press of the view took (the drag of a body
    /// of an assembly, taken by a [`crate::BodyGrab`] by [`crate::GrabBy::Drag`]).
    Drag,
}

/// How a drawing tool lays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drawing {
    /// When the shape is laid.
    pub lays: Lays,
    /// What finishes the drawing.
    pub finish: Finish,
}

/// When a drawing tool lays its shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lays {
    /// Each shape as soon as its clicks are complete (a segment of a chain).
    EachShape,
    /// Once, when the drawing finishes (a spline).
    AtFinish,
}

/// What finishes a drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finish {
    /// The last click of the shape.
    LastClick,
    /// A double click.
    DoubleClick,
    /// The click that places it (a text).
    Placed,
    /// Enter, at the pointer.
    EnterAt,
}

/// A group of exclusive modes on the bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModeGroup {
    /// Which group.
    pub key: ModeKey,
    /// The caption before the choices, when it has one.
    pub caption: Option<MessageKey>,
    /// The choices, in the order shown in its drop-down list.
    pub choices: Vec<ModeChoice>,
    /// The choice of a fresh take.
    pub default: ChoiceKey,
    /// When it is shown.
    pub shown: Shown,
    /// Where it stands on the bar.
    pub place: GroupPlace,
}

impl ModeGroup {
    /// A group with no caption, always shown, in the row of the bar, opening on `default`.
    #[must_use]
    pub fn plain(key: ModeKey, choices: Vec<ModeChoice>, default: ChoiceKey) -> ModeGroup {
        ModeGroup { key, caption: None, choices, default, shown: Shown::Always, place: GroupPlace::Row }
    }
}

/// WHERE A MODE GROUP STANDS ON THE BAR. Every group is a drop-down list showing the choice in force, its choices one
/// of several. Reported behaviour: a row of buttons of the transition of a fillet wraps the bar to a second row and
/// moves the view under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GroupPlace {
    /// In the row of the options, after the switches.
    Row,
    /// First on the bar, by its head, before the switches: the group names what the tool makes (the kind of a
    /// relation), as the released bar laid it.
    First,
}

/// One choice of a mode group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModeChoice {
    /// Which choice.
    pub key: ChoiceKey,
    /// Its word.
    pub word: MessageKey,
    /// Its icon, when it has one.
    pub icon: Option<IconRef>,
    /// The words said when the pointer rests on it (what the way does), when the choice's own word does not say it.
    pub hint: Option<MessageKey>,
}

/// An on/off switch on the bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwitchSpec {
    /// Which switch.
    pub key: SwitchKey,
    /// Its word.
    pub word: MessageKey,
    /// Its state on a fresh take.
    pub default: Lit,
    /// When it is shown.
    pub shown: Shown,
    /// The words said when the pointer rests on it, when its own word does not say what it does.
    pub hint: Option<MessageKey>,
    /// How it is drawn: a tick box, or a glyph that stays pressed in while it is on.
    pub look: SwitchLook,
}

/// How a switch is drawn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum SwitchLook {
    /// A tick box with its word.
    #[default]
    Tick,
    /// A glyph button that stays pressed in while the switch is on, its face and its words under the pointer by its
    /// state, as the released lock of a freedom (closed: the value is set and held; open: free). Each face says its
    /// own words; the switch's `hint` is not said.
    Held(HeldFaces),
    /// A button of a glyph and the switch's words that stays pressed in while the switch is on, as the released
    /// "Pick axis" of an end of a joint: a thing to do, not a state ticked.
    Pressed(crate::ItemGlyph),
}

/// The two faces of a held switch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldFaces {
    /// While it is on.
    pub on: HeldFace,
    /// While it is off.
    pub off: HeldFace,
}

/// A face of a held switch: its glyph and what it says under the pointer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeldFace {
    /// The glyph.
    pub glyph: crate::ItemGlyph,
    /// The words under the pointer.
    pub tip: MessageKey,
}

/// A one-shot button on the bar (flip, swap the reference face, reset the axis). Its key is a command row of the
/// workbench that presses the button of this key on whichever of its tools is in hand and shows it
/// ([`crate::Runs::Press`]), so the key is rebound, searched and shown like any other.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PressSpec {
    /// Which button.
    pub key: PressKey,
    /// Its word.
    pub word: MessageKey,
    /// Its icon, when it has one.
    pub icon: Option<IconRef>,
    /// When it is shown.
    pub shown: Shown,
    /// The words said when the pointer rests on it (what the press does), when its word does not say it.
    pub hint: Option<MessageKey>,
}

/// Whether a switch is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Lit {
    /// On.
    On,
    /// Off.
    Off,
}

impl Lit {
    /// The other state.
    #[must_use]
    pub fn flipped(self) -> Lit {
        match self {
            Lit::On => Lit::Off,
            Lit::Off => Lit::On,
        }
    }
}

impl From<qymcad_settings::Switched> for Lit {
    fn from(ticked: qymcad_settings::Switched) -> Lit {
        match ticked {
            qymcad_settings::Switched::On => Lit::On,
            qymcad_settings::Switched::Off => Lit::Off,
        }
    }
}

impl From<Lit> for qymcad_settings::Switched {
    fn from(lit: Lit) -> qymcad_settings::Switched {
        match lit {
            Lit::On => qymcad_settings::Switched::On,
            Lit::Off => qymcad_settings::Switched::Off,
        }
    }
}

/// When a part of a tool is shown. A part not shown is not drawn, not taken by Tab and not asked for by the draft.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown {
    /// Always.
    Always,
    /// When the condition holds over the tool's state.
    When(Condition),
    /// Never on the bar nor in the box: the command the tool is taken by sets it by its preset, as two commands of one
    /// tool (a linear and a circular pattern of components) name the kind the tool makes in their own names.
    ByCommand,
}

/// A test of the tool's state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Condition {
    /// A mode group is set to a choice.
    Mode(ModeIs),
    /// A switch is in a state.
    Switch(SwitchIs),
    /// A slot holds at least one value.
    Filled(SlotKey),
    /// A slot holds no value.
    Empty(SlotKey),
    /// The tool makes something new, or edits what exists.
    Editing(EditingKind),
    /// The tool found this fact of the record it edits ([`crate::ToolState::facts`]): what a condition reads of the
    /// record, the tool having read it when it reopened it (the drive from the root is offered only off the root, an
    /// end's attach point only where the end stands on a point of its own).
    Fact(FactKey),
    /// Every condition holds.
    All(Vec<Condition>),
    /// At least one condition holds.
    Any(Vec<Condition>),
    /// The condition does not hold.
    Not(Box<Condition>),
}

/// A mode group set to a choice.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ModeIs {
    /// The group.
    pub group: ModeKey,
    /// The choice.
    pub choice: ChoiceKey,
}

/// A switch in a state.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SwitchIs {
    /// The switch.
    pub key: SwitchKey,
    /// Its state.
    pub is: Lit,
}

/// Whether a tool makes something new or edits what exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EditingKind {
    /// Makes something new.
    New,
    /// Edits a record reopened.
    Existing,
}

/// A pick slot: what it takes, how many, whether it must be filled, whether it takes what was selected before the
/// tool, and its words on the bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotSpec {
    /// Which slot; its code is the input of the request it fills, so a refusal at that input lights it.
    pub key: SlotKey,
    /// What the tool asks while the slot waits ("Select edges"): the plate's words and the words of Enter refused.
    pub ask: MessageKey,
    /// The slot's readout on the bar ("Edges: { $n }"); the host gives `n`, the count of values held.
    pub readout: MessageKey,
    /// The kinds of the view it takes and where it looks; a click on empty sheet or space is taken as a point when
    /// it holds [`qymcad_pick::WantKind::Place`] of that kind.
    pub wants: Wants,
    /// The kinds of tree rows it takes (a sketch, a node): a row names a record of any kind, so its kinds are declared
    /// apart from the kinds of the view.
    pub rows: Vec<RowKind>,
    /// How many values it takes.
    pub takes: Takes,
    /// Whether it must be filled before Apply.
    pub need: Need,
    /// Whether it takes what was selected before the tool was taken.
    pub before: TakesBefore,
    /// Whether the bar offers to empty it.
    pub reset: Reset,
    /// When it is shown.
    pub shown: Shown,
    /// When a click may land in it, beside being shown: always for most slots; a slot a switch asks for (the axis of a
    /// revolution) stands on the bar with what it holds, and takes a click only while its switch is on.
    pub picks: Shown,
}

impl SlotSpec {
    /// Whether a click may land in the slot now: shown, and taking clicks ([`SlotSpec::picks`]).
    #[must_use]
    pub fn takes_clicks(&self, state: &crate::ToolState) -> bool {
        self.shown.holds(state) && self.picks.holds(state)
    }
}

/// How many values a slot takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Takes {
    /// One; a new pick replaces it.
    One,
    /// Any number, up to `max` when given; a pick of a value held takes it out.
    Many {
        /// The most taken.
        max: Option<u32>,
    },
    /// Exactly this many.
    Exactly {
        /// The count.
        count: u32,
    },
}

/// Whether a slot must be filled before Apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Need {
    /// It must.
    Required,
    /// It may stay empty.
    Optional,
}

/// Whether a slot takes what was selected before the tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TakesBefore {
    /// It takes what of the selection its wishes take.
    FromSelection,
    /// It waits for picks made with the tool in hand.
    Never,
}

/// Whether the bar offers to empty a slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reset {
    /// It does; the reset empties exactly that slot.
    Offered,
    /// It does not.
    Never,
}

/// A value field, at the geometry.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldSpec {
    /// Which field; its code is the input of the request it fills.
    pub key: FieldKey,
    /// Its caption.
    pub caption: MessageKey,
    /// Where its range comes from.
    pub value: FieldValue,
    /// What it starts with.
    pub default: FieldDefault,
    /// Where it stands.
    pub anchor: FieldAnchor,
    /// Whether a name can be given with the value.
    pub naming: Naming,
    /// When it is shown.
    pub shown: Shown,
}

/// Where the range of a field comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum FieldValue {
    /// A number the operation stores: its spec is the operation's declaration, the one place of its range.
    Op(OpField),
    /// A number of a tool whose product is not an operation; its own spec.
    Own(ValueSpec),
    /// Words (the text of a text, a name), taken as they are typed and never read as a formula. Its text is given by
    /// the tool's start, so its default is [`FieldDefault::Derived`]; no handle drives it.
    Words,
    /// A number the operation stores once for each value of a slot (the radius of each corner of a fillet), or once
    /// for each set of its values ([`crate::Grouping::BySet`]): the field holds the number of every value or set not
    /// given its own, and each may be given its own ([`crate::ToolState::per_item`]).
    PerItem(PerItemField),
}

/// A number given to each value of a slot apart.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PerItemField {
    /// The slot whose values each take the number.
    pub slot: SlotKey,
    /// The number, as the operation stores it.
    pub value: OpField,
    /// Whether each value takes a number of its own, or each set of values ([`crate::SlotSets`]).
    pub grouping: Grouping,
}

/// HOW THE VALUES OF A SLOT TAKE A NUMBER OF A FIELD GIVEN PER ITEM: each its own, or each set of them its own - the
/// sets a person makes with "Add a set" in the box, as a pro-CAD's blend keeps sets of edges sharing one size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Grouping {
    /// A number per value.
    Each,
    /// A number per set of values.
    BySet,
}

impl FieldValue {
    /// The number of an operation the field writes, for every value of a slot or once.
    #[must_use]
    pub fn op(&self) -> Option<&OpField> {
        match self {
            FieldValue::Op(op) | FieldValue::PerItem(PerItemField { slot: _, value: op, grouping: _ }) => Some(op),
            FieldValue::Own(_) | FieldValue::Words => None,
        }
    }
}

/// A number an operation stores, by the declaration that holds its spec.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OpField {
    /// A field of a timeline node of this kind (`qymcad_ops::kind_field_spec`, the kind's field table).
    Feature {
        /// The kind of node.
        kind: FeatureCode,
        /// The field.
        field: FeatureField,
    },
    /// The value of a sketch dimension of this kind (`qymcad_ops::dimension_spec`).
    Dimension(DimensionKind),
    /// A number of a sketch item of this kind (`qymcad_ops::sketch_item_spec`).
    SketchItem(SketchItemKind),
    /// A size a sketch request takes by its meaning (`qymcad_ops::sketch_size_spec`): the sizes of a figure, of a
    /// corner, of an offset, of a touching circle, the turn of a rotation.
    SketchSize(SketchSize),
    /// A number of a datum (`qymcad_ops::datum_spec`).
    Datum(DatumNumber),
    /// A drive or a limit of a joint slot; its spec follows the kind of the joint.
    Joint {
        /// The slot.
        slot: JointSlot,
        /// Drive or limit.
        role: SlotRole,
    },
    /// A placement number of a connector (`qymcad_ops::connector_spec`).
    Connector(ConnectorField),
    /// The ratio of a relation; its spec follows the kind of the relation.
    Relation,
    /// A number of a pattern of components (`qymcad_ops::comp_pattern_spec`).
    CompPattern(CompPatternField),
    /// A number of a step of a component's placement (`qymcad_ops::placement_spec`): the arrows and rings of the
    /// component's gizmo. No record stores it: the step is written as the placement it leads to.
    Placement(PlacementField),
    /// The value of a global parameter.
    Param,
}

impl OpField {
    /// Which number of a record the field writes, without the record: the key of the number is found once the
    /// record is known, the one edited or the one made ([`qymcad_ops::value_key_of`]).
    #[must_use]
    pub fn value_field(&self) -> ValueField {
        match *self {
            OpField::Feature { kind: _, field } => ValueField::Feature(field),
            OpField::Dimension(_) => ValueField::Dimension,
            OpField::SketchItem(kind) => ValueField::SketchItem(kind),
            OpField::SketchSize(size) => ValueField::SketchSize(size),
            OpField::Datum(number) => ValueField::Datum(number),
            OpField::Joint { slot, role } => ValueField::Joint(JointNumber { slot, role }),
            OpField::Connector(field) => ValueField::Connector(field),
            OpField::Relation => ValueField::Relation,
            OpField::CompPattern(field) => ValueField::CompPattern(field),
            OpField::Placement(field) => ValueField::Placement(field),
            OpField::Param => ValueField::Param,
        }
    }
}

/// What a field starts with on a fresh take.
#[derive(Clone, Debug, PartialEq)]
pub enum FieldDefault {
    /// This number.
    Number(f64),
    /// The number of a setting of the workbench (the default extrude length).
    Setting(SettingRef),
    /// What the tool's `derive` hook gives from the picks (a thread's length is the face's span).
    Derived,
    /// The value kept from the tool's last use, `first` before any use. Only for a tool that remembers.
    Kept {
        /// The number of the first use.
        first: f64,
    },
}

/// A number of a workbench's settings record.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SettingRef {
    /// The workbench whose record holds it.
    pub bench: WorkbenchId,
    /// Its name in the record.
    pub name: Code,
}

/// Where a field stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldAnchor {
    /// In the box of the tool.
    InBox,
    /// At the geometry a slot holds.
    AtSlot(SlotKey),
    /// At a handle.
    AtHandle(HandleKey),
}

/// Whether a name can be given with a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Naming {
    /// A name row stands under the field; the name travels with the request, to the numbers `NameReach` says.
    Nameable(NameReach),
    /// No name.
    Plain,
}

impl Naming {
    /// Whether a name row stands under the field.
    #[must_use]
    pub fn has_row(self) -> bool {
        matches!(self, Naming::Nameable(_))
    }
}

/// Which numbers the name given with a value goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NameReach {
    /// The one number the value is: the record's own, or the first of its kind the request makes.
    Number,
    /// Every number the value lays: the first takes the name, every other reads it, as the released box named what one
    /// value laid (`name_what_was_laid`: one radius for a set of corners).
    EveryLaid,
}

/// The buttons that end a tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ends {
    /// Apply and Cancel.
    ApplyCancel,
    /// Close only (a view tool).
    Close,
    /// None: the tool ends by its own clicks or by Esc.
    Nothing,
    /// Close while no box of values stands, Apply and Cancel while one does: the bar of a tool of the sketch ended so
    /// ([`crate::ToolView::ends`] tells which stands now).
    ByBox,
}

/// What follows Apply.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum AfterApply {
    /// The tool is put down and what it made is selected.
    PutDown,
    /// The tool is put down and nothing is left selected: a command of the Part, whose picks would otherwise stand
    /// selected and be taken by the next tool as picked before it.
    PutDownEmpty,
    /// The tool starts again, empty, with the same modes.
    Fresh,
    /// The tool starts again, empty, with the same modes, and nothing is left selected: a sketch edit whose picks
    /// would otherwise stand selected.
    FreshEmpty,
    /// The tool's `after` hook says what follows (a drawing chain).
    Continue,
    /// As the switch `setting` of the settings says: on, the tool starts again empty with the same modes and nothing
    /// left selected ([`AfterApply::FreshEmpty`]); off, it is put down with nothing left selected
    /// ([`AfterApply::PutDownEmpty`]) - a constraint kept in hand for the next pair, as a person chooses in the
    /// settings.
    AsTheSettingSays {
        /// The switch.
        setting: SettingRef,
    },
}

impl AfterApply {
    /// Whether the tool is put down after Apply at the factory settings, a switch that keeps it in hand off.
    #[must_use]
    pub fn puts_down_at_factory(&self) -> bool {
        match self {
            AfterApply::PutDown | AfterApply::PutDownEmpty | AfterApply::AsTheSettingSays { .. } => true,
            AfterApply::Fresh | AfterApply::FreshEmpty | AfterApply::Continue => false,
        }
    }
}

/// A kind of record a tool reopens: by the tool of its own choice when one is registered, else of its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Reopens {
    /// A record of an add-on's section of this kind (a setup of a machining).
    AddOn(qymcad_doc::LaidKind),
    /// A timeline node of this kind.
    Node(FeatureCode),
    /// A primitive node of this shape: one tool per shape.
    Primitive(PrimitiveKind),
    /// A sketch item of this kind.
    SketchItem(SketchReopen),
    /// A joint.
    Joint,
    /// A relation between joints.
    Relation,
    /// A pattern of components.
    CompPattern,
    /// A mate connector.
    Connector,
    /// A mate of this kind (a group, a width, a tangent): one tool per kind.
    Mate(MateReopen),
}

/// What a tool keeps for its next take.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Remember {
    /// Nothing: every take starts from the defaults.
    Nothing,
    /// Its modes, switches and the fields whose default is [`FieldDefault::Kept`], in the workbench's settings.
    ModesAndFields,
}

/// What the preview of a tool shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PreviewKind {
    /// What the operation would make, worked out by the operation door: the same law as Apply. A light preview: Enter
    /// applies while it is still being worked out, and the session checks the same request at Apply.
    OfOperation,
    /// What the operation would make, worked out by a trial build only the body answers (a fillet past the thickness,
    /// a shell as thick as the part, a hole wider than its face). While the trial runs the plate says the value is
    /// being checked and Enter answers so and applies nothing, as the released Part held its ten tried commands
    /// (fillet, chamfer, shell, hole, torus, draft, split body, thicken, split faces, offset surface).
    Trial,
    /// Only the inputs and the marks a tool draws over the view of what a click would do (picks lit, the plane taken,
    /// the piece a trim would take away, the places a break would cut at, the corners a fillet would cut): nothing is
    /// tried in the document before Apply.
    InputsOnly,
    /// What the operation makes, laid in the document by a gesture of the session ([`crate::GestureJob`]).
    Gesture,
    /// The marks of [`PreviewKind::InputsOnly`] for a click; while the tool's own drag of the view runs (a trail,
    /// [`qymcad_pick::WantKind::Trail`]) its draft is laid in the document through a gesture of the session at every
    /// step of the pointer, and the release finishes it: one undo step for the drag. The fence of trim cuts each curve
    /// as the trail reaches it, as the released `power_trim_drag` cut on every frame of the drag.
    InputsOrTrail,
}

impl ToolSpec {
    /// The slot `key`.
    #[must_use]
    pub fn slot(&self, key: &SlotKey) -> Option<&SlotSpec> {
        self.slots.iter().find(|s| s.key == *key)
    }

    /// The field `key`.
    #[must_use]
    pub fn field(&self, key: &FieldKey) -> Option<&FieldSpec> {
        self.fields.iter().find(|f| f.key == *key)
    }

    /// The mode group `key`.
    #[must_use]
    pub fn mode(&self, key: &ModeKey) -> Option<&ModeGroup> {
        self.modes.iter().find(|m| m.key == *key)
    }

    /// The switch `key`.
    #[must_use]
    pub fn switch(&self, key: &SwitchKey) -> Option<&SwitchSpec> {
        self.switches.iter().find(|s| s.key == *key)
    }

    /// The press `key`.
    #[must_use]
    pub fn press(&self, key: &PressKey) -> Option<&PressSpec> {
        self.presses.iter().find(|p| p.key == *key)
    }

    /// The handle `key`.
    #[must_use]
    pub fn handle(&self, key: &HandleKey) -> Option<&HandleSpec> {
        self.handles.iter().find(|h| h.key == *key)
    }

    /// THE AXIS A FIELD GOES ALONG OR TURNS ABOUT: the axis of the handle of the gizmo that drives it as its own - an
    /// arrow or a ring drawn in the colour of that axis - so the field is shown in that colour too, and a person sees
    /// which way the number typed goes. `None` for a field no handle of an axis drives as its own.
    #[must_use]
    pub fn axis_of_field(&self, field: &FieldKey) -> Option<qymcad_doc::Axis3> {
        self.handles.iter().find_map(|handle| {
            let crate::HandleLook::Axis(axis) = handle.look else { return None };
            let own = match &handle.drives {
                crate::Drives::Field(driven) => driven == field,
                crate::Drives::Turn(turn) => turn.about_field() == *field,
                crate::Drives::Direction(_)
                | crate::Drives::EachItem(_)
                | crate::Drives::Sided(_)
                | crate::Drives::FlipsLeg
                | crate::Drives::Clicked => false,
            };
            own.then_some(axis)
        })
    }

    /// Every catalogue key the tool shows: its name, the captions and words of its modes, switches and presses, the
    /// asks and readouts of its slots and the captions of its fields. What the registry looks up in the catalogue, so
    /// a tool cannot show a key that has no words.
    #[must_use]
    pub fn words(&self) -> Vec<&MessageKey> {
        let mut words = vec![&self.head.name];
        for mode in &self.modes {
            words.extend(mode.caption.iter());
            words.extend(mode.choices.iter().map(|c| &c.word));
        }
        words.extend(self.switches.iter().map(|s| &s.word));
        words.extend(self.presses.iter().map(|p| &p.word));
        for slot in &self.slots {
            words.push(&slot.ask);
            words.push(&slot.readout);
        }
        words.extend(self.fields.iter().map(|f| &f.caption));
        words
    }
}
