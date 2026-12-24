//! A MESH BODY SPLIT BY A PLANE: the split of a body whose source has no exact shape. The one job owned here is "the two
//! meshes a split of a mesh gives and the bodies they stand as": the node, its plane and its shift are those of a split
//! of a solid, the cut is the mesh's own ([`qymcad_mesh::Mesh::halves`]), and no kernel is asked.
//!
//! The mesh below the plane is the node's own body and the mesh above it the piece after it, whatever lies apart within
//! either: a scan with loose crumbs would otherwise fall into thousands of bodies, and a slot told by its side of the
//! plane needs no memory of where a piece stood. Each is a mesh body as one read from a file, so either is recognised,
//! made a solid as it is, or left a mesh.

use qymcad_doc::{BodySlot, DocState, FeatureKind, Id, NameId, Node, Refusal, SplitBodyFeature};
use qymcad_kernel_port::{KernelSession, LandingNote, Stop, TrialOutcome};
use qymcad_mesh::{Built, FaceTriangles, MeshHalves, MeshSplitRefusal, Simplifying};

use crate::ctx::Ctx;
use crate::land::{MeshOf, Refused, mesh_laid};
use crate::mesh_edges::MeshNames;
use crate::pass::Pass;
use crate::translate::{Outside, split_plane};
use crate::{
    BodyDerived, BodyKey, Derived, Found, NodeDerived, NodeNote, NodeOutcome, PieceMemo, RebuildRefusal, Sheetness,
};

/// The slot of the mesh above the plane; the one below is the node's own body.
const ABOVE: BodySlot = BodySlot { index: 1 };

/// The two meshes of a split, and the names its plane was carried onto.
struct Split {
    halves: MeshHalves,
    found: Vec<Found>,
}

/// Whether the body `f` splits is a mesh, as `ctx` holds it. A body not built is none: the translation of the split says
/// so in its own words.
fn of_mesh(ctx: &Ctx<'_>, f: &SplitBodyFeature) -> bool {
    ctx.body(BodyKey::from(f.source)).is_ok_and(|body| body.sheet == Sheetness::Mesh)
}

/// The mesh `f` splits, cut by its plane.
fn halves(ctx: &Ctx<'_>, node: Id<Node>, f: &SplitBodyFeature) -> Result<Split, Refusal> {
    let read = split_plane(ctx, node, f)?;
    let body = ctx.body(BodyKey::from(f.source))?;
    let halves = body
        .built
        .mesh()
        .halves(read.plane, ctx.lighter.stopped)
        .map_err(|why| RebuildRefusal::MeshNotSplit(why).of_node(node))?;
    Ok(Split { halves, found: read.found })
}

/// The note of a cut left open; `None` for one closed.
fn left_open(halves: &MeshHalves) -> Option<LandingNote> {
    (halves.unclosed > 0).then(|| LandingNote::CutLeftOpen { ends: qymcad_value::count32(halves.unclosed) })
}

/// WHAT THE NODE `node` OF `state` SPLITS ITS MESH BODY INTO, read against `derived`: what a trial of the split asks, no
/// kernel at hand. Both meshes as one, the faces of the cut alone named, so a preview fills and outlines the cut and not
/// every facet of the mesh. `None` for a node that is no split of a mesh body.
///
/// # Errors
///
/// The refusal of the plane - a face not found, a datum not placed, a value with a fault -, a plane that misses the
/// mesh, or a cut `stop` ended.
pub fn mesh_split_trial(
    state: &DocState,
    derived: &Derived,
    node: Id<Node>,
    stop: &dyn Stop,
) -> Result<Option<TrialOutcome>, Refusal> {
    let Some(FeatureKind::SplitBody(f)) = state.view().node(node).map(|node| &node.kind) else { return Ok(None) };
    let outside = Outside::of(state, derived);
    let read = outside.ctx(state, derived);
    let stopped = || stop.asked();
    let lighter = Simplifying { stopped: &stopped, ..read.lighter };
    let ctx = Ctx { standing: derived.standing(node), lighter, ..read };
    if !of_mesh(&ctx, f) {
        return Ok(None);
    }
    let cut = halves(&ctx, node, f)?.halves;
    let not_taken = |why| RebuildRefusal::MeshNotSplit(MeshSplitRefusal::NotTaken(why)).of_node(node);
    let shown = cut.together().map_err(not_taken)?;
    let face = |slot: BodySlot, triangles| {
        let names = MeshNames::of_piece(node.key(), slot.index);
        FaceTriangles { name: NameId::of_face(&names.face(0)), triangles }
    };
    // a mesh open all round the cut has nothing to close it with
    let mut faces = vec![face(BodySlot::OWN, shown.closing_below), face(ABOVE, shown.closing_above)];
    faces.retain(|face| !face.triangles.is_empty());
    let built = Built::new(shown.mesh, faces, Vec::new()).map_err(not_taken)?;
    Ok(Some(TrialOutcome { built, notes: left_open(&cut).into_iter().collect() }))
}

impl Pass<'_> {
    /// Whether the node `id` splits a mesh body.
    pub(crate) fn splits_a_mesh(&self, id: Id<Node>, f: &SplitBodyFeature) -> bool {
        of_mesh(&self.ctx(&self.names, id), f)
    }

    /// The split of a mesh body derived: each side of the plane a mesh body of its own slot, a slot the person deleted
    /// left out.
    pub(crate) fn split_mesh(&mut self, node: &Node, f: &SplitBodyFeature, kernel: &mut dyn KernelSession) {
        let id = node.id;
        let split = halves(&self.ctx(&self.names, id), id, f);
        let Split { halves, found } = match split {
            Ok(split) => split,
            Err(_) if (self.stopped)() => {
                self.stop(id);
                return;
            }
            Err(refusal) => {
                self.refuse(id, Refused { refusal, found: Vec::new() }, kernel);
                return;
            }
        };
        let open = left_open(&halves);
        let mut bodies = Vec::new();
        let sides = [Side { slot: BodySlot::OWN, mesh: halves.below }, Side { slot: ABOVE, mesh: halves.above }];
        for Side { slot, mesh } in sides.into_iter().filter(|side| !node.dropped.contains(&side.slot)) {
            let names = MeshNames::of_piece(id.key(), slot.index);
            let body = match mesh_laid(self, node, MeshOf { mesh, names }) {
                Ok(Some(body)) => body,
                Ok(None) => {
                    let why = MeshSplitRefusal::NotTaken(qymcad_mesh::MeshRefusal::EmptyFace);
                    self.fail(id, RebuildRefusal::MeshNotSplit(why).of_node(id), found);
                    return;
                }
                Err(refusal) => {
                    self.fail(id, refusal, found);
                    return;
                }
            };
            bodies.push(StandsAt { key: BodyKey { node: id, slot }, body });
        }
        // both laid before either stands: a node that failed holds no body
        let outputs = bodies.iter().map(|one| one.key).collect();
        for StandsAt { key, body } in bodies {
            self.bodies.insert(key, body);
        }
        self.report.built = self.report.built.saturating_add(1);
        let mut notes = crate::land::notes_of(&found, &mut self.report, id);
        notes.extend(open.map(NodeNote::Landing));
        let recipe = self.recipe(id);
        let derived = NodeDerived {
            recipe,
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

/// A side of the plane: the slot it stands in, and its mesh.
struct Side {
    slot: BodySlot,
    mesh: qymcad_mesh::Mesh,
}

/// A piece laid, and where it stands.
struct StandsAt {
    key: BodyKey,
    body: BodyDerived,
}
