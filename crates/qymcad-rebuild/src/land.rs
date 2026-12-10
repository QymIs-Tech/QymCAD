//! What a pass does with the answer of a node's build: its names into the table, its bodies into the derived data,
//! its yellow notes and its references carried onto others into the report; or, on a refusal, the node red with its
//! reason, the body it works on passed through where it has one source, nothing standing for it otherwise. The one
//! job owned here is "land one node".

use std::collections::BTreeMap;
use std::sync::Arc;

use qymcad_doc::{
    FeatureField, FeatureKind, FeatureValue, Id, MeshPieceFeature, NameId, NameTable, Node, Refusal, RefusalCode,
    ValueKey,
};
use qymcad_kernel_port::{FaceRole, KernelSession, LandingNote, NameSource, NeverStop, NewName, RefusalReason};
use qymcad_math::{Affine3, Angle, Rgb};
use qymcad_mesh::{Built, FaceTriangles};

use crate::build::{LandedBody, NodeBuilt, described};
use crate::derived::LighterMemo;
use crate::pass::Pass;
use crate::{
    BodyDerived, BodyKey, EmbeddedFiles, Found, FoundBy, Kept, NodeDerived, NodeFailure, NodeNote, NodeOutcome,
    PieceMemo, Rebound, RebuildRefusal, RebuildReport, ShapeHeld, Sheetness,
};

/// The angle between neighbouring triangles above which a bare mesh body is cut into faces a person can pick: 8 deg,
/// the angle the mesh readers of the program tell the faces of a triangulated file apart by.
const MESH_FACE_ANGLE: f64 = 8.0;

/// Whether a failed node's bodies were lost with the thread that built them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Loss {
    /// The thread that built it ran to its end: the refusal is the node's own, and it stands with no body.
    Own,
    /// They were lost with the thread that built it.
    Lost,
}

/// The yellow notes of the references carried onto others, counted into the report. A reference found by place is
/// noted and counted; one carried onto the other piece of a face is noted as one found by place, as the released
/// program marked it: not the name, so the person is told (reported behaviour: the filter edited, a rounding's
/// references went to the other piece of a wall and the window said nothing). The count of the status line stays the
/// finds by place, as the released one counted them.
pub(crate) fn notes_of(found: &[Found], report: &mut RebuildReport, node: Id<Node>) -> Vec<NodeNote> {
    let mut notes = Vec::new();
    for f in found {
        report.rebinds.push(Rebound { node, was: f.was, now: f.now });
        match f.by {
            FoundBy::Place => {
                report.found_by_place = report.found_by_place.saturating_add(1);
                notes.push(NodeNote::FoundByPlace { was: f.was, now: f.now });
            }
            FoundBy::OtherPiece | FoundBy::Neighbours => notes.push(NodeNote::FoundByPlace { was: f.was, now: f.now }),
            FoundBy::Absorbed | FoundBy::CanonicalEdge | FoundBy::SameRecipe | FoundBy::OnlyFace => {}
        }
    }
    notes
}

/// Adds a note said before the kernel answered: edges of a blend found nowhere join the kernel's own note of the edges
/// it could not take, one line counted out of every edge asked, not two lines counting out of different totals.
fn merge_dropped(notes: &mut Vec<NodeNote>, note: NodeNote) {
    let NodeNote::Landing(LandingNote::EdgesDropped { asked, dropped: lost }) = note else {
        notes.push(note);
        return;
    };
    for kept in notes.iter_mut() {
        if let NodeNote::Landing(LandingNote::EdgesDropped { asked: total, dropped }) = kept {
            // the kernel counted the edges it was sent; the edges found nowhere were asked too
            *total = total.saturating_add(qymcad_value::count32(lost.len()));
            for name in lost {
                if !dropped.contains(&name) {
                    dropped.push(name);
                }
            }
            return;
        }
    }
    notes.push(NodeNote::Landing(LandingNote::EdgesDropped { asked, dropped: lost }));
}

/// Whether the kernel refused a node because the run was asked to stop.
fn stopped_in_kernel(refusal: &Refusal) -> bool {
    matches!(&refusal.cause, RefusalCode::Kernel(kernel) if kernel.reason == RefusalReason::Stopped)
}

/// Whether a node of kind `kind` passes its source through when it is refused: every node that works on one body and
/// leaves one; not a split, nor a boolean of two bodies: refused, a boolean leaves both its inputs standing, as the
/// released program left them when a node failed without ever building. Reported behaviour: a cut refused stood a copy
/// of its base as a body of its own, and both its inputs were taken as used up.
fn passes_its_source(kind: &FeatureKind) -> bool {
    !matches!(kind, FeatureKind::SplitBody(_) | FeatureKind::BodyBoolean(_))
}

/// The names of the faces and edges a body carries.
pub(crate) fn live_names(built: &Built<NameId>) -> Vec<NameId> {
    built.faces().iter().map(|f| f.name).chain(built.edges().iter().map(|e| e.name)).collect()
}

impl Pass<'_> {
    /// Records a refusal of node `id`. A node refused stands with no body, in a run after an edit as in the first
    /// rebuild of an opened file: the body of its last good build would let its dependents build on a shape the
    /// document no longer makes, which the next opening of the file would not find. Bodies lost with the thread that
    /// built them stand with no shape, to be built again by the next run.
    pub(crate) fn fail_kept(&mut self, id: Id<Node>, refusal: Refusal, found: Vec<Found>, loss: Loss) {
        let recipe = self.recipe(id);
        let memo = self.memo;
        let mut outputs = Vec::new();
        if loss == Loss::Lost {
            for key in memo.node(id).map(|n| n.outputs.clone()).unwrap_or_default() {
                if let Some(body) = memo.body(key) {
                    self.bodies.insert(key, BodyDerived { shape: ShapeHeld::None, ..body.clone() });
                    outputs.push(key);
                }
            }
        }
        let kept = match loss {
            Loss::Lost => Kept::Lost,
            Loss::Own => Kept::Nothing,
        };
        self.report.failed.push(NodeFailure { node: id, refusal: refusal.clone() });
        let notes = notes_of(&found, &mut self.report, id);
        let pieces = memo.node(id).map(|n| n.pieces.clone()).unwrap_or_default();
        self.nodes.insert(
            id,
            NodeDerived {
                recipe,
                outcome: NodeOutcome::Failed { refusal, kept },
                notes,
                outputs,
                resolved: found,
                pieces,
                standing: Vec::new(),
            },
        );
    }

    /// Lands the build of one node.
    pub(crate) fn land(&mut self, built: NodeBuilt, kernel: &mut dyn KernelSession, loss: Loss) {
        let id = built.node;
        let found = self.found.remove(&id).unwrap_or_default();
        let said_ahead = self.said_ahead.remove(&id).unwrap_or_default();
        let bodies = match built.result {
            Ok(bodies) => bodies,
            Err(refusal) if stopped_in_kernel(&refusal) => {
                self.stop(id);
                return;
            }
            Err(refusal) => {
                match loss {
                    Loss::Own => self.refuse(id, Refused { refusal, found }, kernel),
                    Loss::Lost => self.fail_kept(id, refusal, found, loss),
                }
                return;
            }
        };
        let Some(part) = self.view().node(id).map(|n| n.part) else { return };
        let mut notes = Vec::new();
        let mut outputs = Vec::new();
        let mut landed = Vec::new();
        for body in bodies {
            let live = live_names(&body.landed.built);
            if let Err(clash) = Arc::make_mut(&mut self.names).land(&body.landed.names, &live) {
                self.fail(id, RebuildRefusal::NameClash(clash).of_node(id), found);
                return;
            }
            notes.extend(body.landed.notes.iter().cloned().map(NodeNote::Landing));
            outputs.push(body.key);
            landed.push(body);
        }
        for body in landed {
            let face_colours = self.colours_of(id, &body);
            self.bodies.insert(
                body.key,
                BodyDerived {
                    built: Arc::new(body.landed.built),
                    sheet: body.sheet,
                    surfaces: Arc::new(body.surfaces),
                    axes: Arc::new(body.axes),
                    normals: Arc::new(body.normals),
                    owner: part,
                    consumed_by: None,
                    shape: ShapeHeld::InKernel,
                    face_colours,
                    lines: Arc::new(body.landed.lines),
                    vertices: Arc::new(body.landed.vertices),
                    lighter: LighterMemo::default(),
                    boxes: crate::derived::BoxMemo::default(),
                },
            );
        }
        let had: Vec<BodyKey> = self.memo.node(id).map(|n| n.outputs.clone()).unwrap_or_default();
        for gone in had.into_iter().filter(|k| !outputs.contains(k)) {
            if let Ok(key) = gone.kernel() {
                kernel.drop_body(key);
            }
            self.bodies.remove(&gone);
        }
        notes.extend(notes_of(&found, &mut self.report, id));
        for note in said_ahead {
            merge_dropped(&mut notes, note);
        }
        self.report.built = self.report.built.saturating_add(1);
        let recipe = self.recipe(id);
        self.nodes.insert(
            id,
            NodeDerived {
                recipe,
                outcome: NodeOutcome::Built,
                notes,
                outputs,
                resolved: found,
                pieces: built.pieces,
                standing: Vec::new(),
            },
        );
    }
}

/// A refusal of a node with the names its references were carried onto.
pub(crate) struct Refused {
    pub(crate) refusal: Refusal,
    pub(crate) found: Vec<Found>,
}

impl Pass<'_> {
    /// A REFUSED NODE passes its source through, as the released program did: the copy of the body it works on stands
    /// as its own, red with the refusal, and the nodes below build on the body as it stood before it - whether or not a
    /// body of an earlier revision stood, so a refusal lands the same after an undo as after a rebuild. A union or an
    /// intersection of two bodies has no one source (a copy of the first took the second out of the part), and a split
    /// makes several bodies, so neither passes anything through: they stand with no body and the nodes reading them are
    /// unbuilt, as after a rebuild from nothing, so the running program and the file opened say alike. Reported
    /// behaviour: a rounding refused again after an edit was undone kept the body it had of the edit. Measured on the
    /// private propeller sample opened: rounding 412 refused by the kernel left nothing, and the six nodes below it
    /// were not built, where the released program showed every one of them.
    pub(crate) fn refuse(&mut self, id: Id<Node>, refused: Refused, kernel: &mut dyn KernelSession) {
        let passes = self.view().node(id).is_some_and(|n| passes_its_source(&n.kind));
        let copy = self.source_copy(id).filter(|_| passes);
        let landed = copy.and_then(|c| kernel.apply(&c.copy, &NeverStop).ok());
        match landed {
            Some(landed) => {
                let body = described(kernel, BodyKey::own(id), landed);
                self.pass_through(id, body, refused, kernel);
            }
            None => self.fail(id, refused.refusal, refused.found),
        }
    }

    /// A node whose result was refused after it landed: red with the refusal, the copy of its source standing as its
    /// own body, so its dependents build on the body as it stood before the node.
    fn pass_through(&mut self, id: Id<Node>, body: LandedBody, refused: Refused, kernel: &mut dyn KernelSession) {
        let Refused { refusal, found } = refused;
        let Some(part) = self.view().node(id).map(|n| n.part) else { return };
        let live = live_names(&body.landed.built);
        if let Err(clash) = Arc::make_mut(&mut self.names).land(&body.landed.names, &live) {
            self.fail_kept(id, RebuildRefusal::NameClash(clash).of_node(id), found, Loss::Lost);
            return;
        }
        let face_colours = self.colours_of(id, &body);
        let own = body.key;
        let had: Vec<BodyKey> = self.memo.node(id).map(|n| n.outputs.clone()).unwrap_or_default();
        for gone in had.into_iter().filter(|k| *k != own) {
            if let Ok(key) = gone.kernel() {
                kernel.drop_body(key);
            }
            self.bodies.remove(&gone);
        }
        self.bodies.insert(
            own,
            BodyDerived {
                built: Arc::new(body.landed.built),
                sheet: body.sheet,
                surfaces: Arc::new(body.surfaces),
                axes: Arc::new(body.axes),
                normals: Arc::new(body.normals),
                owner: part,
                consumed_by: None,
                shape: ShapeHeld::InKernel,
                face_colours,
                lines: Arc::new(body.landed.lines),
                vertices: Arc::new(body.landed.vertices),
                lighter: LighterMemo::default(),
                boxes: crate::derived::BoxMemo::default(),
            },
        );
        self.report.failed.push(NodeFailure { node: id, refusal: refusal.clone() });
        let notes = notes_of(&found, &mut self.report, id);
        let recipe = self.recipe(id);
        self.nodes.insert(
            id,
            NodeDerived {
                recipe,
                outcome: NodeOutcome::Failed { refusal, kept: Kept::PassedThrough },
                notes,
                outputs: vec![own],
                resolved: found,
                pieces: PieceMemo::default(),
                standing: Vec::new(),
            },
        );
    }

    /// The colours single faces of a landed body carry, by name: for an import, the colours its file gives faces by
    /// place, each on the name its face landed as; for any other node, the colours of the bodies it reads, on the
    /// faces that kept their names or are the images of a coloured face (an instance of another part, a copy).
    fn colours_of(&self, id: Id<Node>, body: &LandedBody) -> Arc<BTreeMap<NameId, Rgb>> {
        let live: Vec<NameId> = body.landed.built.faces().iter().map(|f| f.name).collect();
        let mut colours = BTreeMap::new();
        if let Some(FeatureKind::Import(import)) = self.view().node(id).map(|n| &n.kind) {
            for given in &import.face_colours {
                if let Some(read) = body.landed.read_faces.iter().find(|r| r.face == given.face) {
                    colours.insert(read.name, given.colour);
                }
            }
        } else {
            let read: Vec<&BodyDerived> = self
                .graph
                .bodies
                .get(&id)
                .into_iter()
                .flatten()
                .filter_map(|key| self.bodies.get(&self.stands_in(id, *key)))
                .collect();
            for face in &live {
                let from = core::iter::once(*face).chain(image_of(&self.names, *face));
                let found = from.flat_map(|name| read.iter().filter_map(move |s| s.face_colours.get(&name))).next();
                if let Some(colour) = found {
                    colours.insert(*face, *colour);
                }
            }
        }
        Arc::new(colours)
    }
}

/// The face a face is the image of, when the table names it as the image of a face in a copy: an instance of another
/// part, a copy of a pattern, a piece made a part.
fn image_of(names: &NameTable, face: NameId) -> Option<NameId> {
    let name = names.face_name(face)?;
    if let (FaceRole::Instance, NameSource::Name { name }) = (name.role, name.source) { Some(name) } else { None }
}

/// A piece of a mesh file as a mesh body: read by the program's mesh reader, taken at its scale, cut into faces a
/// person can pick, each named after the node and its place, so a reference to a face of the mesh survives a rebuild.
pub(crate) fn mesh_body(
    pass: &mut Pass<'_>,
    node: &Node,
    f: &MeshPieceFeature,
    files: &dyn EmbeddedFiles,
) -> Result<BodyDerived, Refusal> {
    let id = node.id;
    let unread = || RebuildRefusal::MeshPieceUnread { source: f.source }.of_node(id);
    let source = pass.view().source(f.source).ok_or_else(|| crate::ctx::gone(qymcad_doc::AnyId::Source(f.source)))?;
    let mesh = files.piece(source, f.piece).ok_or_else(unread)?;
    let key = ValueKey::Feature(FeatureValue { node: id, field: FeatureField::Scale });
    let scale = pass.state.evaluation.number(&key).map_err(|fault| fault.refusal().at(key.clone()))?;
    let mesh = if (scale - 1.0).abs() > f64::EPSILON {
        mesh.transformed(Affine3::scale(scale)).map_err(|_| unread())?
    } else {
        mesh
    };
    let mut faces: Vec<FaceTriangles<NameId>> = Vec::new();
    for (index, face) in mesh.faces_by_angle(Angle::degrees(MESH_FACE_ANGLE)).into_iter().enumerate() {
        let name = qymcad_kernel_port::FaceName::whole(
            id.key(),
            FaceRole::Placed,
            NameSource::Index { index: qymcad_value::count32(index) },
        );
        let named = NameId::of_face(&name);
        Arc::make_mut(&mut pass.names)
            .intern(&NewName::Face { id: named, name })
            .map_err(|clash| RebuildRefusal::NameClash(clash).of_node(id))?;
        faces.push(FaceTriangles { name: named, triangles: face.triangles().to_vec() });
    }
    let edges = crate::mesh_edges::feature_edges(&mesh, &faces);
    for name in &edges.names {
        Arc::make_mut(&mut pass.names).intern(name).map_err(|clash| RebuildRefusal::NameClash(clash).of_node(id))?;
    }
    let built = Built::new(mesh, faces, edges.edges).map_err(|_| unread())?;
    Ok(BodyDerived {
        built: Arc::new(built),
        sheet: Sheetness::Mesh,
        surfaces: Arc::new(BTreeMap::new()),
        axes: Arc::new(BTreeMap::new()),
        normals: Arc::new(BTreeMap::new()),
        owner: node.part,
        consumed_by: None,
        shape: ShapeHeld::None,
        face_colours: Arc::new(BTreeMap::new()),
        lines: Arc::new(edges.lines),
        vertices: Arc::new(edges.vertices),
        lighter: LighterMemo::default(),
        boxes: crate::derived::BoxMemo::default(),
    })
}
