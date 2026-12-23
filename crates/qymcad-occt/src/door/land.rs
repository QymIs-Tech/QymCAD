//! THE DISPLAY MESH of a body, by the one tessellation rule of the port ([`GeomQuality::step`] of the body's loose box:
//! its deflection and the angle of the quality): the triangles of every face under its name, the edges under theirs. A
//! read solid, whose faces have no names yet, names its faces by their place.

use qymcad_kernel_port::{
    BodyVertex, EdgeEnds, EdgeLine, FaceIndex, GeomQuality, MeetingEdge, MeshStep, NameId, RefusalReason,
};
use qymcad_math::{Length, pack_direction};
use qymcad_mesh::{Built, FaceTriangles, Mesh, MeshEdge, TriangleIndex};

use crate::bridge::{self, BoxMethod, Context, EdgeList, EdgeRow, Label, Refused, Shape, Tessellation};

/// A shape triangulated and its edges listed, before the faces are named in the mesh.
pub(crate) struct Display {
    /// The triangles.
    tess: Tessellation,
    /// The edges and vertices.
    pub(crate) list: EdgeList,
}

/// The step a display mesh of `shape` is laid at: a share of its loose box diagonal and the angle of `quality`.
pub(crate) fn step(cx: &Context, shape: &Shape, quality: GeomQuality) -> Result<MeshStep, Refused> {
    let diagonal = bridge::bounds(cx, shape, BoxMethod::Loose)?.diagonal();
    Ok(quality.step(Length::mm(diagonal)))
}

/// `shape` triangulated at `step` and its edges listed.
pub(crate) fn display(cx: &Context, shape: &Shape, step: MeshStep) -> Result<Display, Refused> {
    let tess = bridge::tessellate(cx, shape, step)?;
    let list = bridge::edges(cx, shape)?;
    Ok(Display { tess, list })
}

/// A shape drawn, and how far its triangles stray from its faces.
pub(crate) struct Fine {
    /// The drawing.
    pub(crate) display: Display,
    /// How far they stray.
    pub(crate) strays: Length,
}

/// The most times a shape is tessellated for one length asked: the second, at a step cut by what was measured, held
/// the length on every ball, torus, blend and free face tried but three small balls, which took a third.
const FINE_TRIES: u32 = 4;
/// The share of the greatest distance the points a triangle is measured at see at the least: 0.96 was the least met.
const STRAYS_SEEN: f64 = 0.95;
/// The share of the length asked the step of another try aims at.
const FINE_AIM: f64 = 0.8;
/// The least a step is cut to in one try: the distance measured does not fall evenly with the step, and a step cut past
/// need lays triangles by the square root of the cut.
const FINE_CUT_MOST: f64 = 0.25;

/// `shape` TRIANGULATED WITHIN `within` OF ITS FACES, measured, and its edges listed: laid at the deflection asked,
/// measured, and laid again finer while it strays past. At the angle of the fine quality whatever the session draws at,
/// so one shape and one length are one mesh. After the last try it is given as it is, its strays told.
pub(crate) fn display_within(cx: &Context, shape: &Shape, within: Length) -> Result<Fine, Refused> {
    let angle = GeomQuality::Fine.angle();
    let seen = Length::mm(within.mm * STRAYS_SEEN);
    let mut deflection = within;
    let mut tries = 1;
    loop {
        let tess = bridge::tessellate(cx, shape, MeshStep { deflection, angle })?;
        let measured = bridge::strays(cx, shape, seen)?;
        if measured.mm <= seen.mm || tries == FINE_TRIES {
            let list = bridge::edges(cx, shape)?;
            return Ok(Fine { display: Display { tess, list }, strays: Length::mm(measured.mm / STRAYS_SEEN) });
        }
        deflection = Length::mm(deflection.mm * (FINE_AIM * seen.mm / measured.mm).max(FINE_CUT_MOST));
        tries += 1;
    }
}

/// The mesh of a tessellation, the surface's normal at every vertex.
fn mesh_of(tess: &Tessellation) -> Result<Mesh, Refused> {
    let step = "mesh/display";
    let normals = tess.normals.iter().map(|n| pack_direction(*n)).collect();
    Mesh::new(tess.vertices.clone(), tess.triangles.clone())
        .and_then(|mesh| mesh.with_normals(normals))
        .map_err(|_| Refused::fault(step, "the tessellation does not make a mesh"))
}

/// The triangles of each face that has any, named by `name`; a mesh of faces none of which gave a triangle is not
/// tessellated. A body of edges alone has no face to give one: a stored body of two loose edges, one on a curve OCCT
/// cannot sample, was refused whole and nothing of it was drawn.
fn faces_of<T>(
    tess: &Tessellation,
    name: impl Fn(usize, Label) -> Result<T, Refused>,
) -> Result<Vec<FaceTriangles<T>>, Refused> {
    let faces = tess
        .faces
        .iter()
        .enumerate()
        .filter(|(_, face)| face.count > 0)
        .map(|(place, face)| {
            let last = face.first.saturating_add(face.count);
            Ok(FaceTriangles {
                name: name(place, face.label)?,
                triangles: (face.first..last).map(TriangleIndex::new).collect(),
            })
        })
        .collect::<Result<Vec<_>, Refused>>()?;
    if faces.is_empty() && !tess.faces.is_empty() {
        return Err(Refused::of(RefusalReason::NotTessellated, "mesh/display"));
    }
    Ok(faces)
}

/// The edge of the display mesh of an edge row named `name`; `None` for an edge with no way at its middle, which
/// OCCT could not sample.
pub(crate) fn mesh_edge<T>(row: &EdgeRow, name: T) -> Option<MeshEdge<T>> {
    Some(MeshEdge {
        name,
        start: row.start,
        end: row.end,
        middle: row.middle,
        tangent: row.tangent?,
        shape: row.shape,
        face_normal: row.face_normal,
    })
}

/// The display mesh of a named body: every face and edge under its name. A face that left the naming without a name
/// is a fault of the door; an edge without one (an edge of no face) is not drawn.
pub(crate) fn named(display: &Display) -> Result<Built<NameId>, Refused> {
    let step = "mesh/display";
    let mesh = mesh_of(&display.tess)?;
    let faces = faces_of(&display.tess, |_, label| {
        label.name().ok_or_else(|| Refused::fault(step, "a face left the naming without a name"))
    })?;
    let edges = display.list.edges.iter().filter_map(|row| mesh_edge(row, row.label.name()?)).collect();
    Built::new(mesh, faces, edges).map_err(|_| Refused::fault(step, "a face does not fit the mesh"))
}

/// Every named edge of a display as it is drawn: its polyline and how its faces meet, in the order of the edges of
/// [`named`]. An edge without a name is not drawn there and not here.
pub(crate) fn lines(display: &Display) -> Vec<EdgeLine> {
    display
        .list
        .edges
        .iter()
        .filter_map(|row| {
            Some(EdgeLine {
                name: row.label.name()?,
                points: row.polyline.clone(),
                junction: row.junction,
                faces: row.faces.iter().filter_map(|face| face.name()).collect(),
            })
        })
        .collect()
}

/// The named edges ending at each vertex of a listing, by the vertex's place among [`EdgeList::vertices`]: an edge
/// ending there once is [`EdgeEnds::Start`] or [`EdgeEnds::Finish`] of it; a closed edge, whose two ends are the one
/// vertex of the shape, is listed once with [`EdgeEnds::Both`]. The one reading of which edges meet at a vertex: the
/// names of the vertices ([`crate::naming::vertices`]) and the vertex list of a landed body ([`vertices`]) are both
/// made from it.
pub(crate) fn meetings(list: &EdgeList) -> Vec<Vec<MeetingEdge>> {
    let mut meetings: Vec<Vec<MeetingEdge>> = vec![Vec::new(); list.vertices.len()];
    let mut meet = |at: u32, met: MeetingEdge| {
        if let Some(slot) = usize::try_from(at).ok().and_then(|v| meetings.get_mut(v)) {
            slot.push(met);
        }
    };
    for row in &list.edges {
        let Some(edge) = row.label.name() else { continue };
        match (row.start_vertex, row.end_vertex) {
            (Some(start), Some(end)) if start == end => meet(start, MeetingEdge { edge, ends: EdgeEnds::Both }),
            (start, end) => {
                if let Some(at) = start {
                    meet(at, MeetingEdge { edge, ends: EdgeEnds::Start });
                }
                if let Some(at) = end {
                    meet(at, MeetingEdge { edge, ends: EdgeEnds::Finish });
                }
            }
        }
    }
    meetings
}

/// Every vertex of a listing that a named edge ends at, with the edges ending there (`meetings`, from [`meetings`])
/// and under its name in `names` (as [`crate::naming::vertices`] gives them), both by place among the listing's
/// vertices. The points are the kernel's own vertex points, so nothing above matches the ends of edges by distance.
pub(crate) fn vertices(list: &EdgeList, meetings: Vec<Vec<MeetingEdge>>, names: &[Option<NameId>]) -> Vec<BodyVertex> {
    list.vertices
        .iter()
        .zip(names)
        .zip(meetings)
        .filter_map(|((at, name), edges)| Some(BodyVertex { name: (*name)?, at: *at, edges }))
        .collect()
}

/// The display mesh of a read solid: every face under its place in the order of the tessellation, the place a file's
/// face colours count by. Its edges have no names yet and are drawn once it lands.
pub(crate) fn indexed(display: &Display) -> Result<Built<FaceIndex>, Refused> {
    let step = "mesh/display";
    let mesh = mesh_of(&display.tess)?;
    let faces = faces_of(&display.tess, |place, _| {
        u32::try_from(place).map(|index| FaceIndex { index }).map_err(|_| Refused::fault(step, "too many faces"))
    })?;
    Built::new(mesh, faces, Vec::new()).map_err(|_| Refused::fault(step, "a face does not fit the mesh"))
}
