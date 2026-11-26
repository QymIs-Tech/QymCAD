//! The state of a tool in hand: what its modes and switches are set to, what its slots hold, what its fields hold as
//! typed, what it edits, and its own record. The one job owned here: hold every fact of a tool in hand in one value
//! the host owns, so no tool keeps a second copy and a replayed list of events gives the same state.
//!
//! A pick is held as a reference or a point, never as a change of the document: an axis taken from an edge, a point
//! at the middle of a line, a quadrant of a circle are described here and made by the operation at Apply.

mod items;
mod sets;

pub use sets::SlotSets;
use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::{
    AnyId, CompPatternRec, ConnectorRec, DocView, Id, ItemRef, JointRec, MateRec, Node, ParamRec, RelationRec,
    SketchRec, ValueInput,
};
use qymcad_math::{Frame3, Point2, Point3};
use qymcad_pick::{AxisRef, PlaneRef, SketchHit};
use qymcad_select::Picked;
use qymcad_value::{ExprError, Formula, Ident, Quantity};
use serde::{Deserialize, Serialize};

use crate::{
    ChoiceKey, Condition, EditingKind, FactKey, FieldKey, Lit, ModeIs, ModeKey, Origin, Shown, SlotKey, SwitchIs,
    SwitchKey, ToolId,
};

/// The state of a tool in hand. The host owns it; the hooks of a tool read it and answer a new one. Serialised, so it
/// crosses the plugin boundary whole.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolState {
    /// The choice of every mode group.
    pub modes: BTreeMap<ModeKey, ChoiceKey>,
    /// The state of every switch.
    pub switches: BTreeMap<SwitchKey, Lit>,
    /// What each slot holds.
    pub slots: BTreeMap<SlotKey, SlotFill>,
    /// What each field holds.
    pub fields: BTreeMap<FieldKey, FieldEntry>,
    /// What the fields of one value each hold, for the values given their own ([`crate::FieldValue::PerItem`]); a
    /// value with no entry here takes its field's entry.
    pub per_item: BTreeMap<ItemField, FieldEntry>,
    /// What the tool edits.
    pub editing: Editing,
    /// Where the tool was taken: kept by the host for as long as the tool is in hand, so a tool that starts itself
    /// again (a gizmo moved onto another body) starts as it was taken, not as if from a button.
    pub origin: Origin,
    /// The tool's own record, opaque to the host (a chain start, a set of corners, a fence).
    pub memo: Memo,
    /// What the tool found of the record it edits, or of where it stands itself (regions picked on the flat sheet, a
    /// polygon laid by its side), for the conditions of its spec ([`Condition::Fact`]): set by the tool
    /// ([`ToolState::set_fact`]), never by the host. A state handed back by a plugin that sets no facts reads as
    /// holding none.
    #[serde(default)]
    pub facts: BTreeSet<FactKey>,
    /// The sections of the box a person folded or opened by their titles, by their place in the layout
    /// ([`crate::BoxLayout`]); a section not here stands as its spec opens it. A state handed back by a plugin holds none.
    #[serde(default)]
    pub folds: BTreeMap<u32, crate::Fold>,
    /// The sets of the values of each slot whose fields take a number per set ([`crate::Grouping::BySet`]); a slot not
    /// here holds its values in the first set. A state handed back by a plugin holds none.
    #[serde(default)]
    pub sets: BTreeMap<SlotKey, SlotSets>,
}

/// The field of one value a slot holds: the field, and the place of the value among the values of its slot, first at
/// zero - or, for a field given per set of values ([`crate::Grouping::BySet`]), the number of the set.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ItemField {
    /// The field.
    pub field: FieldKey,
    /// The place of the value in its slot, or the number of its set for a field given per set.
    pub item: u32,
}

/// Whether a fact of a tool holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// It holds.
    Holds,
    /// It does not.
    Not,
}

impl From<bool> for Found {
    fn from(holds: bool) -> Found {
        if holds { Found::Holds } else { Found::Not }
    }
}

impl ToolState {
    /// The fact `fact` held when it is found, dropped when not.
    pub fn set_fact(&mut self, fact: &FactKey, found: Found) {
        match found {
            Found::Holds => {
                let _held = self.facts.insert(fact.clone());
            }
            Found::Not => {
                let _dropped = self.facts.remove(fact);
            }
        }
    }

    /// A state holding nothing, editing nothing, taken by its button.
    #[must_use]
    pub fn empty() -> ToolState {
        ToolState::taken_at(Origin::Button)
    }

    /// A state holding nothing, editing nothing, taken at `origin`.
    #[must_use]
    pub fn taken_at(origin: Origin) -> ToolState {
        ToolState {
            sets: BTreeMap::new(),
            modes: BTreeMap::new(),
            switches: BTreeMap::new(),
            slots: BTreeMap::new(),
            fields: BTreeMap::new(),
            per_item: BTreeMap::new(),
            editing: Editing::New,
            origin,
            memo: Memo::empty(),
            facts: BTreeSet::new(),
            folds: BTreeMap::new(),
        }
    }

    /// The choice of a mode group.
    #[must_use]
    pub fn choice(&self, mode: &ModeKey) -> Option<&ChoiceKey> {
        self.modes.get(mode)
    }

    /// The state of a switch; off for a switch the state does not hold.
    #[must_use]
    pub fn lit(&self, switch: &SwitchKey) -> Lit {
        self.switches.get(switch).copied().unwrap_or(Lit::Off)
    }

    /// What a slot holds, in the order picked.
    #[must_use]
    pub fn values(&self, slot: &SlotKey) -> &[SlotValue] {
        self.slots.get(slot).map_or(&[], SlotFill::values)
    }

    /// `value` put into the slot `slot` after what it holds, or let go when the slot holds it already: the click on a
    /// pick a tool settles itself (the host puts every other pick so).
    pub fn toggle(&mut self, slot: &SlotKey, value: SlotValue) {
        let values = self.slots.entry(slot.clone()).or_default().values_mut();
        match values.iter().position(|held| *held == value) {
            Some(at) => {
                values.remove(at);
            }
            None => values.push(value),
        }
    }

    /// THE SKETCHES THE TOOL WORKS ON: every sketch a slot holds, whole or by a thing inside it (a region picked),
    /// each once, in the order of the slots. The view shows them while the tool is in hand, whatever hides them
    /// otherwise (a sketch an operation was made of, reopened with that operation).
    #[must_use]
    pub fn sketches_held(&self, doc: DocView<'_>) -> Vec<Id<SketchRec>> {
        let mut held = Vec::new();
        for value in self.slots.values().flat_map(SlotFill::values) {
            let inside = || match value {
                SlotValue::Item(Picked { item: ItemRef::Record(record), sub: _ }) => doc.sketch_of(*record),
                SlotValue::Item(_)
                | SlotValue::Plane(_)
                | SlotValue::Axis(_)
                | SlotValue::Space(_)
                | SlotValue::Sheet(_) => None,
            };
            if let Some(sketch) = value.sketch().or_else(inside)
                && !held.contains(&sketch)
            {
                held.push(sketch);
            }
        }
        held
    }

    /// THE RECORDS THE TOOL HOLDS: every record a slot of `spec` shown now holds, whole or by a thing of it, each once,
    /// in the order of the slots. A list of a workbench lights their rows, as the released list of joints lit the joints
    /// the relation had picked; a slot the tool keeps out of sight (the end a reopened joint stood on) lights nothing.
    #[must_use]
    pub fn records_held(&self, spec: &crate::ToolSpec) -> Vec<AnyId> {
        let shown = |key: &SlotKey| spec.slot(key).is_some_and(|slot| slot.shown.holds(self));
        let mut held = Vec::new();
        for value in self.slots.iter().filter(|(key, _)| shown(key)).flat_map(|(_, fill)| &fill.values) {
            if let Some(Picked { item: ItemRef::Record(record), sub: _ }) = value.stands_on()
                && !held.contains(&record)
            {
                held.push(record);
            }
        }
        held
    }

    /// What a field holds.
    #[must_use]
    pub fn entry(&self, field: &FieldKey) -> Option<&FieldEntry> {
        self.fields.get(field)
    }

    /// The value a field reads as, when its text reads as one.
    #[must_use]
    pub fn input(&self, field: &FieldKey) -> Option<&ValueInput> {
        self.entry(field)?.input.value()
    }

    /// Whether the field holds no more than a default: nothing, the spec's default or one the tool derived - what a
    /// derived default replaces ([`crate::usual::put_derived_defaults`]), so a value it holds is not one the person gave.
    #[must_use]
    pub fn untouched(&self, field: &FieldKey) -> bool {
        self.entry(field).is_none_or(|entry| entry.origin == FieldOrigin::Default)
    }

    /// The value the person gave the field - typed, dragged, reopened or kept from the tool's last use; `None` for a
    /// field that holds a default only ([`ToolState::untouched`]).
    #[must_use]
    pub fn given(&self, field: &FieldKey) -> Option<&ValueInput> {
        if self.untouched(field) { None } else { self.input(field) }
    }

    /// The text of a field of words, when it holds some.
    #[must_use]
    pub fn words(&self, field: &FieldKey) -> Option<&str> {
        let entry = self.entry(field)?;
        match entry.input {
            FieldInput::Words => Some(entry.text.as_str()),
            FieldInput::Empty | FieldInput::Parsed(_) | FieldInput::Unreadable(_) => None,
        }
    }

    /// The modes, switches and fields a tool keeps for its next take.
    #[must_use]
    pub fn remembered(&self, tool: &ToolId, kept: &[FieldKey]) -> Remembered {
        Remembered {
            tool: tool.clone(),
            modes: self
                .modes
                .iter()
                .map(|(group, choice)| ModeIs { group: group.clone(), choice: choice.clone() })
                .collect(),
            switches: self.switches.iter().map(|(key, is)| SwitchIs { key: key.clone(), is: *is }).collect(),
            fields: kept
                .iter()
                .filter_map(|field| {
                    self.input(field).map(|input| FieldSet { field: field.clone(), input: input.clone() })
                })
                .collect(),
        }
    }
}

/// What one slot holds: its values and, where the menu of a pick gave them, the description they were found by.
/// Every change of the values goes through [`SlotFill::values_mut`], which lets the description go: a description
/// stands only while the values stand as it gave them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SlotFill {
    /// The values, in the order picked.
    values: Vec<SlotValue>,
    /// The description the values were found by (the seam of two faces): kept while the values stand as given, so the
    /// operation records the description and its set follows the part.
    #[serde(default)]
    described: Option<qymcad_doc::TopoQuery>,
    /// The descriptions single sets of the slot were found by (the menu of a pick filling one set beside others): the
    /// operation records each set by its description, so the set follows the part.
    #[serde(default)]
    sets_described: Vec<SetDescription>,
}

/// The description one set of a slot was found by.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SetDescription {
    /// The set, as [`crate::SlotSets`] numbers it.
    pub set: u32,
    /// The description.
    pub query: qymcad_doc::TopoQuery,
}

impl SlotFill {
    /// The values `values`, picked one by one: no description.
    #[must_use]
    pub fn of(values: Vec<SlotValue>) -> SlotFill {
        SlotFill { values, described: None, sets_described: Vec::new() }
    }

    /// The values `values` the description `query` found.
    #[must_use]
    pub fn described(values: Vec<SlotValue>, query: qymcad_doc::TopoQuery) -> SlotFill {
        SlotFill { values, described: Some(query), sets_described: Vec::new() }
    }

    /// The descriptions single sets were found by.
    #[must_use]
    pub fn sets_described(&self) -> &[SetDescription] {
        &self.sets_described
    }

    /// The set `set` described by `query`, in place of a description it had.
    pub fn describe_set(&mut self, set: u32, query: qymcad_doc::TopoQuery) {
        self.sets_described.retain(|one| one.set != set);
        self.sets_described.push(SetDescription { set, query });
    }

    /// The description the set `set` was found by.
    #[must_use]
    pub fn set_query(&self, set: u32) -> Option<&qymcad_doc::TopoQuery> {
        self.sets_described.iter().find(|one| one.set == set).map(|one| &one.query)
    }

    /// The values, in the order picked.
    #[must_use]
    pub fn values(&self) -> &[SlotValue] {
        &self.values
    }

    /// The values to change: the description lets go, since the values no longer stand as it gave them.
    pub fn values_mut(&mut self) -> &mut Vec<SlotValue> {
        self.described = None;
        self.sets_described.clear();
        &mut self.values
    }

    /// The values to change within the set `set`: the description of the whole lets go, and that set's; the
    /// descriptions of the other sets stay, their values standing as they gave them.
    pub fn values_in_set_mut(&mut self, set: u32) -> &mut Vec<SlotValue> {
        self.described = None;
        self.sets_described.retain(|one| one.set != set);
        &mut self.values
    }

    /// The values `keep` holds kept, the others let go: the description lets go only when a value went.
    pub fn retain(&mut self, keep: impl FnMut(&SlotValue) -> bool) {
        let before = self.values.len();
        self.values.retain(keep);
        if self.values.len() != before {
            self.described = None;
            self.sets_described.clear();
        }
    }

    /// The description the values were found by, while they stand as it gave them.
    #[must_use]
    pub fn query(&self) -> Option<&qymcad_doc::TopoQuery> {
        self.described.as_ref()
    }
}

/// One value of a slot: a thing of the document, a plane or an axis (which need not be records), or a point.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum SlotValue {
    /// A thing of the document: a record, a body, a face, an edge or a vertex of a body.
    Item(Picked),
    /// A plane: a base plane of the world or a datum plane.
    Plane(PlaneRef),
    /// An axis: a datum axis, a straight edge, the axis of a round face.
    Axis(AxisRef),
    /// A point of space.
    Space(SpacePoint),
    /// A point of the sheet of a sketch.
    Sheet(SheetPoint),
}

impl SlotValue {
    /// THE THING OF THE DOCUMENT THE VALUE STANDS ON: a thing picked; the thing a place in space was taken on (a corner
    /// a measure stands on); a datum plane or axis, its record; the axis of an edge or a round face, that element. A
    /// base plane, a free place and a place on the sheet stand on nothing that can go.
    #[must_use]
    pub fn stands_on(&self) -> Option<Picked> {
        let record = |id: AnyId| Some(Picked::whole(ItemRef::Record(id)));
        match *self {
            SlotValue::Item(picked) => Some(picked),
            SlotValue::Space(place) => place.on,
            SlotValue::Plane(PlaneRef::Datum(id)) => record(AnyId::Plane(id)),
            SlotValue::Axis(AxisRef::Datum(id)) => record(AnyId::Axis(id)),
            SlotValue::Axis(AxisRef::Edge(sub) | AxisRef::FaceAxis(sub)) => Some(Picked::element(sub)),
            SlotValue::Plane(PlaneRef::Base(_)) | SlotValue::Sheet(_) => None,
        }
    }

    /// The sketch the value names whole: a sketch picked as itself (its row of the tree, a click that took the sketch).
    #[must_use]
    pub fn sketch(&self) -> Option<Id<SketchRec>> {
        match self {
            SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Sketch(sketch)), sub: _ }) => Some(*sketch),
            SlotValue::Item(_)
            | SlotValue::Plane(_)
            | SlotValue::Axis(_)
            | SlotValue::Space(_)
            | SlotValue::Sheet(_) => None,
        }
    }
}

/// A point of space a tool took, and what it lay on.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpacePoint {
    /// The point, in the world.
    pub at: Point3,
    /// The thing it lay on, when it lay on one.
    pub on: Option<Picked>,
    /// The frame the point stands in, when what it lay on gives one (a face or a plane clicked to place a primitive
    /// on, its Z axis along the normal); `None` for a point that only stands somewhere.
    pub frame: Option<Frame3>,
}

/// A point of the sheet of a sketch a tool took, and what of the sketch it stood on: the tie the operation lays at
/// Apply (a point at the middle of a line, on a quadrant of a circle).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SheetPoint {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The point, in sketch units.
    pub at: Point2,
    /// What of the sketch it stood on.
    pub on: Option<SketchHit>,
}

/// One field as it stands.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldEntry {
    /// The text as typed; kept while it does not read, so the person mends it rather than typing it again.
    pub text: String,
    /// What the text reads as.
    pub input: FieldInput,
    /// The name given with the value.
    pub name: NameEntry,
    /// Where the text came from.
    pub origin: FieldOrigin,
}

/// What the text of a field reads as.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum FieldInput {
    /// Nothing is typed: the field waits.
    Empty,
    /// A plain number or a formula.
    Parsed(ValueInput),
    /// The text is no formula.
    Unreadable(ExprError),
    /// The text of a field of words ([`crate::FieldValue::Words`]), taken as it is typed: never read as a formula.
    Words,
}

impl FieldInput {
    /// The value it reads as, when it reads as one.
    #[must_use]
    pub fn value(&self) -> Option<&ValueInput> {
        match self {
            FieldInput::Parsed(input) => Some(input),
            FieldInput::Empty | FieldInput::Unreadable(_) | FieldInput::Words => None,
        }
    }
}

/// The name given with a value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NameEntry {
    /// None.
    None,
    /// Typed in the name row; checked when the draft is checked.
    Typed {
        /// The text as typed.
        text: String,
    },
    /// The name the value holds in the document (a reopened field).
    Kept {
        /// The name.
        name: Ident,
    },
    /// The name the value holds in the document, emptied in the name row: the step takes it away.
    Cleared {
        /// The name taken away.
        name: Ident,
    },
}

/// Where the text of a field came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FieldOrigin {
    /// The default of the spec, or one the tool derived.
    Default,
    /// Typed by the person.
    Typed,
    /// Dragged by a handle.
    Dragged,
    /// Read from the record the tool reopened.
    Reopened,
    /// Kept from the tool's last use.
    Kept,
}

impl FieldEntry {
    /// A field holding `text` as typed, read once: a plain number is a literal, anything else a formula
    /// ([`Formula::as_literal`] tells), empty text is a field that waits. A formula with a unit of another quantity
    /// than `quantity`, the quantity of the field where its spec says it, does not read: `1in` typed for an angle
    /// stands refused at the field, and nothing that reads the field (a handle, a preview) moves by 25.4 deg.
    #[must_use]
    pub fn typed(text: &str, origin: FieldOrigin, quantity: Option<Quantity>) -> FieldEntry {
        let input = match (read(text), quantity) {
            (FieldInput::Parsed(input), Some(quantity)) => match input.units_fit(quantity) {
                Ok(()) => FieldInput::Parsed(input),
                Err(error) => FieldInput::Unreadable(error),
            },
            (read, _) => read,
        };
        FieldEntry { text: text.to_owned(), input, name: NameEntry::None, origin }
    }

    /// A field holding `input`, with the text the input is written as: a formula as typed, a number in its canonical
    /// text ([`Formula::literal`]). A number that is not finite has no text and leaves the field waiting.
    #[must_use]
    pub fn of_input(input: &ValueInput, origin: FieldOrigin) -> FieldEntry {
        let text = match input {
            ValueInput::Literal(number) => Formula::literal(*number).map(|f| f.text().to_owned()),
            ValueInput::Formula(formula) => Some(formula.text().to_owned()),
        };
        match text {
            Some(text) => FieldEntry { text, input: FieldInput::Parsed(input.clone()), name: NameEntry::None, origin },
            None => FieldEntry { text: String::new(), input: FieldInput::Empty, name: NameEntry::None, origin },
        }
    }

    /// A field of words holding `text` as typed; empty text is a field that waits.
    #[must_use]
    pub fn words(text: &str, origin: FieldOrigin) -> FieldEntry {
        let input = if text.trim().is_empty() { FieldInput::Empty } else { FieldInput::Words };
        FieldEntry { text: text.to_owned(), input, name: NameEntry::None, origin }
    }

    /// The same field with a name.
    #[must_use]
    pub fn named(mut self, name: NameEntry) -> FieldEntry {
        self.name = name;
        self
    }
}

/// What `text` reads as.
fn read(text: &str) -> FieldInput {
    if text.trim().is_empty() {
        return FieldInput::Empty;
    }
    match ValueInput::of_text(text) {
        Ok(input) => FieldInput::Parsed(input),
        Err(error) => FieldInput::Unreadable(error),
    }
}

/// What a tool in hand edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Editing {
    /// Nothing yet: it makes something new.
    New,
    /// A timeline node.
    Node(Id<Node>),
    /// A joint.
    Joint(Id<JointRec>),
    /// A relation between joints.
    Relation(Id<RelationRec>),
    /// An item of a sketch (a polygon, a dimension, a pattern, a text).
    SketchItem(AnyId),
    /// A pattern of components.
    CompPattern(Id<CompPatternRec>),
    /// A mate connector: its placement numbers (the anchor fields of the joint tool read back).
    Connector(Id<ConnectorRec>),
    /// A global parameter: its value.
    Param(Id<ParamRec>),
    /// A mate (a group, a width, a tangent).
    Mate(Id<MateRec>),
}

impl Editing {
    /// Whether it makes something new or edits what exists.
    #[must_use]
    pub fn kind(&self) -> EditingKind {
        match self {
            Editing::New => EditingKind::New,
            Editing::Node(_)
            | Editing::Joint(_)
            | Editing::Relation(_)
            | Editing::SketchItem(_)
            | Editing::CompPattern(_)
            | Editing::Connector(_)
            | Editing::Param(_)
            | Editing::Mate(_) => EditingKind::Existing,
        }
    }

    /// The record edited; `None` for a tool that makes something new.
    #[must_use]
    pub fn record(&self) -> Option<AnyId> {
        match *self {
            Editing::New => None,
            Editing::Node(node) => Some(AnyId::Node(node)),
            Editing::Joint(joint) => Some(AnyId::Joint(joint)),
            Editing::Relation(relation) => Some(AnyId::Relation(relation)),
            Editing::SketchItem(item) => Some(item),
            Editing::CompPattern(pattern) => Some(AnyId::CompPattern(pattern)),
            Editing::Connector(connector) => Some(AnyId::Connector(connector)),
            Editing::Param(param) => Some(AnyId::Param(param)),
            Editing::Mate(mate) => Some(AnyId::Mate(mate)),
        }
    }
}

/// What a tool is reopened on: from the tree (double click, the menu's Edit), the properties, a glyph, a double click
/// on a sketch item. One door for all of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReopenTarget {
    /// A timeline node.
    Node(Id<Node>),
    /// A joint.
    Joint(Id<JointRec>),
    /// A relation between joints.
    Relation(Id<RelationRec>),
    /// An item of a sketch.
    SketchItem(AnyId),
    /// A pattern of components.
    CompPattern(Id<CompPatternRec>),
    /// A mate connector: its placement numbers.
    Connector(Id<ConnectorRec>),
    /// A mate (a group, a width, a tangent).
    Mate(Id<MateRec>),
}

impl ReopenTarget {
    /// What a tool reopened on it edits.
    #[must_use]
    pub fn editing(&self) -> Editing {
        match *self {
            ReopenTarget::Node(node) => Editing::Node(node),
            ReopenTarget::Joint(joint) => Editing::Joint(joint),
            ReopenTarget::Relation(relation) => Editing::Relation(relation),
            ReopenTarget::SketchItem(item) => Editing::SketchItem(item),
            ReopenTarget::CompPattern(pattern) => Editing::CompPattern(pattern),
            ReopenTarget::Connector(connector) => Editing::Connector(connector),
            ReopenTarget::Mate(mate) => Editing::Mate(mate),
        }
    }

    /// The record reopened.
    #[must_use]
    pub fn record(&self) -> AnyId {
        match *self {
            ReopenTarget::Node(node) => AnyId::Node(node),
            ReopenTarget::Joint(joint) => AnyId::Joint(joint),
            ReopenTarget::Relation(relation) => AnyId::Relation(relation),
            ReopenTarget::SketchItem(item) => item,
            ReopenTarget::CompPattern(pattern) => AnyId::CompPattern(pattern),
            ReopenTarget::Connector(connector) => AnyId::Connector(connector),
            ReopenTarget::Mate(mate) => AnyId::Mate(mate),
        }
    }
}

/// A tool's own record: bytes the tool writes and reads itself, opaque to the host. Bytes, so it crosses the plugin
/// boundary as it is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Memo {
    bytes: Vec<u8>,
}

impl Memo {
    /// A record holding nothing.
    #[must_use]
    pub fn empty() -> Memo {
        Memo { bytes: Vec::new() }
    }

    /// A record of these bytes.
    #[must_use]
    pub fn of(bytes: Vec<u8>) -> Memo {
        Memo { bytes }
    }

    /// The bytes.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// A record of these numbers, eight bytes each, little-endian: what a tool keeps of its own as numbers (the
    /// point a body was grabbed at, the phase of a drive played), written and read back by one rule.
    #[must_use]
    pub fn of_numbers(numbers: &[f64]) -> Memo {
        Memo { bytes: numbers.iter().copied().flat_map(f64::to_le_bytes).collect() }
    }

    /// The numbers of a record written by [`Memo::of_numbers`], in their order; a record whose length is no whole
    /// number of numbers reads as none.
    #[must_use]
    pub fn numbers(&self) -> Vec<f64> {
        let (whole, rest) = self.bytes.as_chunks::<8>();
        if rest.is_empty() { whole.iter().map(|chunk| f64::from_le_bytes(*chunk)).collect() } else { Vec::new() }
    }
}

/// Modes and switches a command presets (Cut is Extrude with the operation Cut; Rigid joint is Joint of kind Rigid).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Preset {
    /// The modes set.
    pub modes: Vec<ModeIs>,
    /// The switches set.
    pub switches: Vec<SwitchIs>,
}

/// A typed value for a field.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldSet {
    /// The field.
    pub field: FieldKey,
    /// The value.
    pub input: ValueInput,
}

/// What a tool kept from its last use, for its next take: kept in the workbench's settings, per tool.
#[derive(Clone, Debug, PartialEq)]
pub struct Remembered {
    /// The tool.
    pub tool: ToolId,
    /// Its modes.
    pub modes: Vec<ModeIs>,
    /// Its switches.
    pub switches: Vec<SwitchIs>,
    /// The values of its fields whose default is kept.
    pub fields: Vec<FieldSet>,
}

/// Where in a tool a refusal lands: a field, a slot, a mode group, or the tool as a whole (its plate).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum InputRef {
    /// A field.
    Field(FieldKey),
    /// A slot.
    Slot(SlotKey),
    /// A mode group.
    Mode(ModeKey),
    /// The tool as a whole.
    Whole,
}

impl Shown {
    /// Whether the part is shown in `state`.
    #[must_use]
    pub fn holds(&self, state: &ToolState) -> bool {
        match self {
            Shown::Always => true,
            Shown::When(condition) => condition.holds(state),
        }
    }
}

impl Condition {
    /// Whether the condition holds over `state`.
    #[must_use]
    pub fn holds(&self, state: &ToolState) -> bool {
        match self {
            Condition::Mode(mode) => state.choice(&mode.group) == Some(&mode.choice),
            Condition::Switch(switch) => state.lit(&switch.key) == switch.is,
            Condition::Filled(slot) => !state.values(slot).is_empty(),
            Condition::Empty(slot) => state.values(slot).is_empty(),
            Condition::Editing(kind) => state.editing.kind() == *kind,
            Condition::Fact(fact) => state.facts.contains(fact),
            Condition::All(all) => all.iter().all(|c| c.holds(state)),
            Condition::Any(any) => any.iter().any(|c| c.holds(state)),
            Condition::Not(not) => !not.holds(state),
        }
    }

    /// THE MODES AND THE SWITCHES A PERSON SETS SO THE CONDITION HOLDS over `state`: a mode or a switch it names set as
    /// it names them, the first choice of an `Any` that can be made to hold; `None` when a part of it no mode or switch
    /// sets (a slot to fill, a fact of a record, a reopen) does not hold. What a contract sets to show a field hidden
    /// on a fresh take before it types into it: read over the state after the ordinary clicks, which have filled the
    /// slots [`Condition::revealable`] counts on.
    #[must_use]
    pub fn reveal(&self, state: &ToolState) -> Option<Reveal> {
        if self.holds(state) {
            return Some(Reveal::default());
        }
        match self {
            Condition::Mode(mode) => Some(Reveal { modes: vec![mode.clone()], switches: Vec::new() }),
            Condition::Switch(switch) => Some(Reveal { modes: Vec::new(), switches: vec![switch.clone()] }),
            Condition::Filled(_)
            | Condition::Empty(_)
            | Condition::Editing(_)
            | Condition::Fact(_)
            | Condition::Not(_) => None,
            Condition::All(all) => all.iter().try_fold(Reveal::default(), |mut sum, one| {
                let more = one.reveal(state)?;
                sum.modes.extend(more.modes);
                sum.switches.extend(more.switches);
                Some(sum)
            }),
            Condition::Any(any) => any.iter().find_map(|one| one.reveal(state)),
        }
    }

    /// Whether the condition can be made to hold from `fresh`, a fresh take, by the modes and switches it names and by
    /// the slots it wants filled, as the ordinary clicks of a contract fill them: a field shown so is typed into by the
    /// contract after it sets them ([`Condition::reveal`]); one shown only on a reopen or by a fact of a record is not.
    #[must_use]
    pub fn revealable(&self, fresh: &ToolState) -> bool {
        self.holds(fresh)
            || match self {
                Condition::Mode(_) | Condition::Switch(_) | Condition::Filled(_) => true,
                Condition::Empty(_) | Condition::Editing(_) | Condition::Fact(_) | Condition::Not(_) => false,
                Condition::All(all) => all.iter().all(|one| one.revealable(fresh)),
                Condition::Any(any) => any.iter().any(|one| one.revealable(fresh)),
            }
    }
}

/// The modes and the switches set so a condition holds ([`Condition::reveal`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reveal {
    /// The modes set, each to its choice.
    pub modes: Vec<ModeIs>,
    /// The switches set, each to its state.
    pub switches: Vec<SwitchIs>,
}
