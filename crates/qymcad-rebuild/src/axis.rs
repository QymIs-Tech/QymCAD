//! The axis a node reads off the geometry of a body: the line of a straight edge or the axis of a circular one, the
//! axis of a round face, the line from one vertex towards another. The one job owned here is "read a body axis, or say
//! why not", for a datum axis, a revolve, a circular pattern of bodies and a circular pattern of components alike: the
//! reading itself ([`read_axis`]) needs a derived body and the table of names only, so the translation of a node and
//! the placing of a pattern of components read one axis the same way.
//!
//! A round face's axis is the one the kernel read off the exact surface when the body landed
//! ([`crate::BodyDerived::axes`]): a translation runs with no kernel at hand (the trial of a tool translates a node as
//! the rebuild does), and both must read the same axis. A face the kernel found no axis of (a plane, a free surface) is
//! refused as not round.

use qymcad_doc::{
    AxisOnBody, BodyAxis, ExternalSource, Id, NameId, NameTable, Node, RefFault, Refusal, TopoRef, VertexPair,
};
use qymcad_math::AxisLine;
use qymcad_mesh::MeshEdge;
use qymcad_phrase::{Key, key};

use crate::ctx::{Ctx, carried, ref_refusal, what};
use crate::resolve::{Live, Witnessing, resolve_one};
use crate::sketch::ForeignSeat;
use crate::{BodyDerived, BodyKey, Found, RebuildRefusal};

/// An axis read off a body, with the names carried on the way.
pub(crate) struct AxisRead {
    /// The axis, in the frame of the body.
    pub(crate) line: AxisLine,
    /// The names its references were found by.
    pub(crate) found: Vec<Found>,
}

/// What an axis is read on: a derived body and the table of names its references resolve against.
pub(crate) struct OnBody<'a> {
    /// The body.
    pub(crate) derived: &'a BodyDerived,
    /// The table of names.
    pub(crate) names: &'a NameTable,
    /// The witnesses of the faces its references name; `None` where none is kept.
    pub(crate) witnessing: Option<Witnessing<'a>>,
}

/// Why an axis could not be read on a body.
pub(crate) enum AxisMiss {
    /// A reference does not resolve on the body, or the name found is no element of the kind asked.
    Lost(RefFault),
    /// The face has no axis.
    FaceNotRound,
    /// The two vertices stand in one place.
    PointsMeet,
}

/// THE AXIS `along` GIVES on a body, in the frame of the body.
///
/// # Errors
///
/// A reference that does not resolve, an edge that is no edge of the body, a face with no axis, two vertices in one
/// place ([`AxisMiss`]).
pub(crate) fn read_axis(on: &OnBody<'_>, along: &BodyAxis) -> Result<AxisRead, AxisMiss> {
    let geometry = Live {
        built: &on.derived.built,
        lines: &on.derived.lines,
        names: on.names,
        witnessing: on.witnessing,
        pools: None,
    };
    match along {
        BodyAxis::Edge(edge) => {
            let what_edge = key!("rebuild-what-axis-edge");
            let picked = resolve_one(edge, &geometry, what(what_edge)).map_err(AxisMiss::Lost)?;
            let line = edge_named(on.derived, picked.name, what_edge)?.axis();
            Ok(AxisRead { line, found: carried(&picked.resolved) })
        }
        BodyAxis::Face(face) => {
            let picked = resolve_one(face, &geometry, what(key!("rebuild-what-axis-face"))).map_err(AxisMiss::Lost)?;
            let line = on.derived.axes.get(&picked.name).copied().ok_or(AxisMiss::FaceNotRound)?;
            Ok(AxisRead { line, found: carried(&picked.resolved) })
        }
        BodyAxis::Vertices(VertexPair { from, to }) => {
            let what_vertex = || what(key!("rebuild-what-axis-vertex"));
            let start = resolve_one(from, &geometry, what_vertex()).map_err(AxisMiss::Lost)?;
            let end = resolve_one(to, &geometry, what_vertex()).map_err(AxisMiss::Lost)?;
            let point = |name: NameId| {
                geometry
                    .vertex_point(name)
                    .ok_or_else(|| AxisMiss::Lost(RefFault::Lost { what: what(key!("rebuild-vertex")), was: None }))
            };
            let origin = point(start.name)?;
            let direction = (point(end.name)? - origin).unit().ok_or(AxisMiss::PointsMeet)?;
            let mut found = carried(&start.resolved);
            found.extend(carried(&end.resolved));
            Ok(AxisRead { line: AxisLine { origin, direction }, found })
        }
    }
}

/// The axis `along` gives on `body`, read for `node`.
///
/// # Errors
///
/// A reference that does not resolve on the body; a body not built; an edge that is no edge of the body; a face with
/// no axis ([`RebuildRefusal::FaceNotRound`]); two vertices in one place ([`RebuildRefusal::AxisPointsMeet`]).
pub(crate) fn body_axis(ctx: &Ctx<'_>, body: BodyKey, along: &BodyAxis, node: Id<Node>) -> Result<AxisRead, Refusal> {
    let on = OnBody { derived: ctx.body(body)?, names: ctx.names, witnessing: Some(ctx.witnesses.on(body)) };
    read_axis(&on, along).map_err(|miss| match miss {
        AxisMiss::Lost(fault) => ref_refusal(fault, body.node),
        AxisMiss::FaceNotRound => RebuildRefusal::FaceNotRound.of_node(node),
        AxisMiss::PointsMeet => RebuildRefusal::AxisPointsMeet.of_node(node),
    })
}

/// THE AXIS A NODE LIES ITS REVOLUTION OR ITS PATTERN ABOUT, on a body: read on the body it names, and, for an edge of
/// another component (`seat`, [`crate::sketch::foreign_seat`]), carried from that component into the node's own part,
/// so the axis follows the edge wherever either component goes, as a sketch on a face of another part follows the
/// face. The dependency is checked first: the node's component, or one it lies in, must hold an external reference to
/// that very edge.
///
/// # Errors
///
/// The refusal of [`body_axis`]; [`RebuildRefusal::ForeignEdgeUnheld`] with no reference to the edge;
/// [`RebuildRefusal::ForeignEdgeUnplaced`] where either component cannot be placed.
pub(crate) fn node_axis(
    ctx: &Ctx<'_>,
    on: &AxisOnBody,
    node: Id<Node>,
    seat: Option<&ForeignSeat>,
) -> Result<AxisRead, Refusal> {
    let read = body_axis(ctx, BodyKey::from(on.body), &on.axis, node)?;
    let (Some(seat), BodyAxis::Edge(edge)) = (seat, &on.axis) else { return Ok(read) };
    let source = ExternalSource::Edge { body: on.body, edge: edge.clone() };
    let carry = crate::sketch::seat_carry(ctx.view, seat, &source).map_err(|miss| match miss {
        crate::sketch::SeatMiss::Unheld => RebuildRefusal::ForeignEdgeUnheld { node }.of_node(node),
        crate::sketch::SeatMiss::Unplaced => RebuildRefusal::ForeignEdgeUnplaced { node }.of_node(node),
    })?;
    let line =
        AxisLine { origin: carry.point(read.line.origin), direction: carry.rotation.apply_unit(read.line.direction) };
    Ok(AxisRead { line, found: read.found })
}

/// The axis of an edge of `body`: its line, or the axis of its circle.
///
/// # Errors
///
/// The reference does not resolve, the body is not built, or the name found is no edge of the body.
pub(crate) fn edge_axis(ctx: &Ctx<'_>, body: BodyKey, edge: &TopoRef) -> Result<AxisRead, Refusal> {
    body_axis(ctx, body, &BodyAxis::Edge(edge.clone()), body.node)
}

/// The axis of a round face of `body`, as the kernel read it when the body landed.
///
/// # Errors
///
/// The reference does not resolve, the body is not built, or the face has no axis.
pub(crate) fn face_axis(ctx: &Ctx<'_>, body: BodyKey, face: &TopoRef, node: Id<Node>) -> Result<AxisRead, Refusal> {
    body_axis(ctx, body, &BodyAxis::Face(face.clone()), node)
}

/// The edge of a body under `name`.
fn edge_named(derived: &BodyDerived, name: NameId, what_edge: Key) -> Result<&MeshEdge<NameId>, AxisMiss> {
    derived
        .built
        .edges()
        .iter()
        .find(|edge| edge.name == name)
        .ok_or_else(|| AxisMiss::Lost(RefFault::Lost { what: what(what_edge), was: None }))
}
