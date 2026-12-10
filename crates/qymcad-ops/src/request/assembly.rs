//! The requests of the Assembly workbench: components, their placement and visibility, and what holds them together
//! (joints, connectors, mates, relations, patterns, references into other components).

use qymcad_doc::{
    AssemblyRule, AttachPoint, Axis3, BodyRef, CompPatternLayout, CompPatternRec, ComponentRec, ConnectorAnchor,
    ConnectorFacing, ConnectorLife, ConnectorRec, CopiesMade, ExternalRefRec, ExternalSource, Grounding, Id, JointHold,
    JointKind, JointRec, JointScope, JointSide, MateRec, Name, RelationKind, RelationRec, RelationSense, RelationSlot,
    SecondaryAxis, TangentMate, ValueInput, Visibility,
};
use qymcad_math::{Placement, Plane, Point3, XyzTurns};

use super::{Cascade, RenameRec};

/// A change of the assembly.
#[derive(Clone, Debug, PartialEq)]
pub enum AssemblyOp {
    /// A new part, entered at once.
    NewPart(NewComponent),
    /// A new subassembly.
    NewAssembly(NewComponent),
    /// A part cloned beside itself: the same part once more.
    Clone(CloneComponent),
    /// A component deleted with what it holds.
    Delete(DeleteComponent),
    /// A component moved into another assembly.
    Reparent(Reparent),
    /// A component moved among its siblings.
    Reorder(ReorderComponent),
    /// Components grouped into a new subassembly.
    Group(GroupInto),
    /// A component placed: a gesture, or numbers typed.
    Place(PlaceComponent),
    /// A component fixed or freed.
    Ground(SetGrounding),
    /// Components shown or hidden.
    Visibility(SetVisibility),
    /// A component of another assembly brought into the context of a part, or taken out again.
    ContextMember(qymcad_doc::ContextMember),
    /// A component renamed.
    Rename(RenameRec<ComponentRec>),
    /// A joint added.
    AddJoint(Box<NewJoint>),
    /// A joint changed.
    ChangeJoint(ChangeJoint),
    /// A joint deleted, with the connectors made for it.
    DeleteJoint(Id<JointRec>),
    /// A connector made on its own.
    AddConnector(NewConnector),
    /// A connector changed.
    ChangeConnector(ChangeConnector),
    /// A connector deleted.
    DeleteConnector(Id<ConnectorRec>),
    /// A mate added (group, width, tangency).
    AddMate(NewMate),
    /// A mate changed: what it holds, of the same kind (the members of a group, the walls and the tab of a width, the
    /// surfaces of a tangency). Boxed: the surfaces of a tangency are many times the size of most requests.
    ChangeMate(Box<ChangeMate>),
    /// A mate deleted.
    DeleteMate(Id<MateRec>),
    /// A relation between joint slots added.
    AddRelation(NewRelation),
    /// A relation changed: what it ties, how and which way; its phase captured again from the slots' readings.
    ChangeRelation(ChangeRelation),
    /// A relation deleted.
    DeleteRelation(Id<RelationRec>),
    /// A pattern of components made, or changed when it names one: one node.
    Pattern(CompPatternSpec),
    /// A pattern of components deleted: the copies go, the source stays.
    DeletePattern(Id<CompPatternRec>),
    /// A part mirrored into a new part.
    MirrorPart(MirrorPartSpec),
    /// A reference into another component's geometry added.
    AddExternalRef(NewExternalRef),
    /// A reference broken: what read it is frozen on what it read last.
    BreakExternalRef(Id<ExternalRefRec>),
    /// A reference removed: what read it turns red.
    RemoveExternalRef(Id<ExternalRefRec>),
    /// A mechanism pulled: a gesture whose solved poses are written as placements when it finishes.
    Pull(PullMechanism),
}

impl AssemblyOp {
    /// WHAT DELETES A RULE of an assembly: a joint with the connectors made for it, a mate, a relation. What the panel
    /// of joints and the tree's panel of mates delete a row by.
    #[must_use]
    pub fn delete_rule(rule: AssemblyRule) -> AssemblyOp {
        match rule {
            AssemblyRule::Joint(id) => AssemblyOp::DeleteJoint(id),
            AssemblyRule::Mate(id) => AssemblyOp::DeleteMate(id),
            AssemblyRule::Relation(id) => AssemblyOp::DeleteRelation(id),
        }
    }
}

/// A new part or subassembly.
#[derive(Clone, Debug, PartialEq)]
pub struct NewComponent {
    /// The assembly it stands in.
    pub parent: Id<ComponentRec>,
    /// Where it stands.
    pub placement: Placement,
}

/// A part cloned: a new part repeating its body, which follows every edit of the original.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloneComponent {
    /// The part cloned.
    pub source: Id<ComponentRec>,
    /// The assembly the clone stands in.
    pub into: Id<ComponentRec>,
}

/// A component deleted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeleteComponent {
    /// The component.
    pub component: Id<ComponentRec>,
    /// Whether what depends on it outside it goes too.
    pub dependents: Cascade,
}

/// A component moved into another assembly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reparent {
    /// The component.
    pub component: Id<ComponentRec>,
    /// The assembly it goes into.
    pub into: Id<ComponentRec>,
}

/// Where a component goes among its siblings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiblingPlace {
    /// First.
    First,
    /// Right after this sibling.
    After(Id<ComponentRec>),
}

/// A component moved among its siblings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReorderComponent {
    /// The component.
    pub component: Id<ComponentRec>,
    /// Where it goes.
    pub place: SiblingPlace,
}

/// Components grouped into a new subassembly of their common parent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupInto {
    /// The components.
    pub members: Vec<Id<ComponentRec>>,
    /// The name the new subassembly takes.
    pub name: Name,
}

/// A component placed in its parent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaceComponent {
    /// The component.
    pub component: Id<ComponentRec>,
    /// Where it stands now.
    pub placement: Placement,
}

/// Which number of a step of a component's placement a field of a tool gives: a shift along a world axis or a turn
/// about one through the component's origin. A step is not stored: what is stored is the placement it leads to
/// ([`PlaceComponent`]), so its numbers have a spec ([`crate::placement_spec`]) and no key of a stored value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlacementField {
    /// A shift along a world axis, mm.
    Shift(Axis3),
    /// A turn about a world axis through the component's origin, deg.
    Turn(Axis3),
}

/// WHERE A COMPONENT IS ASKED TO STAND in its parent, as the numbers of its gizmo give it: its turns about the
/// parent's axes (about X, then Y, then Z) and where its origin goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacementGoal {
    /// The component.
    pub component: Id<ComponentRec>,
    /// The turns about the parent's axes the component stands at.
    pub turns: XyzTurns,
    /// Where its origin goes.
    pub origin: GoalOrigin,
}

/// Where the origin of a component asked to stand somewhere goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GoalOrigin {
    /// To this point of the parent, mm: its coordinates were given.
    At {
        /// The point, in the parent's axes.
        point: Point3,
    },
    /// Where the turn carries it about a point of the world that holds still - the middle of the part a ring turns
    /// about - its coordinates not given.
    TurnedAbout {
        /// The point of the world that holds still.
        about: Point3,
    },
    /// Moved to this point of the parent as the component stands turned now, and the turn asked laid about a point
    /// of the world carried by that move: a part dragged by an arrow, then turned by a ring about the middle of it the
    /// arrow carried.
    AtTurnedAbout {
        /// The point the origin is moved to, in the parent's axes, as the component stands turned now.
        point: Point3,
        /// The point of the world, where the component stands now, that the turn is laid about after the move.
        about: Point3,
    },
}

/// A component fixed or freed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetGrounding {
    /// The component.
    pub component: Id<ComponentRec>,
    /// Fixed or free.
    pub grounding: Grounding,
}

/// Which components or body a visibility change takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisibilityTarget {
    /// One component.
    One(Id<ComponentRec>),
    /// Every component of the document.
    All,
    /// One body of a part, by its own tick: the released program hid a body apart from its part.
    Body(BodyRef),
    /// One component around a part, while that part is worked in context: hidden there only, shown everywhere else.
    InContext {
        /// The part worked in.
        part: Id<ComponentRec>,
        /// The component around it.
        other: Id<ComponentRec>,
    },
}

/// Components or a body shown or hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetVisibility {
    /// Which.
    pub target: VisibilityTarget,
    /// Shown or hidden.
    pub visibility: Visibility,
}

/// A connector a joint stands on: one that exists, or one made for the joint.
#[derive(Clone, Debug, PartialEq)]
pub enum ConnectorPick {
    /// A connector of the document.
    Existing(Id<ConnectorRec>),
    /// A connector made with the joint, with the life its request names ([`NewConnector::life`]): one of
    /// [`ConnectorLife::OfJoint`] goes when the joint goes, a standalone one stays for later joints. On a face,
    /// an edge or a vertex its frame is taken from the anchor on the body as last built
    /// ([`crate::DerivedFacts::anchor_frame`]), so the joint decides its side at once.
    New(NewConnector),
}

/// A joint added.
#[derive(Clone, Debug, PartialEq)]
pub struct NewJoint {
    /// What motion it keeps.
    pub kind: JointKind,
    /// The first connector.
    pub first: ConnectorPick,
    /// The second connector.
    pub second: ConnectorPick,
    /// Align, or hold as built.
    pub hold: JointHold,
    /// Where it can be seen.
    pub scope: JointScope,
    /// The axis a slider travels along.
    pub slide: Axis3,
}

/// Which connector of a joint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum JointEnd {
    /// The first.
    First,
    /// The second.
    Second,
}

/// What changes in a joint.
#[derive(Clone, Debug, PartialEq)]
pub enum JointChange {
    /// Its kind.
    Kind(JointKind),
    /// The side it meets on.
    Side(JointSide),
    /// The first connector becomes the second and the second the first.
    SwapRoles,
    /// Align, or hold as built.
    Hold(JointHold),
    /// Where it can be seen.
    Scope(JointScope),
    /// The axis a slider travels along.
    Slide(Axis3),
    /// One of its connectors re-anchored.
    Anchor {
        /// Which connector.
        end: JointEnd,
        /// What it stands on now.
        anchor: ConnectorAnchor,
    },
    /// Where the secondary axis of one of its connectors comes from.
    Axis {
        /// Which connector.
        end: JointEnd,
        /// The secondary axis now.
        secondary: SecondaryAxis,
    },
}

/// A joint changed.
#[derive(Clone, Debug, PartialEq)]
pub struct ChangeJoint {
    /// The joint.
    pub joint: Id<JointRec>,
    /// What changes.
    pub change: JointChange,
}

/// A connector made. Its offsets and turn start at zero and are set as typed values.
#[derive(Clone, Debug, PartialEq)]
pub struct NewConnector {
    /// The component it stands on.
    pub owner: Id<ComponentRec>,
    /// What it stands on.
    pub anchor: ConnectorAnchor,
    /// Where on the anchor.
    pub point: AttachPoint,
    /// Whether its normal is reversed.
    pub facing: ConnectorFacing,
    /// Where its secondary axis comes from.
    pub secondary: SecondaryAxis,
    /// Whether it outlives its joints.
    pub life: ConnectorLife,
}

/// What changes in a connector.
#[derive(Clone, Debug, PartialEq)]
pub enum ConnectorChange {
    /// What it stands on.
    Anchor(ConnectorAnchor),
    /// Where on the anchor.
    Point(AttachPoint),
    /// Whether its normal is reversed.
    Facing(ConnectorFacing),
    /// Where its secondary axis comes from.
    Secondary(SecondaryAxis),
}

/// A connector changed.
#[derive(Clone, Debug, PartialEq)]
pub struct ChangeConnector {
    /// The connector.
    pub connector: Id<ConnectorRec>,
    /// What changes.
    pub change: ConnectorChange,
}

/// A mate added.
#[derive(Clone, Debug, PartialEq)]
pub struct NewMate {
    /// What it holds.
    pub kind: MateSpec,
}

/// What a new mate holds: the record's kind, its connectors picked as a joint picks them, so a width mate whose walls
/// and tab are faces makes its connectors in the same step.
#[derive(Clone, Debug, PartialEq)]
pub enum MateSpec {
    /// A set of components held rigidly in their current placements.
    Group {
        /// The components.
        members: Vec<Id<ComponentRec>>,
    },
    /// A body midway between two walls. Boxed: three connector picks are many times the size of the other kinds.
    Width(Box<WidthPicks>),
    /// Two surfaces touching.
    Tangent(TangentMate),
}

/// A mate changed: what it holds now, of the kind it is. Its connectors are picked as a new mate picks them, its own
/// among them taken again; a connector made for it that it no longer stands on goes with the change.
#[derive(Clone, Debug, PartialEq)]
pub struct ChangeMate {
    /// The mate.
    pub mate: Id<MateRec>,
    /// What it holds now.
    pub kind: MateSpec,
}

/// The walls and the tab of a width mate, each a connector that exists or one made with the mate.
#[derive(Clone, Debug, PartialEq)]
pub struct WidthPicks {
    /// One wall.
    pub first_wall: ConnectorPick,
    /// The other wall.
    pub second_wall: ConnectorPick,
    /// What stands midway between them.
    pub tab: ConnectorPick,
}

/// A relation between joint slots added. Its phase is captured from the slots' readings when it is made.
#[derive(Clone, Debug, PartialEq)]
pub struct NewRelation {
    /// What it ties.
    pub kind: RelationKind,
    /// The first freedom.
    pub first: RelationSlot,
    /// The second freedom.
    pub second: RelationSlot,
    /// The ratio.
    pub ratio: ValueInput,
    /// Which way the second runs.
    pub sense: RelationSense,
}

/// A relation changed: everything but its ratio, which is a typed value of its own ([`crate::ValueOp::SetValue`]).
/// The phase is captured again from the readings of the slots, so the bodies do not jump: a reversed sense or other
/// slots read the freedoms anew.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChangeRelation {
    /// The relation.
    pub relation: Id<RelationRec>,
    /// What it ties now.
    pub kind: RelationKind,
    /// The first freedom.
    pub first: RelationSlot,
    /// The second freedom.
    pub second: RelationSlot,
    /// Which way the second runs.
    pub sense: RelationSense,
}

/// A pattern of components made, or changed when `pattern` names one.
#[derive(Clone, Debug, PartialEq)]
pub struct CompPatternSpec {
    /// The pattern changed; `None` makes a new one.
    pub pattern: Option<Id<CompPatternRec>>,
    /// The part copied.
    pub source: Id<ComponentRec>,
    /// The layout and its values.
    pub layout: CompPatternLayout,
    /// What the copies are: clones, or parts of their own.
    pub made: CopiesMade,
}

/// A part mirrored through a plane into a new part. The shape is reflected in the source's own frame through the
/// plane's normal there; the new part stands with the source's orientation at the reflection of the source's origin
/// through the plane, so the image lies where the plane puts it and its handle travels with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MirrorPartSpec {
    /// The part reflected.
    pub source: Id<ComponentRec>,
    /// The mirror plane, in the world.
    pub plane: Plane,
    /// The assembly the new part stands in.
    pub into: Id<ComponentRec>,
    /// What the image is: a part following the source ([`CopiesMade::Clones`]), or a part of its own with the
    /// source's features copied and reflected at its end ([`CopiesMade::Parts`]); so is each part of a sub-assembly.
    pub made: CopiesMade,
}

/// A reference into another component's geometry.
#[derive(Clone, Debug, PartialEq)]
pub struct NewExternalRef {
    /// The component that reads outward.
    pub consumer: Id<ComponentRec>,
    /// What it reads.
    pub source: ExternalSource,
}

/// One component's pose at the end of a pull.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedComponent {
    /// The component.
    pub component: Id<ComponentRec>,
    /// Where it stands.
    pub placement: Placement,
}

/// A mechanism pulled: the poses the solve gave the moved components.
#[derive(Clone, Debug, PartialEq)]
pub struct PullMechanism {
    /// The components moved and where they stand.
    pub poses: Vec<PlacedComponent>,
}
