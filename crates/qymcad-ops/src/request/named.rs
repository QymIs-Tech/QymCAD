//! The names a request gives the values it writes: what the person typed in the name row of a field of a tool,
//! carried inside the request so the operation gives them in its own edit ([`OpRequest::Named`]).
//!
//! A name of a value that exists is given by its key. A name of a value the request makes is given by its field and
//! its place among the records made that hold such a number, and is found once they are made: the key of a node's
//! number does not exist before the node does, and finding "the node made" by comparing lists of ids before and after
//! is the fault this shape removes. The place tells apart two records of one step holding the same number (both
//! connectors a new joint makes hold offsets), as [`crate::MadeValue::among`] does for a number set.

use qymcad_doc::{
    CompPatternField, ConnectorField, DatumNumber, FeatureField, InputSlot, JointSlot, SketchItemKind, SlotRole,
    ValueKey,
};
use qymcad_value::Ident;

use crate::{MadeIndex, OpRequest, PlacementField, SketchSize};

/// A request with names given to the values it writes.
#[derive(Clone, Debug, PartialEq)]
pub struct NamedRequest {
    /// The request.
    pub request: Box<OpRequest>,
    /// The names, each with the value it goes to, in the order the fields stand.
    pub names: Vec<ValueName>,
    /// The names taken away from the values the request writes: the name row of a reopened field emptied.
    pub taken: Vec<NameTaken>,
}

/// One name taken away from a value with the request.
#[derive(Clone, Debug, PartialEq)]
pub struct NameTaken {
    /// The input of the request the name stood at: a refusal is placed there, so the field turns red.
    pub at: InputSlot,
    /// The name.
    pub name: Ident,
}

/// One name given with a value.
#[derive(Clone, Debug, PartialEq)]
pub struct ValueName {
    /// The input of the request the name was typed at: a refusal of the name is placed there, so the field it was
    /// typed in turns red.
    pub at: InputSlot,
    /// The value named.
    pub value: NamedValue,
    /// The name.
    pub name: Ident,
}

/// The value a name goes to.
#[derive(Clone, Debug, PartialEq)]
pub enum NamedValue {
    /// A value that exists: a number of the record the request changes.
    Stored(ValueKey),
    /// A number of a record the request makes, by its field and its place among the records made that hold such a
    /// number: found among the records made, after they are made.
    Made(MadeNumber),
    /// Every number `field` of the records the request makes, as one value laid them (one radius for a set of
    /// corners): the first takes the name, every other reads it as its formula, in the same step.
    Laid(ValueField),
}

/// A number of a record a request makes: which number, and which of the records made holding such a number, in the
/// order the request made them (the first end of a new joint before the second).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MadeNumber {
    /// Which number of the record.
    pub field: ValueField,
    /// Which of the records made that hold such a number.
    pub among: MadeIndex,
}

impl MadeNumber {
    /// The number `field` of the first record made that holds one: the only one, for most requests.
    #[must_use]
    pub fn first(field: ValueField) -> MadeNumber {
        MadeNumber { field, among: MadeIndex::FIRST }
    }
}

/// Which number of a record, without the record: what a field of a tool writes, so the key of the number is found
/// once the record is known ([`crate::value_key_of`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ValueField {
    /// A number of a timeline node.
    Feature(FeatureField),
    /// A number of a datum: of the datum's node, or of the datum record itself.
    Datum(DatumNumber),
    /// The value of a sketch dimension.
    Dimension,
    /// A number of a sketch item of this kind.
    SketchItem(SketchItemKind),
    /// A size a sketch request keeps as a dimension of what it made: the width of a rectangle, the radius of a
    /// rounding.
    SketchSize(SketchSize),
    /// A drive or a limit of a joint.
    Joint(JointNumber),
    /// A placement number of a mate connector.
    Connector(ConnectorField),
    /// The ratio of a relation between joints.
    Relation,
    /// A number of a pattern of components.
    CompPattern(CompPatternField),
    /// A number of a step of a component's placement: no record holds it, so it has no key ([`crate::value_key_of`]
    /// answers none), and a name typed on it is refused.
    Placement(PlacementField),
    /// The value of a global parameter.
    Param,
}

/// Which drive or limit of a joint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct JointNumber {
    /// Which of its slots.
    pub slot: JointSlot,
    /// Drive or limit.
    pub role: SlotRole,
}
