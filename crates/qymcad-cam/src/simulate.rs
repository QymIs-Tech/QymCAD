//! THE WORK OF A SETUP RUN WITHOUT A MACHINE: its operations in the order of the plan, each cutting what the ones
//! before it left of the stock. The one job owned here: where the cutter stands at a time, what is left of the stock
//! then, how long the work takes and what goes wrong on the way. The moves are those the program is written from
//! ([`crate::laid_path`]). A cut is held against the parts of the setup, so a cutter that goes into one is named. The
//! way from an operation to the next is run with it as the shortest safe one ([`Clocked::led_by`]): up, the tool
//! changed there, across and down to the first place; the way to the first of them starts where nobody here knows.

mod batch;
mod held;
mod hollows;
mod leave;
mod start;

use std::sync::Arc;

use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Length, Point3, Span3};
use qymcad_mesh::Triangle3;
use qymcad_threads::{Handed, ThreadBudget, map_until};
use qymcad_toolpath::{
    AxisFeeds, BlockLeft, CellAt, ChangeSeconds, Clocked, CutterShape, CutterSwept, DrillCycle, PathLink, Spent,
    SpindleNose, Stretch, Sweep3, TOUCHED, ToolReach,
};

use held::{GoesIn, PartsHeld, stands_in};
use hollows::{Hollow, hollows_drawn};
pub use leave::{LeaveAsk, StockFound, StockLeft, left_after};
pub(crate) use start::untouched;
pub use start::{RestBefore, StockStart};

use crate::clash::{ClashGrounds, GroundsAsk};
use crate::{
    CamRefusal, CopyCut, FixturesLaid, OperationDraft, OperationId, OperationInput, OperationParts, PathOf, PathWork,
    SetupLaid,
};

/// How many cells of the longer side of the stock its grid has: a part of 100 mm is cut in cells of 0.1 mm.
const CELLS_ALONG: f64 = 1000.0;
/// The finest cell, mm: under it the steps of the walls are finer than the sag the path is drawn with.
const FINEST_CELL: f64 = 0.05;
/// How many cells are tried between two places the stock is kept whole at: a jump to any time cuts as many again at
/// most, and one move - 0.03 s in a release build, a frame of a slider dragged.
const CELLS_BETWEEN: f64 = 300_000.0;
/// How many places of a run its stock is kept whole at: past them every second is let go and the cells between are
/// doubled, so a run of any length holds no more. A place kept shares every tile no cut touched since the one before.
const MOST_KEPT: usize = 2_000;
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
    /// Its path at all its copies ([`crate::laid_path`]) where it is computed already - the one the view shows, equal
    /// to what the run would compute; `None` for one the run computes itself.
    pub laid: Option<Arc<PathOf>>,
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
    /// The threads the stock is cut on beside this one; `None`: on this one alone.
    pub threads: Option<&'a ThreadBudget>,
    /// Whether whoever asked wants it no more: asked before each operation and each batch of its moves.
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
/// its cutters may have covered since the stock was last kept.
struct Running<'a> {
    /// Whether the run is wanted no more ([`SimAsk::stopped`]).
    stopped: &'a dyn Fn() -> bool,
    threads: Option<&'a ThreadBudget>,
    /// The box of the stock: no piece over its top meets it.
    block: Span3,
    now: StockAt,
    parts: Option<PartsHeld>,
    tried: f64,
    kept: Vec<StockAt>,
    /// How many cells are tried between two places kept: [`CELLS_BETWEEN`], doubled whenever [`MOST_KEPT`] are.
    between: f64,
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
        let asked = whole.left.standing(&parts.triangles, ask.threads);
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
        threads: ask.threads,
        block: ask.setup.block,
        now: whole.clone(),
        parts,
        tried: 0.0,
        kept: Vec::new(),
        between: CELLS_BETWEEN,
        events: Vec::new(),
    };
    let mut runs: Vec<SimRun> = Vec::new();
    let mut left_out = Vec::new();
    // the first operation with no path: one after it that cuts the rest does not know what it would find
    let mut uncut: Option<OperationId> = None;
    let mut total = 0.0;
    let mut left_at: Option<LeftAt> = None;
    // a path laid already waits for nothing the run finds: all of them are put against the clock at once
    let clocked = |one: &SimOperation| clocked_laid(ask.setup, one, ask.rates);
    let ready = map_until(ask.threads, ask.operations, Handed::OneByOne, ask.stopped, clocked);
    let ready = ready.ok_or(CamRefusal::Stopped)?;
    for ((one, reach), ready) in ask.operations.iter().zip(reaches).zip(ready) {
        running.wanted()?;
        let before = RestBefore { left: &running.now.left, frame: ask.setup.frame };
        let found = StockFound::after(before, uncut);
        let clocked = ready.unwrap_or_else(|| computed_in(ask.setup, one, found, ask.rates, ask.stopped));
        let mut clocked = match clocked {
            Ok(clocked) => clocked,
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

/// THE PATH OF `one` OF THE SETUP `setup` against the clock of a machine that flies at `rates`, as a run cuts it
/// finding the stock `found`: the one path of the simulation and of the stock an operation after it finds.
fn clocked_in(
    setup: SetupLaid,
    one: &SimOperation,
    found: StockFound<'_>,
    rates: AxisFeeds,
    stopped: &dyn Fn() -> bool,
) -> Result<Clocked, CamRefusal> {
    clocked_laid(setup, one, rates).unwrap_or_else(|| computed_in(setup, one, found, rates, stopped))
}

/// The path of `one` laid already against the clock; `None` for one still to be computed. It stands in the axes its own
/// tool is touched off in, along the Z of the setup from the axes of the run: it is carried into them.
fn clocked_laid(setup: SetupLaid, one: &SimOperation, rates: AxisFeeds) -> Option<Result<Clocked, CamRefusal>> {
    let laid = one.laid.as_ref()?;
    let clocked = laid.of_copy(&one.asked.copies, one.cut).map(|path| path.clocked(rates));
    if laid.frame == setup.frame {
        return Some(clocked);
    }
    Some(clocked.map(|clocked| clocked.raised(setup.in_setup(laid.frame.point(Point3::ORIGIN)).z)))
}

/// The path of `one` computed in the setup `setup` over the stock `found`, against the clock.
fn computed_in(
    setup: SetupLaid,
    one: &SimOperation,
    found: StockFound<'_>,
    rates: AxisFeeds,
    stopped: &dyn Fn() -> bool,
) -> Result<Clocked, CamRefusal> {
    let input = OperationInput { found, ..one.input_in(setup) };
    let path = match one.cut {
        CopyCut::Every => crate::laid_path(input, &one.asked.copies, stopped),
        CopyCut::At(copy) => {
            crate::copies::copy_path(&input, crate::copies::CopyOf { copies: &one.asked.copies, copy }, stopped)
        }
    }?;
    Ok(path.clocked(rates))
}

impl SimOperation {
    /// What its path is computed from in the setup `setup`, its stock whole.
    fn input_in(&self, setup: SetupLaid) -> OperationInput<'_> {
        let OperationDraft { kind, tool, turn, .. } = &self.asked;
        let setup = setup.faced_to(self.left_top);
        OperationInput { kind, tool, setup, parts: &self.parts, turn: *turn, found: StockFound::AsSetup }
    }
}

/// How an operation goes into the parts, and the hollows it is drawn as.
#[derive(Clone, Copy)]
struct Going<'a> {
    into: GoesIn,
    hollows: &'a [Hollow],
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

    /// THE STRETCHES GONE OVER in `span`, the one it begins within first: found by halves, so a frame of a run played
    /// walks the moves it plays and none of the rest.
    fn going(&self, span: Between) -> &[Stretch] {
        let stretches = self.clocked.stretches();
        let first = stretches.partition_point(|stretch| stretch.start < span.from).saturating_sub(1);
        let past = stretches.partition_point(|stretch| stretch.start < span.until);
        stretches.get(first..past).unwrap_or(&[])
    }
}

/// A span of the time of a run, seconds from its start.
#[derive(Clone, Copy)]
struct Between {
    from: f64,
    until: f64,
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
        let past = self.kept.partition_point(|kept| kept.time <= time);
        let before = past.checked_sub(1).and_then(|last| self.kept.get(last)).unwrap_or(&self.whole);
        let ours = |held: &&StockAt| Arc::ptr_eq(&held.of, &self.whole.of);
        let from = held.filter(ours).filter(|held| held.time <= time && held.time >= before.time).unwrap_or(before);
        let mut now = from.clone();
        for run in self.runs.iter().filter(|run| run.start < time) {
            for stretch in run.going(Between { from: from.time, until: time }) {
                did(WorkKind::StretchWalked, 1);
                if stretch.start + stretch.takes >= from.time {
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
