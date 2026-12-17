//! The slot of a setup as the document keeps it: the curves the middle of it runs along, closed or not, its heights and
//! rates. The one job owned here: the shape of the record and the check of its own values, so a file read and an
//! operation applied hold the same law.

use qymcad_math::Length;
use qymcad_toolpath::InputRefusal;
use serde::{Deserialize, Serialize};

use crate::{CamTool, CurvesTaken, JobValues, OpEntry, OpHeights, OpRates};

/// THE SLOT as the document keeps it: as wide as the cutter, its centre run along the curves.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlotRecord {
    /// The curves its middle runs along.
    pub curves: CurvesTaken,
    /// The four heights, each from its reference.
    pub heights: OpHeights,
    /// How deep each pass cuts below the one before.
    pub step_down: Length,
    /// How far under its bottom it goes: into the board under a part cut through.
    pub overcut: Length,
    /// The feeds and the speed.
    pub rates: OpRates,
    /// How it goes down into the material: a slope or straight; a helix is wider than the slot.
    #[serde(default, skip_serializing_if = "OpEntry::is_usual")]
    pub entry: OpEntry,
}

impl SlotRecord {
    /// A fresh slot along `curves` cut with `tool`, with the defaults of a router: the heights and the rates of their
    /// `DEFAULT`, a pass half the diameter deep.
    #[must_use]
    pub fn of(curves: CurvesTaken, tool: &CamTool) -> SlotRecord {
        SlotRecord {
            curves,
            heights: OpHeights::DEFAULT,
            step_down: tool.radius(),
            overcut: Length::mm(0.0),
            rates: OpRates::DEFAULT,
            entry: OpEntry::default(),
        }
    }

    /// The values every cut of the slot takes with `tool` ([`JobValues`]).
    ///
    /// # Errors
    ///
    /// The refusal of the first maker that refuses.
    pub fn job_values(&self, tool: &CamTool) -> Result<JobValues, InputRefusal> {
        let cutter = tool.mill()?;
        JobValues::of(crate::operation::CutAsk { tool, cutter, step_down: self.step_down, rates: self.rates })
    }
}
