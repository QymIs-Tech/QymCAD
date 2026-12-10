//! What the ported checks of this crate share beyond the contract's own modules: a session that keeps every name a
//! later step picked and every landing (the names themselves go to the table of the fixture's [`Kernel`]); the names a
//! landing shows; THE BAR every landed body is held to (no two faces, edges or vertices under one name, none unnamed,
//! none named by place where the body has a history, an edge named after two faces of its own body (a free edge of a
//! sheet after its one face and the face beside it in its source), a face one
//! connected patch); a closed polygon through its corners; a profile drawn from sketch entities of given keys; and the
//! works a chain of operations is made of.
//!
//! Everything goes through [`qymcad_kernel_port::KernelSession`] by the fixture's [`Kernel`]; nothing reaches inside
//! the crate. Mounted with every ported check by `tests/ported/entry.rs` inside `mod contract` of `tests/contract.rs`,
//! so the fixture, the matrices and their builders are called by their paths and OCCT is set up once.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use qymcad_curve2::{Arc2, Contour, Curve, Segment2, Sweep, TaggedEdge, wire::EdgeRole, wire::encode};
use qymcad_kernel_port::{
    Answer, BodyKey, BodyKind, BooleanAsk, Combine, DraftAsk, EdgeChoice, EdgeInfo, EntityKey, FaceInfo, FaceRole,
    Hand, HelicalAsk, HelixKind, HelixPitch, HelixRun, HoleAsk, HoleDepth, HoleSite, HoleTool, Intent, Joining,
    KernelRefusal, Landed, LoftAsk, LoftResult, LoftWalls, MirrorAsk, MirrorKeeps, MirrorOf, NameId, NameLookup,
    NewName, PatternAsk, PickedBy, PickedEdge, PieceCount, PiecesTaken, PlacedWire, PrismAsk, PrismReach, ProfileFrom,
    Profiles, Question, Recess, RevolveAsk, RevolveTurn, RoleSources, ShellAsk, ShellSide, SideSource, SiteName,
    SolidIndex, SplitAsk, TakeSolidAsk, ToolEnds, ToolSpan, Way, Work,
};
use qymcad_math::{Angle, AxisLine, Frame3, Length, Placement, Plane, Point2, Point3, Span2, Unit3, Vec3};
use qymcad_value::{CellSide, grid_cell};

use crate::contract::fixture::{Ask, Kernel, Lands, Rod, rod_at};
use crate::contract::merges::up;

/// A place is keyed to a micrometre when the corners of the triangles of one face are joined: the kernel lays the
/// corners shared by two triangles of one face at one point, and two places a micrometre apart are one corner.
const CORNER_STEP: f64 = 1e-3;

/// Whether a body may name a face by where it lies: only a body with no history (a mesh made solid, a mesh
/// recognised, a body brought in from a file) may; every other names by its recipe and its history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ByPlace {
    /// It may.
    Allowed,
    /// It may not.
    Refused,
}

/// The names a landing shows, each list ascending.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Names {
    /// The face names.
    pub(crate) faces: Vec<NameId>,
    /// The edge names.
    pub(crate) edges: Vec<NameId>,
    /// The vertex names.
    pub(crate) vertices: Vec<NameId>,
}

impl Names {
    /// The names `landed` shows, every one as often as it is worn.
    pub(crate) fn of(landed: &Landed) -> Names {
        let sorted = |mut v: Vec<NameId>| {
            v.sort_unstable();
            v
        };
        Names {
            faces: sorted(landed.built.faces().iter().map(|f| f.name).collect()),
            edges: sorted(landed.built.edges().iter().map(|e| e.name).collect()),
            vertices: sorted(landed.vertices.iter().map(|v| v.name).collect()),
        }
    }
}

/// The names worn more than once in `names`, with how often.
fn worn_twice(names: &[NameId]) -> Vec<String> {
    let mut count: BTreeMap<NameId, usize> = BTreeMap::new();
    for n in names {
        *count.entry(*n).or_default() += 1;
    }
    count.into_iter().filter(|(_, c)| *c > 1).map(|(n, c)| format!("{:#x} x{c}", n.bits())).collect()
}

/// The root of `at` among the sets of `parent`, its path halved on the way.
fn root(parent: &mut [usize], mut at: usize) -> usize {
    while parent[at] != at {
        parent[at] = parent[parent[at]];
        at = parent[at];
    }
    at
}

/// How many connected patches the triangles of face `place` of `landed` make, corners joined by where they stand.
fn patches(landed: &Landed, place: usize) -> usize {
    let mesh = landed.built.mesh();
    let Some(face) = landed.built.faces().get(place) else { return 0 };
    let cell = CellSide::new(CORNER_STEP).expect("a micrometre is a cell");
    // the cell a coordinate stands nearest the middle of: half a cell on, then floored
    let key = |p: Point3| {
        let step = |v: f64| grid_cell(v + CORNER_STEP / 2.0, cell).unwrap_or(i64::MAX);
        [step(p.x), step(p.y), step(p.z)]
    };
    let mut corner_of: HashMap<[i64; 3], usize> = HashMap::new();
    let mut parent: Vec<usize> = Vec::new();
    for t in face.face.triangles() {
        let Some(triangle) = usize::try_from(t.get()).ok().and_then(|i| mesh.triangles().get(i)) else { continue };
        let corners: Vec<usize> = triangle
            .corners
            .iter()
            .filter_map(|c| usize::try_from(c.get()).ok().and_then(|i| mesh.vertices().get(i)))
            .map(|p| {
                let next = corner_of.len();
                let slot = *corner_of.entry(key(*p)).or_insert(next);
                if slot == parent.len() {
                    parent.push(slot);
                }
                slot
            })
            .collect();
        for pair in corners.windows(2) {
            let one = root(&mut parent, pair[0]);
            let other = root(&mut parent, pair[1]);
            parent[one] = other;
        }
    }
    let roots: BTreeSet<usize> = (0..parent.len()).map(|i| root(&mut parent, i)).collect();
    roots.len()
}

/// The names of one kind of element of a landing, and what the kind is called in a fault.
struct Kind<'a> {
    /// What the kind is called.
    what: &'static str,
    /// The names.
    list: &'a [NameId],
}

/// What the body of `landed` is, as the kernel holds it now.
pub(crate) fn kind_of(k: &Kernel, landed: &Landed) -> Option<BodyKind> {
    match k.ask(&Question::Kind { body: landed.body }) {
        Answer::Kind(kind) => Some(kind),
        Answer::Clashes(_)
        | Answer::FaceAxis(_)
        | Answer::Edges(_)
        | Answer::FaceEdges(_)
        | Answer::BlendChain(_)
        | Answer::EdgeCurvature(_)
        | Answer::BlendRibbon(_)
        | Answer::ChamferLegs(_)
        | Answer::Validity(_)
        | Answer::Volume(_)
        | Answer::Solids(_)
        | Answer::SolidCount(_)
        | Answer::Tolerance(_)
        | Answer::Faces(_)
        | Answer::Bounds(_)
        | Answer::BlendKept
        | Answer::Topology(_)
        | Answer::Marks(_)
        | Answer::ExportMesh(_) => None,
    }
}

/// THE BAR on one landing, against the names the document holds (`table`), its body of `kind`: every fault, told
/// together.
pub(crate) fn bar(table: &dyn NameLookup, landed: &Landed, by_place: ByPlace, kind: Option<BodyKind>) -> Vec<String> {
    let names = Names::of(landed);
    let mut faults = Vec::new();
    if names.faces.is_empty() {
        faults.push("no faces to look at".to_owned());
    }
    let kinds = [
        Kind { what: "faces", list: &names.faces },
        Kind { what: "edges", list: &names.edges },
        Kind { what: "vertices", list: &names.vertices },
    ];
    for kind in kinds {
        let Kind { what, list } = kind;
        let twice = worn_twice(list);
        if !twice.is_empty() {
            faults.push(format!("{} {what}, these names worn more than once: {twice:?}", list.len()));
        }
        let unknown = list.iter().filter(|n| !table.knows(**n)).count();
        if unknown > 0 {
            faults.push(format!("{unknown} of {} {what} under a name the table does not hold", list.len()));
        }
    }
    let placed = names.faces.iter().filter(|n| table.face(**n).is_some_and(|f| f.role == FaceRole::Placed)).count();
    if placed > 0 && by_place == ByPlace::Refused {
        faults.push(format!("{placed} faces named by where they lie on a body with a history"));
    }
    let faces: BTreeSet<NameId> = names.faces.iter().copied().collect();
    // the free edges of a sheet pair their one face with the face that stood beside it in the body the sheet came
    // from, so one face of the pair is on the sheet; every edge of a solid runs between two of its faces
    let sheet = kind == Some(BodyKind::Sheet);
    for edge in &names.edges {
        if let Some(name) = table.edge(*edge) {
            let pair = name.faces;
            let on = usize::from(faces.contains(&pair.low())) + usize::from(faces.contains(&pair.high()));
            if on == 0 || (on == 1 && !sheet) {
                faults.push(format!("the edge {:#x} is named after a face not on the body", edge.bits()));
            }
        }
    }
    for (place, face) in landed.built.faces().iter().enumerate() {
        let count = patches(landed, place);
        if count != 1 {
            faults.push(format!("the face {:#x} lies as {count} patches", face.name.bits()));
        }
    }
    faults
}

/// An edit a chain is rebuilt with: how much longer its first body is along X, mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Edit {
    /// How much longer.
    pub(crate) grow: f64,
}

impl Edit {
    /// No edit.
    pub(crate) const NONE: Edit = Edit { grow: 0.0 };
    /// The edit a chain is rebuilt with: 1.5 mm, the move of a sketch point the released bar made.
    pub(crate) const GROWN: Edit = Edit { grow: 1.5 };
}

/// One step of a chain on a body there: the work, what it means to do, what its faces are named after.
pub(crate) struct Step {
    /// The work.
    pub(crate) work: Work,
    /// What it means to do.
    pub(crate) intent: Intent,
    /// What its faces are named after.
    pub(crate) sources: RoleSources,
}

impl Step {
    /// A work named after its node alone.
    pub(crate) fn plain(work: Work, intent: Intent) -> Step {
        Step { work, intent, sources: RoleSources::NodeOnly }
    }
}

/// A session that keeps what a chain of landings told: every pick and every landing; every name it told is in the
/// table of the session (`k.table`), as the document interns them.
pub(crate) struct Named {
    /// The session.
    pub(crate) k: Kernel,
    /// The names the steps picked, in order.
    picked: Vec<NameId>,
    /// Every landing, in order.
    landed: Vec<Landed>,
    /// The key of the next body; a body's node has the same key.
    next: u64,
}

impl Named {
    /// A session holding nothing.
    pub(crate) fn new() -> Named {
        Named { k: Kernel::new(), picked: Vec::new(), landed: Vec::new(), next: 1 }
    }

    /// `ask` landed, its names taken into the table of the session.
    pub(crate) fn land(&mut self, ask: Ask) -> Result<&Landed, KernelRefusal> {
        let landed = self.k.apply(ask)?;
        self.landed.push(landed);
        Ok(self.landed.last().expect("just landed"))
    }

    /// A fresh body key.
    fn fresh(&mut self) -> u64 {
        let body = self.next;
        self.next += 1;
        body
    }

    /// `made` landed as a new body from nothing: its key.
    pub(crate) fn make(&mut self, made: Made) -> Result<u64, KernelRefusal> {
        let body = self.fresh();
        let Made { work, sources } = made;
        self.land(Ask { sources, ..Ask::new_body(body, work) })?;
        Ok(body)
    }

    /// `step` landed on `from` as a new body: its key.
    pub(crate) fn on(&mut self, from: u64, step: Step) -> Result<u64, KernelRefusal> {
        let body = self.fresh();
        let Step { work, intent, sources } = step;
        self.land(Ask { sources, ..Ask::on(Lands { body, from }, work, intent) })?;
        Ok(body)
    }

    /// A drawn rectangle of `size.x` (grown by `edit`) by `size.y` from the origin on XY, pushed `size.z` up, its sides
    /// from lines 100 to 103 and its contour 150: the stock most chains start from.
    pub(crate) fn stock(&mut self, size: Vec3, edit: Edit) -> Result<u64, KernelRefusal> {
        let plan = Span2 { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: size.x + edit.grow, y: size.y } };
        self.make(prism(rect_profile(plan, 100), up(size.z)))
    }

    /// The rectangle spanning `section` on XY (its outer side grown by `edit`) turned `degrees` about the Y axis.
    pub(crate) fn ring(&mut self, section: Span2, degrees: f64, edit: Edit) -> Result<u64, KernelRefusal> {
        let outer = Point2 { x: section.max.x + edit.grow, y: section.max.y };
        self.make(turned(rect_profile(Span2 { min: section.min, max: outer }, 100), degrees))
    }

    /// The face of `body` scoring least by `score` (`None` passes it over), recorded as picked.
    pub(crate) fn face_by(&mut self, body: u64, score: &dyn Fn(&FaceInfo) -> Option<f64>) -> Option<NameId> {
        let faces = self.k.faces(body);
        let least = |f: &&FaceInfo| score(f).unwrap_or(f64::INFINITY);
        let best = faces.iter().filter(|f| score(f).is_some()).min_by(|a, b| least(a).total_cmp(&least(b)))?.name;
        self.picked.push(best);
        Some(best)
    }

    /// Every face of `body` that `keep` keeps, in the kernel's order, recorded as picked.
    pub(crate) fn faces_where(&mut self, body: u64, keep: &dyn Fn(&FaceInfo) -> bool) -> Vec<NameId> {
        let names: Vec<NameId> = self.k.faces(body).iter().filter(|f| keep(f)).map(|f| f.name).collect();
        self.picked.extend(names.iter().copied());
        names
    }

    /// The edge of `body` scoring least by `score`, recorded as picked.
    pub(crate) fn edge_by(&mut self, body: u64, score: &dyn Fn(&EdgeInfo) -> Option<f64>) -> Option<NameId> {
        let edges = self.k.edges(body);
        let least = |e: &&EdgeInfo| score(e).unwrap_or(f64::INFINITY);
        let best = edges.iter().filter(|e| score(e).is_some()).min_by(|a, b| least(a).total_cmp(&least(b)))?.edge.name;
        self.picked.push(best);
        Some(best)
    }

    /// The edge of `body` whose middle stands nearest `at`, never a seam, recorded as picked.
    pub(crate) fn edge_at(&mut self, body: u64, at: Point3) -> NameId {
        let edge = self.k.edge(body, at);
        self.picked.push(edge);
        edge
    }

    /// The face of `body` looking along `normal` nearest `near`, recorded as picked.
    pub(crate) fn face_at(&mut self, body: u64, normal: Vec3, near: Point3) -> NameId {
        let face = self.k.face(body, normal, near);
        self.picked.push(face);
        face
    }

    /// The names the steps picked, in order.
    pub(crate) fn picked(&self) -> &[NameId] {
        &self.picked
    }

    /// Every landing, in order.
    pub(crate) fn landings(&self) -> &[Landed] {
        &self.landed
    }

    /// The last landing.
    pub(crate) fn last(&self) -> &Landed {
        self.landed.last().expect("a chain landed something")
    }

    /// The names every landing showed, in order.
    pub(crate) fn names(&self) -> Vec<Names> {
        self.landed.iter().map(Names::of).collect()
    }

    /// THE BAR on every landing of the session, no landing naming by place.
    pub(crate) fn faults(&self) -> Vec<String> {
        let table: &dyn NameLookup = &*self.k.table;
        self.landed
            .iter()
            .enumerate()
            .flat_map(|(i, l)| {
                bar(table, l, ByPlace::Refused, kind_of(&self.k, l)).into_iter().map(move |f| format!("step {i}: {f}"))
            })
            .collect()
    }

    /// The face names a landing told, by id: what a check reads the recipe of a name from.
    pub(crate) fn told_faces(landed: &Landed) -> HashMap<NameId, qymcad_kernel_port::FaceName> {
        landed
            .names
            .new_names
            .iter()
            .filter_map(|n| match n {
                NewName::Face { id, name } => Some((*id, *name)),
                NewName::Edge { .. } | NewName::Vertex { .. } => None,
            })
            .collect()
    }
}

/// Why a chain did not build: a step refused, or what a step picks was not on the body.
#[derive(Debug)]
pub(crate) enum Broke {
    /// A step refused.
    Refused(KernelRefusal),
    /// What a step picks was not found.
    Missing(&'static str),
}

impl From<KernelRefusal> for Broke {
    fn from(refusal: KernelRefusal) -> Broke {
        Broke::Refused(refusal)
    }
}

/// A chain of operations as a person lays it: what it is, and how it is built at an edit.
pub(crate) struct Chain {
    /// What it is.
    pub(crate) name: &'static str,
    /// The chain built at an edit on a session of its own.
    pub(crate) build: fn(&mut Named, Edit) -> Result<(), Broke>,
}

/// What a broken chain is told by.
fn told(broke: &Broke) -> String {
    match broke {
        Broke::Refused(refusal) => format!("refused {:?}", refusal.reason),
        Broke::Missing(what) => format!("{what} not found"),
    }
}

/// EVERY CHAIN HOLDS THE BAR: built, every landing holds it; built again, every landing names alike; built at the edit,
/// it builds and every later step picks what it picked before, by the same name. Every fault of every chain, told
/// together.
pub(crate) fn hold(chains: &[Chain]) -> Vec<String> {
    let mut faults = Vec::new();
    for chain in chains {
        let mut first = Named::new();
        if let Err(broke) = (chain.build)(&mut first, Edit::NONE) {
            faults.push(format!("{}: did not build - {} {:?}", chain.name, told(&broke), first.k.notes()));
            continue;
        }
        faults.extend(first.faults().into_iter().map(|f| format!("{}: {f}", chain.name)));
        let mut again = Named::new();
        match (chain.build)(&mut again, Edit::NONE) {
            Ok(()) if again.names() == first.names() => {}
            Ok(()) => faults.push(format!("{}: a rebuild with no edit named otherwise", chain.name)),
            Err(broke) => faults.push(format!("{}: the rebuild broke - {}", chain.name, told(&broke))),
        }
        let mut edited = Named::new();
        match (chain.build)(&mut edited, Edit::GROWN) {
            Ok(()) if edited.picked() == first.picked() => {}
            Ok(()) => faults.push(format!(
                "{}: after the edit a step picked under another name: {} picks, {} renamed",
                chain.name,
                first.picked().len(),
                first.picked().iter().zip(edited.picked()).filter(|(a, b)| a != b).count()
            )),
            Err(broke) => faults.push(format!("{}: the edit broke the chain - {}", chain.name, told(&broke))),
        }
    }
    faults
}

/// A curve of a profile and the sketch entity it is drawn from.
pub(crate) struct Stroke {
    /// The curve.
    pub(crate) curve: Curve,
    /// The key of its entity.
    pub(crate) entity: u64,
}

/// One region of a profile: its outer loop, its holes, and the key of the contour the person picked.
pub(crate) struct Region {
    /// The outer loop.
    pub(crate) outer: Vec<Stroke>,
    /// The loops it leaves out.
    pub(crate) holes: Vec<Vec<Stroke>>,
    /// The key of its contour.
    pub(crate) contour: u64,
}

/// A profile and what its faces are named after.
pub(crate) struct Profiled {
    /// The profile.
    pub(crate) profiles: Profiles,
    /// The sources of its walls and caps.
    pub(crate) sources: RoleSources,
}

/// The regions `regions` on `plane`, every wall named after its entity and every cap after its contour.
pub(crate) fn drawn(plane: Frame3, regions: Vec<Region>) -> Profiled {
    let mut sides = Vec::new();
    let mut contours = Vec::new();
    let mut wires = Vec::new();
    let tagged = |strokes: Vec<Stroke>, sides: &mut Vec<SideSource>| {
        let edges: Vec<TaggedEdge<u32>> = strokes
            .into_iter()
            .map(|s| {
                let tag = u32::try_from(sides.len()).expect("a small profile");
                sides.push(SideSource {
                    from: ProfileFrom::Sketch(EntityKey::from_bits(s.entity)),
                    piece: 0,
                    cut_by: None,
                });
                TaggedEdge { curve: s.curve, tag }
            })
            .collect();
        Contour::new(edges).expect("a closed loop")
    };
    for region in regions {
        let outer = tagged(region.outer, &mut sides);
        let holes: Vec<Contour<u32>> = region.holes.into_iter().map(|h| tagged(h, &mut sides)).collect();
        wires.push(encode(&outer, &holes, &|e: &TaggedEdge<u32>| EdgeRole::Named { face: e.tag }));
        contours.push(ProfileFrom::Sketch(EntityKey::from_bits(region.contour)));
    }
    let sources = RoleSources::Profile { sides, regions: contours };
    Profiled { profiles: Profiles { plane, regions: wires }, sources }
}

/// A closed polygon through `corners` in their order, every side a line from one corner to the next and the last back
/// to the first. A repeated corner gives a side of no length: what a degenerate profile is made of.
pub(crate) fn polygon(corners: &[Point2]) -> Vec<Curve> {
    (0..corners.len())
        .map(|i| Curve::Line(Segment2 { from: corners[i], to: corners[(i + 1) % corners.len()] }))
        .collect()
}

/// `curves` in their order, drawn from entities numbered from `first`.
pub(crate) fn strokes(curves: Vec<Curve>, first: u64) -> Vec<Stroke> {
    curves.into_iter().zip(first..).map(|(curve, entity)| Stroke { curve, entity }).collect()
}

/// The rectangle spanning `span`, its sides from `first`: the side at y min, x max, y max, x min.
pub(crate) fn rect(span: Span2, first: u64) -> Vec<Stroke> {
    let p = |x: f64, y: f64| Point2 { x, y };
    let a = span.min;
    let c = span.max;
    let corners = [p(a.x, a.y), p(c.x, a.y), p(c.x, c.y), p(a.x, c.y)];
    strokes(polygon(&corners), first)
}

/// A whole circle drawn from entity `entity`.
pub(crate) fn circle(centre: Point2, radius: f64, entity: u64) -> Vec<Stroke> {
    vec![Stroke { curve: Curve::Round(Arc2 { centre, radius, start: Angle::ZERO, sweep: Sweep::Whole }), entity }]
}

/// One region of `outer` with no holes, its contour keyed `contour`.
pub(crate) fn region(outer: Vec<Stroke>, contour: u64) -> Region {
    Region { outer, holes: Vec::new(), contour }
}

/// The plane through `at` facing `normal`.
pub(crate) fn plane(at: Point3, normal: Unit3) -> Plane {
    Plane { origin: at, normal }
}

/// The sketch plane parallel to XY at height `z`.
pub(crate) fn flat_at(z: f64) -> Frame3 {
    Frame3 { origin: Point3 { x: 0.0, y: 0.0, z }, ..Frame3::WORLD }
}

/// A cut from the sketch plane `depth` along its normal, its ends met with the body as a one-sided cut meets them
/// (`ToolEnds::OneSidedCut`, the reach of the slots of the merge matrix).
pub(crate) fn cut_through(depth: f64) -> PrismReach {
    PrismReach::Span(ToolSpan { start: Length::mm(0.0), length: Length::mm(depth), ends: ToolEnds::OneSidedCut })
}

/// A new body: the work that makes it from nothing and what its faces are named after.
pub(crate) struct Made {
    /// The work.
    pub(crate) work: Work,
    /// What its faces are named after.
    pub(crate) sources: RoleSources,
}

impl Made {
    /// A work named after its node alone.
    pub(crate) fn plain(work: Work) -> Made {
        Made { work, sources: RoleSources::NodeOnly }
    }
}

/// A prism of `profiled` as far as `reach`: a new body.
pub(crate) fn prism(profiled: Profiled, reach: PrismReach) -> Made {
    Made {
        work: Work::Prism(PrismAsk { profiles: profiled.profiles, reach, combine: Combine::NewBody }),
        sources: profiled.sources,
    }
}

/// A prism of `profiled` as far as `reach` meeting its source as `combine`.
pub(crate) fn prism_on(profiled: Profiled, reach: PrismReach, combine: Combine) -> Step {
    let intent = match combine {
        Combine::Cut => Intent::RemovesVolumeInside,
        Combine::Intersect => Intent::KeepsVolumeInside,
        Combine::NewBody | Combine::Add => Intent::AddsVolume,
    };
    let work = Work::Prism(PrismAsk { profiles: profiled.profiles, reach, combine });
    Step { work, intent, sources: profiled.sources }
}

/// A block of `size` with its least corner at `at`: a new body (the matrix's own block).
pub(crate) fn block(size: Vec3, at: Point3) -> Made {
    Made::plain(crate::contract::fixture::block_at(size, at, Combine::NewBody))
}

/// A round bar of `bar` standing on the origin along Z: a new body.
pub(crate) fn bar_of(bar: Round) -> Made {
    bar_at(bar, Point3::ORIGIN)
}

/// A round along Z: its radius and how far it runs, mm.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Round {
    /// The radius.
    pub(crate) radius: f64,
    /// How far it runs along Z.
    pub(crate) length: f64,
}

/// A round bar of `bar` standing on `at` along Z: a new body.
pub(crate) fn bar_at(bar: Round, at: Point3) -> Made {
    Made::plain(rod_at(Rod { radius: bar.radius, height: bar.length }, at, Combine::NewBody))
}

/// `profiled` turned `degrees` about the world Y axis: a new body.
pub(crate) fn turned(profiled: Profiled, degrees: f64) -> Made {
    let work = Work::Revolve(RevolveAsk {
        profiles: profiled.profiles,
        axis: AxisLine { origin: Point3::ORIGIN, direction: Unit3::Y },
        turn: RevolveTurn { angle: Angle::degrees(degrees), way: Way::Forward },
        combine: Combine::NewBody,
    });
    Made { work, sources: profiled.sources }
}

/// The rectangle spanning `plan` on XY as one region, its sides from lines `first` to `first + 3` and its contour
/// `first + 50`.
pub(crate) fn rect_profile(plan: Span2, first: u64) -> Profiled {
    drawn(Frame3::WORLD, vec![region(rect(plan, first), first + 50)])
}

/// The picks of `edges`, by their names, in order from place 1.
pub(crate) fn picks(edges: &[NameId]) -> RoleSources {
    let picked =
        (1_u16..).zip(edges).map(|(place, live)| PickedEdge { live: *live, place, by: PickedBy::Name }).collect();
    RoleSources::Blend { picked }
}

/// A rounding of `edges` at `radius` (the work of the operation matrix), each picked by its name.
pub(crate) fn fillet(edges: Vec<NameId>, radius: f64) -> Step {
    let sources = picks(&edges);
    Step { work: crate::contract::matrix::fillet(edges, radius), intent: Intent::ChangesFaces, sources }
}

/// A bevel of `edges` of one leg (the work of the cross matrix), each picked by its name.
pub(crate) fn chamfer(edges: Vec<NameId>, leg: f64) -> Step {
    let sources = picks(&edges);
    let work = crate::contract::cross_shapes::chamfer(EdgeChoice::Named { edges }, leg);
    Step { work, intent: Intent::ChangesFaces, sources }
}

/// A wall of `thickness` inward, the faces `open` left open.
pub(crate) fn shell(open: Vec<NameId>, thickness: f64) -> Step {
    Step::plain(
        Work::Shell(ShellAsk {
            reach: qymcad_kernel_port::ChainReach::Asked,
            thickness: Length::mm(thickness),
            side: ShellSide::Inward,
            open,
        }),
        Intent::RemovesVolumeInside,
    )
}

/// The body and `count - 1` copies, each `by` from the one before.
pub(crate) fn row(count: u32, by: Vec3) -> Vec<Placement> {
    (0..count).map(|i| Placement::shift(by * f64::from(i))).collect()
}

/// The body and `count - 1` copies turned about the world Z axis, `total` degrees spread over the copies.
pub(crate) fn turns(count: u32, total: f64) -> Vec<Placement> {
    let axis = AxisLine { origin: Point3::ORIGIN, direction: Unit3::Z };
    (0..count).map(|i| Placement::about_line(axis, Angle::degrees(total * f64::from(i) / f64::from(count)))).collect()
}

/// A pattern of the body at `copies` (the first the body itself).
pub(crate) fn pattern(copies: Vec<Placement>) -> Step {
    Step::plain(Work::Pattern(PatternAsk { joins: qymcad_kernel_port::PatternJoins::United, copies }), Intent::Places)
}

/// The body mirrored in `plane`, kept beside its image.
pub(crate) fn mirror(plane: Plane) -> Step {
    let of = MirrorOf::Body { keeps: MirrorKeeps::Both };
    Step::plain(Work::Mirror(MirrorAsk { plane, of, with: Vec::new() }), Intent::Places)
}

/// The body split by `plane` into `pieces`.
pub(crate) fn split(plane: Plane, pieces: u32) -> Step {
    Step::plain(Work::SplitBody(SplitAsk { plane }), Intent::SplitsInto { pieces: PieceCount::of(pieces) })
}

/// The solid at `index` of a split taken as a body of its own.
pub(crate) fn take(index: u32) -> Step {
    Step::plain(
        Work::TakeSolid(TakeSolidAsk { solid: SolidIndex { index }, pieces: PiecesTaken::Whole }),
        Intent::ChangesFaces,
    )
}

/// The body met by body `tool` as `joining`.
pub(crate) fn boolean(tool: u64, joining: Joining) -> Step {
    let intent = match joining {
        Joining::Add => Intent::AddsVolume,
        Joining::Cut => Intent::RemovesVolumeInside,
        Joining::Intersect => Intent::KeepsVolumeInside,
    };
    Step::plain(
        Work::Boolean(BooleanAsk { tool: BodyKey::from_bits(tool), joining, carry: Placement::IDENTITY }),
        intent,
    )
}

/// Plain holes of `diameter` through all at `sites`, each frame's normal the outward normal of its face, each site
/// named after its sketch point from `first`.
pub(crate) fn holes(sites: &[Frame3], diameter: f64, first: u64) -> Step {
    let sites = sites
        .iter()
        .zip(first..)
        .map(|(frame, point)| {
            let name = SiteName::AtPoint { point: EntityKey::from_bits(point) };
            HoleSite { frame: *frame, name }
        })
        .collect();
    let tool = HoleTool { diameter: Length::mm(diameter), depth: HoleDepth::ThroughAll, recess: Recess::Plain };
    Step::plain(Work::Hole(HoleAsk { tool, sites }), Intent::RemovesVolumeInside)
}

/// The frame of a site at `at` whose normal is `normal`: what a hole is drilled against, laid as the contract's
/// `bodies::frame_on` lays the frame on a flat face.
pub(crate) fn site(at: Point3, normal: Unit3) -> Frame3 {
    Frame3::from_normal(Plane { origin: at, normal }, Angle::ZERO)
}

/// A thread groove of lead 2 cut along the round face `round` about the Z axis through `at`, from `at` up: the
/// matrix's own groove profile.
pub(crate) fn thread(at: Point3, round: Round) -> Step {
    let groove = [Point2 { x: -0.4, y: -0.5 }, Point2 { x: 0.4, y: -0.5 }, Point2 { x: 0.0, y: 0.2 }];
    let work = Work::Helical(HelicalAsk {
        axis: AxisLine { origin: at, direction: Unit3::Z },
        radius: Length::mm(round.radius),
        profile: qymcad_curve2::wire::encode_curves(&polygon(&groove)),
        pitch: HelixPitch { lead: Length::mm(2.0), starts: 1, hand: Hand::Right },
        run: HelixRun { length: Length::mm(round.length), lead_in: Length::mm(0.0), lead_out: Length::mm(0.0) },
        kind: HelixKind::Groove,
        crest_relief: Length::mm(0.0),
    });
    Step::plain(work, Intent::RemovesVolumeInside)
}

/// `faces` tilted by `degrees` about the plane `neutral`, pulled along its normal.
pub(crate) fn draft(faces: Vec<NameId>, degrees: f64, neutral: Plane) -> Step {
    Step::plain(
        Work::Draft(DraftAsk { faces, angle: Angle::degrees(degrees), pull: neutral.normal, neutral }),
        Intent::ChangesFaces,
    )
}

/// A smooth solid loft through the circle `sections` about the Z axis, each section positional.
pub(crate) fn loft_of_circles(sections: &[Section]) -> Made {
    let sections = sections
        .iter()
        .map(|s| PlacedWire {
            plane: flat_at(s.height),
            wire: qymcad_curve2::wire::encode_curves(&[Curve::Round(Arc2 {
                centre: Point2 { x: 0.0, y: 0.0 },
                radius: s.radius,
                start: Angle::ZERO,
                sweep: Sweep::Whole,
            })]),
        })
        .collect();
    let result = LoftResult::Solid { combine: Combine::NewBody };
    Made::plain(Work::Loft(LoftAsk { sections, walls: LoftWalls::Smooth, result, path: None }))
}

/// A circle section of a loft: its height and its radius, mm.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Section {
    /// Its height.
    pub(crate) height: f64,
    /// Its radius.
    pub(crate) radius: f64,
}

/// The face name `node` gives in `role` from sketch entity `entity`, whole: a name known before the body is built.
pub(crate) fn after_entity(node: u64, role: FaceRole, entity: u64) -> NameId {
    let source = qymcad_kernel_port::NameSource::Entity { entity: EntityKey::from_bits(entity) };
    NameId::of_face(&qymcad_kernel_port::FaceName::whole(qymcad_kernel_port::NodeKey::from_bits(node), role, source))
}

/// The radius of a round edge, `None` for any other.
pub(crate) fn radius_of(edge: &EdgeInfo) -> Option<f64> {
    match edge.edge.shape {
        qymcad_mesh::EdgeShape::Circular(c) => Some(c.radius.mm),
        qymcad_mesh::EdgeShape::Straight | qymcad_mesh::EdgeShape::Other => None,
    }
}

/// Whether `face` looks along `normal`, to a thousandth.
pub(crate) fn looks(face: &FaceInfo, normal: Vec3) -> bool {
    (face.normal.get() - normal).length() < 1e-3
}
