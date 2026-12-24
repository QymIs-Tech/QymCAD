//! A MESH BODY SPLIT BY A PLANE: the split of a body whose source has no exact shape. The one job owned here is "the two
//! meshes a split of a mesh gives and the bodies they stand as": the node, its plane and its shift are those of a split
//! of a solid, the cut is the mesh's own ([`qymcad_mesh::Mesh::halves`]), and no kernel is asked.
//!
//! The mesh below the plane is the node's own body and the mesh above it the piece after it, whatever lies apart within
//! either: a scan with loose crumbs would otherwise fall into thousands of bodies, and a slot told by its side of the
//! plane needs no memory of where a piece stood. Each is a mesh body as one read from a file, so either is recognised,
//! made a solid as it is, or left a mesh.

use qymcad_doc::{BodySlot, Id, NameId, Node, Refusal, SplitBodyFeature};
use qymcad_kernel_port::{KernelSession, LandingNote, TrialOutcome};
use qymcad_mesh::{Built, FaceTriangles, MeshHalves, MeshSplitRefusal};

use crate::ctx::Ctx;
use crate::land::{MeshOf, Refused, mesh_laid};
use crate::mesh_edges::MeshNames;
use crate::mesh_placed::{Meshes, StandsAt};
use crate::pass::Pass;
use crate::translate::split_plane;
use crate::{BodyKey, Found, NodeNote, RebuildRefusal};

/// The slot of the mesh above the plane; the one below is the node's own body.
const ABOVE: BodySlot = BodySlot { index: 1 };

/// The two meshes of a split, and the names its plane was carried onto.
struct Split {
    halves: MeshHalves,
    found: Vec<Found>,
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

/// WHAT THE NODE `node` SPLITS ITS MESH BODY INTO by `f`, as a trial of it shows. Both meshes as one, the faces of the
/// cut alone named, so a preview fills and outlines the cut and not every facet of the mesh.
///
/// # Errors
///
/// The refusal of the plane - a face not found, a datum not placed, a value with a fault -, a plane that misses the
/// mesh, or a cut stopped.
pub(crate) fn split_trial(ctx: &Ctx<'_>, node: Id<Node>, f: &SplitBodyFeature) -> Result<TrialOutcome, Refusal> {
    let cut = halves(ctx, node, f)?.halves;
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
    Ok(TrialOutcome { built, notes: left_open(&cut).into_iter().collect() })
}

impl Pass<'_> {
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
        self.stand_meshes(
            node,
            Meshes { bodies, found, notes: open.map(NodeNote::Landing).into_iter().collect() },
            kernel,
        );
    }
}

/// A side of the plane: the slot it stands in, and its mesh.
struct Side {
    slot: BodySlot,
    mesh: qymcad_mesh::Mesh,
}
