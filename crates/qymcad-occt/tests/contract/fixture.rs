//! What every contract check stands on: a kernel session over a thread pool of its own, a name table that takes in the
//! names every landing gives (as the document does), and the bodies and profiles the rows are built from. Everything
//! goes through [`KernelSession`]; nothing reaches inside the crate.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};

use qymcad_curve2::wire::{ProfileWire, encode_curves};
use qymcad_curve2::{Curve, Segment2};
use qymcad_kernel_port::{
    Answer, BlockSize, BodyKey, BodyOperation, Combine, Diagnostic, DiagnosticSink, Diagnostics, EdgeInfo, EdgeName,
    FaceInfo, FaceName, GeomQuality, Intent, Junction, KernelFactory, KernelRefusal, KernelSession, KernelSettings,
    Landed, NameBook, NameId, NameLookup, NeverStop, NewName, NodeKey, PrimitiveAsk, PrimitiveShape, Profiles,
    Question, RoleRecipe, RoleSources, Stop, TrialOutcome, Validity, Work,
};
use qymcad_math::{Frame3, Length, Placement, Plane, Point2, Point3, Span2, Unit3, Vec3};
use qymcad_occt::OcctFactory;
use qymcad_threads::{ThreadCount, ThreadPool};

/// The names the document holds, filled from every landing as the document's door interns them.
#[derive(Default)]
pub(crate) struct Table {
    /// Face names.
    faces: RwLock<HashMap<NameId, FaceName>>,
    /// Edge names.
    edges: RwLock<HashMap<NameId, EdgeName>>,
    /// Vertex names, by id only.
    vertices: RwLock<Vec<NameId>>,
}

impl Table {
    /// The names a landing gave, taken in.
    pub(crate) fn take(&self, names: &[NewName]) {
        for name in names {
            match name {
                NewName::Face { id, name } => {
                    self.faces.write().expect("faces").insert(*id, *name);
                }
                NewName::Edge { id, name } => {
                    self.edges.write().expect("edges").insert(*id, *name);
                }
                NewName::Vertex { id, .. } => self.vertices.write().expect("vertices").push(*id),
            }
        }
    }
}

impl NameLookup for Table {
    fn knows(&self, id: NameId) -> bool {
        self.faces.read().expect("faces").contains_key(&id)
            || self.edges.read().expect("edges").contains_key(&id)
            || self.vertices.read().expect("vertices").contains(&id)
    }

    fn face(&self, id: NameId) -> Option<FaceName> {
        self.faces.read().expect("faces").get(&id).copied()
    }

    fn edge(&self, id: NameId) -> Option<EdgeName> {
        self.edges.read().expect("edges").get(&id).copied()
    }
}

/// An operation as a row asks it: the body it lands as, the body it reads, the work, what it means to do, and what
/// its faces are named after beyond its node.
pub(crate) struct Ask {
    /// The body it lands as.
    pub(crate) body: u64,
    /// The body it reads.
    pub(crate) source: Option<u64>,
    /// The work.
    pub(crate) work: Work,
    /// What it means to do.
    pub(crate) intent: Intent,
    /// What its faces are named after.
    pub(crate) sources: RoleSources,
}

/// The body a work lands as and the body it works on.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lands {
    /// The body it lands as.
    pub(crate) body: u64,
    /// The body it works on.
    pub(crate) from: u64,
}

impl Ask {
    /// A work landing as `body` from nothing, adding volume, named after its node.
    pub(crate) fn new_body(body: u64, work: Work) -> Ask {
        Ask { body, source: None, work, intent: Intent::AddsVolume, sources: RoleSources::NodeOnly }
    }

    /// A work landing as `lands.body` from `lands.from`.
    pub(crate) fn on(lands: Lands, work: Work, intent: Intent) -> Ask {
        Ask { body: lands.body, source: Some(lands.from), work, intent, sources: RoleSources::NodeOnly }
    }
}

/// A sink that keeps what the kernel notes, so a fault of a row can name what OCCT said.
#[derive(Default)]
pub(crate) struct Notes {
    /// What it was told.
    kept: Mutex<Vec<Diagnostic>>,
}

impl Diagnostics for Notes {
    fn note(&self, diagnostic: Diagnostic) {
        self.kept.lock().expect("notes").push(diagnostic);
    }
}

/// A session of its own, its pool and its name table.
pub(crate) struct Kernel {
    /// The session; dropped before the pool.
    session: Box<dyn KernelSession>,
    /// The names the document holds.
    pub(crate) table: Arc<Table>,
    /// What the session noted.
    notes: Arc<Notes>,
    /// The factory the session was opened by: another session of it shares its memory of blends.
    factory: Arc<OcctFactory>,
    /// The pool the budget comes from; it outlives the session.
    _pool: ThreadPool,
}

impl Kernel {
    /// A session on a budget of two threads.
    pub(crate) fn new() -> Kernel {
        Kernel::with_threads(ThreadCount::new(2))
    }

    /// A session on a budget of `threads`.
    pub(crate) fn with_threads(threads: ThreadCount) -> Kernel {
        Kernel::started(threads, GeomQuality::Normal)
    }

    /// A session drawing at `quality`, on a budget of two threads.
    pub(crate) fn with_quality(quality: GeomQuality) -> Kernel {
        Kernel::started(ThreadCount::new(2), quality)
    }

    /// A session of a factory of its own.
    fn started(threads: ThreadCount, quality: GeomQuality) -> Kernel {
        let pool = ThreadPool::start(threads).expect("a pool of threads");
        let factory =
            OcctFactory::start(&pool.budget(), &DiagnosticSink::silent()).expect("the kernel starts on this machine");
        Kernel::opened(Arc::new(factory), Arc::new(Table::default()), pool, quality)
    }

    /// Another session of the same factory and name table, holding nothing, on a pool of two threads of its own: what a
    /// trial of the window builds on, beside the document's session.
    pub(crate) fn beside(&self) -> Kernel {
        let pool = ThreadPool::start(ThreadCount::new(2)).expect("a pool of threads");
        Kernel::opened(Arc::clone(&self.factory), Arc::clone(&self.table), pool, GeomQuality::Normal)
    }

    /// A session of `factory` on `pool`, naming by `table`, drawing at `quality`.
    fn opened(factory: Arc<OcctFactory>, table: Arc<Table>, pool: ThreadPool, quality: GeomQuality) -> Kernel {
        let notes = Arc::new(Notes::default());
        let settings = KernelSettings {
            quality,
            threads: pool.budget(),
            diagnostics: DiagnosticSink::new(notes.clone()),
            scratch: PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("occt-scratch"),
        };
        Kernel { session: factory.session(settings), table, notes, factory, _pool: pool }
    }

    /// What the session noted since the last call, taken out: the words of OCCT behind a refusal.
    pub(crate) fn notes(&self) -> Vec<Diagnostic> {
        std::mem::take(&mut *self.notes.kept.lock().expect("notes"))
    }

    /// How many times a fillet of the factory built an edge alone (`OcctFactory::edges_built_alone`).
    pub(crate) fn edges_built_alone(&self) -> u64 {
        self.factory.edges_built_alone()
    }

    /// How many blends and solids of meshes the factory built whole (`OcctFactory::works_built`).
    pub(crate) fn works_built(&self) -> u64 {
        self.factory.works_built()
    }

    /// The face name of `id` in the names the document holds.
    pub(crate) fn face_name(&self, id: NameId) -> Option<FaceName> {
        self.table.face(id)
    }

    /// The session.
    pub(crate) fn session(&mut self) -> &mut dyn KernelSession {
        self.session.as_mut()
    }

    /// The operation of `ask`, named after node `ask.body`.
    pub(crate) fn operation(&self, ask: Ask) -> BodyOperation {
        let lookup: Arc<dyn NameLookup> = self.table.clone();
        let book = NameBook::new(lookup);
        BodyOperation {
            body: BodyKey::from_bits(ask.body),
            source: ask.source.map(BodyKey::from_bits),
            work: ask.work,
            roles: RoleRecipe { node: NodeKey::from_bits(ask.body), book, sources: ask.sources },
            intent: ask.intent,
        }
    }

    /// `ask` applied, its names taken into the table.
    pub(crate) fn apply(&mut self, ask: Ask) -> Result<Landed, KernelRefusal> {
        self.apply_hearing(ask, &NeverStop)
    }

    /// `ask` applied with `stop` heard on the way, its names taken into the table.
    pub(crate) fn apply_hearing(&mut self, ask: Ask, stop: &dyn Stop) -> Result<Landed, KernelRefusal> {
        let op = self.operation(ask);
        let landed = self.session.apply(&op, stop)?;
        self.table.take(&landed.names.new_names);
        Ok(landed)
    }

    /// `ask` tried, nothing landed.
    pub(crate) fn trial(&self, ask: Ask) -> Result<TrialOutcome, KernelRefusal> {
        let op = self.operation(ask);
        self.session.trial(&op, &NeverStop)
    }

    /// The answer of `question`.
    pub(crate) fn ask(&self, question: &Question) -> Answer {
        self.session.ask(question).expect("the question is answered")
    }

    /// Whether `body` is a sound shape by the kernel's check.
    pub(crate) fn sound(&self, body: u64) -> bool {
        matches!(self.ask(&Question::Validity { body: BodyKey::from_bits(body) }), Answer::Validity(Validity::Sound))
    }

    /// The exact volume of `body`.
    pub(crate) fn volume(&self, body: u64) -> f64 {
        let answer = self.ask(&Question::Volume { body: BodyKey::from_bits(body) });
        if let Answer::Volume(v) = answer { v.mm3 } else { panic!("a volume question answered {answer:?}") }
    }

    /// The faces of `body`.
    pub(crate) fn faces(&self, body: u64) -> Vec<FaceInfo> {
        let answer = self.ask(&Question::Faces { body: BodyKey::from_bits(body) });
        if let Answer::Faces(faces) = answer { faces } else { panic!("a faces question answered {answer:?}") }
    }

    /// The edges of `body`.
    pub(crate) fn edges(&self, body: u64) -> Vec<EdgeInfo> {
        let answer = self.ask(&Question::Edges { body: BodyKey::from_bits(body) });
        if let Answer::Edges(edges) = answer { edges } else { panic!("an edges question answered {answer:?}") }
    }

    /// The face of `body` whose normal is `normal` and whose point is nearest `near`.
    pub(crate) fn face(&self, body: u64, normal: Vec3, near: Point3) -> NameId {
        self.faces(body)
            .into_iter()
            .filter(|f| (f.normal.get() - normal).length() < 1e-6)
            .min_by(|a, b| a.at.distance(near).total_cmp(&b.at.distance(near)))
            .map(|f| f.name)
            .expect("a face of that normal")
    }

    /// The edge of `body` whose middle is nearest `at`; never a seam, which a pick takes no corner on (the seam of a
    /// cylinder ends on its rim, and its middle stands nearer a point of the rim than the rim's own middle).
    pub(crate) fn edge(&self, body: u64, at: Point3) -> NameId {
        self.edges(body)
            .into_iter()
            .filter(|e| e.junction != Junction::Seam)
            .min_by(|a, b| a.edge.middle.distance(at).total_cmp(&b.edge.middle.distance(at)))
            .map(|e| e.edge.name)
            .expect("an edge")
    }

    /// A block of `side` with a corner at `at` landed as `body`.
    pub(crate) fn block(&mut self, body: u64, side: f64, at: Point3) {
        self.apply(Ask::new_body(body, block_work(side, at, Combine::NewBody))).expect("a block");
    }

    /// A cylinder of radius 5 and height 10 on the origin landed as `body`.
    pub(crate) fn cylinder(&mut self, body: u64) {
        let work = rod_at(Rod { radius: 5.0, height: 10.0 }, Point3::ORIGIN, Combine::NewBody);
        self.apply(Ask::new_body(body, work)).expect("a cylinder");
    }
}

/// Where the bodies of a half ball land: the ball, its two halves, the half kept.
#[derive(Clone, Copy, Debug)]
pub(crate) struct HalfBallAt {
    /// The ball.
    pub(crate) ball: u64,
    /// Its two halves.
    pub(crate) halves: u64,
    /// The half kept.
    pub(crate) half: u64,
}

/// THE HALF BALL: a ball of `radius` on the origin split by the plane z = 0, its first piece landed as `at.half`; its
/// equator the circle of `radius` at z = 0, where the ball meets the flat of the cut at a right angle.
pub(crate) fn half_ball(k: &mut Kernel, at: HalfBallAt, radius: f64) {
    let ball = PrimitiveShape::Sphere { radius: Length::mm(radius) };
    k.apply(Ask::new_body(
        at.ball,
        Work::Primitive(PrimitiveAsk { shape: ball, placement: Placement::IDENTITY, combine: Combine::NewBody }),
    ))
    .expect("the ball");
    let split =
        Work::SplitBody(qymcad_kernel_port::SplitAsk { plane: Plane { origin: Point3::ORIGIN, normal: Unit3::Z } });
    let intent = Intent::SplitsInto { pieces: qymcad_kernel_port::PieceCount::of(2) };
    k.apply(Ask::on(Lands { body: at.halves, from: at.ball }, split, intent)).expect("the split");
    let half = Work::TakeSolid(qymcad_kernel_port::TakeSolidAsk {
        solid: qymcad_kernel_port::SolidIndex { index: 0 },
        pieces: qymcad_kernel_port::PiecesTaken::AsCarried,
    });
    k.apply(Ask::on(Lands { body: at.half, from: at.halves }, half, Intent::ChangesFaces)).expect("the half");
}

/// Where the bodies of a tee land: the upright cylinder first, the tee after.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TeeAt {
    /// The upright cylinder.
    pub(crate) upright: u64,
    /// The tee.
    pub(crate) tee: u64,
}

/// THE TEE: an upright cylinder of R5 and 20 high on the origin crossed by the lying one of [`lying_roll`], of the same
/// radius, united; the middle of an upper edge where they cross, (3.536, 3.536, 13.536): a quarter of an ellipse from
/// (5, 0, 10), where the faces of the two cylinders meet tangent, to (0, 5, 15), where the next quarter goes on from it
/// smoothly - not the seam of the upright cylinder, which also runs above the crossing.
pub(crate) fn tee(k: &mut Kernel, at: TeeAt) -> Point3 {
    let upright = rod_at(Rod { radius: 5.0, height: 20.0 }, Point3::ORIGIN, Combine::NewBody);
    k.apply(Ask::new_body(at.upright, upright)).expect("the upright cylinder");
    let Work::Primitive(mut across) = lying_roll(Placement::IDENTITY) else {
        panic!("the lying cylinder is a primitive")
    };
    across.combine = Combine::Add;
    k.apply(Ask::on(Lands { body: at.tee, from: at.upright }, Work::Primitive(across), Intent::AddsVolume))
        .expect("the tee");
    k.edges(at.tee)
        .into_iter()
        .filter(|e| e.junction != Junction::Seam)
        .map(|e| e.edge.middle)
        .find(|m| m.z > 12.0 && m.z < 15.0 && m.x > 1.0 && m.y > 1.0)
        .expect("an upper edge where the cylinders cross")
}

/// A block of `size` with its least corner at `at` as a work of its own.
pub(crate) fn block_at(size: Vec3, at: Point3, combine: Combine) -> Work {
    let size = BlockSize { x: Length::mm(size.x), y: Length::mm(size.y), z: Length::mm(size.z) };
    Work::Primitive(PrimitiveAsk {
        shape: PrimitiveShape::Block { size },
        placement: Placement::shift(at.to_vec()),
        combine,
    })
}

/// The work of a cube of `side` with a corner at `at`.
pub(crate) fn block_work(side: f64, at: Point3, combine: Combine) -> Work {
    block_at(Vec3 { x: side, y: side, z: side }, at, combine)
}

/// A cylinder along +Z: its radius and its height, mm.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rod {
    /// Its radius.
    pub(crate) radius: f64,
    /// Its height.
    pub(crate) height: f64,
}

/// The work of a cylinder of `rod` standing on `at` along +Z, meeting the source by `combine`.
pub(crate) fn rod_at(rod: Rod, at: Point3, combine: Combine) -> Work {
    let shape = PrimitiveShape::Cylinder { radius: Length::mm(rod.radius), height: Length::mm(rod.height) };
    Work::Primitive(PrimitiveAsk { shape, placement: Placement::shift(at.to_vec()), combine })
}

/// The work of a cylinder of radius 5 lying along Y at the height 10, from y -10 to 10, the whole turned by `turn`: the
/// roll an extrusion up to a curved face runs to.
pub(crate) fn lying_roll(turn: Placement) -> Work {
    let lying = Placement {
        rotation: turn.rotation.after(qymcad_math::Rotation3::about(Unit3::X, qymcad_math::Angle::degrees(-90.0))),
        shift: turn.rotation.apply(Vec3 { x: 0.0, y: -10.0, z: 10.0 }),
    };
    let shape = PrimitiveShape::Cylinder { radius: Length::mm(5.0), height: Length::mm(20.0) };
    Work::Primitive(PrimitiveAsk { shape, placement: lying, combine: Combine::NewBody })
}

/// A rectangle spanning `span` as a profile wire, every edge positional.
pub(crate) fn rectangle(span: Span2) -> ProfileWire {
    let side = |from: Point2, to: Point2| Curve::Line(Segment2 { from, to });
    let a = span.min;
    let b = Point2 { x: span.max.x, y: span.min.y };
    let c = span.max;
    let d = Point2 { x: span.min.x, y: span.max.y };
    encode_curves(&[side(a, b), side(b, c), side(c, d), side(d, a)])
}

/// One region on the world XY plane.
pub(crate) fn on_table(wire: ProfileWire) -> Profiles {
    Profiles { plane: Frame3::WORLD, regions: vec![wire] }
}

/// The plane at height `z`, its normal up.
pub(crate) fn level(z: f64) -> Plane {
    Plane { origin: Point3 { x: 0.0, y: 0.0, z }, normal: Unit3::Z }
}

/// A number expected and how far off it a reading may stand.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Within {
    /// The number expected.
    pub(crate) expected: f64,
    /// How far off it a reading may stand.
    pub(crate) tolerance: f64,
}

/// Whether `actual` is the expected number within its tolerance.
pub(crate) fn near(actual: f64, want: Within) -> bool {
    (actual - want.expected).abs() <= want.tolerance
}

/// A stop that has been asked.
pub(crate) struct Asked;

impl Stop for Asked {
    fn asked(&self) -> bool {
        true
    }
}
