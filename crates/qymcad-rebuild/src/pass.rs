//! The state of one rebuild pass while it runs: the derived data filled node by node, wave by wave. The one job owned
//! here is "derive one node": what is not rebuilt is taken from the memo as it stands, a node whose input is not
//! built stays unbuilt with the cause, a value with a fault fails its node, a sketch and a datum are placed on the
//! document's session, and every other node is translated into a job for the kernel and landed after its wave.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use qymcad_doc::{
    AnyId, DocState, DocView, FeatureKind, Id, ImportFeature, MeshPieceFeature, NameTable, Node, Refusal, SketchPlane,
    SketchRec,
};
use qymcad_kernel_port::{
    BodyKey as KernelKey, BodyOperation, ExchangeSource, Intent, KernelSession, MoveAsk, NameBook, NameLookup,
    NeverStop, RoleRecipe, RoleSources, ShapeBytes, Work,
};
use qymcad_math::{Frame3, Placement, Point3};

use crate::build::NodeJob;
use crate::chain::{Stand, pass_through};
use crate::ctx::{Ctx, ImportOf, WitnessDesk};
use crate::datum::{DatumAt, place_axis, place_plane, place_point};
use crate::derived::Witness;
use crate::graph::Graph;
use crate::imports::ImportFile;
use crate::land::{Loss, Refused};
use crate::project::{Laid, Onto, lay_projections};
use crate::sketch::{ForeignSeat, shifted, sketch_frame};
use crate::translate::translate;
use crate::wave::run_wave;
use crate::{
    BodyDerived, BodyKey, DatumPlace, Derived, Found, NodeDerived, NodeNote, NodeOutcome, PieceMemo, RebuildRefusal,
    RebuildReport, RebuildWatch, RecipeKey, ShapeHeld, SketchDerived, SketchSettled, UnbuiltCause,
};

/// One pass, as it fills the derived data.
pub(crate) struct Pass<'a> {
    pub(crate) state: &'a DocState,
    pub(crate) memo: &'a Derived,
    pub(crate) graph: &'a Graph,
    pub(crate) nodes: BTreeMap<Id<Node>, NodeDerived>,
    pub(crate) bodies: BTreeMap<BodyKey, BodyDerived>,
    pub(crate) sketches: BTreeMap<Id<SketchRec>, SketchDerived>,
    pub(crate) datums: BTreeMap<AnyId, DatumPlace>,
    pub(crate) names: Arc<NameTable>,
    pub(crate) imports: BTreeMap<ImportOf, ShapeBytes>,
    pub(crate) found: BTreeMap<Id<Node>, Vec<Found>>,
    /// What each node says before its build lands: the picks of a list that were gone.
    pub(crate) said_ahead: BTreeMap<Id<Node>, Vec<NodeNote>>,
    pub(crate) report: RebuildReport,
    /// The faces the references of this pass found by name, and where they stood ([`crate::derived::Witnesses`]).
    pub(crate) witnessed: RefCell<Vec<Witness>>,
    /// The threads a sketch is solved on before the nodes reading it are built.
    pub(crate) threads: &'a qymcad_threads::ThreadBudget,
    /// The sketches the settles left standing solved ([`qymcad_ops::SolvedMarks`]).
    pub(crate) marks: &'a qymcad_ops::SolvedMarks,
}

/// What the sketches of a pass are solved with: the threads, and the sketches the settles left standing solved.
#[derive(Clone, Copy)]
pub(crate) struct PassSolve<'a> {
    /// The threads a sketch is solved on before the nodes reading it are built.
    pub(crate) threads: &'a qymcad_threads::ThreadBudget,
    /// The sketches the settles left standing solved.
    pub(crate) marks: &'a qymcad_ops::SolvedMarks,
}

/// What preparing a node gave: a job for the kernel, or the node already derived.
enum Ready {
    Job(Box<NodeJob>),
    Done,
}

impl<'a> Pass<'a> {
    /// A pass over `graph`, every node outside `work` taken from `memo` as it stands.
    pub(crate) fn start(
        state: &'a DocState,
        memo: &'a Derived,
        graph: &'a Graph,
        work: &std::collections::BTreeSet<Id<Node>>,
        solve: PassSolve<'a>,
    ) -> Pass<'a> {
        let mut pass = Pass {
            state,
            memo,
            graph,
            nodes: BTreeMap::new(),
            bodies: BTreeMap::new(),
            sketches: BTreeMap::new(),
            datums: BTreeMap::new(),
            names: memo.names_shared(),
            imports: BTreeMap::new(),
            found: BTreeMap::new(),
            said_ahead: BTreeMap::new(),
            report: RebuildReport::default(),
            witnessed: RefCell::new(Vec::new()),
            threads: solve.threads,
            marks: solve.marks,
        };
        for id in graph.order.iter().filter(|id| !work.contains(id)) {
            pass.keep(*id);
        }
        pass
    }

    pub(crate) fn view(&self) -> DocView<'a> {
        self.state.view()
    }

    /// A node a stopped run did not finish, not reached or stopped in the kernel: it keeps what the memo holds of it,
    /// or stands unbuilt, so the next run builds it. A stop is no outcome of the node: taken as one, a run stopped for
    /// an older revision left a node refused at a recipe the next run then took as built - a block set from 5 to 8 high
    /// while another part was dragged stood 5 high once everything landed, in two runs of three.
    pub(crate) fn stop(&mut self, id: Id<Node>) {
        if self.memo.node(id).is_some() {
            self.keep(id);
        } else {
            self.settle(id, NodeOutcome::Unbuilt { cause: UnbuiltCause::Stopped }, Vec::new());
        }
    }

    /// Takes a node's derived data from the memo as it stands: its state, its bodies, its sketch plane or datum.
    pub(crate) fn keep(&mut self, id: Id<Node>) {
        let memo = self.memo;
        if let Some(done) = memo.node(id) {
            for key in &done.outputs {
                if let Some(body) = memo.body(*key) {
                    self.bodies.insert(*key, body.clone());
                }
            }
            self.nodes.insert(id, done.clone());
        }
        let Some(node) = self.view().node(id) else { return };
        match &node.kind {
            FeatureKind::Sketch(sketch) => {
                if let Some(derived) = memo.sketch(*sketch) {
                    let mut derived = derived.clone();
                    // a sketch read back from a file is solved as it is taken: the nodes below it built again by a
                    // later edit are built from where its constraints place it
                    if derived.settled == SketchSettled::Unchecked
                        && let Some(held) = self.view().sketch(*sketch)
                    {
                        let read = qymcad_ops::CopyRead {
                            projected: &derived.projected,
                            evaluation: &self.state.evaluation,
                            marks: self.marks,
                        };
                        let solved = qymcad_ops::solved_copy(held, read, self.threads);
                        derived.settled = SketchSettled::of(held, solved);
                    }
                    self.sketches.insert(*sketch, derived);
                }
            }
            FeatureKind::Plane(plane) => self.keep_datum(AnyId::Plane(*plane)),
            FeatureKind::Point(point) => self.keep_datum(AnyId::Point(*point)),
            FeatureKind::Axis(axis) => self.keep_datum(AnyId::Axis(*axis)),
            FeatureKind::CompPattern(_)
            | FeatureKind::Prism(_)
            | FeatureKind::Revolve(_)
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
            | FeatureKind::CircularArray(_)
            | FeatureKind::BodyBoolean(_)
            | FeatureKind::Move(_)
            | FeatureKind::Piece(_)
            | FeatureKind::MirrorPart(_)
            | FeatureKind::Instance(_)
            | FeatureKind::Import(_)
            | FeatureKind::MeshPiece(_)
            | FeatureKind::MeshSolid(_)
            | FeatureKind::MeshRecognised(_) => {}
        }
    }

    fn keep_datum(&mut self, datum: AnyId) {
        if let Some(place) = self.memo.datums().get(&datum) {
            self.datums.insert(datum, *place);
        }
    }

    /// The recipe of a node, as the graph made it.
    pub(crate) fn recipe(&self, id: Id<Node>) -> RecipeKey {
        self.graph.recipes.get(&id).copied().unwrap_or_else(|| crate::key::Recipe::start().finish())
    }

    /// Records the derived state of a node with no body of its own.
    pub(crate) fn settle(&mut self, id: Id<Node>, outcome: NodeOutcome, found: Vec<Found>) {
        let recipe = self.recipe(id);
        let notes = crate::land::notes_of(&found, &mut self.report, id);
        self.nodes.insert(
            id,
            NodeDerived { recipe, outcome, notes, outputs: Vec::new(), resolved: found, pieces: PieceMemo::default() },
        );
    }

    /// Derives the nodes of one wave.
    pub(crate) fn wave(&mut self, ids: &[Id<Node>], kernel: &mut dyn KernelSession, watch: &RebuildWatch<'_>) {
        let mut jobs = Vec::new();
        for id in ids {
            // a stop asked while the wave is prepared: the nodes not prepared yet keep what the memo holds
            if watch.stop.asked() {
                self.stop(*id);
                continue;
            }
            let Some(node) = self.view().node(*id) else { continue };
            match self.graph.chain.stand(*id) {
                Stand::PastBar => self.settle(*id, NodeOutcome::PastBar, Vec::new()),
                Stand::Suppressed => self.suppressed(node, kernel),
                Stand::Active => {
                    if let Ready::Job(job) = self.prepare(node, kernel, watch) {
                        jobs.push(*job);
                    }
                }
            }
        }
        let done = run_wave(kernel, jobs, watch.threads, watch.stop);
        self.report.side_by_side.extend(done.parcels);
        self.lose(&done.lost);
        let lost_nodes = done.lost_nodes;
        for built in done.built {
            let loss = if lost_nodes.contains(&built.node) { Loss::Lost } else { Loss::Kept };
            self.land(built, kernel, loss);
        }
    }

    /// The bodies lost with a thread hold no shape any more.
    fn lose(&mut self, lost: &[KernelKey]) {
        for body in self.bodies.iter_mut().filter(|(key, _)| key.kernel().is_ok_and(|k| lost.contains(&k))) {
            body.1.shape = ShapeHeld::None;
        }
    }

    /// A switched-off node passes its source body through as a copy of its own, so the nodes below keep building.
    fn suppressed(&mut self, node: &Node, kernel: &mut dyn KernelSession) {
        let id = node.id;
        let Some(SourceCopy { source, copy }) = self.source_copy(id) else {
            self.settle(id, NodeOutcome::Suppressed, Vec::new());
            return;
        };
        let own = BodyKey::own(id);
        let recipe = self.recipe(id);
        match kernel.apply(&copy, &NeverStop) {
            Ok(landed) => {
                let live = crate::land::live_names(&landed.built);
                if Arc::make_mut(&mut self.names).land(&landed.names, &live).is_err() {
                    self.settle(id, NodeOutcome::Suppressed, Vec::new());
                    return;
                }
                if let Some(body) = self.bodies.get(&source).cloned() {
                    let built = Arc::new(landed.built);
                    let lines = Arc::new(landed.lines);
                    let vertices = Arc::new(landed.vertices);
                    self.bodies.insert(
                        own,
                        BodyDerived {
                            built,
                            lines,
                            vertices,
                            owner: node.part,
                            consumed_by: None,
                            shape: ShapeHeld::InKernel,
                            // its own mesh: the boxes of the source's are not its own
                            boxes: crate::derived::BoxMemo::default(),
                            ..body
                        },
                    );
                }
                self.nodes.insert(
                    id,
                    NodeDerived {
                        recipe,
                        outcome: NodeOutcome::Suppressed,
                        notes: Vec::new(),
                        outputs: vec![own],
                        resolved: Vec::new(),
                        pieces: PieceMemo::default(),
                    },
                );
            }
            Err(_) => self.settle(id, NodeOutcome::Suppressed, Vec::new()),
        }
    }

    /// The copy of the source body node `id` passes through, under the node's own key: its first consumed body, built
    /// in this pass. `None` for a node that consumes no body or whose source is not built.
    pub(crate) fn source_copy(&self, id: Id<Node>) -> Option<SourceCopy> {
        let source = self.graph.chain.link_of(id).and_then(pass_through).filter(|s| self.bodies.contains_key(s))?;
        let CopyKeys { target, from } =
            BodyKey::own(id).kernel().and_then(|target| source.kernel().map(|from| CopyKeys { target, from })).ok()?;
        let lookup: Arc<dyn NameLookup> = self.names.clone();
        let copy = BodyOperation {
            body: target,
            source: Some(from),
            work: Work::Move(MoveAsk { by: Placement::IDENTITY, names: qymcad_kernel_port::MovedNames::Kept }),
            roles: RoleRecipe { node: id.key(), book: NameBook::new(lookup), sources: RoleSources::NodeOnly },
            intent: Intent::Places,
        };
        Some(SourceCopy { source, copy })
    }

    /// Why an active node cannot build: a body it reads was not built, or a node it reads stands put aside by the bar
    /// (a sketch past the bar on a datum plane past it).
    fn unbuilt_cause(&self, id: Id<Node>) -> Option<UnbuiltCause> {
        let aside = self.graph.reads.get(&id).and_then(|reads| {
            reads.iter().copied().find(|read| {
                *read != id && matches!(self.nodes.get(read).map(|n| &n.outcome), Some(NodeOutcome::PastBar))
            })
        });
        if let Some(maker) = aside {
            return Some(UnbuiltCause::InputNotBuilt { maker });
        }
        let read = self.graph.bodies.get(&id)?;
        let missing = read.iter().find(|b| !self.bodies.contains_key(b) && b.node != id)?;
        let maker = missing.node;
        Some(match self.nodes.get(&maker).map(|n| &n.outcome) {
            Some(NodeOutcome::Suppressed) => UnbuiltCause::InputSuppressed { maker },
            Some(_) | None => UnbuiltCause::InputNotBuilt { maker },
        })
    }

    /// THE PLANE A SKETCH KEEPS WHILE THE BAR PUTS ASIDE WHAT IT LIES ON: its seat - the body of the face it lies on, or
    /// its datum plane - standing past the bar, and the sketch laid before: it stays on the plane it last stood on,
    /// shown and worked on, as a sketch does not depend on the history; the plane only, its origin the foot of the
    /// part's origin, the sketch's own shift laid on it again. `None` for any other node, a sketch whose seat is built,
    /// or one never laid.
    fn kept_plane(&self, node: &Node) -> Option<Frame3> {
        let FeatureKind::Sketch(sketch) = node.kind else { return None };
        let seat = match &self.view().sketch(sketch)?.plane {
            SketchPlane::Face { body, .. } => body.node,
            SketchPlane::Datum(plane) => qymcad_doc::node_holding(self.view(), AnyId::Plane(*plane))?.id,
            SketchPlane::World(_) => return None,
        };
        if !matches!(self.nodes.get(&seat).map(|n| &n.outcome), Some(NodeOutcome::PastBar)) {
            return None;
        }
        let laid = self.memo.sketch(sketch)?.frame;
        Some(Frame3 { origin: laid.plane().project(Point3::ORIGIN), ..laid })
    }

    /// The first value of a node with a fault, as its refusal.
    fn value_fault(&self, id: Id<Node>) -> Option<Refusal> {
        let keys = self.graph.values.get(&id)?;
        keys.iter().find_map(|key| self.state.evaluation.number(key).err().map(|fault| fault.refusal().at(key.clone())))
    }

    /// Settles a node that cannot build at all: a sketch on a face that is gone, a node whose input is not built, a
    /// node with a value at fault. `None` for a node that may build.
    fn held_back(&mut self, node: &Node, kernel: &mut dyn KernelSession) -> Option<Ready> {
        let id = node.id;
        // a sketch the bar took its face or plane from stands where it last stood: it is laid on that plane below,
        // unless a value of it is at fault
        if self.kept_plane(node).is_some() {
            let refusal = self.value_fault(id)?;
            self.refuse(id, Refused { refusal, found: Vec::new() }, kernel);
            return Some(Ready::Done);
        }
        if let Some(refusal) = crate::sketch::face_gone(self.view(), node) {
            self.refuse(id, Refused { refusal, found: Vec::new() }, kernel);
        } else if let Some(cause) = self.unbuilt_cause(id) {
            self.settle(id, NodeOutcome::Unbuilt { cause }, Vec::new());
        } else {
            let refusal = self.value_fault(id)?;
            self.refuse(id, Refused { refusal, found: Vec::new() }, kernel);
        }
        Some(Ready::Done)
    }

    /// What a translation in this pass reads, with the table of names `names` as the pass held it: the revision, the
    /// bodies, datums and sketches derived so far, and the witnesses of the faces references name, this pass writing
    /// the ones it finds by name.
    fn ctx<'c>(&'c self, names: &'c Arc<NameTable>) -> Ctx<'c> {
        Ctx {
            view: self.view(),
            evaluation: &self.state.evaluation,
            chain: &self.graph.chain,
            bodies: &self.bodies,
            datums: &self.datums,
            sketches: &self.sketches,
            names,
            imports: &self.imports,
            witnesses: WitnessDesk { before: self.memo.witnesses(), seen: Some(&self.witnessed) },
            read: None,
        }
    }

    /// Prepares an active node: its cascade and values checked, a sketch or a datum placed, a mesh piece read, every
    /// other node translated into a job.
    fn prepare(&mut self, node: &Node, kernel: &mut dyn KernelSession, watch: &RebuildWatch<'_>) -> Ready {
        let id = node.id;
        if let Some(ready) = self.held_back(node, kernel) {
            return ready;
        }
        match &node.kind {
            FeatureKind::MeshPiece(f) => {
                self.mesh_piece(node, f, watch);
                return Ready::Done;
            }
            FeatureKind::CompPattern(pattern) => {
                self.pattern_copies(node, *pattern, kernel);
                return Ready::Done;
            }
            FeatureKind::Import(f) => {
                if let Err(refusal) = self.read_import(id, f, kernel, watch) {
                    self.fail(id, refusal, Vec::new());
                    return Ready::Done;
                }
            }
            FeatureKind::Sketch(_)
            | FeatureKind::Plane(_)
            | FeatureKind::Point(_)
            | FeatureKind::Axis(_)
            | FeatureKind::Prism(_)
            | FeatureKind::Revolve(_)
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
            | FeatureKind::CircularArray(_)
            | FeatureKind::BodyBoolean(_)
            | FeatureKind::Move(_)
            | FeatureKind::Piece(_)
            | FeatureKind::MirrorPart(_)
            | FeatureKind::Instance(_)
            | FeatureKind::MeshSolid(_)
            | FeatureKind::MeshRecognised(_) => {}
        }
        let names = Arc::clone(&self.names);
        let ctx = self.ctx(&names);
        let seat = Seat {
            foreign: self.graph.seats.get(&id),
            memo: self.memo,
            threads: self.threads,
            marks: self.marks,
            kept: self.kept_plane(node),
        };
        let placed = place_held(&ctx, node, &seat);
        if let Some(placed) = placed {
            self.place(id, placed);
            return Ready::Done;
        }
        let translated = translate(&ctx, node, self.graph.seats.get(&id));
        match translated {
            Ok(Some(t)) => {
                let read = self.graph.bodies.get(&id).into_iter().flatten();
                let reads: Vec<KernelKey> = read.filter_map(|b| b.kernel().ok()).collect();
                let pieces = self.memo.node(id).map(|n| n.pieces.clone()).unwrap_or_default();
                self.found.insert(id, t.found);
                self.said_ahead.insert(id, t.notes);
                Ready::Job(Box::new(NodeJob {
                    node: id,
                    op: t.op,
                    parting: t.parting,
                    dropped: t.dropped,
                    pieces,
                    reads,
                }))
            }
            Ok(None) => {
                self.settle(id, NodeOutcome::Built, Vec::new());
                Ready::Done
            }
            Err(refusal) => {
                self.refuse(id, Refused { refusal, found: Vec::new() }, kernel);
                Ready::Done
            }
        }
    }

    /// Records a sketch or a datum placed, or its refusal.
    fn place(&mut self, id: Id<Node>, placed: Result<Placed, Refusal>) {
        match placed {
            Ok(Placed::Sketch { sketch, frame, found, laid, settled }) => {
                let Laid { projected, to_lay } = laid;
                self.sketches.insert(sketch, SketchDerived { frame, projected, to_lay, settled });
                self.report.built = self.report.built.saturating_add(1);
                self.settle(id, NodeOutcome::Built, found);
            }
            Ok(Placed::Datum { datum, place, found }) => {
                self.datums.insert(datum, place);
                self.report.built = self.report.built.saturating_add(1);
                self.settle(id, NodeOutcome::Built, found);
            }
            Ok(Placed::Nothing) => self.settle(id, NodeOutcome::Built, Vec::new()),
            Err(refusal) => self.fail(id, refusal, Vec::new()),
        }
    }

    /// Reads the embedded file of an import into the solids of this run, once per file: from what a read of the same
    /// buffer gave before ([`crate::imports::ImportReads`]), else through the kernel, the read then kept.
    fn read_import(
        &mut self,
        id: Id<Node>,
        f: &ImportFeature,
        kernel: &dyn KernelSession,
        watch: &RebuildWatch<'_>,
    ) -> Result<(), Refusal> {
        let reads = watch.imports;
        if !self.imports.keys().any(|k| k.source == f.source) {
            let source = self.view().source(f.source).ok_or_else(|| crate::ctx::gone(AnyId::Source(f.source)))?;
            let format = watch
                .files
                .exact_format(source)
                .ok_or_else(|| RebuildRefusal::ImportFormat { source: f.source }.of_node(id))?;
            let file = ImportFile { bytes: &source.bytes, format };
            let solids = if let Some(solids) = reads.kept(file) {
                solids
            } else {
                let tree = kernel
                    .read(&ExchangeSource::Bytes { bytes: Arc::clone(&source.bytes) }, format)
                    .map_err(|error| RebuildRefusal::ImportUnread(error).of_node(id))?;
                let solids: Arc<[ShapeBytes]> = tree.solids.into_iter().map(|solid| solid.shape).collect();
                reads.keep(file, Arc::clone(&solids));
                solids
            };
            for (index, shape) in solids.iter().enumerate() {
                let of = ImportOf { source: f.source, solid: qymcad_value::count32(index) };
                self.imports.insert(of, shape.clone());
            }
        }
        let solids = self.imports.keys().filter(|k| k.source == f.source).count();
        if self.imports.contains_key(&ImportOf { source: f.source, solid: f.solid.index }) {
            Ok(())
        } else {
            Err(RebuildRefusal::SolidNotInFile { solid: f.solid.index, solids }.of_node(id))
        }
    }

    /// A piece of a mesh file as a mesh body.
    fn mesh_piece(&mut self, node: &Node, f: &MeshPieceFeature, watch: &RebuildWatch<'_>) {
        match crate::land::mesh_body(self, node, f, watch.files) {
            Ok(body) => {
                let own = BodyKey::own(node.id);
                self.bodies.insert(own, body);
                self.report.built = self.report.built.saturating_add(1);
                let recipe = self.recipe(node.id);
                self.nodes.insert(
                    node.id,
                    NodeDerived {
                        recipe,
                        outcome: NodeOutcome::Built,
                        notes: Vec::new(),
                        outputs: vec![own],
                        resolved: Vec::new(),
                        pieces: PieceMemo::default(),
                    },
                );
            }
            Err(refusal) => self.fail(node.id, refusal, Vec::new()),
        }
    }

    /// Records a refusal, the node's last good bodies standing for its dependents when it had any.
    pub(crate) fn fail(&mut self, id: Id<Node>, refusal: Refusal, found: Vec<Found>) {
        self.fail_kept(id, refusal, found, Loss::Kept);
    }
}

/// Where a sketch is seated: where the component of the face it stands on lies in its own, for a sketch on a face of
/// another component, and the memo whose solve places the bodies of other components a projection reads.
struct Seat<'s> {
    foreign: Option<&'s ForeignSeat>,
    memo: &'s Derived,
    /// The threads the sketch is solved on before the nodes reading it are built.
    threads: &'s qymcad_threads::ThreadBudget,
    /// The sketches the settles left standing solved.
    marks: &'s qymcad_ops::SolvedMarks,
    /// The plane a sketch keeps while the bar puts aside what it lies on ([`Pass::kept_plane`]).
    kept: Option<Frame3>,
}

/// Places a sketch or a datum held by `node`; `None` for a node that holds neither. A sketch has the curves of its
/// projections laid from the bodies built so far.
fn place_held(ctx: &Ctx<'_>, node: &Node, seat: &Seat<'_>) -> Option<Result<Placed, Refusal>> {
    let id = node.id;
    let at = DatumAt { node: id, seat: seat.foreign };
    match &node.kind {
        FeatureKind::Sketch(sketch) => Some(ctx.sketch(*sketch).and_then(|s| {
            let placed = match seat.kept {
                Some(plane) => crate::sketch::Placed { frame: shifted(plane, s.frame.shift), found: Vec::new() },
                None => sketch_frame(ctx, s, seat.foreign)?,
            };
            let onto = Onto { frame: placed.frame, part: node.part, placements: seat.memo.assembly() };
            let laid = lay_projections(ctx, s, &onto);
            let read =
                qymcad_ops::CopyRead { projected: &laid.projected, evaluation: ctx.evaluation, marks: seat.marks };
            let settled = SketchSettled::of(s, qymcad_ops::solved_copy(s, read, seat.threads));
            Ok(Placed::Sketch { sketch: *sketch, frame: placed.frame, found: placed.found, laid, settled })
        })),
        FeatureKind::Plane(plane) => {
            Some(ctx.view.plane(*plane).ok_or_else(|| crate::ctx::gone(AnyId::Plane(*plane))).and_then(|p| {
                place_plane(ctx, at, p).map(|d| Placed::Datum {
                    datum: AnyId::Plane(*plane),
                    place: d.place,
                    found: d.found,
                })
            }))
        }
        FeatureKind::Point(point) => {
            Some(ctx.view.point(*point).ok_or_else(|| crate::ctx::gone(AnyId::Point(*point))).and_then(|p| {
                place_point(ctx, at, p).map(|d| Placed::Datum {
                    datum: AnyId::Point(*point),
                    place: d.place,
                    found: d.found,
                })
            }))
        }
        FeatureKind::Axis(axis) => {
            Some(ctx.view.axis(*axis).ok_or_else(|| crate::ctx::gone(AnyId::Axis(*axis))).and_then(|a| {
                place_axis(ctx, at, a).map(|d| Placed::Datum {
                    datum: AnyId::Axis(*axis),
                    place: d.place,
                    found: d.found,
                })
            }))
        }
        FeatureKind::CompPattern(_) => Some(Ok(Placed::Nothing)),
        FeatureKind::Prism(_)
        | FeatureKind::Revolve(_)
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
        | FeatureKind::CircularArray(_)
        | FeatureKind::BodyBoolean(_)
        | FeatureKind::Move(_)
        | FeatureKind::Piece(_)
        | FeatureKind::MirrorPart(_)
        | FeatureKind::Instance(_)
        | FeatureKind::Import(_)
        | FeatureKind::MeshPiece(_)
        | FeatureKind::MeshSolid(_)
        | FeatureKind::MeshRecognised(_) => None,
    }
}

/// A sketch or a datum placed.
enum Placed {
    Sketch { sketch: Id<SketchRec>, frame: Frame3, found: Vec<Found>, laid: Laid, settled: SketchSettled },
    Datum { datum: AnyId, place: DatumPlace, found: Vec<Found> },
    Nothing,
}

/// The source a node passes through and the request that copies it under the node's own key.
pub(crate) struct SourceCopy {
    pub(crate) source: BodyKey,
    pub(crate) copy: BodyOperation,
}

/// The kernel keys of the copy a node passes through.
struct CopyKeys {
    target: KernelKey,
    from: KernelKey,
}
