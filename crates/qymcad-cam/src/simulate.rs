//! THE WORK OF A SETUP RUN WITHOUT A MACHINE: its operations in the order of the plan, each cutting what the ones
//! before it left of the stock. The one job owned here: where the cutter stands at a time, what is left of the stock
//! then, how long the work takes and what goes wrong on the way. The moves are those the program is written from
//! ([`crate::laid_path`]). A cut is held against the parts of the setup, so a cutter that goes into one is named. The
//! way from an operation to the next is run with it as the shortest safe one ([`Clocked::led_by`]): up, the tool
//! changed there, across and down to the first place; the way to the first of them starts where nobody here knows.

mod hollows;
mod leave;
mod start;

use std::sync::Arc;

use qymcad_math::{Box2, Length, Point3, Span3, tol};
use qymcad_mesh::Triangle3;
use qymcad_toolpath::{
    AxisFeeds, BlockLeft, CellAt, ChangeSeconds, Clocked, CutDone, CutterShape, CutterSwept, DrillCycle, Ground,
    HoleCutter, PathLink, Pieces, Spent, SpindleNose, Stretch, Sweep3, TOUCHED, ToolPiece, ToolReach,
};

use hollows::{Hollow, hollows_drawn};
pub use leave::{LeaveAsk, StockFound, StockLeft, left_after};
pub(crate) use start::untouched;
pub use start::{RestBefore, StockStart};

use crate::clash::{self, ClashGrounds, ClashKind, GroundsAsk};
use crate::{
    CamRefusal, CopyCut, CurvesTaken, FixturesLaid, HeightAt, HeightFrom, OperationDraft, OperationId, OperationInput,
    OperationKind, OperationParts, PathOf, PathWork, SetupLaid,
};

/// How many cells of the longer side of the stock its grid has: a part of 100 mm is cut in cells of 0.1 mm.
const CELLS_ALONG: f64 = 1000.0;
/// The finest cell, mm: under it the steps of the walls are finer than the sag the path is drawn with.
const FINEST_CELL: f64 = 0.05;
/// How many cells are tried between two places the stock is kept whole at: a jump to any time cuts as many again at
/// most, and one move - 0.11 s in a release build.
const CELLS_BETWEEN: u64 = 1_000_000;
/// How deep a cut may go into a part and say nothing, mm: a floor is cut at the very height of its face, so all that is
/// left under it is rounding; a hundredth is what a mill is set to. The same hundredth over the bottom makes a column
/// of the stock a setup before left material: a cell cut through stands at the bottom to the rounding of f32.
pub(crate) const GOUGED: f64 = 0.01;

/// An operation to run: the row it is, what it asks and the parts it cuts.
#[derive(Clone, Debug, PartialEq)]
pub struct SimOperation {
    /// The row.
    pub id: OperationId,
    /// What it asks, its tool whole.
    pub asked: OperationDraft,
    /// The copies of it cut in this going.
    pub cut: CopyCut,
    /// The parts its records name ([`OperationParts::of`]).
    pub parts: OperationParts,
    /// The top of the material it finds left over the zero: the floor of the facings before it
    /// ([`crate::CamSection::measured_before`]).
    pub left_top: f64,
}

/// THE PARTS OF A SETUP as a cut must leave them.
#[derive(Clone, Debug, PartialEq)]
pub struct SimParts {
    /// The triangles of their surfaces, in the axes of the setup.
    pub triangles: Vec<Triangle3>,
    /// How far a triangle may stray from the true surface.
    pub strays: Length,
}

/// What a simulation is run from.
#[derive(Clone, Copy)]
pub struct SimAsk<'a> {
    /// The setup as it stands: its stock and its axes.
    pub setup: SetupLaid,
    /// Its operations, in the order of the plan.
    pub operations: &'a [SimOperation],
    /// How fast the machine goes through the air.
    pub rates: AxisFeeds,
    /// The parts its cuts are held against; `None` for parts with no shape to read, whose gouges are not told.
    pub parts: Option<&'a SimParts>,
    /// What its stock starts from beside its box: the shape of a body, the run of a setup before.
    pub start: StockStart<'a>,
    /// Its clamps, laid in its axes ([`crate::fixtures_laid`]).
    pub fixtures: &'a FixturesLaid,
    /// The nose of the spindle of its machine over the holder, where the maker tells it.
    pub nose: Option<&'a SpindleNose>,
    /// How long its machine changes a tool, where that is told: untold, a change takes no time of the run.
    pub change: Option<ChangeSeconds>,
    /// Whether whoever asked wants it no more: asked before each operation and each of its moves.
    pub stopped: &'a dyn Fn() -> bool,
}

/// An operation run: when it starts and its path against the clock.
#[derive(Clone, Debug)]
pub struct SimRun {
    /// The row it is.
    pub operation: OperationId,
    /// The cutter.
    pub cutter: CutterShape,
    /// The tool whole: the cutter, its shank and its holder - what the run checks and the view draws.
    pub reach: ToolReach,
    /// When it starts, seconds from the start of the setup: where the operation before it ends.
    pub start: f64,
    /// Its path against the clock of the setup, the way from the operation before it first.
    pub clocked: Clocked,
}

/// An operation left out of the run, its path refused.
#[derive(Clone, Debug, PartialEq)]
pub struct SimLeftOut {
    /// The row it is.
    pub operation: OperationId,
    /// Why.
    pub refusal: CamRefusal,
}

/// What goes wrong in a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SimEventKind {
    /// The cutter flies through material.
    RapidInStock,
    /// A cutter that does not cut at its centre is fed straight down into material.
    PlungeInStock,
    /// The cutter is fed into a part.
    Gouge,
    /// The shank over the flutes goes into the stock: the cut is deeper than the flutes are long.
    ShankInStock,
    /// The holder strikes the stock or the part in it.
    HolderInStock,
    /// The cutter is fed into a clamp.
    CutterInFixture,
    /// The cutter flies into a clamp.
    RapidInFixture,
    /// The shank or the holder strikes a clamp.
    HolderInFixture,
    /// The nose of the spindle strikes the stock or the part in it.
    SpindleInStock,
    /// The nose of the spindle strikes a clamp.
    SpindleInFixture,
}

impl SimEventKind {
    /// Every one, in the order they are told.
    pub const ALL: [SimEventKind; 10] = [
        SimEventKind::RapidInStock,
        SimEventKind::PlungeInStock,
        SimEventKind::Gouge,
        SimEventKind::ShankInStock,
        SimEventKind::HolderInStock,
        SimEventKind::CutterInFixture,
        SimEventKind::RapidInFixture,
        SimEventKind::HolderInFixture,
        SimEventKind::SpindleInStock,
        SimEventKind::SpindleInFixture,
    ];
}

/// One thing gone wrong: what, in which operation, and the moves in a row it goes wrong on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SimEvent {
    /// What.
    pub kind: SimEventKind,
    /// The row of the operation.
    pub operation: OperationId,
    /// When the first of its moves starts, seconds from the start of the setup: the cutter asked for then is on it.
    pub time: f64,
    /// When the last of its moves ends.
    pub until: f64,
}

/// THE STOCK AS IT IS LEFT AT A TIME of one run ([`Simulation::stock_at`]).
#[derive(Clone, Debug)]
pub struct StockAt {
    time: f64,
    left: BlockLeft,
    of: Arc<RunMark>,
}

/// What tells a run from any other: every one has a mark of its own.
#[derive(Debug)]
struct RunMark;

/// Where the cutter stands at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CutterAt {
    /// The row of the operation it runs.
    pub operation: OperationId,
    /// The cutter.
    pub cutter: CutterShape,
    /// The place of its lowest point on its axis, in the axes of the setup.
    pub place: Point3,
    /// What it does.
    pub spent: Spent,
}

/// A SETUP RUN: its operations against the clock, the stock kept whole at places of the run close enough for a jump
/// to any time to cut little again, and what goes wrong.
#[derive(Clone, Debug)]
pub struct Simulation {
    runs: Vec<SimRun>,
    whole: StockAt,
    /// In the order of time.
    kept: Vec<StockAt>,
    events: Vec<SimEvent>,
    left_out: Vec<SimLeftOut>,
    total: f64,
    parts: Option<PartsHeld>,
}

/// A run being made: the stock as it is cut on, the parts as the cuts meant to go into them leave them, and the cells
/// tried since the stock was last kept.
struct Running<'a> {
    /// Whether the run is wanted no more ([`SimAsk::stopped`]).
    stopped: &'a dyn Fn() -> bool,
    /// The box of the stock: no piece over its top meets it.
    block: Span3,
    now: StockAt,
    parts: Option<PartsHeld>,
    tried: u64,
    kept: Vec<StockAt>,
    events: Vec<SimEvent>,
}

/// Where an operation run leaves the machine: the place of its cutter and the number of its tool.
#[derive(Clone, Copy)]
struct LeftAt {
    place: Point3,
    number: u32,
}

/// THE SETUP `ask` RUN from its first operation to its last. An operation whose path is refused is left out and named
/// with its reason ([`Simulation::left_out`]); the others run.
///
/// # Errors
///
/// [`CamRefusal::Block`] for a stock that lays no grid; [`CamRefusal::Stopped`] for a run wanted no more.
pub fn simulate(ask: SimAsk<'_>) -> Result<Simulation, CamRefusal> {
    let whole = whole_stock(ask.setup, ask.start)?;
    let parts = ask.parts.map(|parts| {
        let asked = whole.left.standing(&parts.triangles);
        let engraved = asked.drawn_in(parts.strays);
        PartsHeld { allowed: engraved.clone(), engraved, asked }
    });
    // the clamps on a ground of their own, past the stock by the widest tool; the parts stand in the stock, so the
    // holder over a part is the holder over the stock
    let reaches: Vec<ToolReach> =
        ask.operations.iter().map(|one| with_nose(one.asked.tool.record.reach(), ask.nose)).collect();
    let widest = reaches.iter().map(|reach| reach.widest().mm).fold(0.0, f64::max);
    let grounds = ClashGrounds::of(GroundsAsk {
        laid: ask.setup,
        parts: None,
        fixtures: ask.fixtures,
        widest: Length::mm(widest),
    })?;
    let mut running = Running {
        stopped: ask.stopped,
        block: ask.setup.block,
        now: whole.clone(),
        parts,
        tried: 0,
        kept: Vec::new(),
        events: Vec::new(),
    };
    let mut runs: Vec<SimRun> = Vec::new();
    let mut left_out = Vec::new();
    // the first operation with no path: one after it that cuts the rest does not know what it would find
    let mut uncut: Option<OperationId> = None;
    let mut total = 0.0;
    let mut left_at: Option<LeftAt> = None;
    for (one, reach) in ask.operations.iter().zip(reaches) {
        running.wanted()?;
        let before = RestBefore { left: &running.now.left, frame: ask.setup.frame };
        let path = match path_in(ask.setup, one, StockFound::after(before, uncut), ask.stopped) {
            Ok(path) => path,
            // a run given up is no operation left out
            Err(CamRefusal::Stopped) => return Err(CamRefusal::Stopped),
            // an operation cut copy by copy is refused at every one: it is named once
            Err(_) if left_out.iter().any(|left: &SimLeftOut| left.operation == one.id) => continue,
            Err(refusal) => {
                uncut = uncut.or_else(|| leave::unknown_after(one.id, &refusal));
                left_out.push(SimLeftOut { operation: one.id, refusal });
                continue;
            }
        };
        let mut clocked = path.clocked(ask.rates);
        let tool = &one.asked.tool;
        let ends = clocked.stretches().last().map(|last| last.course.to());
        if let Some(LeftAt { place, number }) = left_at {
            let change = ask.change.filter(|_| number != tool.number);
            clocked = clocked.led_by(PathLink { from: place, rates: ask.rates, change });
        }
        left_at = ends.map(|place| LeftAt { place, number: tool.number }).or(left_at);
        let clocked = clocked.starting(total);
        let run = SimRun { operation: one.id, cutter: tool.record.shape, reach, start: total, clocked };
        let into = GoesIn::of(&one.asked);
        let hollows = match into {
            GoesIn::Meant => hollows_drawn(&one.input_in(ask.setup), &one.asked.copies)?,
            GoesIn::UpTo(_) | GoesIn::Never => Vec::new(),
        };
        running.run(&run, Going { into, hollows: &hollows }, &grounds)?;
        total += run.clocked.total();
        runs.push(run);
    }
    let Running { parts, kept, events, .. } = running;
    Ok(Simulation { runs, whole, kept, events, left_out, total, parts })
}

/// THE PATH OF `one` OF THE SETUP `setup` as a run cuts it, finding the stock `found`: the one path of the simulation
/// and of the stock an operation after it finds.
fn path_in(
    setup: SetupLaid,
    one: &SimOperation,
    found: StockFound<'_>,
    stopped: &dyn Fn() -> bool,
) -> Result<PathOf, CamRefusal> {
    let input = OperationInput { found, ..one.input_in(setup) };
    match one.cut {
        CopyCut::Every => crate::laid_path(input, &one.asked.copies, stopped),
        CopyCut::At(copy) => {
            crate::copies::copy_path(&input, crate::copies::CopyOf { copies: &one.asked.copies, copy }, stopped)
        }
    }
}

impl SimOperation {
    /// What its path is computed from in the setup `setup`, its stock whole.
    fn input_in(&self, setup: SetupLaid) -> OperationInput<'_> {
        let OperationDraft { kind, tool, turn, .. } = &self.asked;
        let setup = setup.faced_to(self.left_top);
        OperationInput { kind, tool, setup, parts: &self.parts, turn: *turn, found: StockFound::AsSetup }
    }
}

/// How an operation goes into the parts.
#[derive(Clone, Copy, Debug)]
enum GoesIn {
    /// By what it is for: an engraving, a slot, and a cut along a sketch, go into a part where the drawing asks it - a
    /// pocket drawn on a solid block is meant to go into it - and a cut taken by the outline of the part goes into it
    /// by the depth typed: a flat on a cylinder laid on its side.
    Meant,
    /// This far at most: a drill leaves the cone of its own point, whatever the end of the hole is drawn like, a
    /// counterbore a flat floor; a cut over a surface strays from it within the tolerance it is asked.
    UpTo(Length),
    /// Not at all.
    Never,
}

/// How an operation goes into the parts, and the hollows it is drawn as.
#[derive(Clone, Copy)]
struct Going<'a> {
    into: GoesIn,
    hollows: &'a [Hollow],
}

impl GoesIn {
    /// Of the operation `asked`.
    fn of(asked: &OperationDraft) -> GoesIn {
        let drawn = |curves: &CurvesTaken| curves.sketch().is_some() || curves.outlines_part();
        match &asked.kind {
            OperationKind::Engrave(_)
            | OperationKind::VCarve(_)
            | OperationKind::Chamfer(_)
            | OperationKind::Slot(_)
            | OperationKind::Thread(_) => GoesIn::Meant,
            // a drawing goes under the surface by its depth
            OperationKind::Surface(surface) if surface.way.curves().is_some() => GoesIn::Meant,
            OperationKind::Surface(surface) => GoesIn::UpTo(surface.tolerance),
            OperationKind::Contour(contour) if contour.curves.iter().all(drawn) => GoesIn::Meant,
            OperationKind::Pocket(pocket) if pocket.curves.iter().all(drawn) => GoesIn::Meant,
            // the holes of a sketch go into the part where the drawing asks them
            OperationKind::Drill(drill) if drill.holes.sketch().is_some() => GoesIn::Meant,
            OperationKind::Bore(bore) if bore.holes.sketch().is_some() => GoesIn::Meant,
            // a facing whose depth was typed past its own level - the top of the part, the face picked - cuts a flat
            // into the part as asked; the tool told how deep it goes in before it was made
            OperationKind::Face(face) if under_its_level(face.heights.bottom) => GoesIn::Meant,
            // a cone, a tap and a reamer cut past the plain wall of the hole drawn: a countersink, a thread, a size
            OperationKind::Drill(_) => match asked.tool.hole_cutter() {
                Ok(HoleCutter::Twist(drill)) => GoesIn::UpTo(drill.tip_length()),
                Ok(HoleCutter::Counterbore(_)) => GoesIn::UpTo(Length::mm(0.0)),
                Ok(HoleCutter::Cone(_) | HoleCutter::Tap(_) | HoleCutter::Reamer(_)) => GoesIn::Meant,
                Err(_) => GoesIn::Never,
            },
            OperationKind::Contour(_)
            | OperationKind::Pocket(_)
            | OperationKind::Flats(_)
            | OperationKind::Face(_)
            | OperationKind::Bore(_) => GoesIn::Never,
        }
    }
}

/// Whether `bottom` stands under the level of the cut it is counted from by more than [`tol::HELD`]: past that the
/// tool of the cut says how deep it goes into the part.
fn under_its_level(bottom: HeightAt) -> bool {
    bottom.from == HeightFrom::Chain && bottom.offset.mm < -tol::HELD.mm
}

impl PathOf {
    /// THE PATH AGAINST THE CLOCK of a machine that flies at `rates`: its moves, or its cycles with their pauses.
    #[must_use]
    pub fn clocked(&self, rates: AxisFeeds) -> Clocked {
        match &self.work {
            PathWork::Moves(toolpath) => toolpath.clocked(rates),
            PathWork::Cycles(cycles) => DrillCycle::clocked(&cycles.cycles, cycles.feeds, rates),
        }
    }
}

/// The side of a cell of a grid over `span`: fine enough for its longer side, as the stock of a run and the ground of
/// the check of a path are laid alike, so both say the same of one move.
pub(crate) fn cell_of(span: Span3) -> Length {
    let longest = (span.max.x - span.min.x).max(span.max.y - span.min.y);
    Length::mm((longest / CELLS_ALONG).max(FINEST_CELL))
}

/// The stock of `setup` untouched, laid from `start` in cells fine enough for its longer side.
fn whole_stock(setup: SetupLaid, start: StockStart<'_>) -> Result<StockAt, CamRefusal> {
    let left = untouched(setup, cell_of(setup.block), start)?;
    Ok(StockAt { time: 0.0, left, of: Arc::new(RunMark) })
}

impl SimRun {
    /// The sweep of the cutter along the whole of `stretch`.
    fn swept(&self, stretch: &Stretch) -> Sweep3 {
        let cutter = self.cutter.swept();
        let cutter = match stretch.spent {
            Spent::Air => CutterSwept { radius: Length::mm((cutter.radius.mm - TOUCHED).max(0.0)), ..cutter },
            Spent::Feed | Spent::Pause => cutter,
        };
        Sweep3::new(stretch.course, cutter)
    }

    /// The sweep of the cutter along `stretch` as far as it has gone by `time`.
    fn swept_by(&self, stretch: &Stretch, time: f64) -> Sweep3 {
        let whole = self.swept(stretch);
        if time >= stretch.start + stretch.takes {
            return whole;
        }
        whole.upto((time - stretch.start) / stretch.takes)
    }
}

impl StockAt {
    /// Seconds from the start of the setup.
    #[must_use]
    pub fn time(&self) -> f64 {
        self.time
    }

    /// What is left, in the axes of the setup.
    #[must_use]
    pub fn left(&self) -> &BlockLeft {
        &self.left
    }
}

impl Running<'_> {
    /// Whether the run is still wanted.
    ///
    /// # Errors
    ///
    /// [`CamRefusal::Stopped`] once it is not.
    fn wanted(&self) -> Result<(), CamRefusal> {
        if (self.stopped)() { Err(CamRefusal::Stopped) } else { Ok(()) }
    }

    /// One operation cut, its events noted: one for moves in a row that go wrong alike.
    ///
    /// # Errors
    ///
    /// [`CamRefusal::Stopped`] for a run wanted no more.
    fn run(&mut self, run: &SimRun, going: Going<'_>, grounds: &ClashGrounds) -> Result<(), CamRefusal> {
        let Going { into, hollows } = going;
        let mut last: Option<SimEventKind> = None;
        let before = self.parts.clone();
        let stock = self.now.left.clone();
        for stretch in run.clocked.stretches() {
            self.wanted()?;
            let struck = self.struck(run, stretch, grounds);
            let swept = run.swept(stretch);
            let done = self.now.left.cut(&swept);
            let wrong = struck.or_else(|| match stretch.spent {
                Spent::Feed
                    if done.deepest > TOUCHED
                        && self.parts.as_mut().is_some_and(|parts| parts.gouged(&swept, into)) =>
                {
                    Some(SimEventKind::Gouge)
                }
                Spent::Feed | Spent::Air | Spent::Pause => wrong_with(stretch, run.cutter, done),
            });
            let until = stretch.start + stretch.takes;
            match (wrong, self.events.last_mut()) {
                (Some(kind), Some(event)) if last == Some(kind) => event.until = until,
                (Some(kind), _) => {
                    self.events.push(SimEvent { kind, operation: run.operation, time: stretch.start, until });
                }
                (None, _) => {}
            }
            last = wrong;
            self.now.time = stretch.start + stretch.takes;
            self.tried += u64::from(done.tried);
            if self.tried >= CELLS_BETWEEN {
                self.kept.push(self.now.clone());
                self.tried = 0;
            }
        }
        if let (GoesIn::Meant | GoesIn::UpTo(_), Some(parts), Some(before)) = (into, &mut self.parts, &before) {
            parts.ask_hollows(hollows, self.stopped)?;
            parts.after(before, &stock);
        }
        Ok(())
    }
}

impl Running<'_> {
    /// What goes wrong on `stretch` of `run` before it cuts: the tool against the clamps, then its pieces past the
    /// flutes against the stock as the operations before left it - the part in it with it.
    fn struck(&self, run: &SimRun, stretch: &Stretch, grounds: &ClashGrounds) -> Option<SimEventKind> {
        let clamps = clash::struck(&run.reach, grounds, stretch).map(|struck| match struck.kind {
            ClashKind::CutterInFixture => SimEventKind::CutterInFixture,
            ClashKind::RapidInFixture => SimEventKind::RapidInFixture,
            ClashKind::HolderInFixture | ClashKind::HolderInPart | ClashKind::ShankInPart => {
                SimEventKind::HolderInFixture
            }
            ClashKind::SpindleInFixture | ClashKind::SpindleInPart => SimEventKind::SpindleInFixture,
        });
        clamps.or_else(|| {
            let block = self.block;
            let plan = Box2::of_points([block.min.flat(), block.max.flat()]);
            let stock = Ground { left: &self.now.left, plan, top: block.max.z };
            let reached = run.reach.met(stretch.course, stock, Pieces::PastFlutes)?;
            Some(match reached.piece {
                ToolPiece::Holder => SimEventKind::HolderInStock,
                ToolPiece::Spindle => SimEventKind::SpindleInStock,
                ToolPiece::Shank | ToolPiece::Flutes => SimEventKind::ShankInStock,
            })
        })
    }
}

/// THE PARTS A RUN IS HELD AGAINST, drawn in from their walls but for [`PartsHeld::asked`].
#[derive(Clone, Debug)]
struct PartsHeld {
    /// With what was engraved into them: what a cut is weighed against.
    engraved: BlockLeft,
    /// With the cones the points of the drills left too: what is under them is spoilt.
    allowed: BlockLeft,
    /// As they are asked to come out, their walls where they stand: the shape of the CAD with what is cut into it as
    /// meant. What the stock left is compared with.
    asked: BlockLeft,
}

impl PartsHeld {
    /// Whether the cut `swept` of an operation that goes in as `into` goes into the parts further. The cone of a drill
    /// is weighed against the parts without those of the strokes before it, so steps down are weighed together. What
    /// is meant to go in leaves the parts as it cuts them.
    fn gouged(&mut self, swept: &Sweep3, into: GoesIn) -> bool {
        let most = match into {
            GoesIn::Meant => {
                self.engraved.cut(swept);
                self.allowed.cut(swept);
                self.asked.cut(swept);
                return false;
            }
            GoesIn::UpTo(most) => most.mm + GOUGED,
            GoesIn::Never => GOUGED,
        };
        let deepest = self.engraved.met(swept).deepest;
        if matches!(into, GoesIn::UpTo(_)) && deepest > 0.0 && deepest <= most {
            self.allowed.cut(swept);
            self.asked.cut(swept);
        }
        deepest > most
    }

    /// THE HOLLOWS A POCKET WAS DRAWN AS asked of the parts whole: what its cutter left in their corners is material
    /// left, not the shape asked for.
    ///
    /// # Errors
    ///
    /// [`CamRefusal::Stopped`] once `stopped`, asked at every hollow and in it, says so.
    fn ask_hollows(&mut self, hollows: &[Hollow], stopped: &dyn Fn() -> bool) -> Result<(), CamRefusal> {
        for hollow in hollows {
            if let Box2::Spanned(over) = hollow.region.outer.bounds() {
                let _top = self.asked.sink(over, hollow.bottom, |p| !stopped() && hollow.region.contains(p));
            }
            if stopped() {
                return Err(CamRefusal::Stopped);
            }
        }
        Ok(())
    }

    /// The parts after an operation, `before` as they stood before it with `stock` over them: what was spoilt then
    /// stays spoilt, however deep the operation was meant to go there.
    fn after(&mut self, before: &PartsHeld, stock: &BlockLeft) {
        let spoilt = |at: CellAt| stands_in(&before.allowed, at, stock);
        self.allowed = self.allowed.with_cells_of(&before.allowed, spoilt);
        self.asked = self.asked.with_cells_of(&before.asked, spoilt);
    }
}

/// Whether the cell `at` of the stock `left` stands under the parts `parts`.
fn stands_in(parts: &BlockLeft, at: CellAt, left: &BlockLeft) -> bool {
    let gone = parts.height(at).zip(left.height(at)).map(|(part, left)| f64::from(part) - f64::from(left));
    gone.is_some_and(|gone| gone > GOUGED)
}

/// What goes wrong on `stretch`, which took `done` off the stock.
fn wrong_with(stretch: &Stretch, cutter: CutterShape, done: CutDone) -> Option<SimEventKind> {
    if done.deepest <= TOUCHED {
        return None;
    }
    let way = stretch.course.to() - stretch.course.from();
    let straight_down = way.z < 0.0 && way.x.hypot(way.y) <= tol::SAME_POINT.mm;
    match stretch.spent {
        Spent::Air => Some(SimEventKind::RapidInStock),
        Spent::Feed => (straight_down && !cutter.cuts_at_centre()).then_some(SimEventKind::PlungeInStock),
        Spent::Pause => None,
    }
}

impl Simulation {
    /// How long the work takes, seconds.
    #[must_use]
    pub fn total(&self) -> f64 {
        self.total
    }

    /// The operations run, in order.
    #[must_use]
    pub fn runs(&self) -> &[SimRun] {
        &self.runs
    }

    /// What goes wrong, in the order of time.
    #[must_use]
    pub fn events(&self) -> &[SimEvent] {
        &self.events
    }

    /// WHETHER THE CELL `at` OF THE STOCK `left` of this run stands in a part: cut deeper than any operation is meant
    /// to.
    #[must_use]
    pub fn gouged(&self, left: &BlockLeft, at: CellAt) -> bool {
        self.parts.as_ref().is_some_and(|parts| stands_in(&parts.allowed, at, left))
    }

    /// THE PARTS AS THE WORK IS TO LEAVE THEM, to compare the stock with ([`crate::PartsCompared::of`]); `None` for
    /// parts with no shape to read.
    #[must_use]
    pub fn asked(&self) -> Option<&BlockLeft> {
        self.parts.as_ref().map(|parts| &parts.asked)
    }

    /// The operations left out, their paths refused.
    #[must_use]
    pub fn left_out(&self) -> &[SimLeftOut] {
        &self.left_out
    }

    /// The run and the stretch the work stands in `time` seconds from its start, held between its two ends.
    fn standing(&self, time: f64) -> Option<Standing<'_>> {
        let run = self.runs.iter().rev().find(|run| run.start <= time).or(self.runs.first())?;
        // an operation of no move has no stretch: the one before it stands
        let run = if run.clocked.stretches().is_empty() {
            self.runs.iter().rev().find(|other| other.start <= run.start && !other.clocked.stretches().is_empty())?
        } else {
            run
        };
        let moment = run.clocked.at(time)?;
        let stretch = run.clocked.stretches().get(moment.stretch)?;
        Some(Standing { run, stretch, share: moment.share })
    }

    /// WHERE THE CUTTER STANDS `time` seconds from the start, held between the two ends of the work; `None` for a
    /// setup of no move.
    #[must_use]
    pub fn cutter_at(&self, time: f64) -> Option<CutterAt> {
        let Standing { run, stretch, share } = self.standing(time)?;
        Some(CutterAt {
            operation: run.operation,
            cutter: run.cutter,
            place: stretch.course.at(share),
            spent: stretch.spent,
        })
    }

    /// What goes wrong on the move the work stands in at `time`.
    #[must_use]
    pub fn event_at(&self, time: f64) -> Option<SimEvent> {
        let on = self.standing(time)?;
        // the middle of the move: its ends are sums of times, off those of the event by the last digit
        let middle = on.stretch.start + on.stretch.takes / 2.0;
        self.events.iter().find(|event| (event.time..event.until).contains(&middle)).copied()
    }

    /// THE TIME A STEP `step` FROM `time` COMES TO: the start of the move or of the operation next to it, the end of
    /// the work past the last, its start before the first. A move that takes no time is passed over.
    #[must_use]
    pub fn stepped(&self, time: f64, step: SimStep) -> f64 {
        let moves = || self.runs.iter().flat_map(|run| run.clocked.stretches()).map(|stretch| stretch.start);
        let starts = || self.runs.iter().map(|run| run.start);
        let after = |next: &f64| *next > time;
        let before = |last: &f64| *last < time;
        match step {
            SimStep::MoveOn => moves().find(after).unwrap_or(self.total),
            SimStep::MoveBack => moves().rfind(before).unwrap_or(0.0),
            SimStep::OperationOn => starts().find(after).unwrap_or(self.total),
            SimStep::OperationBack => starts().rfind(before).unwrap_or(0.0),
        }
    }

    /// WHAT IS LEFT OF THE STOCK `time` seconds from the start, held between the two ends of the work: cut on from
    /// `held` when that is of this run and the nearest before it, as a run played on is, else from the nearest place
    /// kept. A move cut to a share and then whole leaves what the whole leaves.
    #[must_use]
    pub fn stock_at(&self, time: f64, held: Option<&StockAt>) -> StockAt {
        let time = time.min(self.total).max(0.0);
        let before = self.kept.iter().take_while(|kept| kept.time <= time).last().unwrap_or(&self.whole);
        let ours = |held: &&StockAt| Arc::ptr_eq(&held.of, &self.whole.of);
        let from = held.filter(ours).filter(|held| held.time <= time && held.time >= before.time).unwrap_or(before);
        let mut now = from.clone();
        for run in self.runs.iter().filter(|run| run.start < time) {
            for stretch in run.clocked.stretches() {
                if stretch.start + stretch.takes >= from.time && stretch.start < time {
                    let _done = now.left.cut(&run.swept_by(stretch, time));
                }
            }
        }
        now.time = time;
        now
    }
}

/// A step along a run ([`Simulation::stepped`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SimStep {
    /// To the next move.
    MoveOn,
    /// To the start of the move, or of the one before it from its start.
    MoveBack,
    /// To the next operation.
    OperationOn,
    /// To the start of the operation, or of the one before it from its start.
    OperationBack,
}

/// The run and the stretch the work stands in, and how far along the stretch.
struct Standing<'a> {
    run: &'a SimRun,
    stretch: &'a Stretch,
    share: f64,
}

/// THE TOOL `reach` UNDER THE NOSE `nose` of the spindle of its machine, where one is told: the one way a run and the
/// check of a path put the nose over a tool.
#[must_use]
pub fn with_nose(reach: ToolReach, nose: Option<&SpindleNose>) -> ToolReach {
    match nose {
        Some(nose) => reach.under(nose),
        None => reach,
    }
}
