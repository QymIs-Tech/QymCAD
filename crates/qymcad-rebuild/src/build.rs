//! One node built on one kernel session: the build door of the port, then the parting of a result that fell into
//! several solids into the node's slots, then what the person's tools need of every landed body (solid or sheet, the
//! kind of each face, the axis of each round face). The one job owned here is "run a translated node on a session"; it runs on the document's
//! session or on a parcel of a wave alike, so a node builds the same on any thread.
//!
//! An addition and a shell never make pieces of a whole body: a result of more solids than its source is refused with
//! [`RebuildRefusal::BodyInPieces`], and the source is copied under the node's key so the session holds no body the
//! derived data does not show, and the nodes below build on the body as it stood.
//!
//! The pieces of a cut keep their slots across edits: every piece the node had takes the free solid nearest the
//! point it stood at, the node's own slot first; a solid no piece takes gets the next slot, the biggest first; a piece
//! with no solid left loses its slot, and what stood on it turns red.

use std::collections::BTreeMap;

use qymcad_doc::{AnyId, BodySlot, Id, NameId, Node, Refusal, RefusalCode, RefusalPlace};
use qymcad_kernel_port::{
    Answer, BodyKind, BodyOperation, FaceAxis, FaceInfo, Intent, KernelSession, Landed, MoveAsk, PiecesTaken, Question,
    RoleRecipe, RoleSources, SolidIndex, SolidInfo, Stop, SurfaceKind, TakeSolidAsk, Work,
};
use qymcad_math::{AxisLine, Placement, Unit3};

use crate::translate::Parting;
use crate::{BodyKey, PieceAt, PieceMemo, RebuildRefusal, Sheetness};

/// A node ready for the kernel.
#[derive(Clone, Debug)]
pub(crate) struct NodeJob {
    /// The node.
    pub(crate) node: Id<Node>,
    /// Its build request.
    pub(crate) op: BodyOperation,
    /// Whether its result parts into slots.
    pub(crate) parting: Parting,
    /// The slots of its pieces the person deleted: they keep their place among the pieces and are not made.
    pub(crate) dropped: Vec<BodySlot>,
    /// Where its pieces stood after its last build.
    pub(crate) pieces: PieceMemo,
    /// The kernel keys of the bodies it reads, for the parcel it runs in.
    pub(crate) reads: Vec<qymcad_kernel_port::BodyKey>,
    /// Its bodies a file kept and the session holds, slot 0 first: when there are any, they are taken as landed and
    /// the operation is not run ([`taken`]).
    pub(crate) from_file: Vec<BodyKey>,
}

/// One body a node landed.
#[derive(Clone, Debug)]
pub(crate) struct LandedBody {
    /// Its key.
    pub(crate) key: BodyKey,
    /// What the kernel gave back.
    pub(crate) landed: Landed,
    /// A solid or a sheet.
    pub(crate) sheet: Sheetness,
    /// The kind of each face.
    pub(crate) surfaces: BTreeMap<NameId, SurfaceKind>,
    /// The axis of each round face.
    pub(crate) axes: BTreeMap<NameId, AxisLine>,
    /// The normal of each face's surface at the middle of its own bounds.
    pub(crate) normals: BTreeMap<NameId, Unit3>,
}

/// What a node's build gave.
#[derive(Clone, Debug)]
pub(crate) struct NodeBuilt {
    /// The node.
    pub(crate) node: Id<Node>,
    /// Its bodies, slot 0 first, or the refusal.
    pub(crate) result: Result<Vec<LandedBody>, Refusal>,
    /// Where its pieces stand now.
    pub(crate) pieces: PieceMemo,
    /// What the session holds under the node's own key after a refusal.
    pub(crate) held: HeldAfter,
    /// Whether its operation ran, or its bodies a file kept were taken as landed.
    pub(crate) made: Made,
}

/// How a node's bodies came to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Made {
    /// Its operation ran.
    ByOperation,
    /// The bodies a file kept were taken as landed ([`taken`]).
    FromFile,
}

/// What the session holds under a refused node's own key.
#[derive(Clone, Debug)]
pub(crate) enum HeldAfter {
    /// What it held before the build: the refusal came before anything landed.
    AsBefore,
    /// The source the refused result was built on, copied in its place.
    Source(Box<LandedBody>),
    /// Nothing: the refused result was dropped and its source could not be copied in its place.
    Nothing,
}

impl NodeBuilt {
    /// A build refused before anything landed.
    pub(crate) fn refused(job: &NodeJob, refusal: Refusal) -> NodeBuilt {
        NodeBuilt {
            node: job.node,
            result: Err(refusal),
            pieces: job.pieces.clone(),
            held: HeldAfter::AsBefore,
            made: Made::ByOperation,
        }
    }
}

/// The refusal of the kernel, placed at `node`.
fn refused(node: Id<Node>, refusal: qymcad_kernel_port::KernelRefusal) -> Refusal {
    Refusal { cause: RefusalCode::Kernel(refusal), at: RefusalPlace::Record(AnyId::Node(node)) }
}

/// The solids of a held body; an answer of another kind or a refusal counts as one solid, which parts nothing.
fn solids(session: &dyn KernelSession, body: qymcad_kernel_port::BodyKey) -> Vec<SolidInfo> {
    match session.ask(&Question::Solids { body }) {
        Ok(Answer::Solids(list)) => list,
        Ok(_) | Err(_) => Vec::new(),
    }
}

/// How many solids a held body is made of; an answer of another kind or a refusal counts as none, as [`solids`]
/// does.
fn solid_count(session: &dyn KernelSession, body: qymcad_kernel_port::BodyKey) -> usize {
    match session.ask(&Question::SolidCount { body }) {
        Ok(Answer::SolidCount(count)) => usize::try_from(count).unwrap_or(usize::MAX),
        Ok(_) | Err(_) => 0,
    }
}

/// THE BODIES A FILE KEPT, TAKEN AS LANDED: each held body of the node described as its landing - its mesh, its lines,
/// its vertices named - without the node's operation run again. What opening a file of the released program does with
/// the shapes it kept: they were made by these very nodes, and building them again cost 2-20 s on the shipped examples.
fn taken(session: &mut dyn KernelSession, job: &NodeJob) -> NodeBuilt {
    let book = job.op.roles.book.lookup();
    let mut bodies = Vec::with_capacity(job.from_file.len());
    for key in &job.from_file {
        let Ok(kernel) = key.kernel() else { continue };
        match session.describe(kernel, book) {
            Ok(landed) => bodies.push(described(session, *key, landed)),
            Err(refusal) => return NodeBuilt::refused(job, refused(job.node, refusal)),
        }
    }
    NodeBuilt {
        node: job.node,
        result: Ok(bodies),
        pieces: job.pieces.clone(),
        held: HeldAfter::AsBefore,
        made: Made::FromFile,
    }
}

/// Builds `job` on `session`.
pub(crate) fn build(session: &mut dyn KernelSession, job: &NodeJob, stop: &dyn Stop) -> NodeBuilt {
    if !job.from_file.is_empty() {
        return taken(session, job);
    }
    let node = job.node;
    let source_pieces = match job.parting {
        Parting::Parts | Parting::OnePiece => job.op.source.map_or(0, |source| solid_count(session, source)),
        Parting::Whole => 0,
    };
    let landed = match session.apply(&job.op, stop) {
        Ok(landed) => landed,
        Err(refusal) => return NodeBuilt::refused(job, refused(node, refusal)),
    };
    let own = BodyKey::own(node);
    let parts = match job.parting {
        // the place of each solid only where there are pieces to part
        Parting::Parts if source_pieces <= 1 && solid_count(session, job.op.body) >= 2 => solids(session, job.op.body),
        Parting::Parts if source_pieces <= 1 => Vec::new(),
        Parting::OnePiece => {
            let pieces = solid_count(session, job.op.body);
            if pieces > source_pieces.max(1) {
                return passed_through(session, job, pieces, stop);
            }
            Vec::new()
        }
        Parting::Parts | Parting::Whole => Vec::new(),
    };
    if parts.len() < 2 {
        let body = described(session, own, landed);
        return NodeBuilt {
            node,
            result: Ok(vec![body]),
            pieces: PieceMemo::default(),
            held: HeldAfter::AsBefore,
            made: Made::ByOperation,
        };
    }
    part(session, job, &parts, stop)
}

/// A result that left the body in `pieces` pieces, refused: the source copied under the node's own key in its place.
/// When even the copy is refused, the result is dropped and nothing stands for the node.
fn passed_through(session: &mut dyn KernelSession, job: &NodeJob, pieces: usize, stop: &dyn Stop) -> NodeBuilt {
    let node = job.node;
    let refusal = RebuildRefusal::BodyInPieces { pieces }.of_node(node);
    let dropped = |session: &mut dyn KernelSession| {
        session.drop_body(job.op.body);
        NodeBuilt {
            node,
            result: Err(refusal.clone()),
            pieces: job.pieces.clone(),
            held: HeldAfter::Nothing,
            made: Made::ByOperation,
        }
    };
    let Some(source) = job.op.source else { return dropped(session) };
    let copy = BodyOperation {
        body: job.op.body,
        source: Some(source),
        work: Work::Move(MoveAsk { by: Placement::IDENTITY, names: qymcad_kernel_port::MovedNames::Kept }),
        roles: RoleRecipe { node: job.op.roles.node, book: job.op.roles.book.clone(), sources: RoleSources::NodeOnly },
        intent: Intent::Places,
    };
    match session.apply(&copy, stop) {
        Ok(landed) => {
            let body = described(session, BodyKey::own(node), landed);
            NodeBuilt {
                node,
                result: Err(refusal.clone()),
                pieces: job.pieces.clone(),
                held: HeldAfter::Source(Box::new(body)),
                made: Made::ByOperation,
            }
        }
        Err(_) => dropped(session),
    }
}

/// A landed body with what the tools read of it.
pub(crate) fn described(session: &dyn KernelSession, key: BodyKey, landed: Landed) -> LandedBody {
    let sheet = match session.ask(&Question::Kind { body: landed.body }) {
        Ok(Answer::Kind(BodyKind::Sheet)) => Sheetness::Sheet,
        Ok(_) | Err(_) => Sheetness::Solid,
    };
    let faces = match session.ask(&Question::Faces { body: landed.body }) {
        Ok(Answer::Faces(faces)) => faces,
        Ok(_) | Err(_) => Vec::new(),
    };
    let surfaces: BTreeMap<NameId, SurfaceKind> = faces.iter().map(|f| (f.name, f.kind)).collect();
    let normals = faces.iter().filter_map(|f| Some((f.name, f.surface_normal?))).collect();
    let axes = round_axes(&faces);
    LandedBody { key, landed, sheet, surfaces, axes, normals }
}

/// The axis of every round face of a landed body, as the kernel reads it off the exact surface with the faces, so an
/// axis taken from a face (a datum axis, a revolve, a circular pattern, a tangent mate) is read off the derived data the
/// same way with the kernel at hand or not: the trial of a tool translates a node with no kernel. A face the kernel
/// finds no axis of is left out. Read with the faces in one answer: asked face by face, a body of 2000 holes took
/// 6.2 s, 18 times the 0.34 s of 500.
fn round_axes(faces: &[FaceInfo]) -> BTreeMap<NameId, AxisLine> {
    faces
        .iter()
        .filter_map(|f| match f.axis {
            FaceAxis::Axis { axis } => Some((f.name, axis)),
            FaceAxis::NotRound => None,
        })
        .collect()
}

/// The slot of every solid: the pieces the node had take the nearest free solid, the own slot first; the rest get new
/// slots, the biggest first.
fn slots(job: &NodeJob, parts: &[SolidInfo]) -> Vec<Slotted> {
    let mut free: Vec<usize> = (0..parts.len()).collect();
    let mut out: Vec<Slotted> = Vec::new();
    let biggest = |free: &[usize]| {
        free.iter().copied().max_by(|a, b| {
            let va = parts.get(*a).map_or(0.0, |s| s.volume.mm3);
            let vb = parts.get(*b).map_or(0.0, |s| s.volume.mm3);
            va.total_cmp(&vb)
        })
    };
    let mut had = job.pieces.pieces.clone();
    had.sort_by_key(|p| p.slot);
    if had.first().is_none_or(|p| p.slot != BodySlot::OWN) {
        if let Some(first) = biggest(&free) {
            free.retain(|f| *f != first);
            out.push(Slotted { slot: BodySlot::OWN, solid: first });
        }
        had.retain(|p| p.slot != BodySlot::OWN);
    }
    for piece in had {
        let nearest = free.iter().copied().enumerate().min_by(|(_, a), (_, b)| {
            let da = parts.get(*a).map_or(f64::INFINITY, |s| s.centre.distance(piece.at));
            let db = parts.get(*b).map_or(f64::INFINITY, |s| s.centre.distance(piece.at));
            da.total_cmp(&db)
        });
        if let Some((at, solid)) = nearest {
            free.remove(at);
            out.push(Slotted { slot: piece.slot, solid });
        }
    }
    let mut next = out.iter().map(|s| s.slot.index).max().map_or(0, |m| m.saturating_add(1));
    while let Some(solid) = biggest(&free) {
        free.retain(|f| *f != solid);
        out.push(Slotted { slot: BodySlot { index: next }, solid });
        next = next.saturating_add(1);
    }
    out
}

/// The slot of every half of a body split by a plane: its place in the order the kernel lists the solids, back to
/// front along the normal of the plane - the order the released split laid its pieces into the node's bodies
/// (`split_body` sorted them along the normal), which a file of the released program names a half by. By place, not by
/// size: two halves of 6000 mm^3 took their slots by which was the biggest, the upper half of a block split 5 below its
/// top first, and an extrusion after the split joined the upper half where the released program joined the lower.
fn along_the_normal(parts: &[SolidInfo]) -> Vec<Slotted> {
    (0..parts.len()).map(|solid| Slotted { slot: BodySlot { index: qymcad_value::count32(solid) }, solid }).collect()
}

/// A solid given a slot.
#[derive(Clone, Copy)]
struct Slotted {
    slot: BodySlot,
    solid: usize,
}

/// Parts a result of several solids into the node's slots: every other piece taken out of the whole first, the own
/// slot last, since taking it replaces the whole.
fn part(session: &mut dyn KernelSession, job: &NodeJob, parts: &[SolidInfo], stop: &dyn Stop) -> NodeBuilt {
    let node = job.node;
    let whole = job.op.body;
    let assigned = if matches!(job.op.work, Work::SplitBody(_)) { along_the_normal(parts) } else { slots(job, parts) };
    let mut bodies: Vec<LandedBody> = Vec::new();
    let mut own: Option<LandedBody> = None;
    let made = |s: &&Slotted| !job.dropped.contains(&s.slot);
    // a half of a body split by a plane is a body of its own, its pieces of a face named after the whole face, as the
    // released program named them; the pieces of a cut that went right through a body keep the names they carry
    let pieces = if matches!(job.op.work, Work::SplitBody(_)) { PiecesTaken::Whole } else { PiecesTaken::AsCarried };
    let order = assigned
        .iter()
        .filter(|s| s.slot != BodySlot::OWN)
        .chain(assigned.iter().filter(|s| s.slot == BodySlot::OWN))
        .filter(made);
    for slotted in order {
        let key = BodyKey { node, slot: slotted.slot };
        let target = match key.kernel() {
            Ok(target) => target,
            Err(refusal) => return NodeBuilt::refused(job, refusal.of_node(node)),
        };
        let take = BodyOperation {
            body: target,
            source: Some(whole),
            work: Work::TakeSolid(TakeSolidAsk {
                solid: SolidIndex { index: qymcad_value::count32(slotted.solid) },
                pieces,
            }),
            roles: RoleRecipe {
                node: job.op.roles.node,
                book: job.op.roles.book.clone(),
                sources: RoleSources::NodeOnly,
            },
            intent: Intent::Places,
        };
        match session.apply(&take, stop) {
            Ok(landed) => {
                let body = described(session, key, landed);
                if slotted.slot == BodySlot::OWN {
                    own = Some(body);
                } else {
                    bodies.push(body);
                }
            }
            Err(refusal) => return NodeBuilt::refused(job, refused(node, refusal)),
        }
    }
    if job.dropped.contains(&BodySlot::OWN) {
        session.drop_body(whole);
    }
    let pieces = PieceMemo {
        pieces: assigned
            .iter()
            .filter_map(|s| parts.get(s.solid).map(|info| PieceAt { slot: s.slot, at: info.centre }))
            .collect(),
    };
    let mut result: Vec<LandedBody> = own.into_iter().collect();
    bodies.sort_by_key(|b| b.key.slot);
    result.append(&mut bodies);
    NodeBuilt { node, result: Ok(result), pieces, held: HeldAfter::AsBefore, made: Made::ByOperation }
}
