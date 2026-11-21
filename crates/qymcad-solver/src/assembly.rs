//! THE ASSEMBLY SOLVER: bodies placed so that their joints hold.
//!
//! A joint ([`Mate`]) aligns two anchor frames, one on each body; its [`JointKind`] says which motions stay free, and
//! [`JointKind::slot`] is THE table of what each value of a joint drives, reads and limits. A joint is taken apart into
//! primitives (points together, axes aligned, a point on an axis or a plane, an angle, a distance) whose residuals and
//! exact derivatives are written out; a width mate ([`WidthMate`]) is one more primitive over three frames, a point
//! midway between two walls; [`solve`] places the bodies of each independent group by
//! [`qymcad_math::lm::minimise`] with curvature damping and a step taken on the poses themselves (a turn applied to the
//! current rotation), then returns every body along the motions its joints leave free to where it stood, or leads it
//! towards the pointer along them ([`Pull`] - a request, never a constraint row).
//!
//! The verdict of a group compares its residual with [`qymcad_math::tol::ASM_RESIDUAL`] whatever the number of
//! unknowns: two grounded bodies joined where they do not meet are [`AsmVerdict::NotHeld`]. A group that does not
//! hold is not moved. Sides are input ([`Side`]): the solver never chooses one behind the caller's back, and
//! [`nearest_side`] is the one rule a caller asks once for a new joint.

mod group;
mod kinds;
mod motion;
mod pose;
mod prims;
mod report;
mod said;
mod system;

use qymcad_math::linalg::SparseRows;
use qymcad_math::{Angle, Length, Placement, Point3};

use qymcad_threads::ThreadBudget;

pub use group::{group_freedoms, joint_rows, solve};
pub use kinds::{WorldFrames, nearest_side};

/// The key of a body (a component placed in the assembly), passed through unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BodyKey {
    /// The caller's number.
    pub raw: u64,
}

/// The key of a joint or of a relation between joints, passed through unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MateKey {
    /// The caller's number.
    pub raw: u64,
}

/// Whether a body may move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchoring {
    /// It never moves and has no unknowns.
    Grounded,
    /// The solve places it.
    Free,
}

/// A body of the assembly where it stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AsmBody {
    /// Its key.
    pub key: BodyKey,
    /// Its placement in the world.
    pub pose: Placement,
    /// Whether it may move.
    pub anchoring: Anchoring,
}

/// Whether the X axis of an anchor frame is held by its body. Every anchor of a connector is (its frame is laid by a
/// fixed rule in the coordinates of its part); a tangent mate's frames are not, and its kinds read no roll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RollKnowledge {
    /// The X axis is the body's own.
    Known,
    /// The X axis is a guess; the turn about Z is not held.
    Unknown,
}

/// A frame on a body a joint attaches to: Z is the main axis, X the secondary.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    /// The body.
    pub body: BodyKey,
    /// The frame in the body's own coordinates.
    pub local: Placement,
    /// Whether its X axis is the body's own.
    pub roll: RollKnowledge,
}

/// Which of the four ways of laying one frame on another a joint takes: as they are, or turned half about X (main
/// axes facing), about Z (secondary axes facing), or about Y (both).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// The frames as they are.
    AsIs,
    /// The first frame turned half about its X: the main axes point against each other.
    MainReversed,
    /// The first frame turned half about its Z: the secondary axes point against each other.
    RollReversed,
    /// Both: the first frame turned half about its Y.
    BothReversed,
}

/// Which value of a joint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlotIndex {
    /// The first value (the turn of a hinge).
    First,
    /// The second value (the travel of a slider).
    Second,
    /// The third value (the second travel of a planar joint).
    Third,
}

impl SlotIndex {
    /// The three slots in order.
    pub const ALL: [SlotIndex; 3] = [SlotIndex::First, SlotIndex::Second, SlotIndex::Third];
}

/// An axis of an anchor frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AxisIndex {
    /// The secondary axis.
    X,
    /// The third axis.
    Y,
    /// The main axis.
    Z,
}

/// The motion of a slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotMotion {
    /// A turn about the axis.
    Turn,
    /// A travel along the axis.
    Travel,
}

/// Which anchor of a joint the axis of a slot is an axis of ([`JointKind::slot_frame`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotFrame {
    /// The first anchor, as the joint's side lays it.
    First,
    /// The second anchor.
    Second,
}

/// What a slot of a joint kind moves: along or about which axis of the first anchor (of the second one for the
/// travel of a pin in its slot).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    /// The axis.
    pub axis: AxisIndex,
    /// The motion.
    pub motion: SlotMotion,
}

/// A value of a slot: a turn or a travel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Amount {
    /// A turn.
    Turn(Angle),
    /// A travel.
    Travel(Length),
}

/// The unit the number of a turn is written in; a travel is always in millimetres.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnUnit {
    /// Degrees, as a person writes a turn.
    Degrees,
    /// Radians, as the solver reads a turn.
    Radians,
}

impl Amount {
    /// The amount of a slot of `motion` from `number`: in `turn` units for a turn, millimetres for a travel.
    #[must_use]
    pub fn of(motion: SlotMotion, number: f64, turn: TurnUnit) -> Amount {
        match motion {
            SlotMotion::Turn => Amount::Turn(match turn {
                TurnUnit::Degrees => Angle::degrees(number),
                TurnUnit::Radians => Angle::radians(number),
            }),
            SlotMotion::Travel => Amount::Travel(Length::mm(number)),
        }
    }
}

/// The values a joint is driven to; `None` leaves the slot free.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Drive {
    /// The first slot.
    pub first: Option<Amount>,
    /// The second slot.
    pub second: Option<Amount>,
    /// The third slot.
    pub third: Option<Amount>,
}

/// The range a free slot may move in; `None` leaves that end open.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Bounds {
    /// The least value.
    pub low: Option<Amount>,
    /// The greatest value.
    pub high: Option<Amount>,
}

/// The ranges of the three slots of a joint.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Limits {
    /// The first slot.
    pub first: Bounds,
    /// The second slot.
    pub second: Bounds,
    /// The third slot.
    pub third: Bounds,
}

/// Which two surfaces a tangent joint lays on each other. The first anchor is the plane (its Z the normal) or the
/// first cylinder (its Z the axis) or the first sphere (its origin the centre); the second likewise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Contact {
    /// A cylinder lying on a plane: its axis square to the normal, at the distance from the plane.
    CylinderOnPlane,
    /// Two cylinders side by side or one inside the other: axes aligned, at the distance apart.
    CylinderOnCylinder,
    /// A sphere on a plane: its centre at the distance from the plane.
    SphereOnPlane,
    /// Two spheres touching: the centres at the distance apart.
    SphereOnSphere,
}

/// What a tangent joint holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tangency {
    /// Which surfaces.
    pub contact: Contact,
    /// The distance held between their elements: the radius over a plane (signed by the side), the sum of the radii
    /// outside or their difference inside.
    pub distance: Length,
}

/// THE KINDS OF JOINT, each defined by what stays free.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum JointKind {
    /// Nothing is free. Its first slot turns it about Z, its second sets a gap along Z.
    Rigid,
    /// The turn about Z.
    Revolute,
    /// The travel along one axis of the first anchor, Z unless a person chose X or Y: the anchors keep their turn, the
    /// second's origin stays on that axis of the first.
    Slider(AxisIndex),
    /// The travel along Z and the turn about it.
    Cylindrical,
    /// Two travels in the plane and the turn about its normal.
    Planar,
    /// Three turns about a shared point.
    Ball,
    /// The turn of a pin about Z and its travel along the X of the slot (the second anchor).
    PinSlot,
    /// Only the main axes are held the same way.
    Parallel,
    /// Two surfaces laid on each other.
    Tangent(Tangency),
}

/// A joint between two bodies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mate {
    /// Its key.
    pub key: MateKey,
    /// What stays free.
    pub kind: JointKind,
    /// The frame on the first body.
    pub first: Anchor,
    /// The frame on the second body.
    pub second: Anchor,
    /// How the first frame is laid on the second.
    pub side: Side,
    /// The values the joint is driven to.
    pub drive: Drive,
    /// The ranges of its free slots.
    pub limits: Limits,
}

/// A slot of a joint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotRef {
    /// The joint.
    pub mate: MateKey,
    /// The slot.
    pub slot: SlotIndex,
}

/// A relation between two slots of two joints (a gear, a rack and pinion, a screw, a linked travel):
/// `driven = ratio x driver + phase`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Relation {
    /// Its key.
    pub key: MateKey,
    /// The slot that drives.
    pub driver: SlotRef,
    /// The slot driven.
    pub driven: SlotRef,
    /// Units of the driven slot per unit of the driver, degrees and millimetres: a gear ratio, millimetres per degree
    /// for a rack.
    pub ratio: f64,
    /// The value of the driven slot where the driver stands at zero.
    pub phase: Amount,
}

/// A width mate: the origin of the tab stands midway between the origins of two walls, measured along the main axis
/// of the first wall. One condition, one freedom taken: the tab still slides and turns in its mid-plane. Both walls
/// are taken to share one normal (else "midway" means nothing), so the normal is the first wall's. The walls are
/// usually two faces of one body, but may stand on two: the row then centres whichever of the three bodies are free.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WidthMate {
    /// Its key.
    pub key: MateKey,
    /// One wall: its Z is the normal the width is measured along.
    pub first_wall: Anchor,
    /// The other wall.
    pub second_wall: Anchor,
    /// What stands midway between them.
    pub tab: Anchor,
}

/// An assembly as the solver sees it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AsmProblem {
    /// Every body, once.
    pub bodies: Vec<AsmBody>,
    /// Every joint.
    pub mates: Vec<Mate>,
    /// Every width mate.
    pub widths: Vec<WidthMate>,
    /// Every relation.
    pub relations: Vec<Relation>,
}

/// A body led by the pointer: a point of it towards a point in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pull {
    /// The body.
    pub body: BodyKey,
    /// The point grabbed, in the body's own coordinates.
    pub grip: Point3,
    /// Where the pointer is, in the world.
    pub to: Point3,
}

/// What a solve is asked to do.
#[derive(Clone, Copy, Debug)]
pub struct AsmRequest<'t> {
    /// A body led by the pointer: a goal followed along the free motions only, never a constraint row.
    pub pull: Option<Pull>,
    /// The thread budget the groups spread over, through [`ThreadBudget::map`]. The answer does not depend on it.
    pub threads: &'t ThreadBudget,
}

/// The value a slot of a joint reads where the bodies stand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlotReading {
    /// The slot.
    pub slot: SlotRef,
    /// Its value.
    pub value: Amount,
}

/// A joint or a relation that does not hold, and by how much.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Violation {
    /// The joint or relation.
    pub mate: MateKey,
    /// The length of its residual rows.
    pub residual: f64,
}

/// THE VERDICT OF A GROUP of bodies joined together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AsmVerdict {
    /// Every joint holds.
    Held,
    /// Some joint does not hold, whatever the number of unknowns; the bodies stay where they stood.
    NotHeld {
        /// The length of the residual vector of the group.
        residual: f64,
    },
    /// The solve came to numbers that are not finite; the bodies stay where they stood.
    Stuck,
}

/// The report of one group.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupReport {
    /// Its bodies, in the order of the problem.
    pub bodies: Vec<BodyKey>,
    /// Its verdict.
    pub verdict: AsmVerdict,
    /// The freedom left: unknowns less the rank of the joint rows (a group with nothing grounded is held by its
    /// first body).
    pub freedom: u32,
    /// The joints whose rows follow from the others: taken away, they free nothing.
    pub redundant: Vec<MateKey>,
    /// The joints and relations that do not hold.
    pub violated: Vec<Violation>,
    /// Whether the run of the solve whose poses were kept settled within its steps.
    pub steps: SolveSteps,
    /// Where the solve started from: the poses the bodies stood at, or a guess where one of them was not finite.
    pub start: SolveStart,
}

/// Where the solve of a group started from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SolveStart {
    /// From the poses its bodies stood at.
    #[default]
    AsStood,
    /// From the guess that lays anchors on anchors: a pose of a body was not a finite number.
    Guessed,
}

/// Whether the run of the solve of a group whose poses were kept settled within the steps it is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SolveSteps {
    /// It settled within its steps.
    #[default]
    Within,
    /// It spent every step it was given.
    RanOut,
}

/// How many freedoms the joints leave one body ([`group_freedoms`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyFreedom {
    /// The body.
    pub body: BodyKey,
    /// How many independent motions move it.
    pub freedom: u32,
}

/// What became of a body the pointer leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PullOutcome {
    /// It moved towards the pointer.
    Moved,
    /// Its joints hold it where it is: no free motion brings it nearer.
    Held,
    /// It is grounded.
    Grounded,
    /// No body of the problem has its key.
    UnknownBody,
}

/// What of an assembly problem a solve could not take; the rest is solved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AsmRefusal {
    /// A joint or a width mate names a body the problem does not have.
    UnknownBody {
        /// The joint or the width mate.
        mate: MateKey,
        /// The body.
        body: BodyKey,
    },
    /// A joint has both frames on one body, or a width mate all three.
    OneBody {
        /// The joint or the width mate.
        mate: MateKey,
    },
    /// A value or a limit of a joint is given for a slot its kind does not have, or a turn for a travel.
    NotOfSlot {
        /// The joint.
        mate: MateKey,
        /// The slot.
        slot: SlotIndex,
    },
    /// A relation names a joint that is not solved, or a slot its kind does not have.
    LooseRelation {
        /// The relation.
        relation: MateKey,
    },
    /// Two bodies of the problem have one key; the second is left out.
    DuplicateBody {
        /// The key.
        body: BodyKey,
    },
}

/// THE ANSWER OF AN ASSEMBLY SOLVE. The placements are reached only through [`AsmSolution::result`], which says first
/// whether every group holds.
#[derive(Clone, Debug, PartialEq)]
pub struct AsmSolution {
    poses: Vec<Placement>,
    readings: Vec<SlotReading>,
    groups: Vec<GroupReport>,
    pull: Option<PullOutcome>,
    refusals: Vec<AsmRefusal>,
}

/// The placements of a solve, by their verdict.
#[derive(Clone, Debug, PartialEq)]
pub enum AsmResult<'s> {
    /// Every group holds.
    Held {
        /// The placement of every body, in the order of the problem.
        poses: &'s [Placement],
        /// The value of every slot.
        readings: &'s [SlotReading],
    },
    /// Some group does not hold; its bodies stand where they were given, the others are placed.
    Partly {
        /// The placement of every body, in the order of the problem.
        poses: &'s [Placement],
        /// The value of every slot of the groups that hold.
        readings: &'s [SlotReading],
        /// The groups that do not hold.
        failing: Vec<&'s GroupReport>,
    },
}

impl AsmSolution {
    /// The placements, by their verdict.
    #[must_use]
    pub fn result(&self) -> AsmResult<'_> {
        let failing: Vec<&GroupReport> = self.groups.iter().filter(|g| g.verdict != AsmVerdict::Held).collect();
        if failing.is_empty() {
            AsmResult::Held { poses: &self.poses, readings: &self.readings }
        } else {
            AsmResult::Partly { poses: &self.poses, readings: &self.readings, failing }
        }
    }

    /// The report of every group, in the order of their first body.
    #[must_use]
    pub fn groups(&self) -> &[GroupReport] {
        &self.groups
    }

    /// What became of the body the pointer leads, where one was asked.
    #[must_use]
    pub fn pull(&self) -> Option<PullOutcome> {
        self.pull
    }

    /// What the solve could not take.
    #[must_use]
    pub fn refusals(&self) -> &[AsmRefusal] {
        &self.refusals
    }
}

/// One of the six motions of a body a step is made of, in world axes about the body's origin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    /// A shift along world X.
    ShiftX,
    /// A shift along world Y.
    ShiftY,
    /// A shift along world Z.
    ShiftZ,
    /// A turn about world X through the body's origin.
    TurnX,
    /// A turn about world Y through the body's origin.
    TurnY,
    /// A turn about world Z through the body's origin.
    TurnZ,
}

impl Motion {
    /// The six motions in the order of the columns of a body.
    pub const ALL: [Motion; 6] =
        [Motion::ShiftX, Motion::ShiftY, Motion::ShiftZ, Motion::TurnX, Motion::TurnY, Motion::TurnZ];
}

/// What a column of the unknowns of an assembly is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyUnknown {
    /// The body.
    pub body: BodyKey,
    /// Its motion.
    pub motion: Motion,
}

/// The rows of the joints of an assembly where its bodies stand ([`joint_rows`]).
#[derive(Clone, Debug, PartialEq)]
pub struct JointRows {
    /// The residual of every row.
    pub values: Vec<f64>,
    /// The joint or relation of every row.
    pub owners: Vec<MateKey>,
    /// The derivative of every row by every unknown (radians for a turn).
    pub jacobian: SparseRows,
    /// What each column is.
    pub unknowns: Vec<BodyUnknown>,
}
