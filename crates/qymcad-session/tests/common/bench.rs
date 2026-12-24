//! The bench the checks of a session on the real kernel stand on, shared by the probes of the session, the rebuild,
//! the scene and the operations: a session in a home of its own, its jobs run in place or on the workers of its own
//! pool, the requests a person's tools make sent through the edit door, and the derived data read back as the rebuild
//! left it. Each crate mounts this one file by its path; a check uses the part of it it needs.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

use qymcad_doc::{
    AnyId, AttachPoint, BasePlane, BodyRef, Combine, ComponentRec, ConnectorAnchor, ConnectorFacing, ConnectorLife,
    DocView, EntityUse, Extent, FeatureField, FeatureKind, FeatureValue, Grounding, Id, NameId, Node, NodePlace,
    OffsetBase, ParamRec, Picked, PlaneDef, PlaneOffset, PlaneRec, PlaneTilt, PrimitiveFeature, PrimitiveShape,
    PrismFeature, Producer, Refusal, SecondaryAxis, SketchPointRec, SketchRec, Target, TopoRef, UndoOutcome, Value,
    ValueInput, ValueKey,
};
use qymcad_home::{Home, RunId, UnixSecs};
use qymcad_jobs::RunMode;
use qymcad_kernel_port::{Answer, DiagnosticSink, Question};
use qymcad_math::work::WorkDone;
use qymcad_math::{Length, Placement, Point2, Vec2, Vec3};
use qymcad_occt::OcctFactory;
use qymcad_ops::{
    AssemblyOp, CircleBy, ConnectorPick, ContextPath, DatumShape, DrawShape, FaceRef, FeatureOp, ItemTransform,
    NewComponent, NewConnector, NewDatum, NewFeature, NewParam, NewSketch, OpDoor, OpRequest, PlaneShape, RectBy,
    SetGrounding, SetValue, Shape, SketchOp, SketchSeat, Spot, Ties, TransformItems, ValueOp,
};
use qymcad_rebuild::{AskAnswer, BodyAsk, BodyDerived, BodyKey, Derived, NodeOutcome};
use qymcad_session::{
    ContextChange, DEBOUNCE, FileOutcome, FileRequest, Navigated, NoJournal, NoRunsSeen, OpOutcome, Session,
    SessionStart,
};
use qymcad_settings::GeneralSettings;
use qymcad_threads::{ThreadCount, ThreadPool, Ticket};
use qymcad_value::Ident;

#[path = "bench/made.rs"]
mod made;
pub(crate) use made::*;

#[path = "files.rs"]
mod files;
#[path = "opening.rs"]
mod opening;
#[path = "samples.rs"]
mod samples;
pub(crate) use samples::*;
#[path = "shot.rs"]
pub(crate) mod shot;

/// How long a check waits for its jobs before it calls the wait a fault.
const PATIENCE: Duration = Duration::from_secs(120);

/// The workers of a bench that asks for no count of its own.
const WORKERS: usize = 2;

/// How close two volumes of one body built twice are taken as the same: a millionth of the volume, far under the
/// 1e-3 of a deflection change and far over the 1e-12 rounding of the sum of the tetrahedra.
const SAME_VOLUME: f64 = 1e-6;

/// Up the Z axis: the way the top of a block faces.
pub(crate) const UP: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };

/// Down the Z axis: the way the bottom of a block faces.
pub(crate) const DOWN: Vec3 = Vec3 { x: 0.0, y: 0.0, z: -1.0 };

/// Against the Y axis: the way the front of a block faces.
pub(crate) const FRONT: Vec3 = Vec3 { x: 0.0, y: -1.0, z: 0.0 };

/// Where the jobs of a bench run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Jobs {
    /// In place, landing at the next tick: a check that reads what landed.
    InPlace,
    /// On the workers of the bench's pool, as in the window: a check that stops a job while it runs.
    OnWorkers,
}

/// A rectangle of a sketch: its centre and its half sides, mm.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rect {
    pub(crate) centre: Point2,
    pub(crate) half: Vec2,
}

/// A circle of a sketch: its centre and its radius, mm.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Circle {
    pub(crate) centre: Point2,
    pub(crate) radius: f64,
}

/// The lines of a connected grid of a sketch, level ones from the bottom up and upright ones from the left.
#[derive(Clone, Debug)]
pub(crate) struct Grid {
    pub(crate) rows: Vec<Id<qymcad_doc::EntityRec>>,
    pub(crate) columns: Vec<Id<qymcad_doc::EntityRec>>,
}

/// A square pocket: its half side, and how deep it is cut.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pocket {
    pub(crate) half: f64,
    pub(crate) depth: Length,
}

/// A box primitive: its size, where it stands, how it meets the part's body.
#[derive(Clone, Copy)]
pub(crate) struct Block {
    pub(crate) size: Vec3,
    pub(crate) at: Vec3,
    pub(crate) combine: Combine,
}

/// A session on the real kernel in a home of its own, and the pool it computes on.
pub(crate) struct Bench {
    pub(crate) session: Session,
    home: PathBuf,
    pool: ThreadPool,
    jobs: Jobs,
}

/// How a bench starts: the second of its run, where its jobs run, how many workers its pool has.
#[derive(Clone, Copy)]
struct Start {
    started: UnixSecs,
    jobs: Jobs,
    workers: ThreadCount,
}

/// The workers of a pool held busy: a job started meanwhile waits in the queue until the hold is dropped.
pub(crate) struct Hold {
    _release: Vec<Sender<()>>,
    _tickets: Vec<Ticket<()>>,
}

impl Bench {
    /// A session holding a new part, in a fresh home named after the check, its jobs run in place.
    pub(crate) fn new(name: &str) -> Bench {
        Bench::with_jobs(name, Jobs::InPlace)
    }

    /// A session holding a new part, in a fresh home named after the check, its jobs run as `jobs` says.
    pub(crate) fn with_jobs(name: &str, jobs: Jobs) -> Bench {
        Bench::in_home(fresh_home(name), Start { started: UnixSecs(1), jobs, workers: ThreadCount::new(WORKERS) })
    }

    /// A session holding a new part, in a fresh home named after the check, computing on `threads` workers.
    pub(crate) fn on(name: &str, threads: ThreadCount) -> Bench {
        Bench::in_home(fresh_home(name), Start { started: UnixSecs(1), jobs: Jobs::InPlace, workers: threads })
    }

    /// A session holding a new part in `home`, started as `start` says.
    fn in_home(home: PathBuf, start: Start) -> Bench {
        let pool = ThreadPool::start(start.workers).expect("a pool");
        let kernels = OcctFactory::start(&pool.budget(), &DiagnosticSink::silent()).expect("the kernel starts");
        let mode = match start.jobs {
            Jobs::InPlace => RunMode::Inline,
            Jobs::OnWorkers => RunMode::Threads { budget: pool.budget() },
        };
        let session = SessionStart {
            run: RunId::of_this_process(start.started),
            home: Home::under(home.clone()),
            general: GeneralSettings::default(),
            kernels: Arc::new(kernels),
            threads: pool.budget(),
            mode,
            view: opening::opening_view(),
            journal: Box::new(NoJournal),
            diagnostics: DiagnosticSink::silent(),
            producer: Producer { build: "qymcad bench".to_owned() },
            now: Instant::now(),
            runs: Arc::new(NoRunsSeen),
        };
        let mut bench = Bench { session: Session::new(session).expect("a session"), home, pool, jobs: start.jobs };
        bench.settle();
        bench
    }

    /// THE POOL STARTED AGAIN with `workers` threads, as the window starts it when the person changes the cores: the
    /// session is asked to move onto it, and only when it moved is the old pool ended.
    pub(crate) fn new_pool(&mut self, workers: usize) -> qymcad_session::PoolMove {
        let pool = ThreadPool::start(ThreadCount::new(workers)).expect("a pool");
        let moved = self.session.threads_changed(pool.budget());
        if moved == qymcad_session::PoolMove::Moved {
            self.pool = pool;
        }
        moved
    }

    /// THE POOL ENDED under the session with its queue unrun, `held` let go, and another started that the session moves
    /// onto: what waited in the queue ends with nothing.
    pub(crate) fn pool_ended(&mut self, held: Hold) {
        let next = ThreadPool::start(ThreadCount::new(WORKERS)).expect("a pool");
        let _closed = std::mem::replace(&mut self.pool, next).close(Duration::ZERO);
        drop(held);
        let _landed = self.session.tick(Instant::now());
        assert_eq!(self.session.threads_changed(self.pool.budget()), qymcad_session::PoolMove::Moved);
    }

    /// The thread budget of the bench's pool, the one its session computes on.
    pub(crate) fn budget(&self) -> qymcad_threads::ThreadBudget {
        self.pool.budget()
    }

    /// A folder of the check's own for the files it writes.
    pub(crate) fn folder(&self) -> PathBuf {
        let folder = self.home.join("files");
        fs::create_dir_all(&folder).expect("a folder for files");
        folder
    }

    /// The exact volume of `body`, asked of the kernel until its shape is there: a mesh of a round body holds less (a
    /// cylinder r10 h20 6261.9 of its 6283.2 mm^3).
    pub(crate) fn exact_volume(&mut self, body: BodyKey) -> f64 {
        let ask = BodyAsk {
            reads: vec![body],
            question: Question::Volume { body: body.kernel().expect("a body of the kernel") },
        };
        match self.asked(&ask) {
            AskAnswer::Answer(Answer::Volume(volume)) => volume.mm3,
            other @ (AskAnswer::Answer(_) | AskAnswer::Refused(_) | AskAnswer::Busy | AskAnswer::NotReady) => {
                panic!("the volume was not answered: {other:?}")
            }
        }
    }

    /// The answer of `ask`, asked again while the session is busy or the shapes it reads are not in the kernel yet,
    /// settling between, for a minute at most.
    pub(crate) fn asked(&mut self, ask: &BodyAsk) -> AskAnswer {
        let until = Instant::now() + Duration::from_secs(60);
        loop {
            match self.session.ask_kernel(ask) {
                AskAnswer::Busy | AskAnswer::NotReady if Instant::now() < until => self.settle(),
                answer @ (AskAnswer::Busy | AskAnswer::NotReady | AskAnswer::Answer(_) | AskAnswer::Refused(_)) => {
                    return answer;
                }
            }
        }
    }

    /// Everything `sketch` holds copied once more, shifted `by`.
    pub(crate) fn copy_all(&mut self, sketch: Id<SketchRec>, by: Vec2) {
        let entities = self.sketch_held(sketch).entities.ids().collect();
        let how = ItemTransform::Copy { by };
        let request = OpRequest::Sketch(SketchOp::Transform(TransformItems {
            sketch,
            entities,
            texts: Vec::new(),
            points: Vec::new(),
            how,
        }));
        let _copies = self.run(&request);
    }

    /// The last `steps` steps undone, each of them undone indeed.
    pub(crate) fn undo_steps(&mut self, steps: usize) {
        for _ in 0..steps {
            assert!(matches!(self.session.undo(), UndoOutcome::Undone { .. }), "a step undone");
        }
    }

    /// The last `steps` steps undone done again, each of them done indeed.
    pub(crate) fn redo_steps(&mut self, steps: usize) {
        for _ in 0..steps {
            assert!(matches!(self.session.redo(), UndoOutcome::Redone { .. }), "a step redone");
        }
    }

    /// THE DOCUMENT BUILT ANEW by the operations of this build, everything rebuilt and settled: a file of the released
    /// program opens on the bodies its kernel kept, in its names, and the first rebuild builds and names them in this
    /// build's.
    pub(crate) fn built_anew(&mut self) {
        self.session.rebuild_everything();
        self.settle();
    }

    /// Ticks until no job runs and nothing lands.
    pub(crate) fn settle(&mut self) {
        let until = Instant::now() + PATIENCE;
        loop {
            let tick = self.session.tick(Instant::now());
            if tick.running.is_empty() && tick.landed == 0 {
                return;
            }
            assert!(Instant::now() < until, "the jobs did not land in {PATIENCE:?}: {:?}", tick.running);
            if self.jobs == Jobs::OnWorkers {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }

    /// Holds every worker of the pool busy until the hold is dropped.
    pub(crate) fn hold_workers(&self) -> Hold {
        let mut release = Vec::new();
        let mut tickets = Vec::new();
        for _ in 0..WORKERS {
            let (send, wait) = channel::<()>();
            tickets.push(self.pool.budget().run(move || {
                let _released = wait.recv();
            }));
            release.push(send);
        }
        Hold { _release: release, _tickets: tickets }
    }

    /// What the edit door answers to `request`. A bench whose jobs run in place lets them land before it answers;
    /// one whose jobs run on the workers leaves them running, for a check that reads or stops them meanwhile.
    pub(crate) fn outcome(&mut self, request: &OpRequest) -> OpOutcome {
        let outcome = self.session.run(request);
        if self.jobs == Jobs::InPlace {
            self.settle();
        }
        outcome
    }

    /// Runs `request` through the edit door ([`Bench::outcome`]); it must make a step. The records it made.
    pub(crate) fn run(&mut self, request: &OpRequest) -> Vec<AnyId> {
        match self.outcome(request) {
            OpOutcome::Done { made, .. } => made,
            other @ (OpOutcome::Unchanged | OpOutcome::Pending | OpOutcome::Refused(_) | OpOutcome::Busy) => {
                panic!("{request:?} made no step: {other:?}")
            }
        }
    }

    /// Asks the check of `request` and lets the trials it waits on run past the pause of a person's typing, so the
    /// check and the run that follow read the kernel's answer.
    pub(crate) fn tried(&mut self, request: &OpRequest) {
        let _asked = self.session.check(request);
        let later = Instant::now() + DEBOUNCE + DEBOUNCE;
        for _ in 0..64 {
            let tick = self.session.tick(later);
            if tick.running.is_empty() && tick.landed == 0 {
                return;
            }
        }
    }

    /// The sketch `sketch` as the document holds it now.
    pub(crate) fn sketch_held(&self, sketch: Id<SketchRec>) -> SketchRec {
        self.doc(|doc| doc.sketch(sketch).cloned().expect("the sketch"))
    }

    /// Reads the document.
    pub(crate) fn doc<R>(&self, read: impl FnOnce(DocView<'_>) -> R) -> R {
        read(self.session.read().doc())
    }

    /// Runs `request` and answers its refusal; panics when it runs. The door's check refuses it first, alike.
    pub(crate) fn refused(&mut self, request: &OpRequest) -> Refusal {
        let checked = self.session.check(request);
        match self.session.run(request) {
            OpOutcome::Refused(refusal) => {
                assert_eq!(checked.as_ref(), Some(&refusal), "the check refuses what the run refuses");
                refusal
            }
            other @ (OpOutcome::Done { .. } | OpOutcome::Unchanged | OpOutcome::Pending | OpOutcome::Busy) => {
                panic!("{request:?} was not refused: {other:?}")
            }
        }
    }

    /// The part the new document works in.
    pub(crate) fn part(&self) -> Id<ComponentRec> {
        self.session.read().context().active().expect("a part worked in")
    }

    /// The root of the assembly.
    pub(crate) fn root(&self) -> Id<ComponentRec> {
        self.session.read().doc().root()
    }

    /// A new part in the root, standing at `placement`; the context is left in the root.
    pub(crate) fn new_part(&mut self, placement: Placement) -> Id<ComponentRec> {
        let parent = self.root();
        let made = self.run(&OpRequest::Assembly(AssemblyOp::NewPart(NewComponent { parent, placement })));
        let part = made.iter().find_map(|id| if let AnyId::Component(c) = id { Some(*c) } else { None });
        self.in_root();
        part.expect("a part made")
    }

    /// The picks of every upright edge of the own body of `node`: the edges rising more than 1 mm.
    pub(crate) fn upright_edges(&self, node: Id<Node>) -> Vec<Picked> {
        self.body(node)
            .built
            .edges()
            .iter()
            .filter(|e| (e.start.z - e.end.z).abs() > 1.0)
            .map(|e| self.pick(node, e.name))
            .collect()
    }

    /// The node of the timeline whose number is `raw`, as a file keeps it.
    pub(crate) fn node_numbered(&self, raw: u64) -> Id<Node> {
        self.doc(|doc| doc.timeline().in_order().find(|n| n.id.raw() == raw).map(|n| n.id))
            .unwrap_or_else(|| panic!("the document holds no node {raw}"))
    }

    /// `part` grounded, as the command of its row does.
    pub(crate) fn ground(&mut self, part: Id<ComponentRec>) {
        let _ground = self.run(&OpRequest::Assembly(AssemblyOp::Ground(SetGrounding {
            component: part,
            grounding: Grounding::Grounded,
        })));
    }

    /// Steps into `component`, as a double click on its row does: through every assembly it lies in under the root.
    pub(crate) fn enter(&mut self, component: Id<ComponentRec>) {
        let path = self.doc(|doc| ContextPath::to_component(doc, component));
        let to = ContextChange::To(path);
        assert_eq!(self.session.navigate(to), Navigated::Moved, "into {component:?}");
    }

    /// Steps into `part` ([`Bench::enter`]) and stands a block of `size` in it ([`Bench::block`]); its prism node.
    pub(crate) fn block_in(&mut self, part: Id<ComponentRec>, size: Vec3) -> Id<Node> {
        self.enter(part);
        self.block(size)
    }

    /// Steps out into the root of the assembly.
    pub(crate) fn in_root(&mut self) {
        let _moved = self.session.navigate(ContextChange::To(ContextPath::root()));
    }

    /// A new sketch on the XY plane of the part worked in.
    pub(crate) fn sketch(&mut self) -> Id<SketchRec> {
        let part = self.part();
        let new = NewSketch { seat: SketchSeat::World(BasePlane::Xy), part, origin: Point2::ORIGIN };
        let made = self.run(&OpRequest::Sketch(SketchOp::Create(new)));
        made.iter().find_map(|id| if let AnyId::Sketch(s) = id { Some(*s) } else { None }).expect("a sketch made")
    }

    /// A new sketch of the part worked in, seated on `seat`.
    pub(crate) fn sketch_on(&mut self, seat: SketchSeat) -> Id<SketchRec> {
        let new = NewSketch { seat, part: self.part(), origin: Point2::ORIGIN };
        let made = self.run(&OpRequest::Sketch(SketchOp::Create(new)));
        made.iter().find_map(|id| if let AnyId::Sketch(s) = id { Some(*s) } else { None }).expect("a sketch made")
    }

    /// Draws `shape` into `sketch` as geometry with nothing tied; answers what it made.
    pub(crate) fn draw(&mut self, sketch: Id<SketchRec>, shape: Shape) -> Vec<AnyId> {
        self.draw_as(sketch, shape, EntityUse::Geometry)
    }

    /// Draws `shape` into `sketch` as `usage` with nothing tied; answers what it made.
    pub(crate) fn draw_as(&mut self, sketch: Id<SketchRec>, shape: Shape, usage: EntityUse) -> Vec<AnyId> {
        self.run(&OpRequest::Sketch(SketchOp::Draw(DrawShape { sketch, shape, usage, ties: Ties::None })))
    }

    /// Draws `rect` into `sketch`.
    pub(crate) fn rect(&mut self, sketch: Id<SketchRec>, rect: Rect) {
        let Rect { centre, half } = rect;
        let shape = Shape::Rect(RectBy::Corners {
            first: Spot::At(Point2 { x: centre.x - half.x, y: centre.y - half.y }),
            opposite: Point2 { x: centre.x + half.x, y: centre.y + half.y },
        });
        let _drawn = self.draw(sketch, shape);
    }

    /// A square of side `2 * half` about the origin of `sketch`.
    pub(crate) fn square(&mut self, sketch: Id<SketchRec>, half: f64) {
        self.rect(sketch, Rect { centre: Point2::ORIGIN, half: Vec2 { x: half, y: half } });
    }

    /// Draws `circle` into `sketch`.
    pub(crate) fn circle(&mut self, sketch: Id<SketchRec>, circle: Circle) {
        let Circle { centre, radius } = circle;
        let rim = Point2 { x: centre.x + radius, y: centre.y };
        let _drawn = self.draw(sketch, Shape::Circle(CircleBy::Centre { centre: Spot::At(centre), rim }));
    }

    /// A CONNECTED GRID drawn into `sketch` as separate lines: `n` level lines 20 apart from y = -10, each from x = 0
    /// to 20 n, and `n` upright ones 20 apart from x = -10, each from y = 0 to 20 n - every line crossing the lines
    /// across it (the grid of the released `a_line_of_a_connected_grid_is_dragged_within_a_frame.rs`).
    pub(crate) fn grid(&mut self, sketch: Id<SketchRec>, n: u32) -> Grid {
        let long = 20.0 * f64::from(n);
        let line = |bench: &mut Bench, by: qymcad_ops::LineBy| {
            curves(&bench.draw(sketch, Shape::Line(by))).first().copied().expect("a line drawn")
        };
        let at = |k: u32| 20.0 * f64::from(k) - 10.0;
        let row = |k: u32| qymcad_ops::LineBy {
            from: Spot::At(Point2 { x: 0.0, y: at(k) }),
            to: Spot::At(Point2 { x: long, y: at(k) }),
        };
        let column = |k: u32| qymcad_ops::LineBy {
            from: Spot::At(Point2 { x: at(k), y: 0.0 }),
            to: Spot::At(Point2 { x: at(k), y: long }),
        };
        let rows = (0..n).map(|k| line(self, row(k))).collect();
        let columns = (0..n).map(|k| line(self, column(k))).collect();
        Grid { rows, columns }
    }

    /// Every contour of `sketch` made into one prism node of the part worked in, by `extent` and `combine`.
    pub(crate) fn prism(&mut self, sketch: Id<SketchRec>, extent: Extent, combine: Combine) -> Id<Node> {
        let profiles =
            self.session.read().doc().sketch(sketch).map(|s| s.contours.ids().collect()).expect("the sketch");
        self.feature(FeatureKind::Prism(PrismFeature { faces: Vec::new(), profiles, extent, combine }))
    }

    /// Every contour of `sketch` extruded `height` up into the body of the part worked in.
    pub(crate) fn extrude(&mut self, sketch: Id<SketchRec>, height: f64) -> Id<Node> {
        self.prism(sketch, Extent::Length { value: Value::literal(height) }, Combine::Add(Target::PartBody))
    }

    /// The request of a node of `spec` in the part worked in, at the bar.
    pub(crate) fn create(&self, spec: FeatureKind) -> OpRequest {
        self.create_at(spec, NodePlace::AtBar)
    }

    /// The request of a node of `spec` in the part worked in, put in at `place`.
    pub(crate) fn create_at(&self, spec: FeatureKind, place: NodePlace) -> OpRequest {
        OpRequest::Feature(FeatureOp::Create(Box::new(NewFeature { spec, part: self.part(), place })))
    }

    /// A node of `spec` made in the part worked in, at the bar.
    pub(crate) fn feature(&mut self, spec: FeatureKind) -> Id<Node> {
        let made = self.run(&self.create(spec));
        qymcad_doc::first_node(&made).expect("a node made")
    }

    /// The face of the body `key` facing up whose centre stands highest.
    pub(crate) fn top_face(&self, key: BodyKey) -> NameId {
        let read = self.session.read();
        let body = read.derived().body(key).expect("the body is built");
        body.built
            .faces()
            .iter()
            .filter(|f| f.face.normal().is_some_and(|n| n.get().z > 0.99))
            .max_by(|a, b| a.face.centroid().z.total_cmp(&b.face.centroid().z))
            .map(|f| f.name)
            .expect("a face facing up")
    }

    /// A block of `size` (its sides along X, Y and Z, mm) standing on XY about the origin of the part worked in,
    /// added to its body and built, on the workers too; its prism node.
    pub(crate) fn block(&mut self, size: Vec3) -> Id<Node> {
        let sketch = self.sketch();
        self.rect(sketch, Rect { centre: Point2::ORIGIN, half: Vec2 { x: size.x / 2.0, y: size.y / 2.0 } });
        let length = Extent::Length { value: Value::literal(size.z) };
        let node = self.prism(sketch, length, Combine::Add(Target::PartBody));
        self.settle();
        node
    }

    /// A box of `block.size` standing at `block.at`, made or met with the part's body as `block.combine` says; its
    /// node.
    pub(crate) fn box_primitive(&mut self, block: Block) -> Id<Node> {
        self.box_primitive_at(block, NodePlace::AtBar)
    }

    /// The box of [`Bench::box_primitive`] put in at `place`; its node.
    pub(crate) fn box_primitive_at(&mut self, block: Block, place: NodePlace) -> Id<Node> {
        let Block { size, at, combine } = block;
        let spec = FeatureKind::Primitive(PrimitiveFeature {
            shape: PrimitiveShape::Box {
                width: Value::literal(size.x),
                depth: Value::literal(size.y),
                height: Value::literal(size.z),
            },
            placement: Placement::shift(at),
            combine,
        });
        let made = self.run(&self.create_at(spec, place));
        qymcad_doc::first_node(&made).expect("a node made")
    }

    /// A square pocket of half side `half` cut `depth` into the top face of the own body of `on`, from a sketch
    /// seated on that face, built, on the workers too; its prism node.
    pub(crate) fn pocket(&mut self, on: Id<Node>, pocket: Pocket) -> Id<Node> {
        let top = self.face_towards(on, UP);
        let face = self.face_ref(on, top);
        let sketch = self.sketch_on(SketchSeat::Face(face));
        self.rect(sketch, Rect { centre: Point2::ORIGIN, half: Vec2 { x: pocket.half, y: pocket.half } });
        let length = Extent::Length { value: Value::literal(-pocket.depth.mm) };
        let node = self.prism(sketch, length, Combine::Cut(Target::PartBody));
        self.settle();
        node
    }

    /// The value `key` set to `input`, as a field of a tool sets it.
    pub(crate) fn set(&mut self, key: ValueKey, input: ValueInput) -> OpOutcome {
        self.outcome(&OpRequest::Value(ValueOp::SetValue(SetValue { key, input })))
    }

    /// The extrusion of `node` set to `height`.
    pub(crate) fn height(&mut self, node: Id<Node>, height: f64) {
        let key = ValueKey::Feature(FeatureValue { node, field: FeatureField::Distance });
        let outcome = self.set(key, ValueInput::Literal(height));
        assert!(matches!(outcome, OpOutcome::Done { .. }), "height {height} of {node:?}: {outcome:?}");
    }

    /// The derived data last installed.
    pub(crate) fn derived(&self) -> &Derived {
        self.session.read().derived()
    }

    /// The nodes of the document that stand failed, in the order of the timeline.
    pub(crate) fn failed_nodes(&self) -> Vec<Id<Node>> {
        let read = self.session.read();
        let ids: Vec<_> = read.doc().timeline().in_order().map(|n| n.id).collect();
        ids.into_iter()
            .filter(|n| matches!(read.derived().node(*n).map(|d| &d.outcome), Some(NodeOutcome::Failed { .. })))
            .collect()
    }

    /// The nodes failed now that were not among `before`, each with its outcome, for a message.
    pub(crate) fn newly_failed(&self, before: &[Id<Node>]) -> Vec<String> {
        let now = self.failed_nodes();
        now.into_iter().filter(|n| !before.contains(n)).map(|n| format!("{}: {:?}", n.raw(), self.state(n))).collect()
    }

    /// The outcome of `node` as derived now.
    pub(crate) fn state(&self, node: Id<Node>) -> Option<NodeOutcome> {
        self.derived().node(node).map(|n| n.outcome.clone())
    }

    /// The own body of `node`, as derived now.
    pub(crate) fn body(&self, node: Id<Node>) -> &BodyDerived {
        self.derived().body(BodyKey::own(node)).unwrap_or_else(|| panic!("the body of {node:?} is derived"))
    }

    /// The volume of the own body of `node`, mm^3 ([`Bench::body`]).
    pub(crate) fn node_volume(&self, node: Id<Node>) -> f64 {
        self.body(node).built.mesh().volume()
    }

    /// The body the part `part` leaves at the end of its timeline.
    pub(crate) fn part_body(&self, part: Id<ComponentRec>) -> Option<&BodyDerived> {
        let derived = self.derived();
        derived.part_body(part).and_then(|key| derived.body(key))
    }

    /// The volume of the body `part` leaves, mm^3; zero for a part with no body.
    pub(crate) fn part_volume(&self, part: Id<ComponentRec>) -> f64 {
        self.part_body(part).map_or(0.0, |body| body.built.mesh().volume())
    }

    /// The face of the own body of `node` whose outward normal is nearest to `way`, among the faces standing
    /// farthest along it: the top of a block for [`UP`], its front for [`FRONT`].
    pub(crate) fn face_towards(&self, node: Id<Node>, way: Vec3) -> NameId {
        let key = BodyKey::own(node);
        let derived = self.derived();
        self.body(node)
            .built
            .faces()
            .iter()
            .filter_map(|f| derived.seen_place(key, f.name).map(|seen| Seen { name: f.name, seen }))
            .filter(|s| s.seen.way.is_some_and(|w| w.get().dot(way) > 0.999))
            .max_by(|a, b| a.seen.at.to_vec().dot(way).total_cmp(&b.seen.at.to_vec().dot(way)))
            .map_or_else(|| panic!("{node:?} has no face towards {way:?}"), |s| s.name)
    }

    /// The pick of the element `name` of the own body of `node`, as a click on it makes it.
    pub(crate) fn pick(&self, node: Id<Node>, name: NameId) -> Picked {
        Picked { name, seen: self.derived().seen_place(BodyKey::own(node), name) }
    }

    /// The face `name` of the own body of `node` as a reference reads it: the body and the face picked where it is
    /// seen ([`Bench::pick`]).
    pub(crate) fn face_ref(&self, node: Id<Node>, name: NameId) -> FaceRef {
        FaceRef { body: Bench::body_ref(node), face: TopoRef::one(self.pick(node, name)) }
    }

    /// The own body of `node` as a reference reads it.
    pub(crate) fn body_ref(node: Id<Node>) -> BodyRef {
        BodyRef::from(BodyKey::own(node))
    }

    /// The edges of the own body of `node` whose every point stands at the height `z`, by name.
    pub(crate) fn edges_at(&self, node: Id<Node>, z: f64) -> Vec<NameId> {
        self.body(node)
            .lines
            .iter()
            .filter(|line| line.points.iter().all(|p| (p.z - z).abs() < 1e-6))
            .map(|line| line.name)
            .collect()
    }

    /// A connector's anchor on the face `name` of the body `key`, as a pick of the face makes it: the face's name and
    /// where it stands as derived now.
    pub(crate) fn face_anchor(&self, key: BodyKey, name: NameId) -> ConnectorAnchor {
        let seen = self.session.read().derived().seen_place(key, name);
        ConnectorAnchor::FaceCentre {
            body: BodyRef { node: key.node, slot: key.slot },
            face: TopoRef::one(Picked { name, seen }),
        }
    }

    /// A parameter named `name` of `value`: a step that builds nothing.
    pub(crate) fn param(&mut self, name: &str, value: f64) {
        let name = Ident::new(name).expect("a name");
        let _made =
            self.run(&OpRequest::Value(ValueOp::AddParam(NewParam { name, value: ValueInput::Literal(value) })));
    }

    /// The parameter named `name`.
    pub(crate) fn param_id(&self, name: &str) -> Id<ParamRec> {
        self.doc(|doc| doc.params().iter().find(|p| p.name.as_str() == name).map(|p| p.id)).expect("the parameter")
    }

    /// The parameter `name`, made by [`Bench::param`], set to `value`, and the rebuild after it settled.
    pub(crate) fn set_param(&mut self, name: &str, value: f64) {
        let outcome = self.set(ValueKey::Param(self.param_id(name)), ValueInput::Literal(value));
        assert!(matches!(outcome, OpOutcome::Done { .. }), "{name:?} set to {value}: {outcome:?}");
        self.settle();
    }

    /// The size of the box of the body `node` makes, as derived now.
    pub(crate) fn size_of(&self, node: Id<Node>) -> Vec3 {
        let read = self.session.read();
        let body = read.derived().body(BodyKey::own(node)).expect("the body is derived");
        body.built.mesh().bounds().size()
    }

    /// The keys of the catalogue the board said, with their tones, in the order said.
    pub(crate) fn said(&self) -> Vec<String> {
        self.session
            .read()
            .board()
            .history()
            .map(|told| format!("{:?} {:?}", told.notice.tone, told.notice.phrase.key))
            .collect()
    }
}

/// A fresh, empty home of its own for one check.
fn fresh_home(name: &str) -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("qymcad-bench").join(name);
    let _gone = fs::remove_dir_all(&home);
    fs::create_dir_all(&home).expect("a home for the check");
    home
}

/// A face and where it stands.
struct Seen {
    name: NameId,
    seen: qymcad_doc::PlaceHint,
}

/// A connector made with its joint on `anchor` of `owner`.
pub(crate) fn connector_on(owner: Id<ComponentRec>, anchor: ConnectorAnchor) -> ConnectorPick {
    ConnectorPick::New(NewConnector {
        owner,
        anchor,
        point: AttachPoint::Middle,
        facing: ConnectorFacing::AsAnchor,
        secondary: SecondaryAxis::Derived,
        life: ConnectorLife::OfJoint,
    })
}

/// How far a measure may stand from what is wanted, as a share of what is wanted.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tolerance {
    pub(crate) share: f64,
}

/// A volume wanted, mm^3, and how far a measure of it may stand off.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Want {
    pub(crate) mm3: f64,
    pub(crate) within: Tolerance,
}

impl Want {
    /// Whether `got`, mm^3, is the volume wanted.
    pub(crate) fn met_by(&self, got: f64) -> bool {
        (got - self.mm3).abs() <= self.within.share * self.mm3.abs()
    }
}

/// THE WORK `step` DID on this thread, every kind counted where it is done ([`qymcad_math::work`]): with the jobs of
/// a bench run in place, the edit, its settle and the rebuild it asks for, the same on any machine.
pub(crate) fn work_of(step: impl FnOnce()) -> WorkDone {
    qymcad_math::work::counted(step).work
}

/// The work of one step among many shapes and among few.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Among {
    pub(crate) many: WorkDone,
    pub(crate) few: WorkDone,
}

impl Among {
    /// Every kind of work the step among many did more than `times` times what it did among few, with both amounts:
    /// work the step among few did not do at all is work among many that grows with the sketch.
    pub(crate) fn grown(&self, times: u64) -> Vec<String> {
        self.many
            .grown_past(self.few, times)
            .into_iter()
            .map(|g| format!("{:?} {} among many, {} among few", g.work, g.larger, g.smaller))
            .collect()
    }
}
