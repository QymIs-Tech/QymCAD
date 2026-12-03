//! The stored form of what the assembly solve derived: the placements, the readings of the joints, the verdicts of
//! the groups, the connectors placed and the surfaces of the tangent mates. Its faults carry refusals and are not
//! written: a cache of an assembly with faults owes the first run after opening ([`super::form::Owed::Run`]).

use std::collections::BTreeMap;

use qymcad_doc::{ComponentRec, ConnectorRec, Id, JointRec, JointSlot, MateRec, SideChoice};
use qymcad_math::{Length, Placement};
use qymcad_solver::assembly::{
    AsmVerdict, BodyKey as SolverBody, GroupReport, MateKey, SolveStart, SolveSteps, Violation,
};
use serde::{Deserialize, Serialize};

use super::form::{CachedSurfaceKind, kind_of, surface_kind};
use crate::{AssemblyDerived, SlotOf, SurfacePlace, TangentPlaces};

/// A placement of a component.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct CachedPose {
    component: Id<ComponentRec>,
    placement: Placement,
}

/// What a slot of a joint reads.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct CachedReading {
    joint: Id<JointRec>,
    slot: JointSlot,
    value: f64,
}

/// A connector placed on its anchor.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct CachedAnchor {
    connector: Id<ConnectorRec>,
    placement: Placement,
}

/// The side a joint was laid on.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct CachedSide {
    joint: Id<JointRec>,
    side: SideChoice,
}

/// A surface of a tangent mate.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct CachedSurfacePlace {
    local: Placement,
    kind: CachedSurfaceKind,
    radius: f64,
}

impl CachedSurfacePlace {
    fn of(place: SurfacePlace) -> CachedSurfacePlace {
        CachedSurfacePlace { local: place.local, kind: surface_kind(place.kind), radius: place.radius.mm }
    }

    fn place(self) -> SurfacePlace {
        SurfacePlace { local: self.local, kind: kind_of(self.kind), radius: Length::mm(self.radius) }
    }
}

/// The surfaces of a tangent mate.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct CachedTangent {
    mate: Id<MateRec>,
    first: CachedSurfacePlace,
    second: CachedSurfacePlace,
}

/// The verdict of a group of the solve.
#[derive(Clone, Copy, Serialize, Deserialize)]
enum CachedVerdict {
    Held,
    NotHeld { residual: f64 },
    Stuck,
}

/// A joint or a relation that does not hold.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct CachedViolation {
    mate: u64,
    residual: f64,
}

/// One group of the solve.
#[derive(Clone, Serialize, Deserialize)]
struct CachedGroup {
    bodies: Vec<u64>,
    verdict: CachedVerdict,
    freedom: u32,
    redundant: Vec<u64>,
    violated: Vec<CachedViolation>,
}

impl CachedGroup {
    fn of(group: &GroupReport) -> CachedGroup {
        CachedGroup {
            bodies: group.bodies.iter().map(|b| b.raw).collect(),
            verdict: match group.verdict {
                AsmVerdict::Held => CachedVerdict::Held,
                AsmVerdict::NotHeld { residual } => CachedVerdict::NotHeld { residual },
                AsmVerdict::Stuck => CachedVerdict::Stuck,
            },
            freedom: group.freedom,
            redundant: group.redundant.iter().map(|m| m.raw).collect(),
            violated: group
                .violated
                .iter()
                .map(|v| CachedViolation { mate: v.mate.raw, residual: v.residual })
                .collect(),
        }
    }

    fn read(self) -> GroupReport {
        GroupReport {
            bodies: self.bodies.into_iter().map(|raw| SolverBody { raw }).collect(),
            verdict: match self.verdict {
                CachedVerdict::Held => AsmVerdict::Held,
                CachedVerdict::NotHeld { residual } => AsmVerdict::NotHeld { residual },
                CachedVerdict::Stuck => AsmVerdict::Stuck,
            },
            freedom: self.freedom,
            redundant: self.redundant.into_iter().map(|raw| MateKey { raw }).collect(),
            violated: self
                .violated
                .into_iter()
                .map(|v| Violation { mate: MateKey { raw: v.mate }, residual: v.residual })
                .collect(),
            // a cached solve is not run again: nothing of it spent its steps or started from a guess
            steps: SolveSteps::Within,
            start: SolveStart::AsStood,
        }
    }
}

/// What the assembly solve derived, its faults aside: they carry refusals, and the first run after opening solves
/// again when there were any ([`Owed::Run`]).
#[derive(Serialize, Deserialize)]
pub(super) struct CachedAssembly {
    poses: Vec<CachedPose>,
    readings: Vec<CachedReading>,
    groups: Vec<CachedGroup>,
    anchors: Vec<CachedAnchor>,
    tangents: Vec<CachedTangent>,
    sides: Vec<CachedSide>,
}

impl CachedAssembly {
    pub(super) fn of(assembly: &AssemblyDerived) -> CachedAssembly {
        CachedAssembly {
            poses: assembly.poses.iter().map(|(c, p)| CachedPose { component: *c, placement: *p }).collect(),
            readings: assembly
                .readings
                .iter()
                .map(|(s, v)| CachedReading { joint: s.joint, slot: s.slot, value: *v })
                .collect(),
            groups: assembly.groups.iter().map(CachedGroup::of).collect(),
            anchors: assembly.anchors.iter().map(|(c, p)| CachedAnchor { connector: *c, placement: *p }).collect(),
            tangents: assembly
                .tangents
                .iter()
                .map(|(m, t)| CachedTangent {
                    mate: *m,
                    first: CachedSurfacePlace::of(t.first),
                    second: CachedSurfacePlace::of(t.second),
                })
                .collect(),
            sides: assembly.sides.iter().map(|(joint, side)| CachedSide { joint: *joint, side: *side }).collect(),
        }
    }

    pub(super) fn read(self) -> AssemblyDerived {
        AssemblyDerived {
            poses: self.poses.into_iter().map(|p| (p.component, p.placement)).collect(),
            readings: self.readings.into_iter().map(|r| (SlotOf { joint: r.joint, slot: r.slot }, r.value)).collect(),
            groups: self.groups.into_iter().map(CachedGroup::read).collect(),
            anchors: self.anchors.into_iter().map(|a| (a.connector, a.placement)).collect(),
            tangents: self
                .tangents
                .into_iter()
                .map(|t| (t.mate, TangentPlaces { first: t.first.place(), second: t.second.place() }))
                .collect::<BTreeMap<_, _>>(),
            sides: self.sides.into_iter().map(|s| (s.joint, s.side)).collect(),
            faults: Vec::new(),
            authored: qymcad_doc::WorldPoses::default(),
            worlds: qymcad_doc::WorldPoses::default(),
        }
    }
}
