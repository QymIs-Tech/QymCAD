//! THE FACING as the document keeps it: the face whose level it goes down to, its heights, its passes and the way its
//! rows run. What it takes off is the whole top of the stock of its setup, read when its path is computed. The one job
//! owned here: the record of a facing.

use qymcad_math::Length;
use qymcad_toolpath::{FaceRows, InputRefusal, RunOut, Stepover};
use serde::{Deserialize, Serialize};

use crate::operation::CutAsk;
use crate::{CamTool, CurvesTaken, JobValues, OpHeights, OpRates};

/// THE FACING as the document keeps it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FaceRecord {
    /// The outline of the face it goes down to: the level its heights are measured from.
    pub curves: CurvesTaken,
    /// The four heights, each from its reference.
    pub heights: OpHeights,
    /// How deep each level cuts below the one before.
    pub step_down: Length,
    /// How far each row stands from the one before at most: up to the diameter of the cutter.
    pub stepover: Length,
    /// The feeds and the speed.
    pub rates: OpRates,
    /// Which way its rows run.
    pub rows: FaceRows,
    /// How far past the edge of the stock the side of the cutter runs at both ends of a row.
    #[serde(default = "usual_run_out", skip_serializing_if = "is_usual_run_out")]
    pub run_out: Length,
}

/// The run-out a file that does not say it means.
fn usual_run_out() -> Length {
    RunOut::DEFAULT.length()
}

/// Whether `run_out` is the one a file does not say.
#[expect(clippy::trivially_copy_pass_by_ref, reason = "the shape `skip_serializing_if` calls")]
fn is_usual_run_out(run_out: &Length) -> bool {
    *run_out == usual_run_out()
}

impl FaceRecord {
    /// The share of the flat of the cutter a fresh facing steps over: 0.7, so its edge runs inside the row before and a
    /// spindle a little out of square leaves no ridge between two rows.
    const STEPOVER_SHARE: f64 = 0.7;

    /// The stepover a fresh facing cut with `tool` takes: 0.7 of the width it cuts a floor level by.
    #[must_use]
    pub fn usual_stepover(tool: &CamTool) -> Length {
        Length::mm(tool.level_width().mm * FaceRecord::STEPOVER_SHARE)
    }

    /// A fresh facing down to `curves` cut with `tool`, with the defaults of a router: the heights and the rates of
    /// their `DEFAULT`, a level of [`CamTool::step_down`] deep, the usual stepover, rows there and back.
    #[must_use]
    pub fn of(curves: CurvesTaken, tool: &CamTool) -> FaceRecord {
        FaceRecord {
            curves,
            heights: OpHeights::DEFAULT,
            step_down: tool.step_down(),
            stepover: FaceRecord::usual_stepover(tool),
            rates: OpRates::DEFAULT,
            rows: FaceRows::BothWays,
            run_out: usual_run_out(),
        }
    }

    /// The stepover of the record as the toolpath takes it, checked against `tool` ([`Stepover::leaves_no_ridge`]).
    ///
    /// # Errors
    ///
    /// The refusal of the cutter, of [`Stepover::new`] or of [`Stepover::leaves_no_ridge`].
    pub fn stepover(&self, tool: &CamTool) -> Result<Stepover, InputRefusal> {
        let stepover = Stepover::new(self.stepover)?;
        stepover.leaves_no_ridge(tool.mill()?)?;
        Ok(stepover)
    }

    /// The values every cut of the facing takes with `tool` ([`JobValues`]).
    ///
    /// # Errors
    ///
    /// The refusal of the first maker that refuses.
    pub fn job_values(&self, tool: &CamTool) -> Result<JobValues, InputRefusal> {
        JobValues::of(CutAsk { tool, cutter: tool.mill()?, step_down: self.step_down, rates: self.rates })
    }
}
