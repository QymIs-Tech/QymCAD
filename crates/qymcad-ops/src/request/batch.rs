//! Several requests as one change ([`Batch`]): the door of every compound edit a tool or a panel makes at once (a
//! projection and the dimension that reads it, several constraints, a joint changed with its drives and limits, a new
//! joint and its values).
//!
//! A step names records that exist before the batch, or, for a number of a record an earlier step makes, the field of
//! that number ([`MadeValue`]): the key of a number of a record made does not exist before the record, and finding the
//! record by comparing lists of ids before and after is the fault this shape removes, as [`crate::NamedRequest`] does
//! for names. A request that stands on records made with it (a joint or a width mate on connectors made for it) names
//! them by [`crate::ConnectorPick::New`] in the request itself.

use qymcad_doc::{BodyRef, BodySlot, InputSlot, ValueInput};

use crate::{AddConstraint, AddDimension, NewFeature, OpRequest, ValueField};

/// Several requests written in order inside one edit: one undo step named by all its requests, checked as one (each
/// step against the document the steps before it leave), refused as a whole when one step is refused.
#[derive(Clone, Debug, PartialEq)]
pub struct Batch {
    /// The steps, in the order they are written.
    pub steps: Vec<BatchStep>,
}

/// One step of a batch.
#[derive(Clone, Debug, PartialEq)]
pub struct BatchStep {
    /// The input of the tool the step was made for: a refusal of the step as a whole is placed there, so the field or
    /// the pick it came from turns red. `None` leaves a refusal where the step's own check places it.
    pub at: Option<InputSlot>,
    /// What the step does.
    pub does: StepDoes,
}

/// What a step of a batch does.
#[derive(Clone, Debug, PartialEq)]
pub enum StepDoes {
    /// A request, run by its own check and write.
    Request(OpRequest),
    /// A number of a record an earlier step made, set.
    MadeValue(MadeValue),
    /// A constraint or a dimension laid on points and curves earlier steps made (a reference point made for a
    /// dimension, a body edge taken in as construction for a point drawn on it).
    OnMade(OnMade),
    /// A node working on a body an earlier step makes (a mesh split by a plane and one side of it recognised).
    OnMadeBody(Box<OnMadeBody>),
}

/// A node made on a body an earlier step of the batch makes. The body has no name before the batch runs, so the node is
/// written as it would stand on a body there already - the one the earlier step works on reads best - and the step puts
/// the body made in its place before the node is checked and written as it would be alone.
///
/// The body made is not built when the batch is checked: a node judged by its records alone is judged whole, and one
/// whose check tries the geometry is judged by its rebuild.
#[derive(Clone, Debug, PartialEq)]
pub struct OnMadeBody {
    /// The node.
    pub create: NewFeature,
    /// The body the node names in place of the one made.
    pub instead_of: BodyRef,
    /// The step that makes the node of the body, by its place in the batch.
    pub step: StepIndex,
    /// Which of the bodies of that node.
    pub slot: BodySlot,
}

/// A constraint or a dimension standing on records earlier steps of the batch made: the request names any point of
/// its sketch at each place a made point takes (the origin of the sketch reads best), and the step puts the made
/// point there, and the curve a made curve is at each place a made curve takes, before the request is checked and
/// written as it would be alone.
#[derive(Clone, Debug, PartialEq)]
pub struct OnMade {
    /// What is laid.
    pub tie: MadeTie,
    /// The points made earlier, each at its place among the points the constraint ties.
    pub points: Vec<MadePoint>,
    /// The curves made earlier, each at its place among the curves the constraint refers to whole.
    pub curves: Vec<MadeCurve>,
}

/// What a step on made records lays.
#[derive(Clone, Debug, PartialEq)]
pub enum MadeTie {
    /// A constraint.
    Constrain(AddConstraint),
    /// A dimension.
    Dimension(AddDimension),
}

/// A point an earlier step made, put at a place of the constraint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MadePoint {
    /// The place among the points the constraint ties, in the order [`qymcad_doc::ConstraintKind::each_point`] hands
    /// them.
    pub place: TiePlace,
    /// The point: among the points the step made, in the order it made them.
    pub made: MadeRecord,
}

/// A curve an earlier step made, put at a place of the constraint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MadeCurve {
    /// The place among the curves the constraint refers to whole, in the order
    /// [`qymcad_doc::ConstraintKind::each_curve_mut`] hands them.
    pub place: TiePlace,
    /// The curve: among the curves the step made, in the order it made them.
    pub made: MadeRecord,
}

/// A place among the points or the curves of a constraint, from 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TiePlace {
    /// The place.
    pub index: usize,
}

/// A record of one kind an earlier step of the batch made: the step, and the record's place among the records of that
/// kind it made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MadeRecord {
    /// The earlier step, by its place in the batch.
    pub step: StepIndex,
    /// The place among the records of the kind the step made.
    pub among: MadeIndex,
}

/// A number of a record an earlier step of the batch made, set: the record is found among the records that step made,
/// and its key by the field ([`crate::value_key_of`]). A step makes several records holding such a number (both
/// connectors of a new joint hold offsets), so which of them is said by its place among them, in the order the step
/// made them: the first end of a joint before the second.
#[derive(Clone, Debug, PartialEq)]
pub struct MadeValue {
    /// The earlier step, by its place in the batch, from 0.
    pub step: StepIndex,
    /// Which of the records the step made that hold such a number.
    pub among: MadeIndex,
    /// Which number of the record.
    pub field: ValueField,
    /// What was typed.
    pub input: ValueInput,
}

/// The place of a step in a batch, from 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct StepIndex {
    /// The place.
    pub index: usize,
}

/// The place of a record among the records a step of a batch made that hold one kind of number, from 0, in the order
/// the step made them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MadeIndex {
    /// The place.
    pub index: usize,
}

impl MadeIndex {
    /// The first record made that holds the number: the only one, for most steps.
    pub const FIRST: MadeIndex = MadeIndex { index: 0 };
}
