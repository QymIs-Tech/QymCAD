//! One node built on one kernel session: the build door of the port, then the parting of a result that fell into
//! several solids into the node's slots, then what the person's tools need of every landed body (solid or sheet, the
//! kind of each face, the axis of each round face). The one job owned here is "run a translated node on a session"; it
//! runs on the document's session or on a parcel of a wave alike, so a node builds the same on any thread.
//!
//! A part holds as many bodies as its operations leave apart: the pieces of an addition, a cut or an intersection
//! become the node's slots. The pieces keep their slots across edits: every piece the node had takes the free solid
//! nearest the point it stood at, the node's own slot first; a solid no piece takes gets the next slot, the biggest
//! first; a piece with no solid left loses its slot, and what stood on it turns red.

use std::collections::BTreeMap;

use qymcad_doc::{AnyId, BodySlot, Id, NameId, Node, Refusal, RefusalCode, RefusalPlace};
use qymcad_kernel_port::{
    Answer, BodyKind, BodyOperation, FaceAxis, FaceInfo, Intent, KernelSession, Landed, PiecesTaken, Question,
    RoleRecipe, RoleSources, SolidIndex, SolidInfo, Stop, SurfaceKind, TakeSolidAsk, Work,
};
use qymcad_math::{AxisLine, Unit3};

use crate::translate::Parting;
use crate::{BodyKey, PieceAt, PieceMemo, Sheetness};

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
}

impl NodeBuilt {
    /// A build refused before anything landed.
    pub(crate) fn refused(job: &NodeJob, refusal: Refusal) -> NodeBuilt {
        NodeBuilt { node: job.node, result: Err(refusal), pieces: job.pieces.clone() }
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

/// Builds `job` on `session`.
pub(crate) fn build(session: &mut dyn KernelSession, job: &NodeJob, stop: &dyn Stop) -> NodeBuilt {
    let node = job.node;
    // the most solids any body worked on holds: the source, and the bodies set beside it (a clone of a part of several
    // bodies) - a body already of pieces is not parted further, whichever of them it is
    let beside: &[qymcad_kernel_port::BodyKey] = if let Work::Move(ask) = &job.op.work {
        &ask.with
    } else if let Work::Mirror(ask) = &job.op.work {
        &ask.with
    } else {
        &[]
    };
    let source_pieces = match job.parting {
        Parting::Parts => job
            .op
            .source
            .into_iter()
            .chain(beside.iter().copied())
            .map(|body| solid_count(session, body))
            .max()
            .unwrap_or(0),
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
        Parting::Parts | Parting::Whole => Vec::new(),
    };
    if parts.len() < 2 {
        let body = described(session, own, landed);
        let pieces = whole_piece(&body);
        return NodeBuilt { node, result: Ok(vec![body]), pieces };
    }
    part(session, job, &parts, stop)
}

/// THE PIECE OF A NODE THAT CAME OUT WHOLE: its own slot, marked by its face of the least name, so a later build that
/// parts it - the node now meeting a body it stands apart from, after the sketch under it was put on another face, the
/// first node of the part now added to a post - gives the own slot to the piece it made, not to the biggest. Reported
/// behaviour: a rounding on the extrusion of a sketch put on another face lost its edge, and the post the extrusion
/// now stood beside was taken in its place.
///
/// The mark is the rule the kernel marks a solid by (`Question::Solids`): the least of the names of its faces, every
/// face of a landed body being named. It is read off the faces landed rather than asked: the kernel's answer weighs
/// each solid for its centre of mass, work a node that came out whole has no other use for. The place is the middle of
/// the box of its mesh, the nearest-solid fallback a mark not found falls to; a body with no mesh records no piece.
fn whole_piece(body: &LandedBody) -> PieceMemo {
    let built = &body.landed.built;
    let mark = built.faces().iter().map(|face| face.name).min_by_key(|name| name.bits());
    let pieces = built.mesh().bounds().centre().map(|at| PieceAt { slot: BodySlot::OWN, at, mark });
    PieceMemo { pieces: pieces.into_iter().collect() }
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

/// The slot of every solid: each piece the node had takes the free solid bearing its mark - the nearest of them when
/// several bear it - else the nearest free solid, the own slot first; the rest get new slots, the biggest first.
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
        // the nearest of the solids bearing the piece's mark, else the nearest of all to where it stood
        let off =
            |at: usize| free.get(at).and_then(|f| parts.get(*f)).map_or(f64::INFINITY, |s| s.centre.distance(piece.at));
        let bears = |at: &usize| {
            let mark = free.get(*at).and_then(|f| parts.get(*f)).and_then(|s| s.mark);
            piece.mark.is_some() && mark == piece.mark
        };
        let marked = (0..free.len()).filter(bears).min_by(|a, b| off(*a).total_cmp(&off(*b)));
        let nearest = || (0..free.len()).min_by(|a, b| off(*a).total_cmp(&off(*b)));
        if let Some(at) = marked.or_else(nearest) {
            let solid = free.remove(at);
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
            .filter_map(|s| parts.get(s.solid).map(|info| PieceAt { slot: s.slot, at: info.centre, mark: info.mark }))
            .collect(),
    };
    let mut result: Vec<LandedBody> = own.into_iter().collect();
    bodies.sort_by_key(|b| b.key.slot);
    result.append(&mut bodies);
    NodeBuilt { node, result: Ok(result), pieces }
}
