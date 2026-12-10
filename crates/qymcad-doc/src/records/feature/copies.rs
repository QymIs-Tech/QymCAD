//! The operations that copy, place or combine whole bodies: mirror, linear and circular arrays, the boolean of two
//! bodies, a rigid move, a piece made a part, and the bodies a part takes from another part (mirrored part, instance).

use super::{
    AxisOnBody, AxisRec, BodyRef, ComponentRec, Deserialize, FeaturePlane, Id, Node, Serialize, TopoRef, Unit3, Value,
    XyzValues,
};
use qymcad_math::Placement;

/// A body reflected in a plane, or - with features named - what those features did to it reflected onto it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MirrorFeature {
    /// The body: reflected whole while [`Self::features`] is empty, else the body the images of the features are laid
    /// on.
    pub source: BodyRef,
    /// The features reflected - what each added to its body and took away from it - in place of the whole body; the
    /// body then keeps itself whatever [`Self::keeps`] says.
    #[serde(default)]
    pub features: Vec<Id<Node>>,
    /// The plane, read at every rebuild.
    pub plane: FeaturePlane,
    /// What the node keeps.
    pub keeps: MirrorKeeps,
}

/// What a mirror keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MirrorKeeps {
    /// The image alone.
    Image,
    /// The image united with the body it reflects.
    Both,
    /// The image a new body beside the body it reflects, which stands on as a body of its own.
    Apart,
}

/// Copies of a body along up to three directions, united into one body or each a body of its own: a row, a grid or a
/// 3D grid.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinearArrayFeature {
    /// The body: copied whole while [`Self::features`] is empty, else the body the copies of the features are laid on.
    pub source: BodyRef,
    /// What the copies of a whole body make; copies of features are laid on the body whatever it says. A file written
    /// before it was kept unites them.
    #[serde(default)]
    pub keeps: ArrayKeeps,
    /// The features repeated - what each added to its body and took away from it - in place of the whole body.
    #[serde(default)]
    pub features: Vec<Id<Node>>,
    /// The first direction ([`crate::ArrayDirection::First`]).
    pub first: ArrayRow,
    /// The second direction ([`crate::ArrayDirection::Second`]); a count of one leaves it unused.
    pub second: ArrayRow,
    /// The third direction ([`crate::ArrayDirection::Third`]); a count of one leaves it unused.
    pub third: ArrayRow,
}

/// WHAT THE COPIES OF A PATTERN OF A BODY MAKE.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ArrayKeeps {
    /// The body and its copies united into one body.
    #[default]
    United,
    /// Every copy a new body beside the body copied, which stands on as a body of its own.
    Apart,
}

/// One direction of a linear array: how many copies and the step between neighbours.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArrayRow {
    /// The number of instances along it, the source counted (key [`crate::FeatureField::Count`]).
    pub count: Value,
    /// The step between neighbours.
    pub step: RowStep,
}

/// The step between neighbours of one direction of a linear array.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum RowStep {
    /// A vector along the axes of the part, so its direction and its length are the same three numbers (keys
    /// [`crate::FeatureField::Step`]).
    Vector(XyzValues),
    /// A length along an edge of the body copied, read at every rebuild, so the copies follow the edge when it turns.
    AlongEdge(EdgeStep),
}

/// A step of a linear array along an edge: the line of a straight edge, the axis of a circular one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EdgeStep {
    /// The body the edge lies on: the body the array copies, or another body of the same part.
    pub body: BodyRef,
    /// The edge, on [`EdgeStep::body`].
    pub edge: TopoRef,
    /// The step between neighbours along it (key [`crate::FeatureField::StepAlong`]); a negative one runs against the
    /// edge's direction.
    pub length: Value,
}

/// Copies of a body filling an angle about an axis, united into one body or each a body of its own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CircularArrayFeature {
    /// The body: copied whole while [`Self::features`] is empty, else the body the copies of the features are laid on.
    pub source: BodyRef,
    /// What the copies of a whole body make; copies of features are laid on the body whatever it says. A file written
    /// before it was kept unites them.
    #[serde(default)]
    pub keeps: ArrayKeeps,
    /// The features repeated - what each added to its body and took away from it - in place of the whole body.
    #[serde(default)]
    pub features: Vec<Id<Node>>,
    /// The number of instances, the source counted (key [`crate::FeatureField::Count`] of
    /// [`crate::ArrayDirection::First`]).
    pub count: Value,
    /// The angle the instances fill (key [`crate::FeatureField::Angle`]).
    pub angle: Value,
    /// The axis.
    pub axis: ArrayAxis,
}

/// What a circular array turns about. A file of an earlier build holding the Z of the part as `PartZ` reads it as
/// `Part(Z)` ([`ArrayAxisFile`]): one form of one axis.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "ArrayAxisFile")]
pub enum ArrayAxis {
    /// A datum axis, read at every rebuild.
    Datum(Id<AxisRec>),
    /// An edge, a round face or two vertices of the body the array copies or of another body of the same part,
    /// followed through every rebuild.
    Body(AxisOnBody),
    /// An axis of the part through its origin, X, Y or Z, as a pattern is turned about a world axis. Reported
    /// behaviour: a circular pattern of a part could not be turned about the X or the Y of the world.
    Part(crate::Axis3),
    /// A line of a sketch, laid by the plane of its sketch at every rebuild. Reported behaviour: a line of a sketch
    /// could not be the axis of a circular pattern of a part.
    Line(Id<crate::EntityRec>),
}

/// [`ArrayAxis`] as a file holds it: the Z of the part written `PartZ` by an earlier build besides `Part(Z)`.
#[derive(Deserialize)]
enum ArrayAxisFile {
    PartZ,
    Datum(Id<AxisRec>),
    Body(AxisOnBody),
    Part(crate::Axis3),
    Line(Id<crate::EntityRec>),
}

impl From<ArrayAxisFile> for ArrayAxis {
    fn from(read: ArrayAxisFile) -> ArrayAxis {
        match read {
            ArrayAxisFile::PartZ => ArrayAxis::Part(crate::Axis3::Z),
            ArrayAxisFile::Datum(axis) => ArrayAxis::Datum(axis),
            ArrayAxisFile::Body(on) => ArrayAxis::Body(on),
            ArrayAxisFile::Part(axis) => ArrayAxis::Part(axis),
            ArrayAxisFile::Line(line) => ArrayAxis::Line(line),
        }
    }
}

/// A boolean of two bodies (pieces of a split or a cut). Both inputs of the part are consumed; a tool of another part,
/// taken in context, stays in its part.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BodyBooleanFeature {
    /// The base.
    pub base: BodyRef,
    /// The tool.
    pub tool: BodyRef,
    /// The boolean.
    pub op: BodyOp,
    /// Where the tool is met: in the part, or held where a tool of another part stood when the boolean was made.
    #[serde(default, skip_serializing_if = "ToolMet::is_in_part")]
    pub met: ToolMet,
}

/// Where the tool of a boolean is met in the part the boolean builds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum ToolMet {
    /// Where it stands: a tool of the part itself.
    #[default]
    InPart,
    /// Carried by `carry` from the frame of its own part into this one: a tool of another part, held where that part
    /// stood when the boolean was made or last edited, so moving that part later leaves the boolean as it was made.
    Held {
        /// The carry from the tool's part into this one.
        carry: Placement,
    },
}

impl ToolMet {
    /// Whether the tool is met where it stands in the part.
    #[must_use]
    pub fn is_in_part(&self) -> bool {
        matches!(self, ToolMet::InPart)
    }
}

/// The boolean of two bodies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BodyOp {
    /// The base minus the tool.
    Cut,
    /// Both united.
    Union,
    /// What both have in common.
    Intersect,
}

/// A body moved and turned rigidly, as a modifier in its chain: the exact body moves, not its mesh. Every gizmo step
/// and every number typed at the gizmo accumulates into the one move node of that body.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MoveFeature {
    /// The body.
    pub source: BodyRef,
    /// The move. The rebuild makes the [`qymcad_math::Placement`] from these numbers.
    pub by: MoveBy,
    /// What stands after it: the body moved, or the body where it was and a copy of it moved; a file written before
    /// it was kept moves the body.
    #[serde(default)]
    pub keeps: MoveKeeps,
}

/// WHAT A MOVE OF A BODY LEAVES: the body moved, or the body where it was and a copy of it moved - the copy a body of
/// the part of its own, its faces named apart from the original's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MoveKeeps {
    /// The body moved.
    #[default]
    Moved,
    /// The body where it was, and a copy of it moved.
    Both,
}

/// The six numbers of a rigid move. The placement is the turns about the part's X, then Y, then Z axes, all through
/// the part's origin, followed by the shift.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MoveBy {
    /// The shift along X, Y and Z (keys [`crate::FeatureField::Move`]).
    pub shift: XyzValues,
    /// The turns about X, Y and Z (keys [`crate::FeatureField::Turn`]).
    pub turn: XyzValues,
}

/// A piece of a cut or a split of another part, made a part of its own by hand, in the same place. It reads the body
/// of the part it came from - the named exception to the isolation of parts - so an edit of the cut rebuilds both.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PieceFeature {
    /// The piece.
    pub source: BodyRef,
}

/// The body of a part reflected from the active body of another part, through a plane through the source's local
/// origin. The shape follows the source; the placement of a part mirrored alone is its own, set once when it is made,
/// and that of a member of the mirror of a sub-assembly is laid by the mirror at the reflection of its source.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MirrorPartFeature {
    /// The part reflected.
    pub source: Id<ComponentRec>,
    /// The normal of the plane, in the source's local frame.
    pub normal: Unit3,
    /// The sub-assembly this part was mirrored as a member of, when the mirror was of a sub-assembly: every node of
    /// one image with the same sub-assembly is one mirror, reopened and changed together. `None` for a part mirrored
    /// alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<Id<ComponentRec>>,
    /// The plane of the mirror of the sub-assembly [`MirrorPartFeature::of`], in the frame of the assembly the image
    /// stands in, where it was picked: what the image and a part added to the source later are reflected through,
    /// wherever the source is moved. `None` for a part mirrored alone; a member that keeps none is read from where the
    /// source and the image stand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plane: Option<qymcad_math::Plane>,
}

/// The body of a part repeated one to one from the active body of another part: a clone. The shape follows the source;
/// the placement is the part's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct InstanceFeature {
    /// The part repeated.
    pub source: Id<ComponentRec>,
}
