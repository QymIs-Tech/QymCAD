//! A MESH BODY STANDING AGAIN: moved, turned, reflected, copied beside itself, or repeated with the part it belongs to.
//! The one job owned here is "the body a mesh gives where a node puts it": what a node asks is read as for the kernel
//! ([`crate::translate::mesh_stands`]), the mesh is carried by the map ([`qymcad_mesh::Built::transformed`]) and no
//! kernel is asked, so a scan of a million triangles is placed as it is, with no recognition before.
//!
//! A mesh carried keeps the name of every face, edge and vertex, as a solid moved does; a copy beside it names its
//! faces apart, by the face copied and the number of the copy, so a reference finds one of the two. The faces are those
//! of the mesh copied, never cut again: the copies of a relief cost their triangles and nothing more.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use qymcad_doc::{BodySlot, DocState, FeatureKind, Id, NameId, Node, Refusal};
use qymcad_kernel_port::{
    BodyVertex, EdgeLine, EdgeName, EndFaces, FaceKinds, FaceName, FacePair, FaceRole, KernelRefusal, KernelSession,
    MeetingEdge, NameSource, NamedAfter, NewName, NodeKey, OpKind, RefusalReason, Stop, TrialOutcome, VertexName,
};
use qymcad_math::Affine3;
use qymcad_mesh::{Built, FaceTriangles, Mesh, MeshEdge, MeshRefusal, Simplifying, TriangleIndex};

use crate::again::Again;
use crate::ctx::{Ctx, kernel_refusal};
use crate::derived::{BoxMemo, LighterMemo};
use crate::land::{Refused, live_names, notes_of};
use crate::mesh_split::split_trial;
use crate::pass::Pass;
use crate::translate::{CopyOf, MeshStand, MeshStands, Outside, StandsBy, mesh_stands};
use crate::{BodyDerived, BodyKey, Derived, Found, NodeDerived, NodeNote, NodeOutcome, PieceMemo, RebuildRefusal};

/// A body laid, and where it stands.
pub(crate) struct StandsAt {
    pub(crate) key: BodyKey,
    pub(crate) body: BodyDerived,
}

/// The bodies a node made with no kernel, the names its references were carried onto, and what it says of them.
pub(crate) struct Meshes {
    pub(crate) bodies: Vec<StandsAt>,
    pub(crate) found: Vec<Found>,
    pub(crate) notes: Vec<NodeNote>,
}

/// A body where a node puts it, and the names it gives that no table holds yet.
struct Placed {
    body: BodyDerived,
    names: Vec<NewName>,
}

/// THE MESH BODY `body` WHERE `by` PUTS IT, made by the node of the names `node`.
///
/// # Errors
///
/// The [`MeshRefusal`] of a mesh carried past the greatest coordinate.
fn placed(body: &BodyDerived, by: StandsBy, node: NodeKey) -> Result<Placed, MeshRefusal> {
    match by {
        StandsBy::Itself => Ok(Placed { body: body.clone(), names: Vec::new() }),
        StandsBy::Carried(by) => Ok(Placed { body: carried(body, by)?, names: Vec::new() }),
        StandsBy::Copy(CopyOf { by, number }) => named_apart(&carried(body, by)?, CopyName { node, number }),
    }
}

/// The mesh body `body` carried by `by` under its own names.
fn carried(body: &BodyDerived, by: Affine3) -> Result<BodyDerived, MeshRefusal> {
    let line = |line: &EdgeLine| EdgeLine {
        name: line.name,
        points: line.points.iter().map(|at| by.point(*at)).collect(),
        junction: line.junction,
        faces: line.faces.clone(),
    };
    let vertex = |vertex: &BodyVertex| BodyVertex { at: by.point(vertex.at), ..vertex.clone() };
    Ok(BodyDerived {
        built: Arc::new(body.built.transformed(by)?),
        lines: Arc::new(body.lines.iter().map(line).collect()),
        vertices: Arc::new(body.vertices.iter().map(vertex).collect()),
        // a mesh has neither: both are read off the exact surfaces by the kernel
        kinds: FaceKinds::default(),
        normals: Arc::new(BTreeMap::new()),
        lighter: LighterMemo::default(),
        boxes: BoxMemo::default(),
        ..body.clone()
    })
}

/// What the faces of a copy are named by, beside the face copied: the node that copies and the number of the copy.
#[derive(Clone, Copy)]
struct CopyName {
    node: NodeKey,
    number: u16,
}

impl CopyName {
    /// The name of the copy of the face `face`, as the kernel names the faces of a copy it lays.
    fn face(self, face: NameId) -> FaceName {
        let source = NameSource::Name { name: face };
        FaceName { piece: self.number, ..FaceName::whole(self.node, FaceRole::Instance, source) }
    }
}

/// THE BODY `body` WITH ITS FACES NAMED AS THOSE OF THE COPY `copy`, its edges after the faces they run between and its
/// vertices after the edges that end there. The runs of one pair of faces are numbered in the order the body lists
/// them, as the edges of a mesh are ([`crate::mesh_edges`]).
fn named_apart(body: &BodyDerived, copy: CopyName) -> Result<Placed, MeshRefusal> {
    let mut names: Vec<NewName> = Vec::new();
    let mut now: BTreeMap<NameId, NameId> = BTreeMap::new();
    let mut faces: Vec<FaceTriangles<NameId>> = Vec::new();
    for face in body.built.faces() {
        let name = copy.face(face.name);
        let id = NameId::of_face(&name);
        now.insert(face.name, id);
        names.push(NewName::Face { id, name });
        faces.push(FaceTriangles { name: id, triangles: face.face.triangles().to_vec() });
    }
    let mut runs: HashMap<FacePair, u16> = HashMap::new();
    let mut lines: Vec<EdgeLine> = Vec::new();
    for line in body.lines.iter() {
        let beside: Vec<NameId> = line.faces.iter().filter_map(|face| now.get(face)).copied().collect();
        let (Some(first), Some(last)) = (beside.first(), beside.last()) else { continue };
        let pair = FacePair::of([*first, *last]);
        let run = runs.entry(pair).or_default();
        let name = EdgeName { faces: pair, ends: EndFaces::of([None, None]), index: *run };
        *run = run.saturating_add(1);
        let id = NameId::of_edge(&name);
        now.insert(line.name, id);
        names.push(NewName::Edge { id, name });
        lines.push(EdgeLine { name: id, points: line.points.clone(), junction: line.junction, faces: beside });
    }
    let renamed = |edge: &MeshEdge<NameId>| now.get(&edge.name).map(|name| MeshEdge { name: *name, ..edge.clone() });
    let edges = body.built.edges().iter().filter_map(renamed).collect();
    let mut vertices: Vec<BodyVertex> = Vec::new();
    for vertex in body.vertices.iter() {
        let meets = |met: &MeetingEdge| now.get(&met.edge).map(|edge| MeetingEdge { edge: *edge, ends: met.ends });
        let edges: Vec<MeetingEdge> = vertex.edges.iter().filter_map(meets).collect();
        let name = VertexName::of_meetings(&edges, edges.iter().map(|met| met.edge).collect());
        let id = NameId::of_vertex(&name);
        names.push(NewName::Vertex { id, name });
        vertices.push(BodyVertex { name: id, at: vertex.at, edges });
    }
    let coloured = body.face_colours.iter().filter_map(|(face, colour)| now.get(face).map(|id| (*id, *colour)));
    let body = BodyDerived {
        built: Arc::new(Built::new(body.built.mesh().clone(), faces, edges)?),
        lines: Arc::new(lines),
        vertices: Arc::new(vertices),
        face_colours: Arc::new(coloured.collect()),
        ..body.clone()
    };
    Ok(Placed { body, names })
}

/// What a trial of a node on a mesh body gave.
#[derive(Debug)]
pub struct MeshTrial {
    /// The bodies it would land, as one.
    pub outcome: TrialOutcome,
    /// The bodies whose faces the outcome holds under the names they had, so a preview fills what is new alone; none
    /// for a split, whose outcome names nothing but the cut.
    pub had: Vec<BodyKey>,
}

/// WHAT THE NODE `node` OF `state` MAKES OF A MESH BODY, read against `derived`: what a trial of it shows, no kernel at
/// hand - a split ([`crate::mesh_split`]), a move, copies, a reflection, a part repeated. `None` for every other node,
/// which the kernel tries.
///
/// # Errors
///
/// The refusal of what the node reads - a face not found, a datum not placed, a value with a fault -, of a plane that
/// misses the mesh, of copies asked united with it, or of a work `stop` ended.
pub fn mesh_trial(
    state: &DocState,
    derived: &Derived,
    node: Id<Node>,
    stop: &dyn Stop,
) -> Result<Option<MeshTrial>, Refusal> {
    let view = state.view();
    let Some(record) = view.node(node) else { return Ok(None) };
    let outside = Outside::of(state, derived);
    let read = outside.ctx(state, derived);
    let stopped = || stop.asked();
    let lighter = Simplifying { stopped: &stopped, ..read.lighter };
    let ctx = Ctx { standing: derived.standing(node), lighter, ..read };
    if let FeatureKind::SplitBody(f) = &record.kind {
        if !ctx.is_mesh(BodyKey::from(f.source)) {
            return Ok(None);
        }
        return split_trial(&ctx, node, f).map(|outcome| Some(MeshTrial { outcome, had: Vec::new() }));
    }
    let seat = crate::sketch::foreign_seat(view, record, derived.assembly());
    let Some(MeshStands { stands, .. }) = mesh_stands(&ctx, record, seat.as_ref())? else { return Ok(None) };
    let refused = |why| RebuildRefusal::MeshNotPlaced(why).of_node(node);
    let mut bodies = Vec::new();
    for MeshStand { of, by } in &stands {
        if stop.asked() {
            let stopped = KernelRefusal { op: OpKind::Move, reason: RefusalReason::Stopped };
            return Err(kernel_refusal(stopped, node));
        }
        bodies.push(placed(ctx.body(*of)?, *by, node.key()).map_err(refused)?.body);
    }
    let outcome = TrialOutcome { built: together(&bodies).map_err(refused)?, notes: Vec::new() };
    Ok(Some(MeshTrial { outcome, had: stands.into_iter().map(|stand| stand.of).collect() }))
}

/// The meshes of `bodies` as one, each face and edge under its name.
fn together(bodies: &[BodyDerived]) -> Result<Built<NameId>, MeshRefusal> {
    if let [body] = bodies {
        return Ok(Built::clone(&body.built));
    }
    let meshes: Vec<Mesh> = bodies.iter().map(|body| body.built.mesh().clone()).collect();
    let mesh = Mesh::joined(&meshes)?;
    let mut faces = Vec::new();
    let mut edges = Vec::new();
    let mut first: u32 = 0;
    for body in bodies {
        let after = |index: &TriangleIndex| TriangleIndex::new(index.get().saturating_add(first));
        faces.extend(body.built.faces().iter().map(|face| FaceTriangles {
            name: face.name,
            triangles: face.face.triangles().iter().map(after).collect(),
        }));
        edges.extend(body.built.edges().iter().cloned());
        first = first.saturating_add(qymcad_value::count32(body.built.mesh().triangles().len()));
    }
    Built::new(mesh, faces, edges)
}

impl Pass<'_> {
    /// The node `node` derived from what it makes of mesh bodies: each body in its slot, a slot the person deleted left
    /// out; the refusal of what it reads settled as the refusal of a translation.
    pub(crate) fn place_meshes(
        &mut self,
        node: &Node,
        asked: Result<MeshStands, Refusal>,
        kernel: &mut dyn KernelSession,
    ) {
        let id = node.id;
        let MeshStands { stands, found } = match asked {
            Ok(asked) => asked,
            Err(refusal) => {
                self.refuse(id, Refused { refusal, found: Vec::new() }, kernel);
                return;
            }
        };
        let mut bodies = Vec::new();
        for (slot, stand) in (0u32..).map(|index| BodySlot { index }).zip(stands) {
            if node.dropped.contains(&slot) {
                continue;
            }
            // a copy of a million triangles takes tens of milliseconds and a pattern may hold thousands of them
            if (self.stopped)() {
                self.stop(id);
                return;
            }
            let key = BodyKey { node: id, slot };
            match self.stood(stand, key, kernel) {
                Ok(body) => bodies.push(StandsAt { key, body: BodyDerived { owner: node.part, ..body } }),
                Err(refusal) => {
                    self.refuse(id, Refused { refusal, found }, kernel);
                    return;
                }
            }
        }
        self.stand_meshes(node, Meshes { bodies, found, notes: Vec::new() }, kernel);
    }

    /// The body `stand` puts under `into`, its names alive in the table of the pass.
    fn stood(
        &mut self,
        stand: MeshStand,
        into: BodyKey,
        kernel: &mut dyn KernelSession,
    ) -> Result<BodyDerived, Refusal> {
        let node = into.node;
        let from = self.stands_in(node, stand.of);
        // the body under its new key with its owner's mark off, an exact one of a part repeated held under it too
        let held = self.stand_again(Again { from, into }, kernel)?;
        let Placed { body, names } =
            placed(&held, stand.by, node.key()).map_err(|why| RebuildRefusal::MeshNotPlaced(why).of_node(node))?;
        let clash = |clash| RebuildRefusal::NameClash(clash).of_node(node);
        let named = NamedAfter { absorbed: Vec::new(), new_names: names };
        Arc::make_mut(&mut self.names).land(&named, &live_names(&body.built)).map_err(clash)?;
        Ok(body)
    }

    /// THE NODE `node` STANDS WITH THE BODIES `made`, all laid before any stands: a node that failed holds no body. The
    /// bodies its last run made and this one did not are let go.
    pub(crate) fn stand_meshes(&mut self, node: &Node, made: Meshes, kernel: &mut dyn KernelSession) {
        let id = node.id;
        let Meshes { bodies, found, notes: said } = made;
        let outputs: Vec<BodyKey> = bodies.iter().map(|one| one.key).collect();
        for StandsAt { key, body } in bodies {
            self.bodies.insert(key, body);
        }
        self.let_go(id, &outputs.iter().copied().collect::<BTreeSet<BodyKey>>(), kernel);
        self.report.built = self.report.built.saturating_add(1);
        let mut notes = notes_of(&found, &mut self.report, id);
        notes.extend(said);
        let derived = NodeDerived {
            recipe: self.recipe(id),
            outcome: NodeOutcome::Built,
            notes,
            outputs,
            resolved: found,
            pieces: PieceMemo::default(),
            standing: Vec::new(),
        };
        self.nodes.insert(id, derived);
    }
}
