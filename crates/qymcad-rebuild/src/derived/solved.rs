//! What the assembly solve derived: the placement of every component, what every joint slot reads, the anchors of
//! the connectors, the surfaces of the tangent mates and what could not be translated or solved.

use std::collections::BTreeMap;

use qymcad_doc::{
    AnyId, ComponentRec, ConnectorRec, DocView, Id, JointRec, JointSlot, MateRec, Placements, Refusal, SideChoice,
    WorldPoses,
};
use qymcad_kernel_port::SurfaceKind;
use qymcad_math::{Length, Placement};
use qymcad_solver::assembly::GroupReport;

/// What the assembly solve derived.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AssemblyDerived {
    /// The placement of every component in its parent, solved.
    pub poses: BTreeMap<Id<ComponentRec>, Placement>,
    /// What every slot of every joint reads.
    pub readings: BTreeMap<SlotOf, f64>,
    /// The groups the solver solved, with their verdicts.
    pub groups: Vec<GroupReport>,
    /// Every connector placed on its anchor, in the frame of its component.
    pub anchors: BTreeMap<Id<ConnectorRec>, Placement>,
    /// Every tangent mate's surfaces, in the frames of their components.
    pub tangents: BTreeMap<Id<MateRec>, TangentPlaces>,
    /// The side every joint was laid on: its decided side, or the nearest one the rebuild took for a side not decided.
    pub sides: BTreeMap<Id<JointRec>, SideChoice>,
    /// What the assembly could not translate or solve, each with its reason.
    pub faults: Vec<AssemblyFault>,
    /// The world placement of every component where the person put it, as the problem of this solve read it: the
    /// next solve composes again only what was written since.
    pub(crate) authored: WorldPoses,
    /// The world placement of every component where this solve put it ([`Placements::world_of`]): the next solve
    /// composes again only what it moved or what was written since. Empty for a solve read back from a cache.
    pub(crate) worlds: WorldPoses,
}

/// A slot of a joint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SlotOf {
    /// The joint.
    pub joint: Id<JointRec>,
    /// The slot.
    pub slot: JointSlot,
}

/// The surfaces a tangent mate holds against each other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TangentPlaces {
    /// The surface of the first component.
    pub first: SurfacePlace,
    /// The surface of the second component.
    pub second: SurfacePlace,
}

/// A surface of a tangent mate: its frame (Z the normal of a plane, the axis of a cylinder), its kind and its radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfacePlace {
    /// Where it stands in its component.
    pub local: Placement,
    /// What surface it is.
    pub kind: SurfaceKind,
    /// The radius of a round surface; zero for a plane.
    pub radius: Length,
}

/// A record of the assembly the rebuild could not translate or solve.
#[derive(Clone, Debug, PartialEq)]
pub struct AssemblyFault {
    /// The record.
    pub at: AnyId,
    /// Why.
    pub refusal: Refusal,
}

impl Placements for AssemblyDerived {
    fn placement_of(&self, component: &ComponentRec) -> Placement {
        self.poses.get(&component.id).copied().unwrap_or(component.placement)
    }

    fn world_of(&self, view: &DocView<'_>, component: Id<ComponentRec>) -> Option<Placement> {
        self.worlds.world(view, component)
    }
}
