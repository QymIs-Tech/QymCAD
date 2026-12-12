//! The round rim a thread or an auger runs from, read off what its slot holds: a cylindrical face clicked (the rim of
//! that face nearest the click, so the click chooses the end the helix starts at), a face taken from the selection (the
//! rim where the face begins along its axis), or a rim edge itself. The one job owned here: the geometry the thread's
//! pick and its defaults are read from, through the derived facts the operation's check reads.

use qymcad_doc::{BodyRef, NameId, TopoKind};
use qymcad_kernel_port::SurfaceKind;
use qymcad_math::Point3;
use qymcad_ops::{FaceAxis, RoundFace};
use qymcad_phrase::{Key, key};
use qymcad_select::Picked;
use qymcad_tool::{SlotValue, ToolRead};

use crate::common::bare;

/// A rim found: the body, the circular edge the helix's axis and radius come from, and the cylinder it bounds.
#[derive(Clone, Copy, Debug)]
pub(super) struct Rim {
    /// The body.
    pub(super) body: BodyRef,
    /// The circular edge.
    pub(super) edge: NameId,
    /// The radius of the rim, mm: the radius of the cylinder it bounds.
    pub(super) radius: f64,
    /// The cylinder face it bounds, with its span along the axis; `None` for a rim no cylinder of the body meets.
    pub(super) face: Option<RoundFace>,
}

/// Why a face clicked gives no rim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RimMiss {
    /// The face has no axis (a plane, a free surface) or is not built.
    NotRound,
    /// The face is round but no cylinder (a cone of a chamfer, a sphere, a torus).
    NotCylinder,
    /// The cylinder has no round rim of its own (both ends cut by other shapes).
    NoRim,
}

impl RimMiss {
    /// The words a refusal of the click says.
    pub(super) fn key(self) -> Key {
        match self {
            RimMiss::NotRound => key!("pk-miss-cylinder"),
            RimMiss::NotCylinder => key!("pk-not-a-cylinder"),
            RimMiss::NoRim => key!("pk-no-round-rim"),
        }
    }
}

/// The cylinder a face of `body` is.
///
/// # Errors
///
/// [`RimMiss::NotRound`] or [`RimMiss::NotCylinder`].
pub(super) fn cylinder(read: &ToolRead<'_>, body: BodyRef, face: NameId) -> Result<RoundFace, RimMiss> {
    let facts = read.facts.face_facts(body, &bare(face)).ok_or(RimMiss::NotRound)?;
    let FaceAxis::Round(round) = facts.axis else { return Err(RimMiss::NotRound) };
    if facts.surface != SurfaceKind::Cylinder {
        return Err(RimMiss::NotCylinder);
    }
    Ok(round)
}

/// A circular edge of a body: its name, the centre of its circle and its radius.
struct Round {
    edge: NameId,
    centre: Point3,
    radius: f64,
}

/// The circular edge of `body` named `edge`, when it is one.
fn round_edge(read: &ToolRead<'_>, body: BodyRef, edge: NameId) -> Option<Round> {
    let facts =
        read.facts.edge_facts(body, &bare(edge)).map(|facts| facts.edge).filter(qymcad_mesh::MeshEdge::is_circular)?;
    let axis = facts.axis();
    Some(Round { edge, centre: axis.origin, radius: axis.distance(facts.middle) })
}

/// The circular edges of `body` running along the face `face`: the rims of a cylinder (its seam is straight) - the
/// round edges the kernel lists on the face now ([`qymcad_ops::DerivedFacts::edges_on_face`]); a rim that runs along
/// the cylinder has the cylinder's radius, a chamfer's outer rim does not touch it.
fn rims_of(read: &ToolRead<'_>, body: BodyRef, face: NameId) -> Vec<Round> {
    read.facts.edges_on_face(body, face).into_iter().filter_map(|id| round_edge(read, body, id)).collect()
}

/// The rim of the cylinder face `face` nearest to `near`.
///
/// # Errors
///
/// What the face is instead ([`RimMiss`]).
pub(super) fn on_face(read: &ToolRead<'_>, body: BodyRef, face: NameId, near: Point3) -> Result<Rim, RimMiss> {
    let round = cylinder(read, body, face)?;
    let distance = |rim: &Round| (rim.centre - near).length();
    let nearest = rims_of(read, body, face).into_iter().min_by(|a, b| distance(a).total_cmp(&distance(b)));
    let rim = nearest.ok_or(RimMiss::NoRim)?;
    Ok(Rim { body, edge: rim.edge, radius: rim.radius, face: Some(round) })
}

/// The rim a slot value holds: a rim edge as it is, a face clicked by the rim nearest the click, a face taken from the
/// selection by the rim where it begins along its axis. `None` for anything else, or a face that gives no rim.
pub(super) fn of_value(read: &ToolRead<'_>, value: &SlotValue) -> Option<Rim> {
    match value {
        SlotValue::Item(Picked { item: _, sub: Some(sub) }) => {
            let body = sub.body()?;
            match sub.kind() {
                TopoKind::Edge => {
                    let round = round_edge(read, body, sub.name())?;
                    let face = cylinder_beside(read, body, sub.name());
                    Some(Rim { body, edge: round.edge, radius: round.radius, face })
                }
                TopoKind::Face => {
                    let start = cylinder(read, body, sub.name()).ok()?.span.from;
                    on_face(read, body, sub.name(), start).ok()
                }
                TopoKind::Vertex => None,
            }
        }
        SlotValue::Space(point) => {
            let sub = point.on.and_then(|on| on.sub).filter(|sub| sub.kind() == TopoKind::Face)?;
            on_face(read, sub.body()?, sub.name(), point.at).ok()
        }
        SlotValue::Item(Picked { item: _, sub: None })
        | SlotValue::Plane(_)
        | SlotValue::Axis(_)
        | SlotValue::Sheet(_) => None,
    }
}

/// The cylinder face a rim edge bounds: the one of the two faces its name was made between that is a cylinder. The
/// wall of a hole is the face the rim was born on, whatever later split the flat face round it; the flat side is read
/// as the body stands ([`qymcad_ops::DerivedFacts::edges_on_face`]).
fn cylinder_beside(read: &ToolRead<'_>, body: BodyRef, edge: NameId) -> Option<RoundFace> {
    let pair = read.facts.names().edge_name(edge)?.faces;
    [pair.low(), pair.high()].into_iter().find_map(|face| cylinder(read, body, face).ok())
}
