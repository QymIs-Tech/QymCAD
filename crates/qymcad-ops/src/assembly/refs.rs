//! References from one component into another's geometry: a sketch on a face of another part, or the axis of a
//! revolution or a circular pattern along an edge of another part, designed in context. The dependency is a record of
//! its own, listed and breakable, not a silent body id.
//!
//! Remove takes the record by the one delete policy: what read the face through it stays and its rebuild is red. Break
//! freezes what read the face on where the face was last ([`DerivedFacts::face_place`]): every sketch of the consumer
//! seated on the face is seated on a fixed datum plane of its own part, one plane per part however many of its
//! sketches lay on the face, put in the timeline right above the first of them, laid so that the face's frame stays
//! where it was (the same origin, normal and X axis), so freezing moves no curve. An edge is frozen the same way: every
//! node of the consumer whose axis lies along the edge is turned onto a fixed datum axis of its own part, one per
//! part, laid where the edge's axis was last ([`DerivedFacts::edge_facts`]). Then the reference goes. A break is
//! refused only while something reads the geometry and its last place is not known (nothing built yet, or the face no
//! longer planar or found, the edge not found).

use qymcad_doc::Nest;
use qymcad_doc::{
    AnyId, ArrayAxis, AxisDef, AxisOnBody, AxisRec, BodyAxis, BodyRef, ComponentRec, DatumRec, DocView, Edit, Extent,
    ExternalRefRec, ExternalSource, FaceRef, FeatureKind, Id, NameKind, Node, NodePlace, NodeState, PlaneDef, PlaneRec,
    Refusal, RevolveAxis, SketchPlane, SketchRec, Value, XyzValues, held_by,
};
use qymcad_math::{AxisLine, Frame3, Point3, Unit3};
use qymcad_phrase::{Phrase, key};

use super::tree::component;
use super::{at_record, remove_records, seen_world};
use crate::naming::auto_name;
use crate::{Applied, ApplyCtx, Cascade, DerivedFacts, NewExternalRef};

mod sketch;

/// The reference, or the refusal that it is gone.
pub(super) fn reference(view: DocView<'_>, id: Id<ExternalRefRec>) -> Result<&ExternalRefRec, Refusal> {
    view.external_ref(id).ok_or_else(|| Refusal::gone(AnyId::ExternalRef(id)))
}

/// Why a reference may not be added: the consumer is gone, the body read is gone, the body is the consumer's own (no
/// reference is needed to read one's own geometry), or the same reference exists.
pub(super) fn check_add(view: DocView<'_>, new: &NewExternalRef) -> Result<(), Refusal> {
    component(view, new.consumer)?;
    let part = new.source.read_in(view).ok_or_else(|| Refusal::gone(read_record(&new.source)))?;
    if part == new.consumer {
        let words = match new.source {
            ExternalSource::Sketch { .. } => key!("external-ref-own-sketch"),
            ExternalSource::Face { .. } | ExternalSource::Edge { .. } | ExternalSource::Vertex { .. } => {
                key!("external-ref-own-part")
            }
        };
        return Err(at_record(Phrase::new(words), AnyId::Component(new.consumer)));
    }
    if let Some(same) = view.external_refs().iter().find(|r| r.consumer == new.consumer && r.source == new.source) {
        return Err(at_record(Phrase::new(key!("external-ref-exists")), AnyId::ExternalRef(same.id)));
    }
    Ok(())
}

/// The record a reference reads through: the node that makes the body read, or the sketch read.
fn read_record(source: &ExternalSource) -> AnyId {
    match source {
        ExternalSource::Face { body, .. } | ExternalSource::Edge { body, .. } | ExternalSource::Vertex { body, .. } => {
            AnyId::Node(body.node)
        }
        ExternalSource::Sketch { sketch } => AnyId::Sketch(*sketch),
    }
}

/// Adds a reference.
pub(super) fn add(edit: &mut Edit<'_>, new: &NewExternalRef) -> Result<Applied, Refusal> {
    let record = ExternalRefRec { id: edit.new_id(), consumer: new.consumer, source: new.source.clone() };
    let id = edit.external_refs().insert(record)?;
    Ok(Applied::made(AnyId::ExternalRef(id)))
}

/// What of the consumer reads the geometry a reference reads, with the node that holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Reader {
    /// What reads.
    reads: Reads,
    /// The node holding it.
    node: Id<Node>,
    /// The part the node stands in: the consumer or a part inside it.
    part: Id<ComponentRec>,
}

/// What reads a reference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reads {
    /// A sketch seated on the face.
    Sketch(Id<SketchRec>),
    /// The axis of the node (a revolution, a circular pattern) along the edge.
    Axis,
    /// The node takes the face as a profile or runs up to it: nothing to freeze it onto, so a break leaves it red,
    /// asking for the face again.
    Profile,
    /// A datum of the assembly stands on the face, the edge or the vertex: a break leaves it red, asking for its base
    /// again, as a profile.
    Datum,
    /// The node builds from contours of the sketch: a break takes it onto the contours of a copy of the sketch in its
    /// own part.
    Contours,
}

/// A datum plane a face is frozen onto in one part: where it lies in the frame of the part, and the sketches of the part
/// seated on it instead of the face. One plane per part however many of its sketches lay on the face, so the frozen
/// sketches still share one plane, as they shared the face.
#[derive(Clone, Debug, PartialEq)]
struct Frozen {
    /// The first of the part's sketches on the face in the order of building: the plane's node stands right above it.
    first: Reader,
    /// Every sketch of the part on the face, the first included.
    sketches: Vec<Id<SketchRec>>,
    /// A point of the plane: the origin of the face's frame.
    origin: Point3,
    /// The normal of the face.
    normal: Unit3,
}

/// HOW MANY READERS A BREAK OF THE REFERENCE `id` FREEZES: the sketches of its consumer on the face it reads, seated on
/// a frozen datum plane, or the nodes whose axis lies along the edge it reads, turned onto a frozen datum axis; 0 for a
/// reference gone.
#[must_use]
pub fn frozen_by_break(view: DocView<'_>, id: Id<ExternalRefRec>) -> usize {
    view.external_ref(id).map_or(0, |record| readers(view, record).len())
}

/// What of the consumer of `record` reads the geometry it reads, in timeline order: the sketches seated on its face and
/// the nodes taking it as a profile or running up to it, or the nodes whose axis lies along its edge.
fn readers(view: DocView<'_>, record: &ExternalRefRec) -> Vec<Reader> {
    let datum = |node: &Node| {
        DatumRec::held_by(&node.kind).and_then(|datum| datum.read_on(view)).filter(|read| *read == record.source)
    };
    let reads = |node: &Node| match &record.source {
        _ if datum(node).is_some() => Some(Reads::Datum),
        ExternalSource::Face { body, face } => match held_by(&node.kind) {
            Some(AnyId::Sketch(sketch)) => view
                .sketch(sketch)
                .filter(|s| matches!(&s.plane, SketchPlane::Face { body: b, face: f } if b == body && f == face))
                .map(|_| Reads::Sketch(sketch)),
            Some(_) | None => faces_read(&node.kind)
                .iter()
                .any(|read| read.body == *body && read.face == *face)
                .then_some(Reads::Profile),
        },
        ExternalSource::Edge { body, edge } => {
            let along = BodyAxis::Edge(edge.clone());
            axis_on_body(&node.kind).filter(|on| on.body == *body && on.axis == along).map(|_| Reads::Axis)
        }
        ExternalSource::Vertex { .. } => None,
        ExternalSource::Sketch { sketch } => {
            qymcad_doc::foreign_sketches(view, node).contains(sketch).then_some(Reads::Contours)
        }
    };
    view.timeline()
        .in_order()
        .filter(|node| view.components().within(Nest { inner: node.part, outer: record.consumer }))
        .filter_map(|node| reads(node).map(|reads| Reader { reads, node: node.id, part: node.part }))
        .collect()
}

/// THE REFERENCE `consumer` READS `source` THROUGH: the one it holds already, or one made. What a sketch seated on a
/// face of another part and an axis along an edge of another part are both held by.
///
/// # Errors
///
/// The refusal of the store written.
pub(crate) fn held_ref(
    edit: &mut Edit<'_>,
    consumer: Id<ComponentRec>,
    source: ExternalSource,
) -> Result<AnyId, Refusal> {
    if let Some(held) = edit.view().external_refs().iter().find(|r| r.consumer == consumer && r.source == source) {
        return Ok(AnyId::ExternalRef(held.id));
    }
    let id = edit.new_id();
    Ok(AnyId::ExternalRef(edit.external_refs().insert(ExternalRefRec { id, consumer, source })?))
}

/// Whether a component is `root` or stands inside it.
fn within(view: DocView<'_>, root: Id<ComponentRec>) -> impl Fn(Id<ComponentRec>) -> bool + '_ {
    move |component| view.components().within(Nest { inner: component, outer: root })
}

/// The component a reference reads in ([`ExternalSource::read_in`]); `None` for what reads through a node gone.
fn source_part(view: DocView<'_>, record: &ExternalRefRec) -> Option<Id<ComponentRec>> {
    record.source.read_in(view)
}

/// THE REFERENCES THAT TIE `component` TO ANOTHER: those held by it or by a component inside it, read by something of
/// it, into the geometry of a part that stands outside it. What a move of the component by hand asks about first:
/// moved, it would no longer stand where that geometry is ("Unlink?"), and each is broken
/// ([`AssemblyOp::BreakExternalRef`]) when the person unlinks.
///
/// [`AssemblyOp::BreakExternalRef`]: crate::AssemblyOp::BreakExternalRef
#[must_use]
pub fn ties_of(view: DocView<'_>, component: Id<ComponentRec>) -> Vec<Id<ExternalRefRec>> {
    view.external_refs()
        .iter()
        .filter(|r| within(view, component)(r.consumer))
        .filter(|r| source_part(view, r).is_some_and(|part| !within(view, component)(part)))
        // a body built from a sketch of another component is carried onto the sketch wherever its part goes: a move
        // by hand leaves it where the sketch is, and nothing is unlinked
        .filter(|r| !matches!(r.source, ExternalSource::Sketch { .. }))
        .filter(|r| !readers(view, r).is_empty())
        .map(|r| r.id)
        .collect()
}

/// DELETES A COMPONENT, its readers in other components frozen first: every reference into the geometry of the
/// component or of one inside it, held by a component outside it and read, is broken ([`break_ref`]) so what read the
/// face or the edge stands on a datum plane or axis where that geometry was last, as the person asked of a part
/// deleted under a sketch or an axis designed in context; then the component goes by the one delete policy. A
/// reference whose geometry has no known place (never built) is left, and its readers turn red as before. With its
/// dependents asked to go too, nothing is frozen: the readers go with it.
///
/// # Errors
///
/// The refusal of a write of the break or of the delete.
pub(super) fn delete_freezing(
    edit: &mut Edit<'_>,
    ctx: &ApplyCtx<'_>,
    delete: &crate::DeleteComponent,
) -> Result<Applied, Refusal> {
    let facts = ctx.facts;
    let mut applied = Applied::in_place();
    if delete.dependents == Cascade::Alone {
        let view = edit.view().as_view();
        let doomed = delete.component;
        let read: Vec<Id<ExternalRefRec>> = view
            .external_refs()
            .iter()
            .filter(|r| source_part(view, r).is_some_and(within(view, doomed)))
            .filter(|r| !within(view, doomed)(r.consumer))
            .filter(|r| check_break(view, facts, r.id).is_ok())
            .map(|r| r.id)
            .collect();
        for id in read {
            let broken = break_ref(edit, ctx, id)?;
            applied.absorb(broken);
        }
    }
    let gone = remove_records(edit, AnyId::Component(delete.component), delete.dependents)?;
    applied.removed.extend(gone.removed);
    Ok(applied)
}

/// A write of the timeline the references of a part are settled after ([`hold_edge_refs`]): the part, the node written
/// (made or changed; none for a node deleted), and the faces and vertices of other parts the write stopped reading
/// (those of a node deleted, or let go by a change).
pub(crate) struct HoldAfter {
    pub(crate) part: Id<ComponentRec>,
    pub(crate) written: Option<Id<Node>>,
    pub(crate) dropped: Vec<ExternalSource>,
}

/// The faces of other parts `nodes` read, as the references they read them through name them: the faces each takes or
/// runs up to ([`faces_read`]), and the face, the edge or the vertex a datum of an assembly stands on.
pub(crate) fn sources_read<'n>(view: DocView<'_>, nodes: impl Iterator<Item = &'n Node>) -> Vec<ExternalSource> {
    let mut read = Vec::new();
    for node in nodes {
        read.extend(
            faces_read(&node.kind).into_iter().map(|face| ExternalSource::Face { body: face.body, face: face.face }),
        );
        read.extend(DatumRec::held_by(&node.kind).and_then(|datum| datum.read_on(view)));
        read.extend(sketch_sources(view, node));
    }
    read
}

/// THE REFERENCES TO EDGES AND FACES OF OTHER PARTS a part HOLDS, settled after a write of its timeline: one for each
/// edge of another part an axis of a node of the part lies along, and none left that no node reads any more; one for
/// each face of another part the node written takes as a profile or runs up to ([`faces_read`]), and none left to a
/// face the write stopped reading that no node and no sketch of the part reads; the same of a sketch of another
/// component the node written builds from. A face or a sketch reference is made for the node written alone, so a
/// reference broken or removed by hand ([`break_ref`]) is not made again by a write of another node. What the
/// write of a node settles, so a revolution about an edge of another part, or an extrusion of a face of one, is held
/// by its reference as a sketch on a face of another part is. The references made.
///
/// # Errors
///
/// The refusal of the store written.
pub(crate) fn hold_edge_refs(edit: &mut Edit<'_>, after: &HoldAfter) -> Result<Vec<AnyId>, Refusal> {
    let part = after.part;
    let view = edit.view().as_view();
    let across = |body: BodyRef| view.node(body.node).is_some_and(|maker| maker.part != part);
    let face_source = |face: FaceRef| ExternalSource::Face { body: face.body, face: face.face };
    // what the datums of the part (an assembly) read on its parts: each is held while its datum reads it
    let datums: Vec<ExternalSource> = view
        .timeline()
        .in_order()
        .filter(|node| node.part == part)
        .filter_map(|node| DatumRec::held_by(&node.kind).and_then(|datum| datum.read_on(view)))
        .collect();
    let mut edges: Vec<ExternalSource> =
        datums.iter().filter(|source| matches!(source, ExternalSource::Edge { .. })).cloned().collect();
    for node in view.timeline().in_order().filter(|node| node.part == part) {
        if let Some(on) = axis_on_body(&node.kind)
            && let BodyAxis::Edge(edge) = &on.axis
            && across(on.body)
        {
            let source = ExternalSource::Edge { body: on.body, edge: edge.clone() };
            if !edges.contains(&source) {
                edges.push(source);
            }
        }
    }
    // the sketches of other components the node written builds from, as its faces: made for that node alone
    let sketches: Vec<ExternalSource> =
        after.written.and_then(|node| view.node(node)).map(|node| sketch_sources(view, node)).unwrap_or_default();
    let faces: Vec<ExternalSource> = after
        .written
        .and_then(|node| view.node(node))
        .map(|node| faces_read(&node.kind).into_iter().filter(|face| across(face.body)).map(face_source).collect())
        .unwrap_or_default();
    // a face still read by a node, a sketch or a datum of the part keeps its reference, a vertex by a datum
    let read_still = |source: &ExternalSource| {
        if datums.contains(source) {
            return true;
        }
        if let ExternalSource::Sketch { .. } = source {
            return view
                .timeline()
                .in_order()
                .filter(|node| node.part == part)
                .any(|node| sketch_sources(view, node).contains(source));
        }
        let ExternalSource::Face { body, face } = source else { return false };
        let by_node = view
            .timeline()
            .in_order()
            .filter(|node| node.part == part)
            .any(|node| faces_read(&node.kind).iter().any(|read| read.body == *body && read.face == *face));
        let by_sketch = view.timeline().in_order().filter(|node| node.part == part).any(|node| {
            let Some(AnyId::Sketch(sketch)) = held_by(&node.kind) else { return false };
            view.sketch(sketch)
                .is_some_and(|s| matches!(&s.plane, SketchPlane::Face { body: b, face: f } if b == body && f == face))
        });
        by_node || by_sketch
    };
    let dropped = &after.dropped;
    let held = |source: &ExternalSource| view.external_refs().iter().any(|r| r.consumer == part && r.source == *source);
    let mut missing: Vec<ExternalSource> = Vec::new();
    for source in edges.iter().chain(&faces).chain(&datums).chain(&sketches) {
        if !held(source) && !missing.contains(source) {
            missing.push(source.clone());
        }
    }
    let stale: Vec<Id<ExternalRefRec>> = view
        .external_refs()
        .iter()
        .filter(|r| r.consumer == part)
        .filter(|r| match &r.source {
            ExternalSource::Edge { .. } => !edges.contains(&r.source),
            ExternalSource::Face { .. } | ExternalSource::Vertex { .. } | ExternalSource::Sketch { .. } => {
                dropped.contains(&r.source) && !read_still(&r.source)
            }
        })
        .map(|r| r.id)
        .collect();
    let mut made = Vec::new();
    for source in missing {
        made.push(held_ref(edit, part, source)?);
    }
    for id in stale {
        let _removed = remove_records(edit, AnyId::ExternalRef(id), Cascade::Alone)?;
    }
    Ok(made)
}

/// The sketches of other components `node` builds from, as the references that hold them name them.
fn sketch_sources(view: DocView<'_>, node: &Node) -> Vec<ExternalSource> {
    qymcad_doc::foreign_sketches(view, node).into_iter().map(|sketch| ExternalSource::Sketch { sketch }).collect()
}

/// THE FACES OF BODIES A NODE READS that it may read on another part through an external reference: the faces an
/// extrusion, a sweep or a loft takes as profiles and the face an extrusion runs up to. Empty for every other node.
#[must_use]
pub fn faces_read(kind: &FeatureKind) -> Vec<FaceRef> {
    match kind {
        FeatureKind::Prism(f) => {
            let mut faces = f.faces.clone();
            if let Extent::ToFace { body, face, .. } = &f.extent {
                faces.push(FaceRef { body: *body, face: face.clone() });
            }
            faces
        }
        FeatureKind::Sweep(f) => f.faces.clone(),
        FeatureKind::Loft(f) => f.face_sections.iter().map(|section| section.face.clone()).collect(),
        FeatureKind::Sketch(_)
        | FeatureKind::Plane(_)
        | FeatureKind::Point(_)
        | FeatureKind::Axis(_)
        | FeatureKind::Revolve(_)
        | FeatureKind::Primitive(_)
        | FeatureKind::Fillet(_)
        | FeatureKind::Chamfer(_)
        | FeatureKind::Shell(_)
        | FeatureKind::Draft(_)
        | FeatureKind::Hole(_)
        | FeatureKind::Thread(_)
        | FeatureKind::Auger(_)
        | FeatureKind::PushFace(_)
        | FeatureKind::RemoveFace(_)
        | FeatureKind::Thicken(_)
        | FeatureKind::FaceCopy(_)
        | FeatureKind::OffsetSurface(_)
        | FeatureKind::SurfaceReplace(_)
        | FeatureKind::Patch(_)
        | FeatureKind::Stitch(_)
        | FeatureKind::Trim(_)
        | FeatureKind::SplitFace(_)
        | FeatureKind::SplitBody(_)
        | FeatureKind::Mirror(_)
        | FeatureKind::LinearArray(_)
        | FeatureKind::CircularArray(_)
        | FeatureKind::BodyBoolean(_)
        | FeatureKind::Move(_)
        | FeatureKind::Piece(_)
        | FeatureKind::MirrorPart(_)
        | FeatureKind::Instance(_)
        | FeatureKind::CompPattern(_)
        | FeatureKind::Import(_)
        | FeatureKind::MeshPiece(_)
        | FeatureKind::MeshSolid(_)
        | FeatureKind::MeshRecognised(_) => Vec::new(),
    }
}

/// `kind` with the faces it may read on another part let go ([`faces_read`]): its profile faces none, its extent up to a
/// face a length of nought. What the check reads the rest of a node by, so the body of another part a face is taken
/// from lets no other reference of the node through.
pub(crate) fn without_faces_read(kind: &FeatureKind) -> FeatureKind {
    let mut rest = kind.clone();
    match &mut rest {
        FeatureKind::Prism(f) => {
            f.faces.clear();
            if matches!(f.extent, Extent::ToFace { .. }) {
                f.extent = Extent::Length { value: Value::literal(0.0) };
            }
        }
        FeatureKind::Sweep(f) => f.faces.clear(),
        FeatureKind::Loft(f) => f.face_sections.clear(),
        FeatureKind::Sketch(_)
        | FeatureKind::Plane(_)
        | FeatureKind::Point(_)
        | FeatureKind::Axis(_)
        | FeatureKind::Revolve(_)
        | FeatureKind::Primitive(_)
        | FeatureKind::Fillet(_)
        | FeatureKind::Chamfer(_)
        | FeatureKind::Shell(_)
        | FeatureKind::Draft(_)
        | FeatureKind::Hole(_)
        | FeatureKind::Thread(_)
        | FeatureKind::Auger(_)
        | FeatureKind::PushFace(_)
        | FeatureKind::RemoveFace(_)
        | FeatureKind::Thicken(_)
        | FeatureKind::FaceCopy(_)
        | FeatureKind::OffsetSurface(_)
        | FeatureKind::SurfaceReplace(_)
        | FeatureKind::Patch(_)
        | FeatureKind::Stitch(_)
        | FeatureKind::Trim(_)
        | FeatureKind::SplitFace(_)
        | FeatureKind::SplitBody(_)
        | FeatureKind::Mirror(_)
        | FeatureKind::LinearArray(_)
        | FeatureKind::CircularArray(_)
        | FeatureKind::BodyBoolean(_)
        | FeatureKind::Move(_)
        | FeatureKind::Piece(_)
        | FeatureKind::MirrorPart(_)
        | FeatureKind::Instance(_)
        | FeatureKind::CompPattern(_)
        | FeatureKind::Import(_)
        | FeatureKind::MeshPiece(_)
        | FeatureKind::MeshSolid(_)
        | FeatureKind::MeshRecognised(_) => {}
    }
    rest
}

/// THE BODY OF THE EDGE an axis of a revolution or of a circular pattern lies along: the one body of another part a
/// node may read, through an external reference to that edge ([`hold_edge_refs`]). `None` for any other node or axis,
/// and for a pattern whose axis lies on the body it copies: copying a body of another part stays refused.
pub(crate) fn edge_axis_body(kind: &FeatureKind) -> Option<BodyRef> {
    let body = axis_on_body(kind).filter(|on| matches!(on.axis, BodyAxis::Edge(_))).map(|on| on.body)?;
    let copied = matches!(kind, FeatureKind::CircularArray(f) if f.source == body);
    (!copied).then_some(body)
}

/// The axis on a body a node lies its revolution or its circular pattern about; `None` for any other node or axis.
pub(crate) fn axis_on_body(kind: &FeatureKind) -> Option<&AxisOnBody> {
    match kind {
        FeatureKind::Revolve(f) => match &f.axis {
            RevolveAxis::Body(on) => Some(on),
            RevolveAxis::Sketch(_) | RevolveAxis::Line(_) | RevolveAxis::Datum(_) => None,
        },
        FeatureKind::CircularArray(f) => match &f.axis {
            ArrayAxis::Body(on) => Some(on),
            ArrayAxis::PartZ | ArrayAxis::Datum(_) => None,
        },
        FeatureKind::Sketch(_)
        | FeatureKind::Plane(_)
        | FeatureKind::Point(_)
        | FeatureKind::Axis(_)
        | FeatureKind::Prism(_)
        | FeatureKind::Sweep(_)
        | FeatureKind::Loft(_)
        | FeatureKind::Primitive(_)
        | FeatureKind::Fillet(_)
        | FeatureKind::Chamfer(_)
        | FeatureKind::Shell(_)
        | FeatureKind::Draft(_)
        | FeatureKind::Hole(_)
        | FeatureKind::Thread(_)
        | FeatureKind::Auger(_)
        | FeatureKind::PushFace(_)
        | FeatureKind::RemoveFace(_)
        | FeatureKind::Thicken(_)
        | FeatureKind::FaceCopy(_)
        | FeatureKind::OffsetSurface(_)
        | FeatureKind::SurfaceReplace(_)
        | FeatureKind::Patch(_)
        | FeatureKind::Stitch(_)
        | FeatureKind::Trim(_)
        | FeatureKind::SplitFace(_)
        | FeatureKind::SplitBody(_)
        | FeatureKind::Mirror(_)
        | FeatureKind::LinearArray(_)
        | FeatureKind::BodyBoolean(_)
        | FeatureKind::Move(_)
        | FeatureKind::Piece(_)
        | FeatureKind::MirrorPart(_)
        | FeatureKind::Instance(_)
        | FeatureKind::CompPattern(_)
        | FeatureKind::Import(_)
        | FeatureKind::MeshPiece(_)
        | FeatureKind::MeshSolid(_)
        | FeatureKind::MeshRecognised(_) => None,
    }
}

/// A datum axis an edge is frozen onto in one part: where it lies in the frame of the part, and the nodes of the part
/// whose axis lay along the edge. One axis per part, as the frozen plane of a face.
#[derive(Clone, Debug, PartialEq)]
struct FrozenAxis {
    /// The first of the part's nodes along the edge in the order of building: the axis's node stands right above it.
    first: Reader,
    /// Every node of the part along the edge, the first included.
    nodes: Vec<Id<Node>>,
    /// The axis, in the frame of the part.
    line: AxisLine,
}

/// What a break freezes: the datum planes of a face, the datum axes of an edge, or the copies of a sketch, one per
/// part.
enum Freezing {
    /// Planes of a face.
    Planes(Vec<Frozen>),
    /// Axes of an edge.
    Axes(Vec<FrozenAxis>),
    /// Copies of a sketch.
    Sketches(Vec<sketch::FrozenSketch>),
}

/// What the readers of `record` are frozen onto, one per part they stand in: the face or the edge where it was last
/// built, carried from the world into the frame of the part.
///
/// # Errors
///
/// Something reads the geometry and its last place is not known, or the place of a reader's part cannot be found.
fn frozen(view: DocView<'_>, facts: &dyn DerivedFacts, record: &ExternalRefRec) -> Result<Freezing, Refusal> {
    let readers = readers(view, record);
    let Some(first) = readers.first().copied() else { return Ok(Freezing::Planes(Vec::new())) };
    let unknown = |words| {
        let at = match first.reads {
            Reads::Sketch(sketch) => AnyId::Sketch(sketch),
            Reads::Axis | Reads::Profile | Reads::Datum | Reads::Contours => AnyId::Node(first.node),
        };
        at_record(Phrase::new(words), at)
    };
    match &record.source {
        ExternalSource::Face { body, face } => {
            let place = facts.face_place(*body, face).ok_or_else(|| unknown(key!("external-ref-face-not-known")))?;
            let mut planes: Vec<Frozen> = Vec::new();
            for reader in readers {
                let Reads::Sketch(sketch) = reader.reads else { continue };
                if let Some(plane) = planes.iter_mut().find(|p| p.first.part == reader.part) {
                    plane.sketches.push(sketch);
                    continue;
                }
                let part = seen_world(view, facts, AnyId::Component(reader.part))?;
                planes.push(laid_on(reader, sketch, place.frame.moved(part.inverse())));
            }
            Ok(Freezing::Planes(planes))
        }
        ExternalSource::Edge { body, edge } => {
            let facts_of = facts.edge_facts(*body, edge).ok_or_else(|| unknown(key!("external-ref-edge-not-known")))?;
            let world = facts_of.edge.axis();
            let mut axes: Vec<FrozenAxis> = Vec::new();
            for reader in readers.into_iter().filter(|reader| reader.reads == Reads::Axis) {
                if let Some(axis) = axes.iter_mut().find(|a| a.first.part == reader.part) {
                    axis.nodes.push(reader.node);
                    continue;
                }
                let into = seen_world(view, facts, AnyId::Component(reader.part))?.inverse();
                let line =
                    AxisLine { origin: into.point(world.origin), direction: into.rotation.apply_unit(world.direction) };
                axes.push(FrozenAxis { first: reader, nodes: vec![reader.node], line });
            }
            Ok(Freezing::Axes(axes))
        }
        // only a datum point of an assembly reads a vertex, and a break leaves it red, as a profile
        ExternalSource::Vertex { .. } => Ok(Freezing::Planes(Vec::new())),
        ExternalSource::Sketch { sketch } => {
            let world = facts.sketch_plane(*sketch).ok_or_else(|| unknown(key!("external-ref-sketch-not-known")))?;
            let mut copies: Vec<sketch::FrozenSketch> = Vec::new();
            for reader in readers.into_iter().filter(|reader| reader.reads == Reads::Contours) {
                if let Some(copy) = copies.iter_mut().find(|c| c.first.part == reader.part) {
                    copy.nodes.push(reader.node);
                    continue;
                }
                let part = seen_world(view, facts, AnyId::Component(reader.part))?;
                copies.push(sketch::FrozenSketch {
                    first: reader,
                    nodes: vec![reader.node],
                    sketch: *sketch,
                    frame: world.moved(part.inverse()),
                });
            }
            Ok(Freezing::Sketches(copies))
        }
    }
}

/// The datum plane that lays a frame where it stands, for the part of `first`: its origin and normal, not turned. A
/// sketch on a face is seated with no turn, and a sketch on a datum by the same rule turned by the datum's turn: turned
/// by the face's own X, a part turned 30 deg turned the sketch frozen on it 30 deg.
fn laid_on(first: Reader, sketch: Id<SketchRec>, frame: Frame3) -> Frozen {
    Frozen { first, sketches: vec![sketch], origin: frame.origin, normal: frame.normal() }
}

/// A frozen datum plane and the face it stands for.
struct FrozenFace {
    /// The body of the face.
    body: BodyRef,
    /// The face.
    face: qymcad_doc::TopoRef,
    /// The plane the sketches seated on the face move onto.
    frozen: Frozen,
}

/// THE SKETCHES SEATED ON A FACE OF THE BODIES OF `node`, FROZEN WHERE THE FACE WAS LAST, as the node goes with no body
/// under it to hand them on to: every sketch of any part on a face of a body the node made is seated on a datum plane
/// laid where that face was last built ([`DerivedFacts::face_place`]), one plane per face and part, right above the
/// first of them, so the sketch keeps its curves where they stood instead of hanging on a face of a body that is gone.
/// A face whose last place is not known (never built) is left, and its sketches turn red as before. The records made.
///
/// # Errors
///
/// The refusal of a write of a plane, its node or a sketch.
pub(crate) fn freeze_face_readers(
    edit: &mut Edit<'_>,
    facts: &dyn DerivedFacts,
    node: Id<Node>,
) -> Result<Vec<AnyId>, Refusal> {
    let view = edit.view().as_view();
    let mut planes: Vec<FrozenFace> = Vec::new();
    for reader in view.timeline().in_order() {
        let Some(AnyId::Sketch(sketch)) = held_by(&reader.kind) else { continue };
        let Some(SketchPlane::Face { body, face }) = view.sketch(sketch).map(|s| s.plane.clone()) else { continue };
        if body.node != node {
            continue;
        }
        let same = |p: &&mut FrozenFace| p.body == body && p.face == face && p.frozen.first.part == reader.part;
        if let Some(plane) = planes.iter_mut().find(same) {
            plane.frozen.sketches.push(sketch);
            continue;
        }
        let Some(place) = facts.face_place(body, &face) else { continue };
        let part = seen_world(view, facts, AnyId::Component(reader.part))?;
        let first = Reader { reads: Reads::Sketch(sketch), node: reader.id, part: reader.part };
        planes.push(FrozenFace { body, face, frozen: laid_on(first, sketch, place.frame.moved(part.inverse())) });
    }
    let mut made = Vec::new();
    for plane in &planes {
        freeze(edit, &plane.frozen, &mut made)?;
    }
    Ok(made)
}

/// Why a reference may not be broken: it is gone, or something of the consumer reads its geometry and the geometry's
/// last place is not known.
pub(super) fn check_break(view: DocView<'_>, facts: &dyn DerivedFacts, id: Id<ExternalRefRec>) -> Result<(), Refusal> {
    frozen(view, facts, reference(view, id)?).map(drop)
}

/// Breaks a reference: every sketch reading the face is seated on a datum plane frozen where the face was last, every
/// axis along the edge is turned onto a datum axis frozen where the edge was last, every node building from the sketch
/// is taken onto a copy of it in its own part, laid where the sketch was last ([`sketch::freeze_sketch`]); then the
/// reference goes by the one delete policy.
pub(super) fn break_ref(edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>, id: Id<ExternalRefRec>) -> Result<Applied, Refusal> {
    let view = edit.view().as_view();
    let frozen = frozen(view, ctx.facts, reference(view, id)?)?;
    let mut made = Vec::new();
    match &frozen {
        Freezing::Planes(planes) => {
            for one in planes {
                freeze(edit, one, &mut made)?;
            }
        }
        Freezing::Axes(axes) => {
            for one in axes {
                freeze_axis(edit, one, &mut made)?;
            }
        }
        Freezing::Sketches(copies) => {
            for one in copies {
                sketch::freeze_sketch(edit, ctx, one, &mut made)?;
            }
        }
    }
    let removed = remove_records(edit, AnyId::ExternalRef(id), Cascade::Alone)?;
    Ok(Applied { made, removed: removed.removed })
}

/// THE NODE OF A FROZEN DATUM put right above the first reader in the same part (at the start of the timeline for a
/// reader that stands first), named by the next ordinal: what a frozen plane and a frozen axis are both laid by.
fn datum_node(edit: &mut Edit<'_>, first: Reader, kind: FeatureKind) -> Result<Id<Node>, Refusal> {
    let view = edit.view().as_view();
    let above = view.timeline().position(first.node).and_then(|at| at.checked_sub(1));
    let above = above.and_then(|at| view.timeline().order().get(at)).copied();
    let name = auto_name(view, NameKind::Operation);
    let node = Node { id: edit.new_id(), name, kind, part: first.part, state: NodeState::Active };
    match above {
        Some(above) => edit.timeline().insert(node, NodePlace::After(above)),
        None => edit.timeline().insert(node, NodePlace::AtStart),
    }
}

/// Seats the sketches of one part on their frozen datum plane: the plane, its node right above the first of them in
/// the same part, and every sketch moved onto it.
fn freeze(edit: &mut Edit<'_>, frozen: &Frozen, made: &mut Vec<AnyId>) -> Result<(), Refusal> {
    let name = auto_name(edit.view().as_view(), NameKind::Plane);
    let plane = PlaneRec {
        id: edit.new_id(),
        name,
        def: PlaneDef::Manual { origin: frozen.origin, normal: frozen.normal },
        turn: Value::literal(0.0),
    };
    let plane = edit.planes().insert(plane)?;
    let node = datum_node(edit, frozen.first, FeatureKind::Plane(plane))?;
    let mut sketches = edit.sketches();
    for id in &frozen.sketches {
        let sketch = sketches.get_mut(*id).ok_or_else(|| Refusal::gone(AnyId::Sketch(*id)))?;
        sketch.plane = SketchPlane::Datum(plane);
    }
    made.extend([AnyId::Plane(plane), AnyId::Node(node)]);
    Ok(())
}

/// Turns the nodes of one part along an edge onto their frozen datum axis: the axis, its node right above the first of
/// them in the same part, and the axis of every node set to it.
fn freeze_axis(edit: &mut Edit<'_>, frozen: &FrozenAxis, made: &mut Vec<AnyId>) -> Result<(), Refusal> {
    let xyz = |x: f64, y: f64, z: f64| {
        Box::new(XyzValues { x: Value::literal(x), y: Value::literal(y), z: Value::literal(z) })
    };
    let AxisLine { origin, direction } = frozen.line;
    let direction = direction.get();
    let name = auto_name(edit.view().as_view(), NameKind::Axis);
    let axis = AxisRec {
        id: edit.new_id(),
        name,
        def: AxisDef::Manual {
            origin: xyz(origin.x, origin.y, origin.z),
            direction: xyz(direction.x, direction.y, direction.z),
        },
    };
    let axis = edit.axes().insert(axis)?;
    let node = datum_node(edit, frozen.first, FeatureKind::Axis(axis))?;
    for reader in &frozen.nodes {
        let mut kind = edit.timeline().get(*reader).ok_or_else(|| Refusal::gone(AnyId::Node(*reader)))?.kind.clone();
        // only a revolution or a circular pattern reads an axis along an edge ([`axis_on_body`])
        if let FeatureKind::Revolve(f) = &mut kind {
            f.axis = RevolveAxis::Datum(axis);
        } else if let FeatureKind::CircularArray(f) = &mut kind {
            f.axis = ArrayAxis::Datum(axis);
        }
        edit.timeline().replace_kind(*reader, kind)?;
    }
    made.extend([AnyId::Axis(axis), AnyId::Node(node)]);
    Ok(())
}
