//! The chamfer of a setup as the document keeps it: the edges a cone runs along, the side of them it stands on, how
//! wide the chamfer is and how far its point goes under it, its heights over the edges and its rates. The one job owned
//! here: the shape of the record and the check of its own values, so a file read and an operation applied hold the
//! same law.

use qymcad_math::Length;
use qymcad_toolpath::{ChamferAsk, ChamferCut, Direction, InputRefusal};
use serde::{Deserialize, Serialize};

use crate::values::CutAsk;
use crate::{
    CamTool, ContourSide, CurvesTaken, FeedHeight, GivenBy, HeightAt, HeightFrom, JobValues, OpHeights, OpRates,
};

/// How wide a fresh chamfer is, mm: the edge of a part of wood, plastics or aluminium broken so it does not cut a
/// hand and does not splinter.
pub const FIRST_CHAMFER: f64 = 1.0;
/// How far the point of the cone of a fresh chamfer goes under its foot, mm: the flat of a worn point kept off the
/// wall, the cone still cutting by its flank.
pub const FIRST_TIP_OFFSET: f64 = 0.5;

/// THE CHAMFER as the document keeps it: a cone run along the edges at the top of the walls of a part, outside or
/// inside them, as deep and as far off them as cuts a chamfer of its width.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChamferRecord {
    /// The edges, in the order cut: of one part or of several, all at one level of the setup; one at least.
    pub curves: Vec<CurvesTaken>,
    /// Outside or inside their outlines, the holes in them on the other side.
    pub side: ContourSide,
    /// How wide the chamfer is across the top of the wall.
    pub width: Length,
    /// How far the point of the cone goes under the foot of the chamfer.
    pub tip_offset: Length,
    /// Where the cutter travels between chains.
    pub clearance: HeightAt,
    /// Where it rises to between passes.
    pub retract: HeightAt,
    /// Where it feeds down from; the retract unwritten.
    #[serde(default, skip_serializing_if = "FeedHeight::is_retract")]
    pub feed: FeedHeight,
    /// The feeds and the speed.
    pub rates: OpRates,
    /// Climb or conventional.
    pub direction: Direction,
}

impl ChamferRecord {
    /// A fresh chamfer along `curves`: outside them, [`FIRST_CHAMFER`] wide, the point [`FIRST_TIP_OFFSET`] under it,
    /// the clearance and retract of a fresh contour over the stock, the rates of an engraver, climb.
    #[must_use]
    pub fn of(curves: Vec<CurvesTaken>) -> ChamferRecord {
        ChamferRecord {
            curves,
            side: ContourSide::Outside,
            width: Length::mm(FIRST_CHAMFER),
            tip_offset: Length::mm(FIRST_TIP_OFFSET),
            clearance: OpHeights::DEFAULT.clearance,
            retract: OpHeights::DEFAULT.retract,
            feed: FeedHeight::Retract,
            rates: OpRates::ENGRAVER,
            direction: Direction::Climb,
        }
    }

    /// Where the cone `tool` runs to cut it ([`qymcad_toolpath::ConeSize::chamfer`]).
    ///
    /// # Errors
    ///
    /// [`InputRefusal::NotCone`] for a cutter of another kind; the refusal of the chamfer.
    pub fn cut(&self, tool: &CamTool) -> Result<ChamferCut, InputRefusal> {
        tool.record.shape.cone()?.chamfer(ChamferAsk { width: self.width, tip_offset: self.tip_offset })
    }

    /// THE CUT OF THE CHAMFER WITH `tool`, worked out once: where the cone runs, the four heights from the edges down
    /// to where its point goes, and the values of its one pass of the whole depth.
    ///
    /// # Errors
    ///
    /// The refusal of [`ChamferRecord::cut`]; the refusal of the first maker that refuses.
    pub fn run(&self, tool: &CamTool) -> Result<ChamferRun, InputRefusal> {
        let cut = self.cut(tool)?;
        let heights = OpHeights {
            clearance: self.clearance,
            retract: self.retract,
            top: HeightAt { from: HeightFrom::Chain, offset: Length::mm(0.0) },
            bottom: HeightAt { from: HeightFrom::Chain, offset: Length::mm(-cut.depth.mm) },
            bottom_by: GivenBy::Typed,
            feed: self.feed,
        };
        let cutter = tool.record.shape.on_a_line()?;
        let values = JobValues::of(CutAsk { tool, cutter, step_down: cut.depth, rates: self.rates })?;
        Ok(ChamferRun { cut, heights, values })
    }

    /// The values the cut of the chamfer takes with `tool` ([`ChamferRecord::run`]).
    ///
    /// # Errors
    ///
    /// The refusal of [`ChamferRecord::run`].
    pub fn job_values(&self, tool: &CamTool) -> Result<JobValues, InputRefusal> {
        self.run(tool).map(|run| run.values)
    }
}

/// The cut of a chamfer with one tool ([`ChamferRecord::run`]).
#[derive(Clone, Copy, Debug)]
pub struct ChamferRun {
    /// Where the cone runs: how deep its point goes and how far its axis stands off the edges.
    pub cut: ChamferCut,
    /// The heights, from the edges down to the point.
    pub heights: OpHeights,
    /// The values of its one pass.
    pub values: JobValues,
}
