//! THE SETUP SHEET OF A SETUP AS DATA: what the operator needs at the machine to work without opening the program -
//! the stock and what it is made of, the work zero and the offset that holds it, the operations worked in the order
//! they are cut (each with its tool, its speed and feeds, how deep it goes, how long it takes), the tools in the order
//! they are first used (each with how far it must stand out of the collet), and the sums of the times. No words: the
//! interface says it. The one job owned here: a setup and the paths of its operations made the sheet; the time of an
//! operation is the clock of its path ([`crate::PathOf::clocked`]), the same the plan and the simulation read.

use qymcad_math::{Length, Span3};
use qymcad_toolpath::{AxisFeeds, ChangeSeconds, Clocked, Coolant, Course, FeedTable, Spent, ToolRecord, WorkOffset};

use crate::{
    BlockSize, CamRefusal, CamSection, OperationId, PathOf, PathWork, SetupId, SetupLaid, SetupSide, StepWords, Stock,
    StockMaterial, TablePlace, ToolValues, ZeroAt,
};

/// THE SHEET OF ONE SETUP: everything on it, in the order the operator reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct SetupSheet {
    /// The setup.
    pub setup: SetupId,
    /// Its place among the setups, from 0: what it is named by when it has no name of its own.
    pub place: usize,
    /// The stock.
    pub stock: SheetStock,
    /// The zero and where the stock lies.
    pub zero: SheetZero,
    /// The operations worked, in the order they are cut.
    pub operations: Vec<SheetOperation>,
    /// The tools, each once, in the order of their first use.
    pub tools: Vec<SheetTool>,
    /// What is done by hand after the last operation.
    pub after: Vec<StepWords>,
    /// The sums.
    pub totals: SheetTimes,
    /// The changes of the cutter.
    pub changes: SheetChanges,
}

impl SetupSheet {
    /// THE TIME OF THE SETUP AT THE MACHINE, seconds: its paths ([`SheetTimes::total`]) and its changes of the cutter
    /// where the machine tells how long one takes. The steps done by hand are never counted.
    #[must_use]
    pub fn cycle(&self) -> f64 {
        self.changes.seconds().map_or(self.totals.total(), |changing| self.totals.total() + changing)
    }
}

/// The changes of the cutter a setup makes, and how long one takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetChanges {
    /// How many ([`CamSection::tool_changes`]): the first tool, put in while the machine is set up, is none.
    pub count: u32,
    /// How long one takes; `None` while the machine does not say.
    pub each: Option<ChangeSeconds>,
}

impl SheetChanges {
    /// Seconds all of them take; `None` while the time of one is not told.
    #[must_use]
    pub fn seconds(self) -> Option<f64> {
        self.each.map(|each| f64::from(self.count) * each.get())
    }
}

/// The stock of a sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetStock {
    /// Its kind and the values it was asked by: grown round the parts, a box, a bar, a body, the rest of a setup.
    pub stock: Stock,
    /// Its size along the axes of the setup: the box it is measured by.
    pub size: BlockSize,
    /// What it is made of; `None`: not chosen.
    pub material: Option<StockMaterial>,
    /// How many parts it holds.
    pub parts: usize,
}

/// Where the zero of a sheet stands and where its stock lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetZero {
    /// Where on the stock.
    pub at: ZeroAt,
    /// The offset that holds it.
    pub offset: WorkOffset,
    /// The side of the parts cut.
    pub side: SetupSide,
    /// Where the stock lies on the table.
    pub place: TablePlace,
}

/// One operation of a sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetOperation {
    /// The operation.
    pub id: OperationId,
    /// Its place among the operations of the plan, from 0: what it is named by ("Contour 3").
    pub place: usize,
    /// Its tool: the number, the diameter, the speed of the spindle.
    pub tool: ToolValues,
    /// The feeds the program writes.
    pub feeds: FeedTable,
    /// The coolant.
    pub coolant: Coolant,
    /// The highest and the lowest the cutter goes while it cuts, from the zero.
    pub heights: CutHeights,
    /// How far it goes cutting and through the air.
    pub lengths: SheetLengths,
    /// How long it takes.
    pub times: SheetTimes,
    /// What is done by hand before it.
    pub before: Vec<StepWords>,
    /// Where its tool is touched off for its Z zero ([`CamSection::touched_off`]).
    pub touch: crate::ZeroHeight,
    /// How deep the cutter goes under the top of the stock as it came: what it must stand out of its holder by.
    pub reach: Length,
}

/// The highest and the lowest Z of the cutting moves of an operation, from the zero of its setup.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CutHeights {
    /// The highest.
    pub top: Length,
    /// The lowest.
    pub bottom: Length,
}

/// How far a path goes, mm.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SheetLengths {
    /// At a feed.
    pub feed: Length,
    /// Through the air.
    pub air: Length,
}

/// How long work takes, seconds, by what it is spent on: the sum is [`SheetTimes::total`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SheetTimes {
    /// At a feed.
    pub feed: f64,
    /// Through the air.
    pub air: f64,
    /// Standing at the bottom of a hole.
    pub pause: f64,
}

impl SheetTimes {
    /// The whole of it, seconds: equal to [`Clocked::total`] of the paths summed.
    #[must_use]
    pub fn total(self) -> f64 {
        self.feed + self.air + self.pause
    }

    /// The two summed.
    fn plus(self, other: SheetTimes) -> SheetTimes {
        SheetTimes { feed: self.feed + other.feed, air: self.air + other.air, pause: self.pause + other.pause }
    }
}

/// One tool of a sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetTool {
    /// The number the controller knows it by.
    pub number: u32,
    /// The cutter.
    pub record: ToolRecord,
    /// The operations that cut with it, in order.
    pub operations: Vec<OperationId>,
    /// How far it must reach down from the top of the stock: the deepest of its operations.
    pub reach: Length,
    /// Whether it stands out of the collet far enough.
    pub stands_out: StandsOut,
    /// How long it cuts in this setup.
    pub times: SheetTimes,
}

/// WHETHER A TOOL STANDS OUT FAR ENOUGH: its stick-out against the reach its operations ask.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StandsOut {
    /// Its stick-out is not told.
    Untold,
    /// Told and enough.
    Enough {
        /// The stick-out told.
        told: Length,
    },
    /// Told and short: the collet goes into the stock.
    Short {
        /// The stick-out told.
        told: Length,
    },
}

/// One operation's path given to the sheet: the path the view draws and the program writes.
#[derive(Clone, Copy, Debug)]
pub struct SheetPath<'a> {
    /// The operation.
    pub operation: OperationId,
    /// Its path.
    pub path: &'a PathOf,
}

/// What a sheet is made of.
#[derive(Clone, Copy, Debug)]
pub struct SheetAsk<'a> {
    /// The setup.
    pub setup: SetupId,
    /// The path of every operation worked in it.
    pub paths: &'a [SheetPath<'a>],
    /// How fast the machine goes through the air: what the time is counted by.
    pub rates: AxisFeeds,
    /// How long a change of the cutter takes on the machine; `None` while it does not say.
    pub change: Option<ChangeSeconds>,
}

impl CamSection {
    /// THE SHEET OF `ask.setup`: its stock measured ([`CamSection::measured`]), its operations worked in the order
    /// they are cut, each timed by its path at `ask.rates`, its tools in the order of their first use.
    ///
    /// # Errors
    ///
    /// [`CamRefusal::NoSuchSetup`]; [`CamRefusal::SheetNothingWorked`] for a setup of no operation worked;
    /// [`CamRefusal::SheetPathMissing`] for an operation worked whose path is not given; [`CamRefusal::NoSuchTool`];
    /// what [`CamSection::measured`] and [`crate::OperationKind::tool`] refuse.
    pub fn sheet(&self, ask: SheetAsk<'_>) -> Result<SetupSheet, CamRefusal> {
        let gone = || CamRefusal::NoSuchSetup { setup: ask.setup };
        let setup = self.setup(ask.setup).ok_or_else(gone)?;
        let place = self.setups().position(|entry| entry.id == ask.setup).ok_or_else(gone)?;
        let laid = self.measured(setup)?;
        let mut operations = Vec::new();
        for entry in self.worked_in(ask.setup) {
            let missing = || CamRefusal::SheetPathMissing { operation: entry.id };
            let path = ask.paths.iter().find(|given| given.operation == entry.id).ok_or_else(missing)?.path;
            let place = self.operations().position(|other| other.id == entry.id).ok_or_else(missing)?;
            let tool = self.tool(entry.op.tool).ok_or(CamRefusal::NoSuchTool { tool: entry.op.tool })?;
            let values = entry.op.kind.tool(tool).map_err(|value| CamRefusal::Value { value })?;
            let clocked = path.clocked(ask.rates);
            operations.push(SheetOperation {
                id: entry.id,
                place,
                tool: values,
                feeds: feeds_of(path),
                coolant: entry.op.coolant,
                heights: heights_of(&clocked),
                lengths: lengths_of(&clocked),
                times: times_of(&clocked),
                before: self.steps_around(entry.id).before,
                touch: self.touched_off(ask.setup, crate::Before::Op(entry.id))?,
                reach: reach_of(&clocked, self.measured_to_cut(ask.setup, crate::Before::Op(entry.id))?),
            });
        }
        if operations.is_empty() {
            return Err(CamRefusal::SheetNothingWorked);
        }
        let after = operations.last().map(|last| self.steps_around(last.id).after).unwrap_or_default();
        let totals = operations.iter().fold(SheetTimes::default(), |sum, op| sum.plus(op.times));
        let tools = self.sheet_tools(&operations);
        Ok(SetupSheet {
            setup: ask.setup,
            place,
            stock: SheetStock {
                stock: setup.stock,
                size: size_of(laid.block),
                material: setup.material.clone(),
                parts: setup.parts.len(),
            },
            zero: SheetZero { at: setup.zero, offset: setup.offset, side: setup.side, place: setup.place },
            operations,
            tools,
            after,
            totals,
            changes: SheetChanges { count: self.tool_changes(ask.setup), each: ask.change },
        })
    }

    /// The tools of `operations`, each once in the order of its first use, with the deepest any of them reaches below
    /// the top of the stock as it came.
    fn sheet_tools(&self, operations: &[SheetOperation]) -> Vec<SheetTool> {
        let mut tools: Vec<SheetTool> = Vec::new();
        for op in operations {
            let reach = op.reach;
            let number = op.tool.number.get();
            if let Some(held) = tools.iter_mut().find(|tool| tool.number == number) {
                held.operations.push(op.id);
                held.reach = Length::mm(held.reach.mm.max(reach.mm));
                held.times = held.times.plus(op.times);
                continue;
            }
            // a number held twice is refused before any program is written (`CamSection::number_shared`)
            let Some(record) = self.holder_of(number).and_then(|id| self.tool(id)).map(|tool| tool.record.clone())
            else {
                continue;
            };
            tools.push(SheetTool {
                number,
                record,
                operations: vec![op.id],
                reach,
                stands_out: StandsOut::Untold,
                times: op.times,
            });
        }
        for tool in &mut tools {
            tool.stands_out = match tool.record.body.stickout {
                None => StandsOut::Untold,
                Some(told) if told.mm >= tool.reach.mm => StandsOut::Enough { told },
                Some(told) => StandsOut::Short { told },
            };
        }
        tools
    }
}

/// The feeds a path is written at.
fn feeds_of(path: &PathOf) -> FeedTable {
    match &path.work {
        PathWork::Moves(toolpath) => toolpath.feeds(),
        PathWork::Cycles(cycles) => cycles.feeds,
    }
}

/// The size of the box `block`.
fn size_of(block: Span3) -> BlockSize {
    BlockSize {
        length: Length::mm(block.max.x - block.min.x),
        width: Length::mm(block.max.y - block.min.y),
        height: Length::mm(block.max.z - block.min.z),
    }
}

/// The stretches of `clocked` at a feed: its cutting.
fn fed(clocked: &Clocked) -> impl Iterator<Item = Course> + '_ {
    clocked.stretches().iter().filter(|stretch| stretch.spent == Spent::Feed).map(|stretch| stretch.course)
}

/// The highest and the lowest Z of the cutting of `clocked`: the ends of its moves at a feed (an arc runs evenly in Z
/// between its ends, so its ends bound it); zero for a path that never cuts.
fn heights_of(clocked: &Clocked) -> CutHeights {
    let zs = || fed(clocked).flat_map(|course| [course.from().z, course.to().z]);
    let top = zs().fold(f64::NEG_INFINITY, f64::max);
    let bottom = zs().fold(f64::INFINITY, f64::min);
    if top.is_finite() && bottom.is_finite() {
        CutHeights { top: Length::mm(top), bottom: Length::mm(bottom) }
    } else {
        CutHeights { top: Length::mm(0.0), bottom: Length::mm(0.0) }
    }
}

/// HOW DEEP `clocked` GOES UNDER THE TOP OF THE STOCK AS IT CAME, its moves measured in `laid`: the program of a cut
/// after a facing may count from the faced floor, the holder stands over the raw top all the same.
fn reach_of(clocked: &Clocked, laid: SetupLaid) -> Length {
    Length::mm((laid.stock_top() - heights_of(clocked).bottom.mm).max(0.0))
}

/// How far `clocked` goes at a feed and through the air.
fn lengths_of(clocked: &Clocked) -> SheetLengths {
    let mut lengths = SheetLengths::default();
    for stretch in clocked.stretches() {
        match stretch.spent {
            Spent::Feed => lengths.feed.mm += stretch.course.length(),
            Spent::Air => lengths.air.mm += stretch.course.length(),
            Spent::Pause => {}
        }
    }
    lengths
}

/// How long `clocked` takes, by what the time is spent on.
fn times_of(clocked: &Clocked) -> SheetTimes {
    let mut times = SheetTimes::default();
    for stretch in clocked.stretches() {
        match stretch.spent {
            Spent::Feed => times.feed += stretch.takes,
            Spent::Air => times.air += stretch.takes,
            Spent::Pause => times.pause += stretch.takes,
        }
    }
    times
}
