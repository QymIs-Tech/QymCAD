//! THE FACING as the document keeps it: what it goes down to - the level of a face picked, or the top of a part with
//! no level face of its own - its heights, its passes and the way its rows run. What it takes off is the whole top of
//! the stock of its setup, read when its path is computed. The one job owned here: the record of a facing.

use qymcad_math::Length;
use qymcad_toolpath::{FaceRows, InputRefusal, RunOut, Stepover};
use serde::{Deserialize, Serialize};

use crate::codec::StoredFault;
use crate::operation::CutAsk;
use crate::{CamTool, CurvesTaken, JobValues, OpHeights, OpRates, PartCopyId};

/// WHAT A FACING GOES DOWN TO: the level its heights are measured from.
#[derive(Clone, Debug, PartialEq)]
pub enum FaceTo {
    /// The plane of the outline of a flat, level face picked, or of curves picked.
    Plane(CurvesTaken),
    /// The top of a part as its setup sees it, the top of its box toward the spindle ([`crate::PartLevels`]): a part
    /// with no level face of its own - a cylinder laid on its side - faced down to its top.
    TopOf(PartCopyId),
}

impl FaceTo {
    /// The part it is on.
    #[must_use]
    pub fn part(&self) -> PartCopyId {
        match self {
            FaceTo::Plane(curves) => curves.part,
            FaceTo::TopOf(part) => *part,
        }
    }

    /// What it was taken from: the copy of the face picked, or the part whose top it goes down to, stale on none.
    #[must_use]
    pub fn taken(&self) -> crate::TakenFrom {
        match self {
            FaceTo::Plane(curves) => curves.taken(),
            FaceTo::TopOf(part) => crate::TakenFrom { part: *part, imports: None },
        }
    }

    /// The curves picked, if it goes down to their plane.
    #[must_use]
    pub fn curves(&self) -> Option<&CurvesTaken> {
        match self {
            FaceTo::Plane(curves) => Some(curves),
            FaceTo::TopOf(_) => None,
        }
    }

    /// The curves picked, to be changed, if it goes down to their plane.
    pub fn curves_mut(&mut self) -> Option<&mut CurvesTaken> {
        match self {
            FaceTo::Plane(curves) => Some(curves),
            FaceTo::TopOf(_) => None,
        }
    }
}

/// THE FACING as the document keeps it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "FaceStored", into = "FaceStored")]
pub struct FaceRecord {
    /// What it goes down to: the level its heights are measured from.
    pub to: FaceTo,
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
    pub run_out: Length,
    /// How the cutter goes from one level to the next: up and down again, or back over the level just cut and down
    /// past the edge of the stock.
    pub between: qymcad_toolpath::Between,
}

/// A FACING AS ITS FILE KEEPS IT: the curves it goes down to as they were always kept, or the part whose top it goes
/// down to - one of the two.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FaceStored {
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::codec::bare",
        serialize_with = "crate::codec::write_bare"
    )]
    curves: Option<CurvesTaken>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::codec::bare",
        serialize_with = "crate::codec::write_bare"
    )]
    top_of: Option<PartCopyId>,
    heights: OpHeights,
    step_down: Length,
    stepover: Length,
    rates: OpRates,
    rows: FaceRows,
    #[serde(default = "usual_run_out", skip_serializing_if = "is_usual_run_out")]
    run_out: Length,
    #[serde(default, skip_serializing_if = "crate::entries::lifted")]
    between: qymcad_toolpath::Between,
}

impl TryFrom<FaceStored> for FaceRecord {
    type Error = StoredFault;

    fn try_from(stored: FaceStored) -> Result<FaceRecord, StoredFault> {
        let FaceStored { curves, top_of, heights, step_down, stepover, rates, rows, run_out, between } = stored;
        let to = match (curves, top_of) {
            (Some(curves), None) => FaceTo::Plane(curves),
            (None, Some(part)) => FaceTo::TopOf(part),
            (Some(_), Some(_)) | (None, None) => return Err(StoredFault::NoChains),
        };
        Ok(FaceRecord { to, heights, step_down, stepover, rates, rows, run_out, between })
    }
}

impl From<FaceRecord> for FaceStored {
    fn from(record: FaceRecord) -> FaceStored {
        let FaceRecord { to, heights, step_down, stepover, rates, rows, run_out, between } = record;
        let top_of = match to {
            FaceTo::Plane(_) => None,
            FaceTo::TopOf(part) => Some(part),
        };
        let curves = to.curves().cloned();
        FaceStored { curves, top_of, heights, step_down, stepover, rates, rows, run_out, between }
    }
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

    /// A fresh facing down to `to` cut with `tool`, with the defaults of a router: the heights and the rates of
    /// their `DEFAULT`, a level of [`CamTool::step_down`] deep, the usual stepover, rows there and back.
    #[must_use]
    pub fn of(to: FaceTo, tool: &CamTool) -> FaceRecord {
        FaceRecord {
            to,
            heights: OpHeights::DEFAULT,
            step_down: tool.step_down(),
            stepover: FaceRecord::usual_stepover(tool),
            rates: OpRates::DEFAULT,
            rows: FaceRows::BothWays,
            run_out: usual_run_out(),
            between: qymcad_toolpath::Between::Lift,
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
