//! THE MOVES OF AN OPERATION RUN IN BATCHES, each cut tile by tile on the threads of the machine
//! ([`qymcad_toolpath::BlockLeft::cut_in_turn`]). The one job owned here: the stock and the parts taken through the
//! moves of an operation in their order, what goes wrong on each of them, and the places of the run the stock is kept
//! whole at. A relief of 500 x 500 mm is three million moves: 39 s cut one after another.

use qymcad_math::{Box2, tol};
use qymcad_threads::map_counted;
use qymcad_toolpath::{
    CutDone, CutterShape, Ground, PieceSweep, Pieces, Spent, Stretch, SweepTurn, TOUCHED, ToolPiece,
};

use super::held::GoesIn;
use super::{CELLS_BETWEEN, Going, MOST_KEPT, Running, SimEvent, SimEventKind, SimRun, StockAt};
use crate::CamRefusal;
use crate::clash::{self, ClashGrounds, ClashKind};

/// How many places the stock is kept whole at one batch lays: each is a part of a tile's own work, and between two
/// batches the run is asked whether it is still wanted.
const KEPT_IN_BATCH: u16 = 256;
/// How many moves a batch holds: their sweeps are held at once, and a run of short ones is given up between two
/// batches as soon as a run of long ones.
pub(super) const MOVES_IN_BATCH: usize = 1 << 18;

/// A batch of the moves ahead.
struct Batch {
    /// How many of them.
    moves: usize,
    /// The moves of them the stock is kept whole after.
    kept: Vec<usize>,
}

/// The turns of the moves of a batch over the stock.
struct Turns {
    swept: Vec<SweepTurn>,
    /// The turn each move cuts in.
    cuts: Vec<usize>,
    /// The pieces of the tool past its flutes weighed against the stock, the lowest of a move first.
    past: Vec<PastFlutes>,
}

/// A piece past the flutes weighed on a move.
struct PastFlutes {
    turn: usize,
    at: usize,
    piece: ToolPiece,
}

impl Running<'_> {
    /// One operation cut, its events noted: one for moves in a row that go wrong alike.
    ///
    /// # Errors
    ///
    /// [`CamRefusal::Stopped`] for a run wanted no more.
    pub(super) fn run(&mut self, run: &SimRun, going: Going<'_>, grounds: &ClashGrounds) -> Result<(), CamRefusal> {
        let Going { into, hollows } = going;
        let mut last: Option<SimEventKind> = None;
        let before = self.parts.clone();
        let stock = self.now.left.clone();
        let mut ahead = run.clocked.stretches();
        while !ahead.is_empty() {
            self.wanted()?;
            let batch = self.batch(run, ahead);
            let (moves, after) = ahead.split_at(batch.moves);
            ahead = after;
            let wrong = self.batch_cut(run, moves, &batch.kept, Against { into, grounds });
            for (stretch, wrong) in moves.iter().zip(wrong) {
                self.noted(run, stretch, Noted { wrong, last });
                last = wrong;
            }
        }
        if let (GoesIn::Meant | GoesIn::UpTo(_), Some(parts), Some(before)) = (into, &mut self.parts, &before) {
            parts.ask_hollows(hollows, self.stopped)?;
            parts.after(before, &stock);
        }
        Ok(())
    }

    /// THE NEXT BATCH of the moves `ahead` of `run`: the stock is kept after the move the cells tried since it was last
    /// kept come to [`Running::between`] with, the cells of a move counted as those its cutter may cover.
    fn batch(&mut self, run: &SimRun, ahead: &[Stretch]) -> Batch {
        let mut batch = Batch { moves: 0, kept: Vec::new() };
        let mut covered = 0.0;
        // however far apart the places kept stand, a long run is given up as soon as a short one
        let most = f64::from(KEPT_IN_BATCH) * CELLS_BETWEEN;
        for (place, stretch) in ahead.iter().enumerate().take(MOVES_IN_BATCH) {
            batch.moves = place + 1;
            let cells = self.cells_under(run, stretch);
            covered += cells;
            self.tried += cells;
            if self.tried >= self.between {
                self.tried = 0.0;
                batch.kept.push(place);
            }
            if batch.kept.len() == usize::from(KEPT_IN_BATCH) || covered >= most {
                break;
            }
        }
        batch
    }

    /// How many cells of the stock the cutter of `run` may cover on `stretch`, at most.
    fn cells_under(&self, run: &SimRun, stretch: &Stretch) -> f64 {
        let size = run.swept(stretch).bounds().common(self.plan()).size();
        let wide = 2.0 * run.cutter.swept().radius.mm;
        let under = (size.x * size.y).min(wide * (stretch.course.length() + wide));
        let cell = self.now.left.grid().cell().size();
        under / (cell * cell)
    }

    /// The box of the stock from above.
    fn plan(&self) -> Box2 {
        Box2::of_points([self.block.min.flat(), self.block.max.flat()])
    }

    /// THE MOVES `moves` OF A BATCH CUT, the stock kept after each of `kept`: what goes wrong on each of them.
    fn batch_cut(
        &mut self,
        run: &SimRun,
        moves: &[Stretch],
        kept: &[usize],
        against: Against<'_>,
    ) -> Vec<Option<SimEventKind>> {
        let Against { into, grounds } = against;
        let Turns { swept: turns, cuts, past } = self.turns(run, moves);
        let places: Vec<usize> = kept.iter().filter_map(|place| cuts.get(*place).copied()).collect();
        let taken = self.now.left.cut_in_turn(&turns, &places, self.threads);
        let mut wrong = self.on_clamps(run, moves, grounds);
        past_flutes(&past, &taken.done, &mut wrong);
        // what took nothing off is held against no part
        let done: Vec<CutDone> = cuts.iter().map(|turn| taken.done.get(*turn).copied().unwrap_or_default()).collect();
        self.gouges(run, moves, Weighing { into, done: &done }, &mut wrong);
        for (wrong, (stretch, done)) in wrong.iter_mut().zip(moves.iter().zip(done)) {
            *wrong = wrong.or_else(|| wrong_with(stretch, run.cutter, done));
        }
        for (place, left) in kept.iter().zip(taken.kept) {
            if let Some(stretch) = moves.get(*place) {
                self.keep(StockAt { time: stretch.start + stretch.takes, left, of: self.now.of.clone() });
            }
        }
        if let Some(end) = moves.last() {
            self.now.time = end.start + end.takes;
        }
        wrong
    }

    /// The moves of `moves` that go into the parts marked in `wrong`: of those cut at feed that took material off and
    /// have struck nothing yet.
    fn gouges(&mut self, run: &SimRun, moves: &[Stretch], of: Weighing<'_>, wrong: &mut [Option<SimEventKind>]) {
        let Some(parts) = &mut self.parts else { return };
        let weighed: Vec<usize> = (0..moves.len())
            .filter(|at| {
                moves.get(*at).is_some_and(|stretch| stretch.spent == Spent::Feed)
                    && wrong.get(*at).is_some_and(Option::is_none)
                    && of.done.get(*at).is_some_and(|done| done.deepest > TOUCHED)
            })
            .collect();
        let sweeps: Vec<_> = weighed.iter().filter_map(|at| moves.get(*at)).map(|stretch| run.swept(stretch)).collect();
        for (at, _) in weighed.iter().zip(parts.gouged(&sweeps, of.into, self.threads)).filter(|(_, gouged)| *gouged) {
            if let Some(wrong) = wrong.get_mut(*at) {
                *wrong = Some(SimEventKind::Gouge);
            }
        }
    }

    /// The turns of `moves` over the stock: on each the pieces past the flutes weighed against it as the moves before
    /// left it - the part in it with it -, then the cut.
    fn turns(&self, run: &SimRun, moves: &[Stretch]) -> Turns {
        let mut laid = Turns { swept: Vec::new(), cuts: Vec::new(), past: Vec::new() };
        let stock = Ground { left: &self.now.left, plan: self.plan(), top: self.block.max.z };
        for (at, stretch) in moves.iter().enumerate() {
            for PieceSweep { piece, swept } in run.reach.sweeps_over(stretch.course, stock, Pieces::PastFlutes) {
                laid.past.push(PastFlutes { turn: laid.swept.len(), at, piece });
                laid.swept.push(SweepTurn::Weighed(swept));
            }
            laid.cuts.push(laid.swept.len());
            laid.swept.push(SweepTurn::Cuts(run.swept(stretch)));
        }
        laid
    }

    /// What of the tool goes into a clamp on each of `moves`: it says more than anything in the stock.
    fn on_clamps(&self, run: &SimRun, moves: &[Stretch], grounds: &ClashGrounds) -> Vec<Option<SimEventKind>> {
        if grounds.fixtures().is_none() {
            return vec![None; moves.len()];
        }
        map_counted(self.threads, moves, 1, |stretch| {
            clash::struck(&run.reach, grounds, stretch).map(|struck| match struck.kind {
                ClashKind::CutterInFixture => SimEventKind::CutterInFixture,
                ClashKind::RapidInFixture => SimEventKind::RapidInFixture,
                ClashKind::HolderInFixture | ClashKind::HolderInPart | ClashKind::ShankInPart => {
                    SimEventKind::HolderInFixture
                }
                ClashKind::SpindleInFixture | ClashKind::SpindleInPart => SimEventKind::SpindleInFixture,
            })
        })
    }

    /// What went wrong on `stretch` noted: the event of the move before it goes on where it went wrong alike.
    fn noted(&mut self, run: &SimRun, stretch: &Stretch, noted: Noted) {
        let until = stretch.start + stretch.takes;
        match (noted.wrong, self.events.last_mut()) {
            (Some(kind), Some(event)) if noted.last == Some(kind) => event.until = until,
            (Some(kind), _) => {
                self.events.push(SimEvent { kind, operation: run.operation, time: stretch.start, until });
            }
            (None, _) => {}
        }
    }

    /// THE STOCK `now` KEPT; past [`MOST_KEPT`] places every second is let go and the next stand twice as far.
    fn keep(&mut self, now: StockAt) {
        self.kept.push(now);
        if self.kept.len() >= MOST_KEPT {
            self.kept = self.kept.iter().skip(1).step_by(2).cloned().collect();
            self.between *= 2.0;
        }
    }
}

/// What the moves of an operation are held against: how it goes into the parts, and the clamps.
#[derive(Clone, Copy)]
struct Against<'a> {
    into: GoesIn,
    grounds: &'a ClashGrounds,
}

/// What the moves of a batch are weighed against the parts by: how the operation goes into them, and what each move
/// took off the stock.
#[derive(Clone, Copy)]
struct Weighing<'a> {
    into: GoesIn,
    done: &'a [CutDone],
}

/// The moves the pieces `past` the flutes went into the stock on marked in `wrong`, those that struck something before
/// left as they are; `done` is what every turn of the batch took off or met.
fn past_flutes(past: &[PastFlutes], done: &[CutDone], wrong: &mut [Option<SimEventKind>]) {
    for one in past {
        let deep = done.get(one.turn).is_some_and(|done| done.deepest > TOUCHED);
        if let Some(wrong) = wrong.get_mut(one.at).filter(|wrong| deep && wrong.is_none()) {
            *wrong = Some(match one.piece {
                ToolPiece::Holder => SimEventKind::HolderInStock,
                ToolPiece::Spindle => SimEventKind::SpindleInStock,
                ToolPiece::Shank | ToolPiece::Flutes => SimEventKind::ShankInStock,
            });
        }
    }
}

/// What goes wrong on a move, and what went wrong on the one before it.
#[derive(Clone, Copy)]
struct Noted {
    wrong: Option<SimEventKind>,
    last: Option<SimEventKind>,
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
