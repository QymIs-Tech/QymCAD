//! WHAT THE OPERATIONS BEFORE LEAVE OF THE STOCK, with nothing else worked out of the run: no clash, no time, no part.
//! The one job owned here: that stock, and what an operation that cuts the rest finds of it - refused where its cells
//! are too coarse for the cutter.

use qymcad_math::{Length, Placement};
use qymcad_threads::ThreadBudget;
use qymcad_toolpath::{AxisFeeds, BlockLeft, RestRefusal, RoughRefusal, Sweep3, SweepTurn};

use super::batch::MOVES_IN_BATCH;
use super::{RestBefore, SimOperation, SimRun, StockStart, cell_of, clocked_in, untouched, whole_stock};
use crate::{CamRefusal, OperationId, SetupLaid, SurfaceFault};

/// How many cells of a stock nothing was cut of a radius of a cutter is read by at most: 0.25 mm under a cutter of
/// 6 mm. It has no fin and no layer on a wall to be passed over, and a level of it is sunk in a part of the work.
const CELLS_IN_RADIUS: f64 = 12.0;

/// The coarsest cell the rest is read by, in radii of the cutter: past half of one a step of the grid reads as a corner
/// left, or a corner left as a step of the grid.
const COARSEST: f64 = 0.5;

/// THE STOCK AN OPERATION FINDS: what one that cuts the rest cuts, and no other operation reads.
#[derive(Clone, Copy, Debug, Default)]
pub enum StockFound<'a> {
    /// The stock of its setup whole: nothing is cut before it.
    #[default]
    AsSetup,
    /// What the operations before it left.
    Left(RestBefore<'a>),
    /// Not known: an operation before it has no path, so nobody can say what it leaves.
    Unknown {
        /// That operation.
        operation: OperationId,
    },
}

/// What the stock before an operation is worked out from.
#[derive(Clone, Copy)]
pub struct LeaveAsk<'a> {
    /// The setup as it stands: its stock and its axes.
    pub setup: SetupLaid,
    /// The operations worked before, in the order of the plan.
    pub operations: &'a [SimOperation],
    /// What the stock starts from beside its box.
    pub start: StockStart<'a>,
    /// How fast the machine goes through the air: any rates, the stock left does not depend on them.
    pub rates: AxisFeeds,
    /// The threads the stock is cut on beside this one; `None`: on this one alone.
    pub threads: Option<&'a ThreadBudget>,
    /// Whether whoever asked wants it no more.
    pub stopped: &'a dyn Fn() -> bool,
}

/// THE STOCK THE OPERATIONS BEFORE LEFT ([`left_after`]).
#[derive(Clone, Debug)]
pub struct StockLeft {
    left: BlockLeft,
    frame: Placement,
    uncut: Option<OperationId>,
}

impl StockLeft {
    /// What the operation after them finds.
    #[must_use]
    pub fn found(&self) -> StockFound<'_> {
        StockFound::after(RestBefore { left: &self.left, frame: self.frame }, self.uncut)
    }

    /// The stock itself, what is cut of it and what is not, whether every operation has its path or not: what a setup
    /// after this one starts from.
    #[must_use]
    pub fn rest(&self) -> RestBefore<'_> {
        RestBefore { left: &self.left, frame: self.frame }
    }
}

impl<'a> StockFound<'a> {
    /// The stock `left`, not known once the operation `uncut` before has no path.
    pub(super) fn after(left: RestBefore<'a>, uncut: Option<OperationId>) -> StockFound<'a> {
        uncut.map_or(StockFound::Left(left), |operation| StockFound::Unknown { operation })
    }
}

/// THE STOCK THE OPERATIONS OF `ask` LEAVE, each cutting what the ones before it left: the stock of [`super::simulate`]
/// at the end of the same operations, by the same paths and the same sweeps. An operation with no path cuts nothing and
/// is named by what is found ([`StockLeft::found`]).
///
/// # Errors
///
/// [`CamRefusal::Block`] for a stock that lays no grid; [`CamRefusal::Stopped`] for one wanted no more.
pub fn left_after(ask: LeaveAsk<'_>) -> Result<StockLeft, CamRefusal> {
    let LeaveAsk { setup, operations, start, rates, threads, stopped } = ask;
    let wanted = || if stopped() { Err(CamRefusal::Stopped) } else { Ok(()) };
    let mut stock = StockLeft { left: whole_stock(setup, start)?.left, frame: setup.frame, uncut: None };
    for one in operations {
        wanted()?;
        let clocked = match clocked_in(setup, one, stock.found(), rates, stopped) {
            Ok(clocked) => clocked,
            Err(CamRefusal::Stopped) => return Err(CamRefusal::Stopped),
            Err(refusal) => {
                stock.uncut = stock.uncut.or_else(|| unknown_after(one.id, &refusal));
                continue;
            }
        };
        let run = SimRun {
            operation: one.id,
            cutter: one.asked.tool.record.shape,
            reach: one.asked.tool.record.reach(),
            start: 0.0,
            clocked,
        };
        for moves in run.clocked.stretches().chunks(MOVES_IN_BATCH) {
            wanted()?;
            let swept: Vec<Sweep3> = moves.iter().map(|stretch| run.swept(stretch)).collect();
            let turns: Vec<SweepTurn<'_>> = swept.iter().map(SweepTurn::Cuts).collect();
            let _taken = stock.left.cut_in_turn(&turns, &[], threads);
        }
    }
    Ok(stock)
}

/// The operation `id` refused its path by `refusal`, when nobody can say what it leaves: one that found nothing left to
/// cut leaves the stock as it was.
pub(super) fn unknown_after(id: OperationId, refusal: &CamRefusal) -> Option<OperationId> {
    let nothing = matches!(
        refusal,
        CamRefusal::Rest { rest: RestRefusal::NothingLeft }
            | CamRefusal::Surface { fault: SurfaceFault::Rough { refusal: RoughRefusal::NothingToCut } }
    );
    (!nothing).then_some(id)
}

/// A stock read for a cutter.
pub(crate) struct StockRead {
    /// It, in the axes of the setup of the operation.
    pub(crate) left: BlockLeft,
    /// The side of its cells.
    pub(crate) cell: Length,
}

impl StockFound<'_> {
    /// THE STOCK FOUND READ FOR A CUTTER of `radius` in the axes of `setup`: what was left in the cells the run of the
    /// setup is shown in - a wider one would pass over a fin thinner than it, and over a layer left on a wall -, a
    /// stock whole in cells no finer than a part of the cutter.
    ///
    /// # Errors
    ///
    /// [`CamRefusal::RestAfterUncut`] for a stock not known; [`CamRefusal::RestCoarse`] for one kept in cells too
    /// coarse for the cutter; [`CamRefusal::Block`] for a box that lays no grid.
    pub(crate) fn read(self, setup: SetupLaid, radius: Length) -> Result<StockRead, CamRefusal> {
        let mut cell = cell_of(setup.block);
        let start = match self {
            StockFound::AsSetup => {
                cell = Length::mm(cell.mm.max(radius.mm / CELLS_IN_RADIUS));
                StockStart::OfSetup
            }
            StockFound::Left(rest) => {
                if cell.mm > radius.mm * COARSEST {
                    return Err(CamRefusal::RestCoarse { cell, least: Length::mm(2.0 * cell.mm / COARSEST) });
                }
                StockStart::Rest(rest)
            }
            StockFound::Unknown { operation } => return Err(CamRefusal::RestAfterUncut { operation }),
        };
        Ok(StockRead { left: untouched(setup, cell, start)?, cell })
    }
}
