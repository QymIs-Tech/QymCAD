//! The slot of a setup as the document keeps it: the curves the middle of it runs along, closed or not, its heights and
//! rates. The one job owned here: the shape of the record and the check of its own values, so a file read and an
//! operation applied hold the same law.

use qymcad_math::{Length, tol};
use qymcad_toolpath::InputRefusal;
use serde::{Deserialize, Serialize};

use crate::{CamTool, CurvesTaken, JobValues, OpEntry, OpHeights, OpRates};

/// THE SLOT as the document keeps it: as wide as the cutter, its centre run along the curves, or wider, cleared to
/// both sides of them.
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
    /// How wide it is, its ends round; `None` for as wide as its cutter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<Length>,
    /// The feeds and the speed.
    pub rates: OpRates,
    /// How it goes down into the material: a slope or straight; a helix is wider than the slot.
    #[serde(default, skip_serializing_if = "OpEntry::is_usual")]
    pub entry: OpEntry,
    /// How the cutter goes from one level to the next: up and down again, or on without rising where it can.
    #[serde(default, skip_serializing_if = "crate::entries::lifted")]
    pub between: qymcad_toolpath::Between,
}

impl SlotRecord {
    /// A fresh slot along `curves` cut with `tool`, with the defaults of a router: the heights and the rates of their
    /// `DEFAULT`, a pass of [`CamTool::step_down`] deep.
    #[must_use]
    pub fn of(curves: CurvesTaken, tool: &CamTool) -> SlotRecord {
        SlotRecord {
            curves,
            heights: OpHeights::DEFAULT,
            step_down: tool.step_down(),
            overcut: Length::mm(0.0),
            width: None,
            rates: OpRates::DEFAULT,
            entry: OpEntry::default(),
            between: qymcad_toolpath::Between::Lift,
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
    /// Half the width of the slot where it is cleared wider than the cutter of `tool`; `None` for one its centre is run
    /// along once.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::NotFinite`], [`InputRefusal::SlotNarrowerThanTool`] and [`InputRefusal::WideSlotNeedsFlat`]
    /// for a width the cutter cannot make, the refusal of the cutter.
    pub(crate) fn wide(&self, tool: &CamTool) -> Result<Option<Length>, InputRefusal> {
        let Some(width) = self.width else { return Ok(None) };
        let mill = tool.mill()?;
        let diameter = mill.diameter().length();
        let wider = width.mm - diameter.mm;
        if !width.mm.is_finite() {
            Err(InputRefusal::NotFinite)
        } else if wider < -tol::SAME_POINT.mm {
            Err(InputRefusal::SlotNarrowerThanTool { width, diameter })
        } else if wider <= tol::SAME_POINT.mm {
            Ok(None)
        } else if mill.flat_radius().mm <= tol::SAME_POINT.mm {
            Err(InputRefusal::WideSlotNeedsFlat)
        } else {
            Ok(Some(Length::mm(width.mm / 2.0)))
        }
    }
}
