//! The engraving and the V-carving of a setup as the document keeps them: the curves they run along or carve, their
//! heights and rates. The one job owned here: the shape of the record and the check of its own values, so a file read
//! and an operation applied hold the same law.

use qymcad_math::Length;
use qymcad_toolpath::InputRefusal;
use serde::{Deserialize, Serialize};

use crate::{CurvesTaken, GivenBy, HeightAt, HeightFrom, JobValues, OpHeights, OpRates};

/// THE ENGRAVING as the document keeps it, and the V-carving: an engraving runs the centre of its cutter along the
/// curves down to its bottom; a V-carving carves the regions the curves close by the flanks of a cone, each place as
/// deep as the cone touches both walls of its stroke there, no deeper than its bottom.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EngraveRecord {
    /// The curves it runs along.
    pub curves: CurvesTaken,
    /// The four heights; the chain is the plane of the curves.
    pub heights: OpHeights,
    /// How deep each pass cuts below the one before.
    pub step_down: Length,
    /// The feeds and the speed.
    pub rates: OpRates,
    /// How the cutter of an engraving goes from one level of a closed curve to the next: up and down again, or on
    /// round it; a V-carving does not read it.
    #[serde(default, skip_serializing_if = "crate::entries::lifted")]
    pub between: qymcad_toolpath::Between,
}

/// The depth of a fresh engraving below its curves, mm: a line that reads in wood and plastics.
pub const FIRST_DEPTH: f64 = 0.5;

/// The deepest a fresh V-carving goes below its curves, mm: a stroke of 3.4 mm under a cone of 60 deg, past the
/// strokes of letters 10 mm high, so they are carved whole, a wider one held to a floor.
pub const FIRST_CARVE_DEPTH: f64 = 3.0;

impl EngraveRecord {
    /// A fresh engraving along `curves`: clearance 10 and retract 5 over the stock, from the plane of the curves down
    /// by [`FIRST_DEPTH`] in one pass, 400 mm/min along, 100 down, 18 000 rpm - the rates of an engraver of 1 mm in
    /// wood.
    #[must_use]
    pub fn of(curves: CurvesTaken) -> EngraveRecord {
        EngraveRecord {
            curves,
            heights: OpHeights {
                top: HeightAt { from: HeightFrom::Chain, offset: Length::mm(0.0) },
                bottom: HeightAt { from: HeightFrom::Chain, offset: Length::mm(-FIRST_DEPTH) },
                // the depth of an engraving is a value of it, not a height its curves offer
                bottom_by: GivenBy::Typed,
                ..OpHeights::DEFAULT
            },
            step_down: Length::mm(FIRST_DEPTH),
            rates: OpRates::ENGRAVER,
            between: qymcad_toolpath::Between::Lift,
        }
    }

    /// A fresh V-carving of the regions `curves` close: an engraving ([`EngraveRecord::of`]) no deeper than
    /// [`FIRST_CARVE_DEPTH`], in one pass.
    #[must_use]
    pub fn carving(curves: CurvesTaken) -> EngraveRecord {
        let mut record = EngraveRecord::of(curves);
        record.heights.bottom = HeightAt { from: HeightFrom::Chain, offset: Length::mm(-FIRST_CARVE_DEPTH) };
        record.step_down = Length::mm(FIRST_CARVE_DEPTH);
        record
    }

    /// The values every cut of the V-carving takes with `tool`, a cone ([`JobValues`]).
    ///
    /// # Errors
    ///
    /// [`InputRefusal::NotCone`] for a cutter of another kind; the refusal of the first maker that refuses.
    pub fn carve_values(&self, tool: &crate::CamTool) -> Result<JobValues, InputRefusal> {
        tool.record.shape.cone()?;
        self.job_values(tool)
    }

    /// The values every cut of the engraving takes with `tool`, any end mill or cone, its centre on the curves
    /// ([`JobValues`]).
    ///
    /// # Errors
    ///
    /// The refusal of the first maker that refuses.
    pub fn job_values(&self, tool: &crate::CamTool) -> Result<JobValues, InputRefusal> {
        let cutter = tool.record.shape.on_a_line()?;
        JobValues::of(crate::values::CutAsk { tool, cutter, step_down: self.step_down, rates: self.rates })
    }
}
