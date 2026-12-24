//! THE RUN OF A SETUP AS THE VIEW SHOWS IT: computed off the window's thread by the one door of the CAM's data
//! ([`qymcad_cam::simulate()`]), and at any time of it the stock as it is left and the cutter over it, made meshes. The
//! one job owned here: the run asked of the seat of derived values, and what stands in the view of it at a time; its
//! stock is drawn by [`crate::sim_tiles`], the work it is made of planned by [`crate::setup_work`].

use std::any::Any;
use std::sync::{Arc, Mutex, PoisonError};

use qymcad_cam::{
    Before, CamRefusal, CamSection, CopyCut, CutterAt, FixtureId, FixturesLaid, OffAsk, OffParts, OperationId,
    PartsCompared, RestBefore, SetupId, SetupLaid, SimAsk, SimParts, Simulation, StockAt, off_parts,
};
use qymcad_doc::LaidRef;
use qymcad_kernel_port::{NodeKey, Stop};
use qymcad_math::{Fnv128, Length, Placement, Point2, Rotation3};
use qymcad_mesh::{Mesh, MeshRefusal};
use qymcad_ops::{Derive, DeriveAsk, DerivedFacts, Keeps, LastOf};
use qymcad_phrase::{Phrase, Said, key};
use qymcad_raster::{Overlay, OverlayList};
use qymcad_rebuild::drawn_mesh;
use qymcad_scene::{LaidBody, LaidLook};
use qymcad_threads::ThreadBudget;
use qymcad_toolpath::CutterShape;

use crate::derived::{KnownAsk, Seen, seen, seen_before};
use crate::kit::{Flying, KitFrom};
use crate::marks::STOCK_LOOK;
use crate::path_view::Paths;
use crate::setup_bodies::{BodiesOf, ClampsOf, FixturesHeld, PartDrawn, PartsRead, drawn_of, fixtures_held, parts_of};
use crate::setup_work::{WorkAsked, WorkMade, WorkPlanned, work_planned};
use crate::sim_tiles::{Coloured, StockDrawn, TilesOf, tile_solid};
use crate::surfaces::FinestCuts;

/// What tells the run of a setup apart from another value the Machining derives under its digest.
const RUN_TAG: &str = "machining-run";
/// The name the rest a setup leaves is kept under among the derived values.
const REST_TAG: &str = "machining-rest";
/// The name the comparison of the stock shown with its parts is kept under.
const COMPARED_TAG: &str = "machining-compared";
/// The name the worst places of the stock shown are kept under.
const OFF_TAG: &str = "machining-worst";
/// The tag the clamps of a run are laid under, each by its id: a tag of its own, so a clamp of the run is no record
/// of the plan the view selects.
const FIXTURE: &str = "machining-run-fixture";
/// The tag the cutter is laid under.
const CUTTER: &str = "machining-cutter";
/// How far the cutter drawn stands over the top of the stock at its deepest, in its diameters.
const CUTTER_OVER: f64 = 2.0;
/// How many flats the cutter drawn has round it: one of 20 mm is 0.005 mm off round between.
const CUTTER_SIDES: u32 = 96;

/// What a run is asked of.
#[derive(Clone, Copy)]
pub(crate) struct RunAsked<'a> {
    /// The setup.
    pub(crate) setup: SetupId,
    /// The section that holds it.
    pub(crate) held: &'a CamSection,
    /// The section as the document keeps it, with the copies of the parts, and the keys of its paths.
    pub(crate) from: KitFrom<'a>,
    /// How fast its machine goes through the air, and the nose of its spindle.
    pub(crate) flying: &'a Flying,
}

/// THE RUN OF A SETUP `asked`, computed once for what it is run from and read by every frame after.
///
/// # Errors
///
/// The setup is gone or does not measure, the tool of one of its operations is gone.
pub(crate) fn run_seen(asked: RunAsked<'_>, facts: &dyn DerivedFacts) -> Result<Seen<Arc<RunShown>>, CamRefusal> {
    let of = BodiesOf { held: asked.held, sides: asked.from.sides };
    let paths = asked.from.own.paths_of(of);
    let Some(keyed) = run_keyed(asked, &paths, facts)? else { return Ok(Seen::Waiting) };
    // one setup is shown at once, and a run holds its stock at many times and its meshes: the one before is let go
    let (key, keeps, unfinished) = (keyed.key, Keeps::Last(RUN_TAG), key!("cam-sim-unfinished"));
    // the work is planned only for a run never asked: the view asks at every frame of a run played
    if let Some(held) = seen_before(facts, KnownAsk { key, keeps, unfinished }) {
        return Ok(held);
    }
    let rates = asked.flying.rapids.rates;
    let work = WorkAsked { paths: &paths, setup: asked.setup, until: Before::End, rates };
    let Some(work) = work_planned(work, facts)? else { return Ok(Seen::Waiting) };
    let make = || -> Arc<dyn Derive> { Arc::new(keyed.clone().made(work.clone(), asked)) };
    Ok(seen(facts, &DeriveAsk { key, make: &make, keeps }, unfinished))
}

/// THE REST THE SETUP `asked` LEAVES: its run made to its end, the block left as the veils of its tiles - what the
/// stock of a setup after it is drawn as. One kept for each setup: the view asks it at every frame for each setup that
/// takes a rest, beside the run of the setup shown; an edit asks another key and lets the one before of that setup go.
///
/// # Errors
///
/// The setup is gone or does not measure, the tool of one of its operations is gone.
pub(crate) fn rest_seen(asked: RunAsked<'_>, facts: &dyn DerivedFacts) -> Result<Seen<Arc<RestShown>>, CamRefusal> {
    let of = BodiesOf { held: asked.held, sides: asked.from.sides };
    let (setup, rates) = (asked.setup, asked.flying.rapids.rates);
    let paths = asked.from.own.paths_of(of);
    let key = paths.stock_before(setup, Before::End)?;
    let mut hash = Fnv128::new();
    hash.bytes(REST_TAG.as_bytes());
    hash.bytes(&key.to_le_bytes());
    let key = hash.value();
    let keeps = Keeps::LastOf(LastOf { name: REST_TAG, of: u128::from(setup.raw()) });
    let unfinished = key!("cam-sim-unfinished");
    if let Some(held) = seen_before(facts, KnownAsk { key, keeps, unfinished }) {
        return Ok(held);
    }
    let Some(planned) = work_planned(WorkAsked { paths: &paths, setup, until: Before::End, rates }, facts)? else {
        return Ok(Seen::Waiting);
    };
    let make = || -> Arc<dyn Derive> { Arc::new(RestMade { work: planned.clone().made(asked.held) }) };
    Ok(seen(facts, &DeriveAsk { key, make: &make, keeps }, unfinished))
}

/// THE BLOCK A SETUP LEAVES, as the veils of its tiles in the world, laid once when its run is made: a rest of a fine
/// grid holds millions of triangles, and the view draws it at every frame.
#[derive(Debug)]
pub(crate) struct RestShown {
    veils: Vec<Overlay>,
}

impl RestShown {
    /// Its tiles as veils of the stock in the world: shared, not laid again.
    pub(crate) fn veils(&self) -> Vec<Overlay> {
        self.veils.clone()
    }
}

/// The work of a setup, done to tell what it leaves.
struct RestMade {
    work: WorkMade,
}

impl Derive for RestMade {
    fn derive(&self, stop: &dyn Stop) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        let end = self.work.left_at_end(stop).map_err(|refusal| refusal.phrase())?;
        let RestBefore { left, frame } = end.rest();
        let veils = left
            .tiles()
            .iter()
            .enumerate()
            .filter_map(|(number, tile)| tile_solid(left, number, tile.heights()).ok())
            .flat_map(|mesh| qymcad_raster::mesh_veil(&mesh, frame, &[], STOCK_LOOK))
            .collect();
        Ok(Arc::new(Arc::new(RestShown { veils })))
    }
}

/// A run told by its key: what it is keyed by beside its operations, read already.
#[derive(Clone)]
struct RunKeyed {
    key: u128,
    parts: Option<Vec<PartDrawn>>,
    fixtures: FixturesHeld,
}

impl RunKeyed {
    /// The run `asked` of the work `work`, its operations drafted.
    fn made(self, work: WorkPlanned, asked: RunAsked<'_>) -> RunMade {
        let fixtures = self.fixtures.laid(work.laid());
        RunMade {
            key: self.key,
            work: work.made(asked.held),
            flying: asked.flying.clone(),
            parts: self.parts,
            fixtures,
            held_fixtures: self.fixtures,
        }
    }
}

/// THE KEY OF THE RUN OF THE SETUP `asked`: the numbers of the setup, all its stock starts from, the keys of its
/// `paths` in the order they are cut with the numbers of their tools - a change is between two of them -, its machine,
/// its clamps and its parts. `None` while a copy is being drawn.
///
/// # Errors
///
/// The setup is gone or does not measure, the tool of one of its operations is gone.
fn run_keyed(asked: RunAsked<'_>, paths: &Paths<'_>, facts: &dyn DerivedFacts) -> Result<Option<RunKeyed>, CamRefusal> {
    let RunAsked { setup, held, flying, .. } = asked;
    let of = paths.of();
    let mut hash = Fnv128::new();
    hash.bytes(RUN_TAG.as_bytes());
    hash.bytes(&paths.stock_start(setup)?.to_le_bytes());
    for one in held.cuts_in(setup) {
        hash.bytes(&one.operation.raw().to_le_bytes());
        // the key of a path holds the meshes it is computed from
        hash.bytes(&paths.key_of(one.operation)?.to_le_bytes());
        let tool = held.operation(one.operation).and_then(|op| held.tool(op.tool));
        hash.bytes(&tool.map_or(0, |tool| tool.number).to_le_bytes());
        match one.cut {
            CopyCut::Every => hash.bytes(b"every"),
            CopyCut::At(copy) => hash.bytes(&copy.to_le_bytes()),
        }
    }
    flying.key_in(&mut hash);
    let on = held.setup(setup).map(|kept| kept.parts.clone()).unwrap_or_default();
    let Some(fixtures) = fixtures_held(of, facts, ClampsOf::Kept(setup)) else { return Ok(None) };
    fixtures.key_in(&mut hash);
    let finest = FinestCuts::of(held);
    let parts = match drawn_of(of, facts, &on, &|part| finest.fineness(setup, part)) {
        PartsRead::Drawn(parts) => Some(parts),
        PartsRead::Unread => None,
        PartsRead::Waiting => return Ok(None),
    };
    for part in parts.iter().flatten() {
        part.key_in(&mut hash);
    }
    Ok(Some(RunKeyed { key: hash.value(), parts, fixtures }))
}

/// Whether the cuts of a run are held against its parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PartsSeen {
    /// They are.
    Held,
    /// A part has no shape to be drawn: a cut into it is not told.
    Unread,
}

/// The run of a setup, computed off the window's thread.
struct RunMade {
    key: u128,
    /// The setup, its operations and what its stock starts from.
    work: WorkMade,
    flying: Flying,
    /// Its parts; `None` for parts with no shape to read.
    parts: Option<Vec<PartDrawn>>,
    /// Its clamps, laid in its axes.
    fixtures: FixturesLaid,
    /// Its clamps as the view draws them.
    held_fixtures: FixturesHeld,
}

impl RunMade {
    /// THE RUN, from its stock as it starts.
    ///
    /// # Errors
    ///
    /// The stock lays no grid; the run was stopped.
    fn simulated(&self, parts: Option<&SimParts>, stop: &dyn Stop) -> Result<Simulation, CamRefusal> {
        self.work.started(stop, |start| {
            qymcad_cam::simulate(SimAsk {
                setup: self.work.setup(),
                operations: self.work.operations(),
                rates: self.flying.rapids.rates,
                parts,
                start,
                fixtures: &self.fixtures,
                nose: self.flying.nose.as_ref(),
                change: self.flying.change,
                threads: self.work.threads(),
                stopped: &|| stop.asked(),
            })
        })
    }
}

impl Derive for RunMade {
    fn derive(&self, stop: &dyn Stop) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        let setup = self.work.setup();
        let SetupLaid { frame, block, .. } = setup;
        let parts = self.parts.as_deref().map(|parts| parts_of(parts, frame));
        let seen = if parts.is_some() { PartsSeen::Held } else { PartsSeen::Unread };
        let run = self.simulated(parts.as_ref(), stop).map_err(|refusal| refusal.phrase())?;
        let outline = self.parts.iter().flatten().flat_map(PartDrawn::outline).collect();
        let outline = Arc::new(OverlayList { items: outline });
        let height = block.max.z - block.min.z;
        let item = |id: FixtureId| LaidRef::new(FIXTURE, id.raw());
        let fixtures = self.held_fixtures.bodies(setup, &item);
        let key = self.key;
        let shown = RunShown { key, run, parts: seen, outline, frame, height, fixtures, drawn: Mutex::default() };
        Ok(Arc::new(Arc::new(shown)))
    }
}

/// A RUN AND WHAT IS DRAWN OF IT: the meshes of the time shown last are kept, as a run is shown at one time at once.
#[derive(Debug)]
pub(crate) struct RunShown {
    /// What it is held under.
    key: u128,
    run: Simulation,
    parts: PartsSeen,
    /// The edges of the parts, in the world.
    outline: Arc<OverlayList>,
    /// Where the axes of the setup stand in the world.
    frame: Placement,
    /// How tall the box of the stock is, mm.
    height: f64,
    /// Its clamps, standing in the world.
    fixtures: Vec<LaidBody>,
    drawn: Mutex<Kept>,
}

/// What was drawn last.
#[derive(Debug, Default)]
struct Kept {
    stock: Option<StockAt>,
    tiles: StockDrawn,
    cutter: Option<CutterDrawn>,
}

/// The tool of an operation drawn whole - its cutter, shank and holder as the run checks them - its tip at the origin.
#[derive(Debug)]
struct CutterDrawn {
    operation: OperationId,
    drawn: Result<qymcad_kernel_port::Drawn, MeshRefusal>,
}

/// What stands in the view at a time of a run.
pub(crate) struct RunLaid {
    /// The tiles of the stock and the cutter.
    pub(crate) bodies: Vec<LaidBody>,
    /// Why one of them does not stand there, when no mesh holds it.
    pub(crate) refused: Option<MeshRefusal>,
}

impl RunLaid {
    /// One body more, none where there is nothing to show, or why no mesh holds it.
    fn put(&mut self, body: Result<Option<LaidBody>, &MeshRefusal>) {
        match body {
            Ok(body) => self.bodies.extend(body),
            Err(why) => self.refused = Some(*why),
        }
    }
}

impl RunShown {
    /// The run.
    pub(crate) fn run(&self) -> &Simulation {
        &self.run
    }

    /// Whether its cuts are held against its parts.
    pub(crate) fn parts(&self) -> PartsSeen {
        self.parts
    }

    /// THE EDGES OF THE PARTS OVER THE STOCK, in the world: the part stands inside the stock, and seen through it tells
    /// where the cutter may go. Reported behaviour: a cut into the part was told of while only the block and the cutter
    /// were seen, and nothing showed what it was cut into.
    pub(crate) fn outline(&self) -> Overlay {
        Overlay::standing(&self.outline)
    }

    /// THE STOCK AS IT IS LEFT AND THE CUTTER OVER IT `time` seconds from the start, laid in the world, the surface of
    /// the stock coloured by `coloured`.
    /// Its tiles are made on `threads`.
    pub(crate) fn laid(&self, time: f64, coloured: &Coloured, threads: Option<&ThreadBudget>) -> RunLaid {
        let mut drawn = self.drawn.lock().unwrap_or_else(PoisonError::into_inner);
        let Kept { stock, tiles, cutter } = &mut *drawn;
        let now = self.run.stock_at(time, stock.as_ref());
        tiles.retile(TilesOf { run: &self.run, left: now.left(), coloured }, threads);
        let mut laid = RunLaid { bodies: self.fixtures.clone(), refused: None };
        for body in tiles.bodies(self.frame) {
            laid.put(body);
        }
        if let Some(at) = self.run.cutter_at(time) {
            laid.put(self.cutter_laid(at, cutter).map(Some));
        }
        *stock = Some(now);
        laid
    }

    /// The tool where it stands `at`, drawn again into `held` when it is the tool of another operation: whole, as the
    /// run checks it, where the run holds its operation; its cutter alone where it does not.
    fn cutter_laid<'a>(&self, at: CutterAt, held: &'a mut Option<CutterDrawn>) -> Result<LaidBody, &'a MeshRefusal> {
        let fresh = || {
            let tall = self.tall(at.cutter);
            let outline = match self.run.runs().iter().find(|run| run.operation == at.operation) {
                // the holder and the nose of the spindle drawn whole, not cut off over the stock
                Some(run) => {
                    run.reach.outline(run.reach.told_top().map_or(tall, |top| Length::mm(top.mm.max(tall.mm))))
                }
                None => at.cutter.swept().outline(tall),
            };
            CutterDrawn { operation: at.operation, drawn: cutter_drawn(&outline) }
        };
        if held.as_ref().is_some_and(|held| held.operation != at.operation) {
            *held = None;
        }
        let drawn = held.get_or_insert_with(fresh).drawn.as_ref()?;
        Ok(LaidBody {
            item: LaidRef::new(CUTTER, 0),
            built: Arc::clone(&drawn.built),
            kinds: drawn.faces.clone(),
            lines: Arc::clone(&drawn.lines),
            vertices: Arc::default(),
            world: Placement { rotation: Rotation3::IDENTITY, shift: at.place.to_vec() }.then(self.frame),
            look: LaidLook::Cutter,
        })
    }

    /// How tall the cutter `shape` is drawn: over the top of the stock even at its bottom.
    fn tall(&self, shape: CutterShape) -> Length {
        // the height of the box, not of a cell: a bar or a body may stand at the bottom over the first one
        Length::mm(self.height + CUTTER_OVER * shape.diameter().mm)
    }
}

/// THE WORST PLACES OF THE STOCK AT THE END OF THE RUN `shown`, worked out by a job off the window's thread once its
/// colours are asked, whatever the tolerance; one kept at a time, as one run is shown.
pub(crate) fn off_seen(shown: &Arc<RunShown>, facts: &dyn DerivedFacts) -> Seen<OffParts> {
    let mut hash = Fnv128::new();
    hash.bytes(OFF_TAG.as_bytes());
    hash.bytes(&shown.key.to_le_bytes());
    let make = || -> Arc<dyn Derive> { Arc::new(OffMade { shown: Arc::clone(shown) }) };
    let ask = DeriveAsk { key: hash.value(), make: &make, keeps: Keeps::Last(OFF_TAG) };
    seen(facts, &ask, key!("cam-sim-unfinished"))
}

/// A run whose stock is to be measured against its parts.
struct OffMade {
    shown: Arc<RunShown>,
}

impl Derive for OffMade {
    fn derive(&self, stop: &dyn Stop) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        let run = &self.shown.run;
        let asked = run.asked().ok_or_else(|| Phrase::new(key!("cam-sim-parts-unread")))?;
        let end = run.stock_at(run.total(), None);
        let off = off_parts(OffAsk { left: end.left(), asked, stopped: &|| stop.asked() });
        Ok(Arc::new(off.map_err(|refusal| refusal.phrase())?))
    }
}

/// THE PARTS OF THE RUN `shown` READY TO BE COMPARED WITH ITS STOCK within `within`, worked out by a job off the
/// window's thread; one kept at a time, as one run is shown. `None` for parts with no shape to read.
pub(crate) fn compared_seen(
    shown: &Arc<RunShown>,
    within: Length,
    facts: &dyn DerivedFacts,
) -> Option<Seen<Arc<PartsCompared>>> {
    shown.run.asked()?;
    let mut hash = Fnv128::new();
    hash.bytes(COMPARED_TAG.as_bytes());
    hash.bytes(&shown.key.to_le_bytes());
    hash.bytes(&within.mm.to_le_bytes());
    let make = || -> Arc<dyn Derive> { Arc::new(ComparedMade { shown: Arc::clone(shown), within }) };
    let ask = DeriveAsk { key: hash.value(), make: &make, keeps: Keeps::Last(COMPARED_TAG) };
    Some(seen(facts, &ask, key!("cam-sim-unfinished")))
}

/// A run whose parts are to be compared with its stock.
struct ComparedMade {
    shown: Arc<RunShown>,
    within: Length,
}

impl Derive for ComparedMade {
    fn derive(&self, stop: &dyn Stop) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        let asked = self.shown.run.asked().ok_or_else(|| Phrase::new(key!("cam-sim-parts-unread")))?;
        let parts = PartsCompared::of(asked, self.within, &|| stop.asked()).map_err(|refusal| refusal.phrase())?;
        Ok(Arc::new(Arc::new(parts)))
    }
}

/// The tool turned from `outline`, its tip at the origin.
fn cutter_drawn(outline: &[Point2]) -> Result<qymcad_kernel_port::Drawn, MeshRefusal> {
    drawn_mesh(Mesh::turned(outline, CUTTER_SIDES)?, NodeKey::from_bits(0))
}
