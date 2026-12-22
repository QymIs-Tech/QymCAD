//! The documents a contract is checked on besides its own, and the runs of clicks made there: what is set on each
//! document (mode, switch, single values, the fields swept) and what follows. The one job owned here: the records of
//! the cases of a contract that are not its own fixture.

use qymcad_phrase::PluginId;

use super::{Aim, ModeOutcome, Outcome, RefusalKind};
use crate::{FieldKey, FixtureCode, ItemField, ModeIs, SlotKey, SwitchIs};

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
    /// What else is set on the document: a switch, numbers of single values, the fields swept there.
    pub setup: FixtureSetup,
}

/// WHAT IS SET ON ANOTHER DOCUMENT besides its mode and clicks: the switch set after the mode, the numbers typed into
/// single values after the clicks, and the fields whose sweep is typed on this document - a field that acts only
/// where the document has what it acts on (the setback of a corner of three edges, the share of a point on an edge
/// whose ends differ).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FixtureSetup {
    /// The switch set after the clicks: a switch folded in the box stands once a slot holds a pick.
    pub switch: Option<SwitchIs>,
    /// The numbers typed into single values after the clicks.
    pub items: Vec<ItemNumber>,
    /// The fields whose sweep is typed on this document.
    pub sweeps: Vec<FieldKey>,
}

/// A number typed into one value of a slot.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemNumber {
    /// The field and the place of the value in its slot.
    pub at: ItemField,
    /// The number.
    pub value: f64,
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
    /// The choice set after the take, before the clicks: a button or slot a mode offers is reached so. One the tool
    /// shows only once something is picked is set after the first click.
    pub mode: Option<ModeIs>,
    /// The switch set after the mode, before the clicks left: a rule a switch changes is reached so.
    pub switch: Option<SwitchIs>,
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
