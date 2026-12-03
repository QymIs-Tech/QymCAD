//! The vertices of a shown item: where the edges of its body meet, each under the name the kernel gives a vertex and
//! with what it is to a person (a corner, the seam of a closed edge, the end of a tangent line). The one job owned
//! here is "the vertices of a body as the view offers them", built with the item's block, so the pick and the box
//! read one list and never lay the ends of edges out again.
//!
//! A vertex is the kernel's: the derived body carries the kernel's own list of its vertices ([`BodyVertex`]: the
//! point, the name the kernel gives it, the edges ending there), so the scene neither matches the ends of edges by
//! distance nor names a vertex itself. What a vertex is to a person is read off the edges ending there and how their
//! faces meet.
//!
//! Reported behaviour: the rim of a hole offered a "vertex" where its seam starts, and the ends of an edge cut by the
//! section, standing on the plane where the body has no vertex, were offered too. A vertex here is a vertex of the
//! body, and one the section cuts away is not offered.

use std::collections::BTreeMap;

use qymcad_doc::NameId;
use qymcad_kernel_port::{BodyVertex, EdgeEnds, Junction, MeetingEdge};
use qymcad_math::Point3;

use crate::block::BlockSource;

/// What a vertex is to a person.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VertexKind {
    /// A corner: an end of an edge that is neither closed nor smooth, where no closed edge has its seam. Every tool
    /// that takes a vertex takes it.
    Corner,
    /// Where a closed edge (a full circle) has its seam: no corner of the body, taken only by a tool that asks for any
    /// vertex.
    Seam,
    /// Where only tangent lines of blends or seams of faces end: no corner, taken only by a tool that asks for any
    /// vertex.
    Smooth,
}

/// One vertex of a shown item: in the frame of its body in the block, in the world as [`crate::SceneItem::vertices`]
/// reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneVertex {
    /// Its name, as the kernel names a vertex.
    pub name: NameId,
    /// Where it stands in the world.
    pub at: Point3,
    /// What it is to a person.
    pub kind: VertexKind,
}

impl VertexKind {
    /// What a vertex is once one more edge ends at it: a closed edge's seam makes it a seam whatever else meets there,
    /// an open sharp edge makes it a corner unless it is a seam, a smooth or seam junction changes nothing.
    fn with(self, end: EdgeEnd) -> VertexKind {
        match (self, end) {
            (VertexKind::Seam, _) | (_, EdgeEnd::ClosedSeam) => VertexKind::Seam,
            (VertexKind::Corner, _) | (VertexKind::Smooth, EdgeEnd::Sharp) => VertexKind::Corner,
            (VertexKind::Smooth, EdgeEnd::Smooth) => VertexKind::Smooth,
        }
    }
}

/// What the end of one edge brings to the vertex it ends at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EdgeEnd {
    /// The seam of an edge that closes on itself.
    ClosedSeam,
    /// An end of an open edge whose faces meet sharp.
    Sharp,
    /// An end of a tangent line of a blend or of a seam of a face.
    Smooth,
}

/// What the edge `met` brings to a vertex it ends at, by how its faces meet (`junctions`, by edge name; an edge with
/// no line drawn counts as sharp).
fn brought(met: &MeetingEdge, junctions: &BTreeMap<NameId, Junction>) -> EdgeEnd {
    match (met.ends, junctions.get(&met.edge).copied().unwrap_or(Junction::Sharp { lean: None })) {
        (EdgeEnds::Both, _) => EdgeEnd::ClosedSeam,
        (EdgeEnds::Start | EdgeEnds::Finish, Junction::Sharp { .. }) => EdgeEnd::Sharp,
        (EdgeEnds::Start | EdgeEnds::Finish, Junction::Smooth | Junction::Seam) => EdgeEnd::Smooth,
    }
}

/// The vertices of the body of `source`, as the kernel listed them, placed where it stands, without the ones the
/// section cuts away.
pub(crate) fn vertices_of(source: &BlockSource<'_>) -> Vec<SceneVertex> {
    let junctions: BTreeMap<NameId, Junction> = source.lines.iter().map(|l| (l.name, l.junction)).collect();
    source
        .vertices
        .iter()
        .filter_map(|vertex: &BodyVertex| {
            let at = source.world.point(vertex.at);
            if source.section.is_some_and(|s| s.cuts_away(at)) {
                return None;
            }
            let kind = vertex.edges.iter().fold(VertexKind::Smooth, |kind, met| kind.with(brought(met, &junctions)));
            Some(SceneVertex { name: vertex.name, at, kind })
        })
        .collect()
}
