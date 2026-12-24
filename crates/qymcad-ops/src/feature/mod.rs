//! The behaviour of the requests of the Part workbench ([`FeatureOp`]) and of every kind of node: its field table, its
//! check, its intent and its cost.
//!
//! - `FeatureBehaviour`: implemented by the payload of every [`FeatureKind`] variant (the behaviour files `profile`,
//!   `finish`, `surface`, `copies`), dispatched by one exhaustive match (`behaviour`). The numbers of a kind with their
//!   specs are the one place a range of a feature field is written; `fields_of` hands them to [`crate::Specs`], so the
//!   field on every keystroke, Apply, the evaluation of each revision and the file reader judge a number by the same
//!   spec.
//! - `check_kind`: THE check of a kind standing at a place: its records are there, it stands in a part, the bodies it
//!   reads are its part's, a cut or an intersection has a body to work on, every number evaluates within its spec, and
//!   the kind's own relations between its numbers and records hold (`values` works the numbers out, a node changed
//!   reading its own new numbers); then, for a kind whose result is the body's to judge, the trial of the node. Create
//!   and Change ask it with the same spec type, so reopening a node reads back exactly what was applied.
//! - `impl Operation for FeatureOp`: step names (a new node's as the released Part named it, `step_name`), effects,
//!   costs, intents, the check; the writes live in `apply` and, for the requests about a body, in `body`.
//!
//! What needs the geometry of a built body (a hole wider than its face, an auger flight not above its shaft, a thread
//! not of its face's size, a revolve axis from an edge or a sketch on a face square to the sketch plane, a split plane
//! that misses the body) cannot be judged from the document: a kind whose check needs it says so (`Trial`), and the
//! check asks the session's trial of the node ([`crate::TrialProbe::try_feature`]) once the records pass. A trial
//! that cannot answer yet (the kernel busy, the body above not built) leaves the node to the door that builds it,
//! whose intent check (a cut removes volume inside its tool) refuses a result that did nothing.

use qymcad_doc::{
    AnyId, BodyRef, Combine, ComponentKind, ComponentRec, DocView, Edit, FeatureCode, FeatureField, FeatureKind, Id,
    Name, NameKind, Node, NodePlace, NodeState, OpName, Refusal, RefusalCode, RefusalPlace, Target, held_by,
};
use qymcad_kernel_port::{Intent, PieceCount, RefusalReason};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_value::ValueSpec;

use crate::naming::{auto_name, operation_name};
use crate::operation::{refused_first, said};
use crate::{
    Applied, ApplyCtx, ChangeFeature, CheckCtx, Cost, FeatureOp, FieldDecl, NewFeature, OpEffect, OpIntent, Operation,
    TrialAnswer,
};

mod apply;
mod body;
mod copies;
mod datum;
mod datum_base;
mod datum_frame;
mod datum_here;
mod datum_reads;
mod finish;
mod holds;
pub(crate) mod profile;
mod sketch_fixed;
pub(crate) use sketch_fixed::fixed_where_it_stands;
mod step_name;
mod surface;
mod table;
mod values;

pub(crate) use apply::apply_feature;
pub(crate) use datum::{Laid, lay, make as make_datum};
pub use datum_base::{DatumBase, DatumOn, datum_base_refusal};
pub use datum_frame::{OffsetBy, OffsetFrom, OffsetLaid, PlacedPlane, face_base, offset_plane};
pub use datum_here::datum_where_it_stands;
pub use datum_here::manual_shape;
pub(crate) use datum_reads::{PastReads, named_reads, past_its_reads};
pub(crate) use holds::kind_holds;
use table::{At, Number, Read, whole};
use values::evaluated;

/// Whether the check of a kind needs the geometry of the body it works on besides the records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Trial {
    /// The records judge the kind whole.
    RecordsSuffice,
    /// What the kind makes depends on the built body (a fillet bigger than its edge allows, a hole wider than its
    /// face, a plane that misses the body): the check asks the session's trial of the node.
    AsksGeometry,
}

/// The behaviour of one kind of node, implemented by the payload of every [`FeatureKind`] variant.
pub(crate) trait FeatureBehaviour {
    /// Every typed number the kind holds as it stands, with its declaration: the kind's field table.
    fn numbers(&self) -> Vec<Number<'_>>;

    /// The kind's own check beyond the spec of each number: the relations between its numbers and its records. Asked
    /// only when every number evaluated within its spec.
    fn relation(&self, _read: &Read<'_>) -> Option<Refusal> {
        None
    }

    /// Whether the check needs the geometry of the body besides the records. Asked only when the records passed.
    fn trial(&self, _read: &Read<'_>) -> Trial {
        Trial::RecordsSuffice
    }

    /// How the tool of the kind meets the body of its part, for a kind that brings a tool.
    fn combine(&self) -> Option<Combine> {
        None
    }

    /// What the kind means to do to its body; `None` for a kind that builds no body (a sketch, a datum, a pattern of
    /// components).
    fn intent(&self) -> Option<Intent>;

    /// How heavy its rebuild is.
    fn cost(&self) -> Cost {
        Cost::Heavy
    }
}

/// The behaviour of a kind: the one exhaustive match over [`FeatureKind`].
pub(crate) fn behaviour(kind: &FeatureKind) -> &dyn FeatureBehaviour {
    match kind {
        FeatureKind::Sketch(id) => id,
        FeatureKind::Plane(id) => id,
        FeatureKind::Point(id) => id,
        FeatureKind::Axis(id) => id,
        FeatureKind::Prism(f) => f,
        FeatureKind::Revolve(f) => f,
        FeatureKind::Sweep(f) => f,
        FeatureKind::Loft(f) => f,
        FeatureKind::Primitive(f) => f,
        FeatureKind::Fillet(f) => f,
        FeatureKind::Chamfer(f) => f,
        FeatureKind::Shell(f) => f,
        FeatureKind::Draft(f) => f,
        FeatureKind::Hole(f) => f,
        FeatureKind::Thread(f) => f,
        FeatureKind::Auger(f) => f,
        FeatureKind::PushFace(f) => f,
        FeatureKind::RemoveFace(f) => f,
        FeatureKind::Thicken(f) => f,
        FeatureKind::FaceCopy(f) => f,
        FeatureKind::OffsetSurface(f) => f,
        FeatureKind::SurfaceReplace(f) => f,
        FeatureKind::Patch(f) => f,
        FeatureKind::Stitch(f) => f,
        FeatureKind::Trim(f) => f,
        FeatureKind::SplitFace(f) => f,
        FeatureKind::SplitBody(f) => f,
        FeatureKind::Mirror(f) => f,
        FeatureKind::LinearArray(f) => f,
        FeatureKind::CircularArray(f) => f,
        FeatureKind::BodyBoolean(f) => f,
        FeatureKind::Move(f) => f,
        FeatureKind::Piece(f) => f,
        FeatureKind::MirrorPart(f) => f,
        FeatureKind::Instance(f) => f,
        FeatureKind::CompPattern(id) => id,
        FeatureKind::Import(f) => f,
        FeatureKind::MeshPiece(f) => f,
        FeatureKind::MeshSolid(f) => f,
        FeatureKind::MeshRecognised(f) => f,
    }
}

/// The field table of a kind as it stands, for [`crate::Specs`].
pub(crate) fn fields_of(kind: &FeatureKind) -> Vec<FieldDecl> {
    behaviour(kind).numbers().into_iter().map(|n| n.decl).collect()
}

/// The spec a field of a kind of `code` takes whatever the kind's choices: the span its behaviour file declares for
/// it. `None` when the kind holds no such field, or when its choices decide the spec (a primitive's radius by its
/// shape, a chamfer's second number a leg or an angle); a node of the kind then answers by its own field table.
pub(crate) fn kind_spec(code: FeatureCode, field: FeatureField) -> Option<ValueSpec> {
    let takes = match code {
        FeatureCode::Prism => profile::prism_takes(field),
        FeatureCode::Revolve => profile::revolve_takes(field),
        FeatureCode::Primitive => profile::primitive_takes(field),
        FeatureCode::Fillet => finish::fillet_takes(field),
        FeatureCode::Chamfer => finish::chamfer_takes(field),
        FeatureCode::Shell => finish::wall_takes(field),
        FeatureCode::Thicken => finish::plate_takes(field),
        FeatureCode::Draft => finish::draft_takes(field),
        FeatureCode::Hole => finish::hole_takes(field),
        FeatureCode::Thread => finish::thread_takes(field),
        FeatureCode::Auger => finish::auger_takes(field),
        FeatureCode::PushFace => finish::push_takes(field),
        FeatureCode::OffsetSurface => surface::offset_surface_takes(field),
        FeatureCode::Stitch => surface::stitch_takes(field),
        FeatureCode::SplitFace | FeatureCode::SplitBody => surface::split_takes(field),
        FeatureCode::LinearArray => copies::linear_array_takes(field),
        FeatureCode::CircularArray => copies::circular_array_takes(field),
        FeatureCode::Move => copies::move_takes(field),
        FeatureCode::Import | FeatureCode::MeshPiece => copies::file_takes(field),
        FeatureCode::MeshSolid => copies::mesh_solid_takes(field),
        FeatureCode::MeshRecognised => copies::recognised_takes(field),
        FeatureCode::Sketch
        | FeatureCode::Plane
        | FeatureCode::Point
        | FeatureCode::Axis
        | FeatureCode::CompPattern
        | FeatureCode::Sweep
        | FeatureCode::Loft
        | FeatureCode::RemoveFace
        | FeatureCode::FaceCopy
        | FeatureCode::SurfaceReplace
        | FeatureCode::Patch
        | FeatureCode::Trim
        | FeatureCode::Mirror
        | FeatureCode::BodyBoolean
        | FeatureCode::Piece
        | FeatureCode::MirrorPart
        | FeatureCode::Instance => None,
    };
    takes.map(|takes| table::spec_of(field, takes))
}

/// What a kind's intent is as an operation's: body work, or records only for a kind that builds no body.
fn kind_intent(kind: &FeatureKind) -> OpIntent {
    behaviour(kind).intent().map_or(OpIntent::Structure, OpIntent::Body)
}

/// The intent of a tool meeting the body of its part: a new body and a join add volume, a cut removes the volume
/// inside its tool (so a cut, a revolve cut or a hole that removes nothing is refused by the door that builds it), an
/// intersection keeps what is inside.
pub(crate) fn combine_intent(combine: Combine) -> Intent {
    match combine {
        Combine::NewBody | Combine::Add(_) => Intent::AddsVolume,
        Combine::Cut(_) => Intent::RemovesVolumeInside,
        Combine::Intersect(_) => Intent::KeepsVolumeInside,
    }
}

/// What a check is above in the order of building: the place a new node is put at, or an existing node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Above {
    /// The place a new node is put at.
    Place(NodePlace),
    /// An existing node.
    Node(Id<Node>),
}

/// Where a kind stands for its check: its part, the node it is (or none yet), and what stands above it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Stand {
    /// The part the node belongs to.
    pub(crate) part: Id<ComponentRec>,
    /// The node, or a node not made yet.
    pub(crate) at: At,
    /// What stands above it.
    pub(crate) above: Above,
}

/// The nodes standing above `above` in the order of building, a place at the bar read at the bar of `part`.
fn nodes_above(view: DocView<'_>, part: Id<ComponentRec>, above: Above) -> Vec<&Node> {
    let timeline = view.timeline();
    let through = match above {
        Above::Node(node) => timeline.position(node),
        Above::Place(NodePlace::AtStart) => Some(0),
        Above::Place(NodePlace::After(anchor)) => timeline.position(anchor).map(|p| p.saturating_add(1)),
        Above::Place(NodePlace::AtBar) => Some(timeline.bar_position(part)),
    };
    timeline.in_order().take(through.unwrap_or(0)).collect()
}

/// THE check of `kind` standing at `stand`: `None` when it may be built there, else why not. The records first; then,
/// for a kind whose result depends on the built body, the trial of the node.
fn check_kind(ctx: &CheckCtx<'_>, kind: &FeatureKind, stand: Stand) -> Option<Refusal> {
    let view = ctx.view;
    let Some(part) = view.component(stand.part) else {
        return Some(Refusal::gone(AnyId::Component(stand.part)));
    };
    let held = held_by(kind);
    if held.is_none() && part.kind == ComponentKind::Assembly {
        return Some(said(Phrase::new(key!("feature-needs-part")), whole(stand.at)));
    }
    let refs = kind.refs();
    if let Some(missing) = refs.ids().find(|id| !view.holds(*id)) {
        return Some(Refusal::gone(missing));
    }
    // an axis along an edge of another part, the faces of another part a profile node takes, and the body of another
    // part a boolean takes as its tool, are read through their external references
    // ([`crate::assembly::edge_axis_body`], [`crate::assembly::faces_read`], [`crate::assembly::boolean_tool_body`]) -
    // of one other part only, which the node's one seat carries from
    let part_of = |b: &BodyRef| view.node(b.node).map(|n| n.part).filter(|part| *part != stand.part);
    let mut across: Vec<BodyRef> = crate::assembly::faces_read(kind).iter().map(|face| face.body).collect();
    across.extend(crate::assembly::edge_axis_body(kind));
    let tool_across = crate::assembly::boolean_tool_body(kind).filter(|body| part_of(body).is_some());
    across.extend(tool_across);
    let mut others: Vec<Id<ComponentRec>> = across.iter().filter_map(part_of).collect();
    others.sort_unstable();
    others.dedup();
    // what the node reads besides those faces and that axis - a path of a sweep, a target of the combine - is read on
    // its own part only: the body of another part a face is taken from passes for the face alone
    let rest = crate::assembly::without_faces_read(kind);
    let rest_across = crate::assembly::edge_axis_body(&rest);
    let rest_refs = rest.refs();
    let reads_rest = rest_refs
        .bodies()
        .iter()
        .filter(|b| Some(**b) != rest_across && Some(**b) != tool_across)
        .any(|b| part_of(b).is_some());
    let reads_other_part = !matches!(kind, FeatureKind::Piece(_)) && (others.len() > 1 || reads_rest);
    if reads_other_part {
        return Some(said(Phrase::new(key!("feature-body-of-other-part")), whole(stand.at)));
    }
    if let Some(record) = held {
        let other = |n: &&Node| !matches!(stand.at, At::Node(id) if id == n.id);
        if view.timeline().in_order().filter(other).any(|n| held_by(&n.kind) == Some(record)) {
            return Some(said(Phrase::new(key!("feature-record-held")), RefusalPlace::Record(record)));
        }
    }
    let behaves = behaviour(kind);
    if let Some(Combine::Cut(Target::PartBody) | Combine::Intersect(Target::PartBody)) = behaves.combine() {
        let has_body = nodes_above(view, stand.part, stand.above)
            .iter()
            .any(|n| n.part == stand.part && n.state == NodeState::Active && held_by(&n.kind).is_none());
        if !has_body {
            return Some(said(Phrase::new(key!("cmd-cut-needs-body")), whole(stand.at)));
        }
    }
    let read = match evaluated(Read::new(view, stand.at, stand.part).of_revision(ctx.revision()), &behaves.numbers()) {
        Ok(read) => read,
        Err(refusal) => return Some(refusal),
    };
    behaves.relation(&read).or_else(|| match behaves.trial(&read) {
        Trial::RecordsSuffice => None,
        Trial::AsksGeometry => tried(ctx, kind, stand),
    })
}

/// The trial of `kind` standing at `stand`, as a refusal. A trial that cannot answer yet ([`TrialAnswer::Busy`],
/// [`TrialAnswer::NotReady`]) does not judge: the node is left to the door that builds it.
fn tried(ctx: &CheckCtx<'_>, kind: &FeatureKind, stand: Stand) -> Option<Refusal> {
    let place = trial_place(ctx.view, stand.above)?;
    match ctx.probe.try_feature(stand.part, place, kind) {
        TrialAnswer::Refused(refusal) => Some(placed(refusal, stand.at)),
        TrialAnswer::Fits | TrialAnswer::Busy | TrialAnswer::NotReady => None,
    }
}

/// WHERE THE TRIAL OF A CHANGE OF `node` PUTS IT: right below the node above it ([`trial_place`]), so the trial of the
/// check and the trial of the preview are one trial, keyed alike. `None` for a node the timeline does not hold.
#[must_use]
pub fn trial_place_of(view: DocView<'_>, node: Id<Node>) -> Option<NodePlace> {
    trial_place(view, Above::Node(node))
}

/// Where the trial puts the node: the place asked for a new node; right below the node above it for an operation
/// replaced, so the trial builds on the body the node itself works on, and first in the timeline for a node that
/// stands first (a primitive or an import, which read nothing built above them, are tried on their own).
fn trial_place(view: DocView<'_>, above: Above) -> Option<NodePlace> {
    match above {
        Above::Place(place) => Some(place),
        Above::Node(node) => {
            let timeline = view.timeline();
            match timeline.position(node)?.checked_sub(1) {
                Some(over) => timeline.order().get(over).copied().map(NodePlace::After),
                None => Some(NodePlace::AtStart),
            }
        }
    }
}

/// A refusal of a trial placed for the kind checked: a refusal of the node as a whole lands on the node, or on the tool
/// for a node not made yet; one the trial placed more precisely keeps its place.
fn placed(refusal: Refusal, at: At) -> Refusal {
    match refusal.at {
        RefusalPlace::Whole => Refusal { cause: refusal.cause, at: whole(at) },
        RefusalPlace::Record(_) | RefusalPlace::Value(_) | RefusalPlace::Input(_) => refusal,
    }
}

/// The kind as the node will hold it: what the request asked, with the counts the program fills itself. A split of a
/// body holds how many pieces it leaves, and that is the body's to say: the trial of the split is asked with the count
/// the request holds (two, the least a split leaves, when it holds fewer), and a trial that leaves another count gives
/// its count to the node. So the count is the one the person saw when applying, and a later edit above that makes
/// the plane miss an arm turns the node red. A trial that cannot answer yet leaves the count asked.
///
/// # Errors
///
/// The trial leaves fewer than two pieces: the plane splits nothing.
pub(crate) fn counted(ctx: &CheckCtx<'_>, kind: &FeatureKind, stand: Stand) -> Result<FeatureKind, Refusal> {
    let FeatureKind::SplitBody(split) = kind else { return Ok(kind.clone()) };
    let mut split = split.clone();
    split.pieces = split.pieces.max(PieceCount::of(2));
    let asked = FeatureKind::SplitBody(split.clone());
    let Some(place) = trial_place(ctx.view, stand.above) else { return Ok(asked) };
    if let TrialAnswer::Refused(Refusal { cause: RefusalCode::Kernel(refusal), .. }) =
        ctx.probe.try_feature(stand.part, place, &asked)
        && let RefusalReason::SplitPieceCount { got, .. } = refusal.reason
    {
        if got < PieceCount::of(2) {
            return Err(said(Phrase::new(key!("split-body-needs-two-pieces")), whole(stand.at)));
        }
        split.pieces = got;
        return Ok(FeatureKind::SplitBody(split));
    }
    Ok(asked)
}

/// The check of a node put into the timeline, with the counts the program fills ([`counted`]).
fn create_refusal(ctx: &CheckCtx<'_>, new: &NewFeature) -> Option<Refusal> {
    if let NodePlace::After(anchor) = new.place
        && ctx.view.node(anchor).is_none()
    {
        return Some(Refusal::gone(AnyId::Node(anchor)));
    }
    // a sketch read from below that cannot come up as it lies is fixed where it stands; one that cannot be is refused
    if let Err(refusal) = sketch_fixed::to_fix(ctx.view, ctx.facts, &new.spec, new.part, new.place) {
        return Some(refusal);
    }
    let stand = Stand { part: new.part, at: At::New, above: Above::Place(new.place) };
    match counted(ctx, &new.spec, stand) {
        Ok(spec) => check_kind(ctx, &spec, stand),
        Err(refusal) => Some(refusal),
    }
}

/// The check of the operation of a node replaced: the node is there, the new operation is of the same kind (a node
/// reopened by its tool comes back as its own kind), and the kind stands where the node stands.
fn change_refusal(ctx: &CheckCtx<'_>, change: &ChangeFeature) -> Option<Refusal> {
    let Some(node) = ctx.view.node(change.node) else {
        return Some(Refusal::gone(AnyId::Node(change.node)));
    };
    if node.kind.code() != change.spec.code() {
        return Some(said(Phrase::new(key!("feature-change-other-kind")), RefusalPlace::Record(AnyId::Node(node.id))));
    }
    let stand = Stand { part: node.part, at: At::Node(node.id), above: Above::Node(node.id) };
    match counted(ctx, &change.spec, stand) {
        Ok(spec) => pieces_changed(node, &spec).or_else(|| check_kind(ctx, &spec, stand)),
        Err(refusal) => Some(refusal),
    }
}

/// The refusal of a change of a split of a body that leaves another number of pieces than the node leaves: the nodes
/// after it stand on its pieces by their slots, and a piece made or taken away by an edit would move them onto other
/// bodies or leave them on none. The split `node` is left as it is; a split of another count is a new node. `None` for
/// any other kind, and for a split whose count stays.
fn pieces_changed(node: &Node, asked: &FeatureKind) -> Option<Refusal> {
    let (FeatureKind::SplitBody(had), FeatureKind::SplitBody(got)) = (&node.kind, asked) else { return None };
    (had.pieces != got.pieces).then(|| {
        let count = |pieces: PieceCount| Arg::count(pieces.pieces);
        said(
            Phrase::new(key!("cmd-split-count-changed")).with("got", count(got.pieces)).with("had", count(had.pieces)),
            RefusalPlace::Record(AnyId::Node(node.id)),
        )
    })
}

impl Operation for FeatureOp {
    fn name(&self, view: &DocView<'_>) -> OpName {
        let view = *view;
        let phrase = match self {
            FeatureOp::Create(new) => Phrase::new(step_name::created(&new.spec)),
            FeatureOp::Change(change) => Phrase::new(key!("op-change-node"))
                .with("name", qymcad_doc::display_name_arg(&view, AnyId::Node(change.node))),
            FeatureOp::NewDatum(_) => Phrase::new(key!("f-operation")),
            FeatureOp::ChangeDatum(change) => Phrase::new(key!("op-change-node"))
                .with("name", qymcad_doc::display_name_arg(&view, AnyId::Node(change.node))),
            FeatureOp::DatumWhereItStands(node) => Phrase::new(key!("op-datum-where-it-stands"))
                .with("name", qymcad_doc::display_name_arg(&view, AnyId::Node(*node))),
            FeatureOp::MoveBody(_) => Phrase::new(key!("op-move-body")),
            FeatureOp::PieceToPart(_) => Phrase::new(key!("act-piece-to-part")),
            FeatureOp::DeleteBody(body) => Phrase::new(key!("op-delete-body"))
                .with("name", qymcad_doc::display_name_arg(&view, AnyId::Node(body.node))),
            FeatureOp::AcceptFoundByPlace(accept) => Phrase::new(key!("op-accept-found-by-place"))
                .with("name", qymcad_doc::display_name_arg(&view, AnyId::Node(accept.node))),
            FeatureOp::SetBodyLook(_) => Phrase::new(key!("op-set-body-look")),
        };
        OpName::new(phrase)
    }

    fn effect(&self) -> OpEffect {
        match self {
            FeatureOp::Create(_)
            | FeatureOp::Change(_)
            | FeatureOp::NewDatum(_)
            | FeatureOp::ChangeDatum(_)
            | FeatureOp::DatumWhereItStands(_)
            | FeatureOp::MoveBody(_)
            | FeatureOp::PieceToPart(_)
            | FeatureOp::DeleteBody(_)
            | FeatureOp::AcceptFoundByPlace(_) => OpEffect::Topology,
            FeatureOp::SetBodyLook(_) => OpEffect::Structure,
        }
    }

    fn cost(&self) -> Cost {
        match self {
            FeatureOp::Create(new) => behaviour(&new.spec).cost(),
            FeatureOp::Change(change) => behaviour(&change.spec).cost(),
            FeatureOp::MoveBody(_)
            | FeatureOp::PieceToPart(_)
            | FeatureOp::DeleteBody(_)
            | FeatureOp::AcceptFoundByPlace(_) => Cost::Heavy,
            FeatureOp::NewDatum(_)
            | FeatureOp::ChangeDatum(_)
            | FeatureOp::DatumWhereItStands(_)
            | FeatureOp::SetBodyLook(_) => Cost::Light,
        }
    }

    fn intent(&self) -> OpIntent {
        match self {
            FeatureOp::Create(new) => kind_intent(&new.spec),
            FeatureOp::Change(change) => kind_intent(&change.spec),
            FeatureOp::MoveBody(_) | FeatureOp::PieceToPart(_) => OpIntent::Body(Intent::Places),
            FeatureOp::NewDatum(_)
            | FeatureOp::ChangeDatum(_)
            | FeatureOp::DatumWhereItStands(_)
            | FeatureOp::DeleteBody(_)
            | FeatureOp::AcceptFoundByPlace(_)
            | FeatureOp::SetBodyLook(_) => OpIntent::Structure,
        }
    }

    fn refusal(&self, ctx: &CheckCtx<'_>) -> Option<Refusal> {
        let view = ctx.view;
        match self {
            FeatureOp::Create(new) => create_refusal(ctx, new),
            FeatureOp::Change(change) => change_refusal(ctx, change),
            FeatureOp::NewDatum(new) => datum::new_refusal(ctx, new),
            FeatureOp::ChangeDatum(change) => datum::change_refusal(ctx, change),
            FeatureOp::DatumWhereItStands(node) => match datum_where_it_stands(view, ctx.facts, *node) {
                Ok(change) => datum::change_refusal(ctx, &change),
                Err(refusal) => Some(refusal),
            },
            FeatureOp::MoveBody(moved) => body::move_refusal(view, moved),
            FeatureOp::PieceToPart(piece) => body::piece_refusal(view, piece),
            FeatureOp::DeleteBody(body) => body::delete_refusal(view, *body),
            FeatureOp::AcceptFoundByPlace(accept) => body::accept_refusal(view, accept),
            FeatureOp::SetBodyLook(look) => body::look_refusal(view, look),
        }
    }

    fn apply(&self, edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal> {
        refused_first(self, edit, ctx)?;
        apply_feature(self, edit, ctx)
    }
}

/// The name a new node of `kind` is given: an operation the first free ordinal among the nodes of its kind of
/// feature ([`operation_name`]), a node of a record the first free ordinal of that record's kind ([`auto_name`]).
pub(crate) fn node_name(view: DocView<'_>, kind: &FeatureKind) -> Name {
    let code = kind.code();
    let kind = name_kind(code);
    if kind == NameKind::Operation { operation_name(view, code) } else { auto_name(view, kind) }
}

/// The kind of automatic name a node of `code` takes: a sketch, a datum and a pattern of components are named as the
/// record they hold, every other node as an operation of its kind.
fn name_kind(code: FeatureCode) -> NameKind {
    match code {
        FeatureCode::Sketch => NameKind::Sketch,
        FeatureCode::Plane => NameKind::Plane,
        FeatureCode::Point => NameKind::Point,
        FeatureCode::Axis => NameKind::Axis,
        FeatureCode::CompPattern => NameKind::CompPattern,
        FeatureCode::Prism
        | FeatureCode::Revolve
        | FeatureCode::Sweep
        | FeatureCode::Loft
        | FeatureCode::Primitive
        | FeatureCode::Fillet
        | FeatureCode::Chamfer
        | FeatureCode::Shell
        | FeatureCode::Draft
        | FeatureCode::Hole
        | FeatureCode::Thread
        | FeatureCode::Auger
        | FeatureCode::PushFace
        | FeatureCode::RemoveFace
        | FeatureCode::Thicken
        | FeatureCode::FaceCopy
        | FeatureCode::OffsetSurface
        | FeatureCode::SurfaceReplace
        | FeatureCode::Patch
        | FeatureCode::Stitch
        | FeatureCode::Trim
        | FeatureCode::SplitFace
        | FeatureCode::SplitBody
        | FeatureCode::Mirror
        | FeatureCode::LinearArray
        | FeatureCode::CircularArray
        | FeatureCode::BodyBoolean
        | FeatureCode::Move
        | FeatureCode::Piece
        | FeatureCode::MirrorPart
        | FeatureCode::Instance
        | FeatureCode::Import
        | FeatureCode::MeshPiece
        | FeatureCode::MeshSolid
        | FeatureCode::MeshRecognised => NameKind::Operation,
    }
}
