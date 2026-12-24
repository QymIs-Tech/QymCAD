//! THE TRANSLATOR from a node of the timeline to the one build request of the kernel port ([`BodyOperation`]). The
//! one job owned here is "say what the kernel builds for a node": every typed number from the revision's evaluation,
//! every body by its derived key, every face and edge by resolving the node's references on the bodies built so far,
//! the intent the node's own operation declares, and the recipe its faces are named after.
//!
//! The rebuild, a trial of a tool and a check ask the same translation, so a node refused here is refused alike
//! everywhere. A node that builds no body (a sketch, a datum, a pattern of components, a piece of a mesh file, whose
//! mesh is its geometry) translates to nothing.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use qymcad_doc::{
    AnyId, BodySlot, Combine as DocCombine, DocState, FeatureKind, Id, NameTable, Node, Record, RefSet, Refusal,
    RefusalPlace, ValueKey,
};
use qymcad_kernel_port::{
    BodyKey as KernelKey, BodyOperation, Combine, Intent, LandingNote, NameBook, NameLookup, RoleRecipe, RoleSources,
    Work,
};
use qymcad_ops::{ChangeFeature, FeatureOp, OpIntent, Operation, PlateAsk};

use crate::chain::Chain;
use crate::ctx::{Ctx, ImportOf, WitnessDesk};
use crate::resolve::Resolved;
use crate::sketch::ForeignSeat;
use crate::{BodyKey, Derived, Found, NodeNote, RebuildRefusal};

mod copies;
pub(crate) use copies::{CopyOf, MeshStand, MeshStands, StandsBy, mesh_stands};
mod counted;
mod finish;
mod helix;
pub(crate) use finish::reach_of;
mod profile;
mod surface;
pub(crate) use surface::split_plane;

/// Whether the result of a node may fall into pieces that become bodies of their own (a cut, an intersection, a
/// split), must stay in as many pieces as its source (an addition, a shell), or stays one body however many solids it
/// holds (a pattern of copies, a mirror, a new body).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Parting {
    /// Its solids become the node's slots.
    Parts,
    /// It stays one body.
    Whole,
}

/// A node translated.
#[derive(Clone, Debug)]
pub(crate) struct Translated {
    /// The build request.
    pub(crate) op: BodyOperation,
    /// The names its references were carried onto.
    pub(crate) found: Vec<Found>,
    /// Whether its result parts into slots.
    pub(crate) parting: Parting,
    /// The slots of its pieces the person deleted ([`qymcad_doc::Node::dropped`]): the result parts as before, these
    /// slots are not made.
    pub(crate) dropped: Vec<BodySlot>,
    /// What the node says before the kernel answers: the picks of a list that were gone.
    pub(crate) notes: Vec<NodeNote>,
}

/// What a translator of one family gives back before the node's own key, intent and roles are added.
pub(crate) struct Asked {
    pub(crate) source: Option<KernelKey>,
    pub(crate) work: Work,
    pub(crate) sources: RoleSources,
    pub(crate) found: Vec<Found>,
    pub(crate) parting: Parting,
    pub(crate) notes: Vec<NodeNote>,
}

impl Asked {
    /// A work on `source` named after the node alone, staying one body.
    pub(crate) fn on(source: Option<KernelKey>, work: Work) -> Asked {
        Asked {
            source,
            work,
            sources: RoleSources::NodeOnly,
            found: Vec::new(),
            parting: Parting::Whole,
            notes: Vec::new(),
        }
    }

    /// The same, saying the edges of a blend that were gone: the rest are built, and the node is yellow with how many
    /// of the asked were left out, as a blend the kernel could not take wholly says it.
    pub(crate) fn lost_edges(mut self, resolved: &Resolved) -> Asked {
        if !resolved.lost.is_empty() {
            let asked = qymcad_value::count32(resolved.names.len() + resolved.lost.len());
            let note = LandingNote::EdgesDropped { asked, dropped: resolved.lost.clone() };
            self.notes.push(NodeNote::Landing(note));
        }
        self
    }

    /// The same, with the notes said before the kernel answers (contours of a profile left out).
    pub(crate) fn noted(mut self, notes: Vec<NodeNote>) -> Asked {
        self.notes.extend(notes);
        self
    }

    /// The same, with the names carried on the way.
    pub(crate) fn found(mut self, found: Vec<Found>) -> Asked {
        self.found.extend(found);
        self
    }

    /// The same, its result parting into slots.
    pub(crate) fn parting(mut self) -> Asked {
        self.parting = Parting::Parts;
        self
    }

    /// The same, parting as the tool's combine says: a cut, an intersection and an addition part their body - a part
    /// holds as many bodies as come apart - a new body stays one body however many solids it holds.
    pub(crate) fn parting_by(mut self, meets: &Meets) -> Asked {
        self.parting = match meets.combine {
            Combine::Cut | Combine::Intersect | Combine::Add => Parting::Parts,
            Combine::NewBody => Parting::Whole,
        };
        self
    }

    /// The same, named by `sources`.
    pub(crate) fn named(mut self, sources: RoleSources) -> Asked {
        self.sources = sources;
        self
    }
}

/// How a tool meets a body, as the kernel reads it, and the body it meets.
pub(crate) struct Meets {
    pub(crate) combine: Combine,
    pub(crate) source: Option<KernelKey>,
}

/// The kernel's combine for a node's combine, with the body the tool meets.
pub(crate) fn meets(ctx: &Ctx<'_>, node: Id<Node>, combine: DocCombine) -> Result<Meets, Refusal> {
    let kernel = match combine {
        DocCombine::NewBody => return Ok(Meets { combine: Combine::NewBody, source: None }),
        // A part with no body yet takes an addition as its first body: adding is the one way a tool of a part begins
        // (no choice of its bar says "a new body"), and refusing it left a fresh part with no way to its first body.
        // Reported behaviour: a box taken in a new part stood refused, "no body of the part".
        DocCombine::Add(qymcad_doc::Target::PartBody) if ctx.target(node).is_err() => {
            return Ok(Meets { combine: Combine::NewBody, source: None });
        }
        DocCombine::Add(_) => Combine::Add,
        DocCombine::Cut(_) => Combine::Cut,
        DocCombine::Intersect(_) => Combine::Intersect,
    };
    let target = ctx.target(node)?;
    Ok(Meets { combine: kernel, source: Some(ctx.held(target)?) })
}

/// The intent a node's own operation declares; a node that builds a body without declaring one is judged by its
/// faces only.
fn intent_of(node: &Node) -> Intent {
    match FeatureOp::Change(Box::new(ChangeFeature { node: node.id, spec: node.kind.clone() })).intent() {
        OpIntent::Body(intent) => intent,
        OpIntent::SetsValue { .. } | OpIntent::Solves | OpIntent::Structure => Intent::ChangesFaces,
    }
}

/// Refuses a node that reads a body of another part, except a piece made a part, which reads the part it came from,
/// and the axis along an edge of another part ([`crate::sketch::foreign_read`]), which its external reference holds.
fn isolation(ctx: &Ctx<'_>, node: &Node) -> Result<(), Refusal> {
    if matches!(node.kind, FeatureKind::Piece(_)) {
        return Ok(());
    }
    let across = crate::sketch::foreign_read(ctx.view, node);
    let mut refs = RefSet::new();
    node.refs(&mut refs);
    for body in refs.bodies().iter().filter(|body| Some(**body) != across) {
        let maker = ctx.view.node(body.node).ok_or_else(|| crate::ctx::gone(AnyId::Node(body.node)))?;
        if maker.part != node.part {
            return Err(RebuildRefusal::InputOtherPart { maker: body.node }.of_node(node.id));
        }
    }
    Ok(())
}

/// THE TRANSLATION of a node, or `None` for a node that builds no body through the kernel.
pub(crate) fn translate(ctx: &Ctx<'_>, node: &Node, seat: Option<&ForeignSeat>) -> Result<Option<Translated>, Refusal> {
    isolation(ctx, node)?;
    let id = node.id;
    let asked = match &node.kind {
        FeatureKind::Sketch(_)
        | FeatureKind::Plane(_)
        | FeatureKind::Point(_)
        | FeatureKind::Axis(_)
        | FeatureKind::CompPattern(_)
        | FeatureKind::MeshPiece(_) => return Ok(None),
        FeatureKind::Prism(f) => profile::prism(ctx, node, f, seat)?,
        FeatureKind::Revolve(f) => profile::revolve(ctx, id, f, seat)?,
        FeatureKind::Sweep(f) => profile::sweep(ctx, node, f, seat)?,
        FeatureKind::Loft(f) => profile::loft(ctx, node, f, seat)?,
        FeatureKind::Primitive(f) => profile::primitive(ctx, id, f)?,
        FeatureKind::Fillet(f) => finish::fillet(ctx, id, f)?,
        FeatureKind::Chamfer(f) => finish::chamfer(ctx, id, f)?,
        FeatureKind::Shell(f) => finish::shell(ctx, id, f)?,
        FeatureKind::Draft(f) => finish::draft(ctx, id, f)?,
        FeatureKind::Hole(f) => finish::hole(ctx, id, f)?,
        FeatureKind::Thread(f) => helix::thread(ctx, id, f)?,
        FeatureKind::Auger(f) => helix::auger(ctx, id, f)?,
        FeatureKind::PushFace(f) => finish::push_face(ctx, id, f)?,
        FeatureKind::RemoveFace(f) => finish::remove_face(ctx, f)?,
        FeatureKind::Thicken(f) => finish::thicken(ctx, id, f)?,
        FeatureKind::FaceCopy(f) => surface::face_copy(ctx, f)?,
        FeatureKind::OffsetSurface(f) => surface::offset_surface(ctx, id, f)?,
        FeatureKind::SurfaceReplace(f) => surface::surface_replace(ctx, f)?,
        FeatureKind::Patch(f) => surface::patch(ctx, f)?,
        FeatureKind::Stitch(f) => surface::stitch(ctx, id, f)?,
        FeatureKind::Trim(f) => surface::trim(ctx, f)?,
        FeatureKind::SplitFace(f) => surface::split_face(ctx, id, f)?,
        FeatureKind::SplitBody(f) => surface::split_body(ctx, id, f)?,
        FeatureKind::Mirror(f) => copies::mirror(ctx, id, f)?,
        FeatureKind::LinearArray(f) => copies::linear_array(ctx, id, f)?,
        FeatureKind::CircularArray(f) => copies::circular_array(ctx, id, f, seat)?,
        FeatureKind::BodyBoolean(f) => copies::body_boolean(ctx, node, f, seat)?,
        FeatureKind::Move(f) => copies::move_body(ctx, id, f)?,
        FeatureKind::Piece(f) => copies::piece(ctx, f)?,
        FeatureKind::MirrorPart(f) => copies::mirror_part(ctx, id, f)?,
        FeatureKind::Instance(f) => copies::instance(ctx, id, *f)?,
        FeatureKind::Import(f) => copies::import(ctx, id, f)?,
        FeatureKind::MeshSolid(f) => copies::mesh_solid(ctx, id, f)?,
        FeatureKind::MeshRecognised(f) => copies::mesh_recognised(ctx, id, f)?,
    };
    let body = BodyKey::own(id).kernel().map_err(|r| r.of_node(id))?;
    let lookup: Arc<dyn NameLookup> = ctx.names.clone();
    let book = NameBook::new(lookup);
    let roles = RoleRecipe { node: id.key(), book, sources: asked.sources };
    let op = BodyOperation { body, source: asked.source, work: asked.work, roles, intent: intent_of(node) };
    Ok(Some(Translated {
        op,
        found: asked.found,
        parting: asked.parting,
        dropped: node.dropped.clone(),
        notes: asked.notes,
    }))
}

/// What a translation outside a rebuild holds for its context: the chain of the document, the names, no solid of an
/// import read.
pub(crate) struct Outside {
    chain: Chain,
    names: Arc<NameTable>,
    imports: BTreeMap<ImportOf, qymcad_kernel_port::ShapeBytes>,
}

impl Outside {
    /// For the revision `state` with the derived data `derived`.
    pub(crate) fn of(state: &DocState, derived: &Derived) -> Outside {
        Outside { chain: Chain::of(state.view()), names: derived.names_shared(), imports: BTreeMap::new() }
    }

    /// The context of it, its witnesses read and none written, no value marked read and no lost piece standing.
    pub(crate) fn ctx<'a>(&'a self, state: &'a DocState, derived: &'a Derived) -> Ctx<'a> {
        Ctx {
            view: state.view(),
            evaluation: &state.evaluation,
            chain: &self.chain,
            bodies: derived.bodies(),
            datums: derived.datums(),
            sketches: derived.sketches(),
            names: &self.names,
            imports: &self.imports,
            witnesses: WitnessDesk { before: derived.witnesses(), seen: None },
            read: None,
            standing: &[],
            lighter: qymcad_mesh::Simplifying::ALONE,
        }
    }
}

/// THE BUILD REQUEST of node `node` of the revision `state`, read against the derived data `derived` (bodies, datum
/// places, sketch planes, names): what the rebuild hands the kernel, and what a tool's trial asks the kernel to try.
/// `None` for a node that builds no body through the kernel.
///
/// The solid of an imported file is read by the kernel only inside a rebuild; outside one an import is refused with
/// [`RebuildRefusal::ImportShapeNotRead`].
///
/// # Errors
///
/// The refusal of the translation: a value with a fault, a body not built, a reference that does not resolve, a datum
/// not placed, a contour that encloses no region.
pub fn body_operation(state: &DocState, derived: &Derived, node: Id<Node>) -> Result<Option<BodyOperation>, Refusal> {
    let view = state.view();
    let record = view.node(node).ok_or_else(|| crate::ctx::gone(AnyId::Node(node)))?;
    let outside = Outside::of(state, derived);
    let ctx = Ctx { standing: derived.standing(node), ..outside.ctx(state, derived) };
    let seat = crate::sketch::foreign_seat(view, record, derived.assembly());
    Ok(translate(&ctx, record, seat.as_ref())?.map(|t| t.op))
}

/// THE BUILD REQUEST OF THE PLATE `asked` of the revision `state`, read against `derived`: the contours of the plate
/// ([`qymcad_ops::plate_contours`]) pushed down from the plane of their sketch, in the frame of its part - for a kernel
/// session that holds no body of the document. Its faces are named after the node of the sketch, so the same sketch
/// gives the same bytes whatever else of the document changed.
///
/// # Errors
///
/// The sketch is gone, not placed, or bounds no plate; the refusal of its profile.
pub fn plate_operation(state: &DocState, derived: &Derived, asked: PlateAsk) -> Result<BodyOperation, Refusal> {
    let of = AnyId::Sketch(asked.sketch);
    let node = qymcad_doc::node_holding(state.view(), of).ok_or_else(|| crate::ctx::gone(of))?.id;
    let outside = Outside::of(state, derived);
    let asked = profile::plate(&outside.ctx(state, derived), asked)?;
    Ok(BodyOperation {
        body: BodyKey::own(node).kernel().map_err(|refused| refused.at(RefusalPlace::Record(of)))?,
        source: None,
        work: asked.work,
        roles: RoleRecipe { node: node.key(), book: NameBook::new(outside.names.clone()), sources: asked.sources },
        intent: Intent::AddsVolume,
    })
}

/// THE VALUES A NODE READS, for a check that the numbers a node holds are the numbers its build reads: the node `node`
/// of `state` translated as [`body_operation`] translates it, every key of a value it asks written down. The keys of
/// the node's own numbers among them are what its build reads of it.
///
/// # Errors
///
/// The refusal of the translation, as [`body_operation`] gives it.
pub fn values_read(state: &DocState, derived: &Derived, node: Id<Node>) -> Result<BTreeSet<ValueKey>, Refusal> {
    let view = state.view();
    let record = view.node(node).ok_or_else(|| crate::ctx::gone(AnyId::Node(node)))?;
    let outside = Outside::of(state, derived);
    let read = std::cell::RefCell::new(BTreeSet::new());
    let ctx = Ctx { read: Some(&read), standing: derived.standing(node), ..outside.ctx(state, derived) };
    let seat = crate::sketch::foreign_seat(view, record, derived.assembly());
    let _translated = translate(&ctx, record, seat.as_ref())?;
    Ok(read.into_inner())
}

/// The solid an import reads, as the kernel read it in this run.
pub(crate) fn import_shape(ctx: &Ctx<'_>, of: ImportOf) -> Result<qymcad_kernel_port::ShapeBytes, Refusal> {
    ctx.imports.get(&of).cloned().ok_or_else(|| {
        RebuildRefusal::ImportShapeNotRead { source: of.source }.at(RefusalPlace::Record(AnyId::Source(of.source)))
    })
}
