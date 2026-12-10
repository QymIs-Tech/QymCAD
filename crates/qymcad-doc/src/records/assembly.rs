//! The records of an assembly: components (parts and assemblies), mate connectors, joints, mates that are not a pair
//! of connectors (group, width, tangency), relations between joint slots, patterns of components, and references
//! into another component's geometry.
//!
//! Authored data only. Where the solver puts a component, the readings of a joint's slots, the side a joint settled
//! on before the person chose one, which joints conflict or are violated: all derived by the rebuild from these
//! records and never stored here, so an undo step, the dirty key and a saved file cover what the person made and
//! nothing the solver measured.

mod context;
pub use context::*;
use serde::{Deserialize, Serialize};

use qymcad_math::{Placement, Point3, Unit3};

use crate::records::{AxisOnBody, AxisRec, BasePlane, BodyRef, TopoRef, XyzValues};
use crate::{Axis3, Id, JointSlot, Name, Value};

/// The stored form of a [`Placement`]: the twelve numbers of [`qymcad_math::PlacementRows`], read back through
/// [`Placement::from_rows`], which repairs a rotation that drifted by rounding or by hand.
mod rows {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use qymcad_math::{Placement, PlacementRows};

    pub(super) fn serialize<S: Serializer>(placement: &Placement, s: S) -> Result<S::Ok, S::Error> {
        placement.rows().serialize(s)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Placement, D::Error> {
        PlacementRows::deserialize(d).map(Placement::from_rows)
    }
}

/// A part or an assembly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ComponentKind {
    /// Holds its bodies - each of one solid or of several standing apart, the pieces of a split bodies of their own -
    /// its nodes, sketches and datums.
    Part,
    /// Holds components (parts and assemblies), datums and skeleton sketches; no body of its own.
    Assembly,
}

/// Whether a component is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Visibility {
    /// Drawn.
    Shown,
    /// Hidden from the tree's eye button.
    Hidden,
}

/// Whether a component is fixed in its assembly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Grounding {
    /// Fixed: joints never move it, and placements are propagated from it.
    Grounded,
    /// Moved by its joints.
    Free,
}

/// A component: a container of the build tree. The nodes, sketches and datums whose parent is a component belong to
/// it; components nest through [`ComponentRec::parent`]. The root of the document is the one component without a
/// parent, and it is an assembly.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComponentRec {
    /// The id.
    pub id: Id<ComponentRec>,
    /// The name shown in the tree.
    pub name: Name,
    /// Part or assembly.
    pub kind: ComponentKind,
    /// The assembly it stands in; `None` only for the root.
    pub parent: Option<Id<ComponentRec>>,
    /// Its place among the components of its parent, from 0: the tree lists siblings by it, so a reorder of the
    /// tree is a change of these numbers and nothing else. Two siblings with one number stand in id order; a file
    /// written before the place was kept reads 0 for every component, which is id order.
    #[serde(default)]
    pub order: u32,
    /// Where the person put it in its parent: by hand, by an import, or as a pattern laid it. Joints move it from
    /// here; where the solver put it is derived and never written back.
    #[serde(with = "rows")]
    pub placement: Placement,
    /// Whether it is drawn.
    pub visibility: Visibility,
    /// Whether it is fixed.
    pub grounding: Grounding,
    /// The components around it hidden while it is worked in with "In context" on, and the components of any other
    /// assembly brought into its context: a part's own choice of the neighbours it shows, saved with it; empty, every
    /// neighbour of its assembly shows and nothing else.
    #[serde(default, skip_serializing_if = "HiddenInContext::is_empty")]
    pub context_hidden: HiddenInContext,
}

/// Which end of an edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AnchorEnd {
    /// The end the edge starts at, as it runs.
    Start,
    /// The end it finishes at.
    Finish,
}

/// What a connector frame stands on, in the local space of its component. Geometry is held by topological name, so
/// the anchor follows its face or edge through rebuilds above it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ConnectorAnchor {
    /// The origin of the component: local zero, its axes.
    Origin,
    /// A base plane of the component.
    BasePlane(BasePlane),
    /// The centre of a face, its normal as the main axis.
    FaceCentre {
        /// The body of the component the face lies on.
        body: BodyRef,
        /// The face.
        face: TopoRef,
    },
    /// The middle of an edge, its tangent as the main axis.
    EdgeMiddle {
        /// The body of the component the edge lies on.
        body: BodyRef,
        /// The edge.
        edge: TopoRef,
    },
    /// An end of an edge: a point anchor.
    Vertex {
        /// The body of the component the edge lies on.
        body: BodyRef,
        /// The edge.
        edge: TopoRef,
        /// Which end.
        end: AnchorEnd,
    },
}

/// What an anchor gives a frame: a plane (a point and a normal), an axis (a point and a direction) or a point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AnchorShape {
    /// A face, a base plane or the origin.
    Plane,
    /// An edge.
    Axis,
    /// A vertex.
    Point,
}

impl ConnectorAnchor {
    /// What the anchor gives a frame. Parallel and angle mates need a direction: a plane or an axis.
    #[must_use]
    pub fn shape(&self) -> AnchorShape {
        match self {
            ConnectorAnchor::Origin | ConnectorAnchor::BasePlane(_) | ConnectorAnchor::FaceCentre { .. } => {
                AnchorShape::Plane
            }
            ConnectorAnchor::EdgeMiddle { .. } => AnchorShape::Axis,
            ConnectorAnchor::Vertex { .. } => AnchorShape::Point,
        }
    }
}

/// Where on the picked geometry the frame stands.
///
/// The middle is not a universal answer: for a hinge built on two holes of different lengths the middles are tens of
/// millimetres apart and the body honestly moves by the difference. A cylinder therefore offers its middle and both
/// ends, chosen by the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AttachPoint {
    /// The face centre, the edge middle, the middle of a cylinder's length.
    Middle,
    /// The end nearer the start of the axis.
    Start,
    /// The far end.
    End,
}

/// Whether a connector's normal is the anchor's or reversed (half a turn about the frame's X).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ConnectorFacing {
    /// As the anchor gives it.
    AsAnchor,
    /// Reversed.
    Reversed,
}

/// Why a connector exists, which decides whether it outlives its joints.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ConnectorLife {
    /// Made on its own: it stays when its joints go, since a later joint may stand on it.
    Standalone,
    /// Made for one joint or one mate: it goes with what it was made for, or the document fills with debris nobody
    /// made.
    OfJoint,
}

/// Where the secondary axis of a connector comes from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum SecondaryAxis {
    /// Derived from the anchor: the long side of a face, the neighbouring face of an edge.
    Derived,
    /// Along a second pick (an edge or a face), laid perpendicular to the main axis: the pick chooses a side, it does
    /// not replace the anchor. A square face has no long side, and the derived answer is arbitrary there.
    Along(ConnectorAnchor),
}

/// A mate connector: a named frame on a component, in its local space. A joint places one connector's frame against
/// another's. A connector is a record of its own, not a part of a joint: made in advance, used by several joints and
/// edited alone, so it has a name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConnectorRec {
    /// The id.
    pub id: Id<ConnectorRec>,
    /// The name shown in the tree.
    pub name: Name,
    /// Whether it outlives its joints.
    pub life: ConnectorLife,
    /// The component it stands on.
    pub owner: Id<ComponentRec>,
    /// What it stands on.
    pub anchor: ConnectorAnchor,
    /// Where on the anchor.
    pub point: AttachPoint,
    /// Whether its normal is reversed.
    pub facing: ConnectorFacing,
    /// The shift of the origin along the connector's own axes, in mm (keys [`crate::ConnectorField::Offset`]). Its own
    /// axes, not the world's: otherwise one number would mean different things on different bodies. A single shift
    /// along the main axis left no way to move the frame sideways, and an anchor almost never lies exactly where the
    /// joint should.
    pub offset: XyzValues,
    /// The turn of the secondary axis about the main one, in degrees (key [`crate::ConnectorField::Turn`]). Any angle,
    /// not quarter turns: a slot at 30 deg to the body's axis cannot be put in quarters. A "+90 deg" button adds to it.
    pub turn: Value,
    /// Where the secondary axis comes from.
    pub secondary: SecondaryAxis,
}

/// The kinds of joint: which motion a pair of connector frames keeps, in connector space (R a turn, T a travel).
/// Mirrors the solver's one table of kinds (`qymcad_solver::assembly::JointKind`); the freedom and the slot meaning of
/// each kind are read there, never written again here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum JointKind {
    /// Fastened: no freedom, the frames coincide. Its first slot (a turn about the joint axis) and second slot (a gap
    /// along the normal; 0 is flush) still take driven values: they are parameters of the joint, not freedoms.
    Rigid,
    /// 1R about the connector Z axis.
    Revolute,
    /// 1T along the connector Z axis.
    Slider,
    /// 1R and 1T, about and along Z: coaxial alignment.
    Cylindrical,
    /// 2T in XY and 1R about Z: two faces on each other.
    Planar,
    /// 3R about a point.
    Ball,
    /// 1R about Z and 1T along X.
    PinSlot,
    /// Holds the direction only: 3T and 1R about Z. A condition, not a fit: shelves parallel to a base. Not a planar
    /// joint: a planar joint also holds the distance along the normal, which parallelism never promises.
    Parallel,
}

/// What a joint holds one of its slots at, and between what.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SlotRec {
    /// The value the slot is held at (key [`crate::SlotRole::Drive`]); `None` leaves it free, so the body stays where
    /// it was put. A joint never invents a value until one is given. The reading of a free slot is derived: using one
    /// field for both made the measured value a requirement on the next solve, and a body slid along a cylindrical
    /// joint sprang back.
    pub drive: Option<Value>,
    /// The bounds of the slot.
    pub limits: SlotLimits,
}

impl SlotRec {
    /// A slot holding nothing: free and unbounded, what a new joint's slots and a slot its kind no longer has hold.
    #[must_use]
    pub fn free() -> SlotRec {
        SlotRec { drive: None, limits: SlotLimits { min: None, max: None } }
    }
}

/// The bounds of a joint slot; `None` is unbounded. A plain number typed for the drive outside them is refused; a drive
/// a formula works out past them, or a handle drags past them, is held at the bound passed, in the solve and while
/// dragged; a reading is a fact and is never clamped.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SlotLimits {
    /// The least value (key [`crate::SlotRole::LimitMin`]).
    pub min: Option<Value>,
    /// The greatest value (key [`crate::SlotRole::LimitMax`]).
    pub max: Option<Value>,
}

/// The three slots of a joint. One meaning, three places: what each slot moves (a turn or a travel, about or along
/// which axis) is the solver's slot table for the joint's kind. In connector order: the first is the angle about Z,
/// the second the offset, the third the second offset.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct JointSlots {
    /// The first slot.
    pub first: SlotRec,
    /// The second slot.
    pub second: SlotRec,
    /// The third slot.
    pub third: SlotRec,
}

impl JointSlots {
    /// The slot named by `slot`.
    #[must_use]
    pub fn get(&self, slot: JointSlot) -> &SlotRec {
        match slot {
            JointSlot::First => &self.first,
            JointSlot::Second => &self.second,
            JointSlot::Third => &self.third,
        }
    }

    /// The slot named by `slot`, to change.
    pub fn get_mut(&mut self, slot: JointSlot) -> &mut SlotRec {
        match slot {
            JointSlot::First => &mut self.first,
            JointSlot::Second => &mut self.second,
            JointSlot::Third => &mut self.third,
        }
    }
}

/// Whether the first connector is turned to face the second.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SideFacing {
    /// Coplanar with the smallest turn, so the body is not flipped.
    Kept,
    /// The opposite side: turned half a turn to bring the faces face to face.
    Turned,
}

/// Whether the first connector's secondary axis is reversed (half a turn about the main one).
///
/// Aligning two frames is ambiguous in two ways, giving four equally valid placements: the main axis may point either
/// way, and independently so may the secondary. With the side kept as one switch, the second half was left to
/// geometry: for a slider on a flat face the main axis is the travel (the same on neighbouring faces) while the
/// secondary is the face normal, which points the other way on the opposite face, so replacing a face turned the body
/// half a turn about its travel. The sign of a derived secondary axis is arbitrary in any case (a principal direction
/// is a line, not an arrow), so the side nearest the current placement is the honest choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SideRoll {
    /// As derived.
    Kept,
    /// Rolled half a turn.
    HalfTurn,
}

/// Which way round two connectors meet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SideChoice {
    /// Whether the first faces the second.
    pub facing: SideFacing,
    /// Whether its secondary axis is reversed.
    pub roll: SideRoll,
}

/// The side a joint meets on.
///
/// The side is chosen as the one nearest the current placement, but once. Chosen again on every solve, while the
/// joint itself moves that placement, the answer depends on its own consequence. Measured on a machine document: a
/// slider with 150 mm of travel read -310, -310, -10 over three solves, the body swinging 300 mm as the side flipped.
/// The operation that makes a joint decides the side from the placement at that moment; from then on it changes only
/// by the person's request. While undecided, the solve's pick is derived data and is never written back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum JointSide {
    /// Not decided yet: the solve takes the side nearest the placement.
    Undecided,
    /// Decided.
    Decided(SideChoice),
}

/// Where a joint can be seen and edited.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum JointScope {
    /// In its home: the lowest assembly holding both connectors' components.
    Local,
    /// Also from the root, for driving a joint of a nested assembly from the top (a slider of a subassembly).
    Global,
}

/// The axis a slider travels along unless another is chosen: Z, the normal of its first connector.
#[must_use]
pub fn slide_default() -> Axis3 {
    Axis3::Z
}

/// Whether `axis` is the one a slider travels along unless another is chosen ([`slide_default`]): not written.
#[must_use]
pub fn slides_by_default(axis: &Axis3) -> bool {
    *axis == slide_default()
}

/// How a joint places its connectors.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum JointHold {
    /// Aligns the frames: right when a body is being placed by the joint.
    Align,
    /// Holds the arrangement the joint was declared correct in. An assembly arranged by hand or brought in by an import
    /// needs no alignment, only keeping from drifting apart; aligning collapsed an imported assembly into a point.
    AsBuilt {
        /// The second frame in the first frame. Relative, not a world placement: the assembly moves as a whole later,
        /// and a remembered world placement would silently disagree with it.
        #[serde(with = "rows")]
        relative: Placement,
    },
}

/// A joint between two connectors, joining their components.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct JointRec {
    /// The id.
    pub id: Id<JointRec>,
    /// The name; an automatic one is shown by the joint's kind at display time.
    pub name: Name,
    /// What motion it keeps.
    pub kind: JointKind,
    /// The first connector.
    pub first: Id<ConnectorRec>,
    /// The second connector.
    pub second: Id<ConnectorRec>,
    /// The drives and limits of its slots.
    pub slots: JointSlots,
    /// The side it meets on.
    pub side: JointSide,
    /// Where it can be seen.
    pub scope: JointScope,
    /// Align, or hold as built.
    pub hold: JointHold,
    /// The axis of its first connector a slider travels along: Z, the connector's normal, unless a person chose X or
    /// Y, the way a part slides along the face it stands on. Z is not written, so a file holds the field only for a
    /// slider given another axis; a joint of another kind keeps it untouched for a later change of kind back.
    #[serde(default = "slide_default", skip_serializing_if = "slides_by_default")]
    pub slide: Axis3,
}

/// The walls and the tab of a width mate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct WidthMate {
    /// One wall.
    pub first_wall: Id<ConnectorRec>,
    /// The other wall.
    pub second_wall: Id<ConnectorRec>,
    /// What stands midway between them.
    pub tab: Id<ConnectorRec>,
}

/// One surface of a tangency: geometry held directly, since tangency needs no connector.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TangentSurface {
    /// The component it belongs to.
    pub owner: Id<ComponentRec>,
    /// The surface.
    pub surface: ConnectorAnchor,
}

/// The two surfaces of a tangency.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TangentMate {
    /// One surface.
    pub first: TangentSurface,
    /// The other.
    pub second: TangentSurface,
}

/// What a mate holds. One record for every condition that is not a pair of connectors: two near-identical structures
/// drift apart silently.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum MateKind {
    /// A set of components held rigidly in their current placements. Fewer than two leaves nothing to hold.
    Group {
        /// The components.
        members: Vec<Id<ComponentRec>>,
    },
    /// A body midway between two walls, at equal distance from both.
    Width(WidthMate),
    /// Two surfaces touching.
    Tangent(TangentMate),
}

/// A mate: a condition over components that is not a joint kind between a pair of connectors. Joints, mates and
/// relations are one thing to the person (the rules holding the assembly together); they are separate records to
/// know what a click does.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MateRec {
    /// The id.
    pub id: Id<MateRec>,
    /// The name.
    pub name: Name,
    /// What it holds.
    pub kind: MateKind,
}

/// The kinds of relation between joint slots. A relation places no body and removes no freedom of a pair: it ties two
/// freedoms that exist by a constant factor, which neither a joint nor a mate can say.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RelationKind {
    /// A constant ratio between two turns.
    Gear,
    /// A turn of one joint against the travel of another.
    RackPinion,
    /// A turn against a travel within one cylindrical joint (a thread pitch).
    Screw,
    /// A constant ratio between two travels.
    Linear,
}

/// What a slot of a relation moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RelationMotion {
    /// A turn.
    Turn,
    /// A travel.
    Travel,
}

/// What each slot of a relation kind moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RelationMotions {
    /// The first slot.
    pub first: RelationMotion,
    /// The second slot.
    pub second: RelationMotion,
}

/// How many joints a relation kind ties.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RelationJoints {
    /// Two slots of one joint (a screw lives in one cylindrical joint).
    One,
    /// Slots of two different joints.
    Two,
}

/// What a relation's ratio means.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RatioMeaning {
    /// A plain ratio: how much faster the second runs than the first.
    Plain,
    /// Travel per revolution, in mm.
    PerTurn,
}

impl RelationKind {
    /// What each slot moves. This is the definition of the kind: the person's pick is checked against it and the
    /// solve's coefficient is computed from it. For a rack the order is fixed (the turn first, the travel second), or
    /// "travel per revolution" would be divided in one case and multiplied in the other.
    #[must_use]
    pub fn motions(self) -> RelationMotions {
        let both = |first, second| RelationMotions { first, second };
        match self {
            RelationKind::Gear => both(RelationMotion::Turn, RelationMotion::Turn),
            RelationKind::RackPinion | RelationKind::Screw => both(RelationMotion::Turn, RelationMotion::Travel),
            RelationKind::Linear => both(RelationMotion::Travel, RelationMotion::Travel),
        }
    }

    /// How many joints it ties.
    #[must_use]
    pub fn joints(self) -> RelationJoints {
        match self {
            RelationKind::Screw => RelationJoints::One,
            RelationKind::Gear | RelationKind::RackPinion | RelationKind::Linear => RelationJoints::Two,
        }
    }

    /// What its ratio means.
    #[must_use]
    pub fn ratio_meaning(self) -> RatioMeaning {
        match self {
            RelationKind::RackPinion | RelationKind::Screw => RatioMeaning::PerTurn,
            RelationKind::Gear | RelationKind::Linear => RatioMeaning::Plain,
        }
    }
}

/// One freedom a relation ties: a joint and its slot, addressed as its drive, reading and limits are, so the relation
/// cannot hold one freedom while the joint's field shows another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RelationSlot {
    /// The joint.
    pub joint: Id<JointRec>,
    /// Its slot.
    pub slot: JointSlot,
}

/// Whether a relation runs its second freedom the same way as the first. It changes the sign of the ratio, not its
/// meaning.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RelationSense {
    /// The same way.
    Same,
    /// The other way.
    Reversed,
}

/// A relation between two joint slots.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RelationRec {
    /// The id.
    pub id: Id<RelationRec>,
    /// The name.
    pub name: Name,
    /// What it ties.
    pub kind: RelationKind,
    /// The first freedom; for kinds of mixed motion, the turn.
    pub first: RelationSlot,
    /// The second freedom; for a screw, another slot of the same joint.
    pub second: RelationSlot,
    /// The ratio, as [`RelationKind::ratio_meaning`] says (key [`crate::ValueKey::Relation`]).
    pub ratio: Value,
    /// Which way the second runs.
    pub sense: RelationSense,
    /// The offset between the two freedoms captured when the relation was made, in radians or mm as the freedoms
    /// are. A relation ties motion, not absolute readings: gears standing anywhere must not jump when the relation is
    /// made, only never diverge after. Holding `second = k * first` without it turned a body by an arbitrary angle the
    /// moment the relation appeared. Captured once by the operation that makes the relation, not typed by the person.
    pub phase: f64,
}

/// One direction of a linear pattern of components.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CompRow {
    /// The direction, in the frame of the assembly the pattern stands in.
    pub direction: Unit3,
    /// The step between neighbours, in mm (key [`crate::CompPatternField::Step`]).
    pub step: Value,
    /// The instances along it, the source counted; whole, at least one; one leaves the direction unused (key
    /// [`crate::CompPatternField::Count`]).
    pub count: Value,
    /// The line the row runs along, read at every rebuild as the axis of a circular pattern is: a datum axis, an edge
    /// or two vertices of a body, a line of a sketch. Its direction stands for [`CompRow::direction`], and a negative
    /// step runs against it, as a linear array of bodies runs along an edge. `None` runs along `direction`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub along: Option<CompPatternAxis>,
}

/// The three directions of a linear pattern of components: a grid, as a pattern of bodies makes one. Instance `i`
/// stands at `a` steps along the first, `b` along the second and `c` along the third, the first running fastest
/// (`a = i mod n1`, `b = (i / n1) mod n2`, `c = i / (n1 n2)`), computed in 64 bits so the product of two counts never
/// wraps to zero.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CompRows {
    /// The first direction.
    pub first: CompRow,
    /// The second direction.
    pub second: CompRow,
    /// The third direction.
    pub third: CompRow,
}

/// One row of a linear pattern of components and the direction it is.
#[derive(Clone, Copy, Debug)]
pub struct DirectionRow<'a> {
    /// Which direction.
    pub direction: crate::ArrayDirection,
    /// The row.
    pub row: &'a CompRow,
}

impl CompRows {
    /// THE ROWS WITH THEIR DIRECTIONS, the first to the third: the one pairing of a row with the direction it is.
    #[must_use]
    pub fn by_direction(&self) -> [DirectionRow<'_>; 3] {
        use crate::ArrayDirection;
        [
            DirectionRow { direction: ArrayDirection::First, row: &self.first },
            DirectionRow { direction: ArrayDirection::Second, row: &self.second },
            DirectionRow { direction: ArrayDirection::Third, row: &self.third },
        ]
    }

    /// THE ROWS MADE AGAIN ROW BY ROW, the first to the third, by `row`: the one walk a copy of a pattern (mirrored or
    /// cloned) lays its rows by; the first row `row` refuses refuses the whole.
    ///
    /// # Errors
    ///
    /// What `row` answers for the first row it refuses.
    pub fn try_map<E>(&self, mut row: impl FnMut(&CompRow) -> Result<CompRow, E>) -> Result<CompRows, E> {
        Ok(CompRows { first: row(&self.first)?, second: row(&self.second)?, third: row(&self.third)? })
    }
}

/// The axis of a circular pattern of components.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CompPatternAxis {
    /// Given by a point and a direction in the frame of the assembly.
    Fixed {
        /// A point of the axis.
        origin: Point3,
        /// Its direction.
        direction: Unit3,
    },
    /// A datum axis (picked on an edge, a cylindrical face or placed by hand), read at every rebuild, so the pattern
    /// turns about it and follows it.
    Datum(Id<AxisRec>),
    /// An edge, a round face or two vertices of a body of a part, read on the body as built at every rebuild and
    /// carried into the world by where its part stands: the pattern follows the edge or the face it was picked on.
    /// Boxed: a reference to geometry is many times the size of a fixed line.
    Body(Box<AxisOnBody>),
    /// A line of a sketch, laid by its sketch and carried into the world by where the sketch's component stands, read
    /// at every rebuild. Reported behaviour: a circular pattern of components could not turn about a line of a sketch.
    Line(Id<crate::EntityRec>),
}

/// The layout of a pattern of components.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CompPatternLayout {
    /// Copies along up to three directions. Boxed: three rows of values are many times the size of a circular
    /// layout.
    Linear(Box<CompRows>),
    /// Copies filling an angle about an axis. A full circle (an angle of 359.9 deg or more) is divided by the count,
    /// and so is a part of one: the same convention as a pattern of bodies, or the same 360 deg would lay out bodies
    /// and components differently.
    Circular {
        /// The axis.
        axis: CompPatternAxis,
        /// The angle filled, in degrees (key [`crate::CompPatternField::Angle`]).
        angle: Value,
        /// The instances, the source counted (key [`crate::CompPatternField::Count`] of
        /// [`crate::ArrayDirection::First`]).
        count: Value,
    },
}

impl CompPatternLayout {
    /// THE LINES A LAYOUT READS: the axis a circular one turns about, the lines the rows of a linear one run along.
    #[must_use]
    pub fn lines(&self) -> Vec<&CompPatternAxis> {
        match self {
            CompPatternLayout::Linear(rows) => {
                [&rows.first, &rows.second, &rows.third].into_iter().filter_map(|row| row.along.as_ref()).collect()
            }
            CompPatternLayout::Circular { axis, .. } => vec![axis],
        }
    }
}

/// A pattern of components: one record that lays copies of a part. It builds the body of every copy from the
/// source's body while the copies stay parts of their own that it places. Edit the source and every copy follows; move
/// the source and the row follows; delete the pattern and the copies go while the source stays. Reported behaviour: a
/// pattern of three laid a record per copy, and could not be reopened or deleted as one operation.
///
/// The total of instances is the product of the counts, the source counted first; a total past the program's pattern
/// limit is refused, and a total of one makes no pattern. When the count changes, copies are added or removed at the
/// end and the ones kept keep their ids: joints may stand on them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CompPatternRec {
    /// The id.
    pub id: Id<CompPatternRec>,
    /// The name.
    pub name: Name,
    /// The assembly it stands in: the source's parent.
    pub parent: Id<ComponentRec>,
    /// The part copied (its one body; a part of several pieces is copied by its first).
    pub source: Id<ComponentRec>,
    /// The layout.
    pub layout: CompPatternLayout,
    /// The copies, the source not among them, in instance order from 1.
    pub copies: Vec<Id<ComponentRec>>,
    /// What the copies are: clones the pattern builds from the source, or parts of their own. A file that does not
    /// say holds clones, the pattern every earlier file made.
    #[serde(default)]
    pub made: CopiesMade,
}

/// What the copies of a pattern of components are: the "Create clones" switch of the pattern tools.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CopiesMade {
    /// Clones: the pattern builds the body of every copy from the source's, so an edit of the source reaches every
    /// copy.
    #[default]
    Clones,
    /// Parts of their own: every copy is made with its own sketches and features copied from the source, so an edit of
    /// one copy, or of the source, reaches no other. The pattern still places them.
    Parts,
}
