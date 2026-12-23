//! The values the operations of every kind share: the heights, the rates, and what a cut of an end mill is run with.
//! The one job owned here: their shape in the document and the one making of the values of a cut by their own makers.

use qymcad_math::Length;
use qymcad_toolpath::{EndMill, Feed, FeedTable, InputRefusal, SpindleSpeed, StepDown, ToolNumber};
use serde::{Deserialize, Serialize};

use crate::travel::FeedHeight;
use crate::{CamTool, CutRatesBy, GivenBy};

/// The heights of an operation, each a reference and an offset from it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct OpHeights {
    /// Where the cutter travels between chains.
    pub clearance: HeightAt,
    /// Where it rises to between passes and plunges from.
    pub retract: HeightAt,
    /// The top of the material it cuts.
    pub top: HeightAt,
    /// The deepest it goes.
    pub bottom: HeightAt,
    /// Who gave the bottom: one offered is offered anew along new curves
    /// ([`OperationKind::offer_bottom`](crate::OperationKind::offer_bottom)).
    #[serde(default, skip_serializing_if = "GivenBy::typed")]
    pub bottom_by: GivenBy,
    /// Where it feeds down from; the retract unwritten.
    #[serde(default, skip_serializing_if = "FeedHeight::is_retract")]
    pub feed: FeedHeight,
}

impl OpHeights {
    /// The heights of a fresh contour: clearance 10 mm and retract 5 mm over the stock, from the top of the stock down
    /// to the chain picked, the bottom one offered.
    pub const DEFAULT: OpHeights = OpHeights {
        clearance: HeightAt { from: HeightFrom::StockTop, offset: Length::mm(10.0) },
        retract: HeightAt { from: HeightFrom::StockTop, offset: Length::mm(5.0) },
        top: HeightAt { from: HeightFrom::StockTop, offset: Length::mm(0.0) },
        bottom: HeightAt { from: HeightFrom::Chain, offset: Length::mm(0.0) },
        bottom_by: GivenBy::Offered,
        feed: FeedHeight::Retract,
    };

    /// These heights with the bottom `by` lower.
    #[must_use]
    pub fn deeper(self, by: Length) -> OpHeights {
        let HeightAt { from, offset } = self.bottom;
        OpHeights { bottom: HeightAt { from, offset: Length::mm(offset.mm - by.mm) }, ..self }
    }
}

/// A height: a reference and how far above it (below where negative).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeightAt {
    /// What it is measured from.
    pub from: HeightFrom,
    /// How far above it.
    pub offset: Length,
}

/// What a height is measured from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HeightFrom {
    /// The top of the stock of the setup.
    StockTop,
    /// The plane of the chain picked.
    Chain,
    /// The zero of the setup.
    Zero,
}

/// The rates of an operation.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct OpRates {
    /// The feed along the cut and the leads, mm/min.
    pub cut: f64,
    /// The feed down into the material, mm/min.
    pub plunge: f64,
    /// The speed of the spindle, turns per minute, clockwise.
    pub spindle: f64,
    /// Who gave each: the ones the program offers follow the cutter's own preset for the stock, else the material of
    /// the setup ([`crate::offered_rates`]).
    #[serde(default, skip_serializing_if = "CutRatesBy::typed")]
    pub by: CutRatesBy,
}

impl OpRates {
    /// The rates of a fresh contour with no material chosen: 1000 mm/min along, 300 down, 18 000 rpm - a router's
    /// spindle and a feed a 6 mm cutter takes in wood.
    pub const DEFAULT: OpRates = OpRates { cut: 1000.0, plunge: 300.0, spindle: 18_000.0, by: CutRatesBy::OFFERED };
    /// The rates of a fresh engraving: 400 mm/min along, 100 down, 18 000 rpm - an engraver of 1 mm in wood.
    pub const ENGRAVER: OpRates = OpRates { cut: 400.0, plunge: 100.0, spindle: 18_000.0, by: CutRatesBy::OFFERED };
}

/// What every cut is asked with, read off its record and its tool.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CutAsk<'a> {
    /// The tool.
    pub(crate) tool: &'a CamTool,
    /// Its cutter as the strategy of the record takes it.
    pub(crate) cutter: EndMill,
    /// The step down.
    pub(crate) step_down: Length,
    /// The rates.
    pub(crate) rates: OpRates,
}

/// The values every cut of an operation takes, as the toolpath takes them ([`OperationKind::job_values`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JobValues {
    /// The cutter.
    pub tool: EndMill,
    /// The number the controller knows it by.
    pub number: ToolNumber,
    /// How deep each pass cuts.
    pub step_down: StepDown,
    /// The feeds.
    pub feeds: FeedTable,
    /// The speed of the spindle.
    pub spindle: SpindleSpeed,
}

impl JobValues {
    /// THE ONE MAKING of the values every cut takes, each by its own maker: for the check of an operation, a file
    /// read, the path computed and the program written alike.
    pub(crate) fn of(ask: CutAsk<'_>) -> Result<JobValues, InputRefusal> {
        Ok(JobValues {
            tool: ask.cutter,
            number: ask.tool.tool_number()?,
            step_down: StepDown::new(ask.step_down)?,
            feeds: FeedTable { cut: Feed::new(ask.rates.cut)?, plunge: Feed::new(ask.rates.plunge)? },
            spindle: SpindleSpeed::new(ask.rates.spindle)?,
        })
    }
}

/// `overcut` as far under the bottom as a cut goes: nothing or more.
pub(crate) fn overcut_taken(overcut: Length) -> Result<Length, InputRefusal> {
    if !overcut.mm.is_finite() {
        Err(InputRefusal::NotFinite)
    } else if overcut.mm < 0.0 {
        Err(InputRefusal::OvercutBelowZero { overcut })
    } else {
        Ok(overcut)
    }
}
