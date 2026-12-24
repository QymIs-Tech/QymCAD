//! The edges of a body of a bare mesh: its feature edges, where two of its faces meet or the mesh ends. The one job
//! owned here is "the edges of a mesh body": a mesh read from a file has no edges of its own, and drawn with none it
//! reads as a blob of colour; drawn with every side of its triangles it fills the frame (a chamfered mesh body grew
//! the frame's geometry to 402 601 368 bytes). The faces are the mesh's own faces of [`crate::land::mesh_body`], so
//! the edges follow what a person picks.
//!
//! The corners of a mesh file are welded first ([`Weld`] at [`weld_distance`]): a file carries every corner once per
//! triangle, and two triangles of one face would otherwise meet along no side at all. The sides between two faces
//! (or with one face only: the rim of an open mesh) are chained end to end into one edge per run, each named by the
//! pair of its faces and its place among the runs of that pair, so the names stay while the mesh does.
//!
//! An edge is a circle where it runs round the axis of a face beside it, a line where its corners stand in one, and a
//! line of points else ([`shape_of`]).
//!
//! The vertices are the welded corners where a run starts or ends, each named by the kernel's rule for a vertex
//! ([`VertexName::of_meetings`] of the runs ending there: the end of a run alone): a run is chained over welded
//! corners, so its ends are corners of the weld and two runs ending together end at the same corner, with no distance
//! to compare.

use std::collections::{BTreeMap, BTreeSet};

use core::f64::consts::FRAC_PI_2;
use std::sync::Arc;

use qymcad_kernel_port::{
    BodyVertex, Drawn, EdgeEnds, EdgeLine, EdgeName, EndFaces, FaceKinds, FaceName, FacePair, FaceRole, Junction,
    KindsKept, MeetingEdge, NameId, NameSource, NewName, NodeKey, SurfaceKind, VertexName, chords_inside,
};
use qymcad_math::measure::Segment3;
use qymcad_math::{Angle, AxisLine, Length, Point3, Unit3, tol};
use qymcad_mesh::{
    Built, EdgeCircle, EdgeShape, FaceTriangles, Mesh, MeshEdge, MeshRefusal, TriangleIndex, Weld, weld_distance,
};

/// The edges of a mesh body: as the display mesh carries them, as they are drawn, and the names they take.
pub(crate) struct MeshEdges {
    /// The edges of the display mesh.
    pub(crate) edges: Vec<MeshEdge<NameId>>,
    /// The edges as they are drawn.
    pub(crate) lines: Vec<EdgeLine>,
    /// The vertices where the edges end.
    pub(crate) vertices: Vec<BodyVertex>,
    /// The names the table interns.
    pub(crate) names: Vec<NewName>,
}

/// A side of a triangle between two welded corners, the smaller first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Side {
    low: usize,
    high: usize,
}

/// Two ends of a side or two faces of a run, in no order.
#[derive(Clone, Copy)]
struct Two<T> {
    one: T,
    other: T,
}

impl Side {
    fn of(ends: Two<usize>) -> Side {
        Side { low: ends.one.min(ends.other), high: ends.one.max(ends.other) }
    }

    /// The other end of the side from `node`.
    fn other(self, node: usize) -> usize {
        if self.low == node { self.high } else { self.low }
    }
}

/// The two faces a run of sides lies between, the smaller first, as the order of runs reads them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Pair {
    low: NameId,
    high: NameId,
}

impl Pair {
    fn of(faces: Two<NameId>) -> Pair {
        Pair { low: faces.one.min(faces.other), high: faces.one.max(faces.other) }
    }
}

/// How far a corner of a round or a straight edge of a mesh may stand off the circle or the line it is read as: a file
/// writes its corners in three decimals or in single precision, and the axis fitted to the triangles beside is as exact
/// as they are.
const ON_THE_EDGE: Length = Length::mm(0.01);

/// The most faces a mesh is cut into. A mesh that turns between its triangles everywhere - a relief, a scan, a figure -
/// has no faces to pick: a relief of 1 101 709 triangles fell into 95 000 faces of a dozen triangles and 176 000 edges,
/// each named, drawn and searched on every pick. Past this many the mesh is one face, its edges only where it ends.
const MOST_FACES: usize = 10_000;

/// A face a mesh is given: its triangles, and the surface they are known to lie on.
#[derive(Clone, Debug, PartialEq)]
pub struct GivenFace {
    /// Its triangles.
    pub triangles: Vec<TriangleIndex>,
    /// The kind of its surface; `None` where it is not known.
    pub kind: Option<SurfaceKind>,
    /// The axis of a round face.
    pub axis: Option<AxisLine>,
}

/// A BARE MESH LAID OUT AS A BODY: its faces - where the mesh turns by more than [`crate::land::MESH_FACE_ANGLE`] (one
/// face past [`MOST_FACES`] of them), or as given ([`drawn_faces`]) -, each named by its place under a key, its feature
/// edges, their lines and their vertices, and every name it gives - the one laying out of a mesh body, landed by the
/// rebuild ([`crate::land`]) or drawn alone ([`drawn_mesh`]).
pub(crate) struct LaidMesh {
    /// The mesh with its faces and edges.
    pub(crate) built: Built<NameId>,
    /// The edges as they are drawn.
    pub(crate) lines: Vec<EdgeLine>,
    /// The vertices where the edges end.
    pub(crate) vertices: Vec<BodyVertex>,
    /// Every name it gives: its faces' first, then its edges' and vertices'.
    pub(crate) names: Vec<NewName>,
    /// The kinds and the axes of the faces given with them; empty for faces cut by angle.
    pub(crate) kinds: FaceKinds,
}

/// What the faces of a mesh are named by: a key, and the place among the names of that key the first of them takes. Two
/// meshes of one node start apart, so no face of one takes the name of a face of the other.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MeshNames {
    pub(crate) under: NodeKey,
    pub(crate) from: u32,
}

impl MeshNames {
    /// The names of the only mesh of `under`.
    pub(crate) fn alone(under: NodeKey) -> MeshNames {
        MeshNames { under, from: 0 }
    }

    /// The names of the mesh at `place` among the meshes of `under`, each with room for [`MOST_FACES`] faces, so the
    /// names of one do not shift with the count of faces of another.
    pub(crate) fn of_piece(under: NodeKey, place: u32) -> MeshNames {
        MeshNames { under, from: place.saturating_mul(qymcad_value::count32(MOST_FACES)) }
    }

    /// The name of the face at `index` among the faces of the mesh.
    pub(crate) fn face(self, index: usize) -> FaceName {
        let source = NameSource::Index { index: self.from.saturating_add(qymcad_value::count32(index)) };
        FaceName::whole(self.under, FaceRole::Placed, source)
    }
}

/// THE MESH `mesh` LAID OUT AS A BODY cut by angle, its faces named by `names` ([`LaidMesh`]).
///
/// # Errors
///
/// The [`MeshRefusal`] of a face whose triangles the mesh does not hold.
pub(crate) fn laid_mesh(mesh: Mesh, names: MeshNames) -> Result<LaidMesh, MeshRefusal> {
    let mut cut = mesh.faces_by_angle(Angle::degrees(crate::land::MESH_FACE_ANGLE));
    if cut.len() > MOST_FACES {
        cut = vec![mesh.face_of(mesh.triangle_indices().collect())?];
    }
    let faces = cut.iter().map(|face| GivenFace { triangles: face.triangles().to_vec(), kind: None, axis: None });
    let faces = faces.collect();
    laid_faces(mesh, names, faces)
}

/// The mesh `mesh` laid out as a body of the faces `cut`, each named by its place among them under `names`.
///
/// # Errors
///
/// The [`MeshRefusal`] of a face whose triangles the mesh does not hold.
fn laid_faces(mesh: Mesh, names: MeshNames, cut: Vec<GivenFace>) -> Result<LaidMesh, MeshRefusal> {
    let mut given: Vec<NewName> = Vec::new();
    let mut faces: Vec<FaceTriangles<NameId>> = Vec::new();
    let mut kept = KindsKept::default();
    for (index, GivenFace { triangles, kind, axis }) in cut.into_iter().enumerate() {
        let name = names.face(index);
        let id = NameId::of_face(&name);
        given.push(NewName::Face { id, name });
        faces.push(FaceTriangles { name: id, triangles });
        if let Some(kind) = kind {
            kept.surfaces.insert(id, kind);
        }
        if let Some(axis) = axis {
            kept.axes.insert(id, axis);
        }
    }
    let edges = feature_edges(&mesh, &faces, &kept.axes);
    given.extend(edges.names);
    let built = Built::new(mesh, faces, edges.edges)?;
    let kinds = FaceKinds::kept(kept);
    Ok(LaidMesh { built, lines: edges.lines, vertices: edges.vertices, names: given, kinds })
}

/// A BARE MESH DRAWN AS A BODY IS, no document holding it: [`laid_mesh`], its names kept by no table - what a view lays
/// beside the bodies (the table of a machine under the parts brought in).
///
/// # Errors
///
/// The [`MeshRefusal`] of a face whose triangles the mesh does not hold.
pub fn drawn_mesh(mesh: Mesh, names: NodeKey) -> Result<Drawn, MeshRefusal> {
    laid_mesh(mesh, MeshNames::alone(names)).map(drawn)
}

/// A BARE MESH DRAWN AS A BODY OF THE FACES `faces` IS, no document holding it: as [`drawn_mesh`] with the faces and
/// their kinds given, not cut by angle, so its holes and its flat faces are read as those of an exact shape. A
/// triangle in no face is drawn in the mesh and lies in none.
///
/// # Errors
///
/// The [`MeshRefusal`] of a face whose triangles the mesh does not hold.
pub fn drawn_faces(mesh: Mesh, names: NodeKey, faces: Vec<GivenFace>) -> Result<Drawn, MeshRefusal> {
    laid_faces(mesh, MeshNames::alone(names), faces).map(drawn)
}

/// The mesh laid out as it is drawn, its names kept by no table.
fn drawn(laid: LaidMesh) -> Drawn {
    let rounded = chords_inside(&laid.built, &laid.lines, &|_| true);
    Drawn {
        built: Arc::new(laid.built),
        lines: laid.lines.into(),
        vertices: laid.vertices.into(),
        faces: laid.kinds,
        strays: rounded,
        rounded,
    }
}

/// THE FEATURE EDGES of `mesh` cut into `faces`: every run of sides where two faces meet, or where the mesh ends.
/// `axes` are those of the round faces known, the circles of the edges are read about.
pub(crate) fn feature_edges(
    mesh: &Mesh,
    faces: &[FaceTriangles<NameId>],
    axes: &BTreeMap<NameId, AxisLine>,
) -> MeshEdges {
    let mut weld = Weld::new(weld_distance(mesh.bounds()));
    let nodes: Vec<usize> = mesh.vertices().iter().map(|p| weld.node(*p)).collect();
    let points = weld.into_points();
    let face_of = face_of_triangles(mesh, faces);
    let sides = sides_of(mesh, &face_of, &nodes);
    let mut out = MeshEdges { edges: Vec::new(), lines: Vec::new(), vertices: Vec::new(), names: Vec::new() };
    let meetings = lay_runs(by_pairs(&sides), RunsOn { points: &points, axes }, &mut out);
    lay_vertices(meetings, &points, &mut out);
    out
}

/// The face each triangle of the mesh lies in.
fn face_of_triangles(mesh: &Mesh, faces: &[FaceTriangles<NameId>]) -> Vec<Option<NameId>> {
    let mut face_of: Vec<Option<NameId>> = vec![None; mesh.triangles().len()];
    for face in faces {
        for t in &face.triangles {
            if let Some(slot) = usize::try_from(t.get()).ok().and_then(|i| face_of.get_mut(i)) {
                *slot = Some(face.name);
            }
        }
    }
    face_of
}

/// A side of a triangle (between two welded corners) and the face the triangle lies in.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct OnFace {
    side: Side,
    triangle: usize,
    face: NameId,
}

/// The sides of the triangles, the ones between the same two corners together, in the order of the triangles.
fn sides_of(mesh: &Mesh, face_of: &[Option<NameId>], nodes: &[usize]) -> Vec<OnFace> {
    let mut sides: Vec<OnFace> = Vec::with_capacity(mesh.triangles().len().saturating_mul(3));
    for (place, (triangle, face)) in mesh.triangles().iter().zip(face_of).enumerate() {
        let Some(face) = face else { continue };
        let corner = |k: usize| {
            triangle.corners.get(k).and_then(|c| usize::try_from(c.get()).ok()).and_then(|i| nodes.get(i)).copied()
        };
        let (Some(a), Some(b), Some(c)) = (corner(0), corner(1), corner(2)) else { continue };
        let side = |one: usize, other: usize| Side::of(Two { one, other });
        for side in [side(a, b), side(b, c), side(c, a)] {
            if side.low != side.high {
                sides.push(OnFace { side, triangle: place, face: *face });
            }
        }
    }
    sides.sort_unstable();
    sides
}

/// The sides of each pair of faces a side lies between (a face and itself at the rim of an open mesh); a side inside
/// one face, between two triangles of it, is no edge.
fn by_pairs(sides: &[OnFace]) -> BTreeMap<Pair, BTreeSet<Side>> {
    let mut by_pair: BTreeMap<Pair, BTreeSet<Side>> = BTreeMap::new();
    for on in sides.chunk_by(|a, b| a.side == b.side) {
        let pair = match on {
            [one] => Some(Pair::of(Two { one: one.face, other: one.face })),
            [one, other] if one.face == other.face => None,
            [one, other, ..] => Some(Pair::of(Two { one: one.face, other: other.face })),
            [] => None,
        };
        if let (Some(pair), Some(first)) = (pair, on.first()) {
            by_pair.entry(pair).or_default().insert(first.side);
        }
    }
    by_pair
}

/// What the runs are laid on: the welded corners, and the axes of the round faces.
#[derive(Clone, Copy)]
struct RunsOn<'a> {
    points: &'a [Point3],
    axes: &'a BTreeMap<NameId, AxisLine>,
}

/// The edges of the runs of every pair laid into `out`, each named by its pair and its place among the runs of that
/// pair; the edges that end at each welded corner.
fn lay_runs(
    by_pair: BTreeMap<Pair, BTreeSet<Side>>,
    on: RunsOn<'_>,
    out: &mut MeshEdges,
) -> BTreeMap<usize, Vec<MeetingEdge>> {
    let RunsOn { points, axes } = on;
    let mut meetings: BTreeMap<usize, Vec<MeetingEdge>> = BTreeMap::new();
    for (pair, sides) in by_pair {
        let beside: Vec<AxisLine> = [pair.low, pair.high].iter().filter_map(|face| axes.get(face)).copied().collect();
        for (index, chain) in runs(sides).into_iter().enumerate() {
            let run: Vec<Point3> = chain.iter().filter_map(|n| points.get(*n)).copied().collect();
            let name = EdgeName {
                faces: FacePair::of([pair.low, pair.high]),
                ends: EndFaces::of([None, None]),
                index: u16::try_from(index).unwrap_or(u16::MAX),
            };
            let id = NameId::of_edge(&name);
            let Some(edge) = edge_of(id, &run, &beside) else { continue };
            out.names.push(NewName::Edge { id, name });
            out.edges.push(edge);
            // the two faces of the mesh the run lies between, or the one face a border of the mesh ends
            let faces = if pair.low == pair.high { vec![pair.low] } else { vec![pair.low, pair.high] };
            out.lines.push(EdgeLine { name: id, points: run, junction: Junction::Sharp { lean: None }, faces });
            match (chain.first(), chain.last()) {
                (Some(start), Some(end)) if start == end => {
                    meetings.entry(*start).or_default().push(MeetingEdge { edge: id, ends: EdgeEnds::Both });
                }
                (start, end) => {
                    if let Some(node) = start {
                        meetings.entry(*node).or_default().push(MeetingEdge { edge: id, ends: EdgeEnds::Start });
                    }
                    if let Some(node) = end {
                        meetings.entry(*node).or_default().push(MeetingEdge { edge: id, ends: EdgeEnds::Finish });
                    }
                }
            }
        }
    }
    meetings
}

/// The vertices where the runs end laid into `out`, each named by the runs that end there.
fn lay_vertices(meetings: BTreeMap<usize, Vec<MeetingEdge>>, points: &[Point3], out: &mut MeshEdges) {
    for (node, edges) in meetings {
        let Some(at) = points.get(node).copied() else { continue };
        let name = VertexName::of_meetings(&edges, edges.iter().map(|m| m.edge).collect());
        let id = NameId::of_vertex(&name);
        out.names.push(NewName::Vertex { id, name });
        out.vertices.push(BodyVertex { name: id, at, edges });
    }
}

/// The sides of one pair of faces chained end to end: a run goes on through every node where exactly two of its sides
/// meet, so it starts at an end or a branch; the closed loops left after those are walked from their smallest side.
fn runs(sides: BTreeSet<Side>) -> Vec<Vec<usize>> {
    let mut at_node: BTreeMap<usize, Vec<Side>> = BTreeMap::new();
    for side in &sides {
        at_node.entry(side.low).or_default().push(*side);
        at_node.entry(side.high).or_default().push(*side);
    }
    let mut left = sides;
    let starts: Vec<usize> = at_node.iter().filter(|(_, met)| met.len() != 2).map(|(node, _)| *node).collect();
    let mut out = Vec::new();
    for start in starts {
        let from: Vec<Side> = at_node.get(&start).into_iter().flatten().copied().collect();
        for first in from {
            if left.contains(&first) {
                out.push(walk(&mut left, &at_node, start, first));
            }
        }
    }
    while let Some(first) = left.first().copied() {
        out.push(walk(&mut left, &at_node, first.low, first));
    }
    out
}

/// The run that starts at `start` along `first`, taking its sides out of `left`: it goes on through every node where
/// two sides of the pair meet, and ends at an end, a branch, or where it closed.
fn walk(left: &mut BTreeSet<Side>, at_node: &BTreeMap<usize, Vec<Side>>, start: usize, first: Side) -> Vec<usize> {
    let mut run = vec![start];
    let mut at = start;
    let mut side = first;
    loop {
        left.remove(&side);
        at = side.other(at);
        run.push(at);
        let met = at_node.get(&at).map_or(&[][..], Vec::as_slice);
        let next = match met {
            [one, other] => [*one, *other].into_iter().find(|s| left.contains(s)),
            _ => None,
        };
        let Some(next) = next else { break };
        side = next;
    }
    run
}

/// The edge of the display mesh of a run of points: its ends, its middle by length, the way it runs there and its
/// shape beside faces of the axes `beside`.
fn edge_of(name: NameId, run: &[Point3], beside: &[AxisLine]) -> Option<MeshEdge<NameId>> {
    let start = *run.first()?;
    let end = *run.last()?;
    let ChordAt { at: middle, chord } = at_share(run, 0.5)?;
    let tangent: Unit3 = (*run.get(chord + 1)? - *run.get(chord)?).unit()?;
    Some(MeshEdge { name, start, end, middle, tangent, shape: shape_of(run, beside), face_normal: None })
}

/// The shape of the run `run` of corners: a circle about an axis of `beside`, a line, or neither. The line is looked at
/// second: a run of two corners is a line, and no circle is read off one chord.
fn shape_of(run: &[Point3], beside: &[AxisLine]) -> EdgeShape {
    if let Some(circle) = beside.iter().find_map(|axis| circle_of(run, *axis)) {
        return EdgeShape::Circular(circle);
    }
    if in_line(run) { EdgeShape::Straight } else { EdgeShape::Other }
}

/// Whether every corner of `run` stands within [`ON_THE_EDGE`] of the line between its ends.
fn in_line(run: &[Point3]) -> bool {
    let (Some(start), Some(end)) = (run.first(), run.last()) else { return false };
    let Some(line) = Segment3::new(*start, *end - *start) else { return false };
    run.iter().all(|p| line.nearest(*p).distance(*p) <= ON_THE_EDGE.mm)
}

/// THE CIRCLE ABOUT `axis` THE CORNERS `run` STAND ON: each within [`ON_THE_EDGE`] of one height along the axis and of
/// one distance from it. `None` for a run of one chord, for one that stands elsewhere, and for one a chord of which
/// spans a quarter turn or more: the four corners of a square stand on a circle too, and are none.
fn circle_of(run: &[Point3], axis: AxisLine) -> Option<EdgeCircle> {
    if run.len() < 3 {
        return None;
    }
    let way = axis.direction.get();
    let count = qymcad_value::real(run.len());
    let height = |p: &Point3| (*p - axis.origin).dot(way);
    let mean_height = run.iter().map(height).sum::<f64>() / count;
    let radius = run.iter().map(|p| axis.distance(*p)).sum::<f64>() / count;
    let held = |p: &Point3| {
        (height(p) - mean_height).abs() <= ON_THE_EDGE.mm && (axis.distance(*p) - radius).abs() <= ON_THE_EDGE.mm
    };
    let centre = axis.origin + way * mean_height;
    let turn = |chord: &[Point3]| (chord[0] - centre).angle_to(chord[1] - centre).to_radians();
    let short = |chord: &[Point3]| turn(chord) < FRAC_PI_2 - tol::SAME_WAY;
    let round = radius > ON_THE_EDGE.mm && run.iter().all(held) && run.windows(2).all(short);
    round.then_some(EdgeCircle { centre, axis: axis.direction, radius: Length::mm(radius) })
}

/// The point of a line of points at a share of its length from its first point, and the chord it lies on.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ChordAt {
    /// The point.
    pub(crate) at: Point3,
    /// The place of the first point of the chord holding it.
    pub(crate) chord: usize,
}

/// THE POINT OF THE LINE `points` AT `share` OF ITS LENGTH from its first point, on the first chord of some length that
/// reaches it: the one walk along a line of points to a share of it. `None` for a line with no chord of any length.
pub(crate) fn at_share(points: &[Point3], share: f64) -> Option<ChordAt> {
    let wanted = share * points.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>();
    let mut gone = 0.0;
    for (chord, w) in points.windows(2).enumerate() {
        let length = w[0].distance(w[1]);
        if gone + length >= wanted && length > 0.0 {
            return Some(ChordAt { at: w[0].lerp(w[1], ((wanted - gone) / length).clamp(0.0, 1.0)), chord });
        }
        gone += length;
    }
    None
}

/// THE WAY OUT OF THE CORNER two faces of `built` make at `at`, a point of the edge they meet along: in each face the
/// triangle with a side nearest `at` - the face's own side on the edge - and the sum of the two triangles' normals,
/// which face out of the body by their winding (the kernel lays every face outward; a mesh read from a file is trusted
/// as it is wound). `None` for a face with no triangles, or normals that cancel (two faces meeting flat).
pub(crate) fn out_between(built: &Built<NameId>, faces: FacePair, at: Point3) -> Option<Unit3> {
    let mesh = built.mesh();
    let normal_of = |face: NameId| {
        let named = built.faces().iter().find(|f| f.name == face)?;
        let mut best: Option<FaceNear> = None;
        for index in named.face.triangles() {
            let Some(triangle) = mesh.placed(*index) else { continue };
            let Some(normal) = triangle.facet().normal else { continue };
            let [a, b, c] = triangle.corners;
            for side in
                [Segment3::new(a, b - a), Segment3::new(b, c - b), Segment3::new(c, a - c)].into_iter().flatten()
            {
                let distance = side.nearest(at).distance(at);
                if best.is_none_or(|held| distance < held.distance) {
                    best = Some(FaceNear { distance, normal });
                }
            }
        }
        best.map(|near| near.normal)
    };
    let one = normal_of(faces.low())?;
    let other = normal_of(faces.high())?;
    (one.get() + other.get()).unit()
}

/// A face near a point: the distance of its nearest side and the normal of the triangle holding it.
#[derive(Clone, Copy)]
struct FaceNear {
    distance: f64,
    normal: Unit3,
}
