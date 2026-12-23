//! The state of a tool in hand: what its modes and switches are set to, what its slots hold, what its fields hold as
//! typed, what it edits, and its own record. The one job owned here: hold every fact of a tool in hand in one value
//! the host owns, so no tool keeps a second copy and a replayed list of events gives the same state.
//!
//! A pick is held as a reference or a point, never as a change of the document: an axis taken from an edge, a point
//! at the middle of a line, a quadrant of a circle are described here and made by the operation at Apply.

mod field;
mod fill;
mod items;
mod sets;

pub use field::{FieldEntry, FieldInput, FieldOrigin, NameEntry};
pub use fill::{SetDescription, SlotFill};
pub use sets::SlotSets;
use std::collections::{BTreeMap, BTreeSet, HashSet};

use qymcad_doc::{
    AnyId, BodyRef, CompPatternRec, ConnectorRec, DocView, Id, ItemRef, JointRec, MateRec, Node, ParamRec, RelationRec,
    SketchRec, ValueInput,
};
use qymcad_math::{Frame3, Point2, Point3};
use qymcad_pick::{AxisRef, PlaneRef, SketchHit};
use qymcad_select::Picked;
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
    /// ([`crate::BoxLayout`]); a section not here stands as its spec opens it. A state handed back by a plugin holds
    /// none.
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

/// Which value of a slot is asked of [`ToolState::set_at`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueAt {
    /// The value at this place, from 0.
    Place(usize),
    /// The last value.
    Last,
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

    /// The choice of a mode group as a request carries it.
    #[must_use]
    pub fn chosen(&self, mode: &ModeKey) -> Option<ModeIs> {
        self.choice(mode).map(|choice| ModeIs { group: mode.clone(), choice: choice.clone() })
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

    /// The set of the value `at` of the slot `slot`, as [`SlotSets`] numbers it: the current set where the slot holds
    /// no such value (an empty slot is filling its current set), 0 where the slot has no sets.
    #[must_use]
    pub fn set_at(&self, slot: &SlotKey, at: ValueAt) -> u32 {
        let values = self.values(slot);
        let value = match at {
            ValueAt::Place(at) => values.get(at),
            ValueAt::Last => values.last(),
        };
        match value {
            Some(value) => self.sets.get(slot).map_or(0, |sets| sets.set_of(value)),
            None => self.current_set(slot),
        }
    }

    /// The set of the slot `slot` being filled, as [`SlotSets`] numbers it; 0 where the slot has no sets.
    #[must_use]
    pub fn current_set(&self, slot: &SlotKey) -> u32 {
        self.sets.get(slot).map_or(0, SlotSets::current)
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
    /// each once, in the order of the slots, then every sketch the record reopened names - a contour or a line of it
    /// lost since and left out of the slots is picked again where its sketch is drawn. The view shows them while the
    /// tool is in hand, whatever hides them otherwise (a sketch an operation was made of, reopened with that
    /// operation).
    #[must_use]
    pub fn sketches_held(&self, doc: DocView<'_>) -> Vec<Id<SketchRec>> {
        let mut held = Vec::new();
        let mut keep = |sketch: Id<SketchRec>| {
            if !held.contains(&sketch) {
                held.push(sketch);
            }
        };
        for value in self.slots.values().flat_map(SlotFill::values) {
            let inside = || match value {
                SlotValue::Item(Picked { item: ItemRef::Record(record), sub: _ }) => doc.sketch_of(*record),
                SlotValue::Item(_)
                | SlotValue::Plane(_)
                | SlotValue::Axis(_)
                | SlotValue::Space(_)
                | SlotValue::Sheet(_) => None,
            };
            if let Some(sketch) = value.sketch().or_else(inside) {
                keep(sketch);
            }
        }
        let mut refs = qymcad_doc::RefSet::new();
        match self.editing {
            Editing::Node(node) => {
                if let Some(record) = doc.node(node) {
                    qymcad_doc::Record::refs(record, &mut refs);
                }
            }
            Editing::CompPattern(pattern) => {
                if let Some(record) = doc.comp_pattern(pattern) {
                    qymcad_doc::Record::refs(record, &mut refs);
                }
            }
            Editing::New
            | Editing::Joint(_)
            | Editing::Relation(_)
            | Editing::SketchItem(_)
            | Editing::Connector(_)
            | Editing::Param(_)
            | Editing::Mate(_)
            | Editing::AddOn(_) => {}
        }
        for id in refs.ids() {
            let sketch = if let AnyId::Sketch(sketch) = id { Some(sketch) } else { doc.sketch_of(id) };
            if let Some(sketch) = sketch {
                keep(sketch);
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
        // every curve of a drawing of 3236 is held by the tool moving it, asked by every button of the bars each frame
        let mut seen = HashSet::new();
        for value in self.slots.keys().filter(|key| shown(key)).flat_map(|key| self.values(key)) {
            if let Some(Picked { item: ItemRef::Record(record), sub: _ }) = value.stands_on()
                && seen.insert(record)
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
    /// derived default replaces ([`crate::usual::put_derived_defaults`]), so a value it holds is not one the person
    /// gave.
    #[must_use]
    pub fn untouched(&self, field: &FieldKey) -> bool {
        self.entry(field).is_none_or(|entry| entry.origin.is_default())
    }

    /// The value the field is set to past its default - typed, dragged, read back from the record reopened or kept
    /// from the tool's last use; `None` for a field that holds a default only ([`ToolState::untouched`]). Whether the
    /// person gave it is [`FieldOrigin::given_by_person`].
    #[must_use]
    pub fn past_default(&self, field: &FieldKey) -> Option<&ValueInput> {
        if self.untouched(field) { None } else { self.input(field) }
    }

    /// Whether the person typed or dragged a value into any field in this take: a change that waits for Enter, which a
    /// click elsewhere must not throw away. A value read from a record reopened or kept from the last use is no such
    /// change.
    #[must_use]
    pub fn has_input(&self) -> bool {
        self.fields.values().any(|entry| entry.origin.given_by_person())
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
    /// THE BODY OF AN ELEMENT the value names: of a face, an edge or a vertex picked, or of the element a place in space
    /// was taken on; `None` for a thing picked whole, a plane, an axis and a place on the sheet.
    #[must_use]
    pub fn element_body(&self) -> Option<BodyRef> {
        match self {
            SlotValue::Item(Picked { item: _, sub: Some(sub) }) => sub.body(),
            SlotValue::Space(point) => point.on.and_then(|on| on.sub).and_then(|sub| sub.body()),
            SlotValue::Item(Picked { item: _, sub: None })
            | SlotValue::Plane(_)
            | SlotValue::Axis(_)
            | SlotValue::Sheet(_) => None,
        }
    }

    /// THE BODY THE VALUE NAMES: a body picked whole, or the body of a face, an edge or a vertex picked.
    #[must_use]
    pub fn body(&self) -> Option<BodyRef> {
        match self {
            SlotValue::Item(Picked { item: ItemRef::Body(body), sub: _ }) => Some(*body),
            SlotValue::Item(_)
            | SlotValue::Plane(_)
            | SlotValue::Axis(_)
            | SlotValue::Sheet(_)
            | SlotValue::Space(_) => self.element_body(),
        }
    }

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

    /// THE DATUM AXIS THE VALUE NAMES, however it was taken: the axis clicked in the view, or its row picked in the tree
    /// (an item of the record). Reported behaviour: a datum axis picked from the tree for a circular pattern was read as
    /// the world's Z.
    #[must_use]
    pub fn datum_axis(&self) -> Option<Id<qymcad_doc::AxisRec>> {
        match self {
            SlotValue::Axis(AxisRef::Datum(axis))
            | SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Axis(axis)), sub: _ }) => Some(*axis),
            SlotValue::Item(_)
            | SlotValue::Axis(AxisRef::Edge(_) | AxisRef::FaceAxis(_))
            | SlotValue::Plane(_)
            | SlotValue::Space(_)
            | SlotValue::Sheet(_) => None,
        }
    }

    /// THE CURVE OF A SKETCH THE VALUE NAMES, however it was taken: clicked in the view (with the place on it the click
    /// stood at), or selected before as the curve's record - the line an axis is read off.
    #[must_use]
    pub fn sketch_curve(&self) -> Option<Id<qymcad_doc::EntityRec>> {
        match self {
            SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Entity(curve)), sub: _ })
            | SlotValue::Sheet(SheetPoint { sketch: _, at: _, on: Some(SketchHit::Curve { curve, at: _ }) }) => {
                Some(*curve)
            }
            SlotValue::Item(_)
            | SlotValue::Axis(_)
            | SlotValue::Plane(_)
            | SlotValue::Space(_)
            | SlotValue::Sheet(_) => None,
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
    /// A record of the section of an add-on, by the item it is named by (a setup of a machining).
    AddOn(qymcad_doc::LaidRef),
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
            | Editing::Mate(_)
            | Editing::AddOn(_) => EditingKind::Existing,
        }
    }

    /// The record of the document edited; `None` for a tool that makes something new, or edits a record of an add-on's
    /// section.
    #[must_use]
    pub fn record(&self) -> Option<AnyId> {
        match *self {
            Editing::New | Editing::AddOn(_) => None,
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
    /// A record of the section of an add-on, by the item it is named by: a row of its panel double clicked.
    AddOn(qymcad_doc::LaidRef),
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
            ReopenTarget::AddOn(item) => Editing::AddOn(item),
        }
    }

    /// Where a refusal of the reopen is said: at the record of the document, or over the whole for a record of an
    /// add-on's section, which no panel of the document shows.
    #[must_use]
    pub fn place(&self) -> qymcad_doc::RefusalPlace {
        self.record().map_or(qymcad_doc::RefusalPlace::Whole, qymcad_doc::RefusalPlace::Record)
    }

    /// THE REFUSAL THAT THE RECORD REOPENED IS GONE, said where [`ReopenTarget::place`] says.
    #[must_use]
    pub fn gone(&self) -> qymcad_doc::Refusal {
        match self.record() {
            Some(record) => qymcad_doc::Refusal::gone(record),
            None => qymcad_doc::Refusal::gone_whole(),
        }
    }

    /// The record of the document reopened; `None` for a record of an add-on's section.
    #[must_use]
    pub fn record(&self) -> Option<AnyId> {
        Some(match *self {
            ReopenTarget::Node(node) => AnyId::Node(node),
            ReopenTarget::Joint(joint) => AnyId::Joint(joint),
            ReopenTarget::Relation(relation) => AnyId::Relation(relation),
            ReopenTarget::SketchItem(item) => item,
            ReopenTarget::CompPattern(pattern) => AnyId::CompPattern(pattern),
            ReopenTarget::Connector(connector) => AnyId::Connector(connector),
            ReopenTarget::Mate(mate) => AnyId::Mate(mate),
            ReopenTarget::AddOn(_) => return None,
        })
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

/// The text of one field of words ([`crate::FieldValue::Words`]), as a request carries it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordsSet {
    /// The field.
    pub field: FieldKey,
    /// Its text, as typed.
    pub text: String,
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
            Shown::ByCommand => false,
        }
    }

    /// Shown as this says and only while `more` holds too; a part the command sets stays the command's.
    #[must_use]
    pub fn and(self, more: Condition) -> Shown {
        match self {
            Shown::Always => Shown::When(more),
            Shown::When(condition) => Shown::When(Condition::All(vec![condition, more])),
            Shown::ByCommand => Shown::ByCommand,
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
