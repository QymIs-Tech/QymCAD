//! The flat areas of a setup as the document keeps them: the level faces of a part looking up the spindle, each with
//! what stands over its level, their heights, steps and rates. The one job owned here: the shape of the record and the
//! check of its own values, so a file read and an operation applied hold the same law.

use qymcad_math::Length;
use qymcad_toolpath::{Direction, InputRefusal, Stepover};
use serde::{Deserialize, Serialize};

use crate::curves::{contours_of, regions_bound};
use crate::operation::CutAsk;
use crate::pocket::rings_apart;
use crate::{
    CamRefusal, CamTool, CurveRun, CurvesTaken, JobValues, OpEntry, OpHeights, OpLeads, OpRates, PocketRecord,
};

/// THE FLAT AREAS as the document keeps them, each cleared at its own level.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlatsRecord {
    /// The areas, in the order cut: the highest first; one at least.
    pub areas: Vec<FlatTaken>,
    /// Which faces of its parts it takes.
    pub of: FlatsOf,
    /// The four heights, the level of each area its chain.
    pub heights: OpHeights,
    /// How deep each pass cuts below the one before.
    pub step_down: Length,
    /// How far each ring stands from the one before: at most the radius of the flat of the cutter.
    pub stepover: Length,
    /// The material left on what stands over the areas.
    pub stock_to_leave: Length,
    /// How far the loops of what stands over the areas may lie inside it, read off facets as they are: the cutter keeps
    /// that much farther off.
    pub strays: Length,
    /// How it gets down to an area.
    pub passes: FlatPasses,
    /// The feeds and the speed.
    pub rates: OpRates,
    /// Climb or conventional.
    pub direction: Direction,
    /// How the cutter goes down into the material.
    #[serde(default, skip_serializing_if = "OpEntry::is_usual")]
    pub entry: OpEntry,
    /// How the cutter goes from one level of an area to the next: up and down again, or back over its floor.
    #[serde(default, skip_serializing_if = "crate::entries::lifted")]
    pub between: qymcad_toolpath::Between,
    /// How the cutter comes onto the loops along the edges of an area and leaves them; none until asked, and none in
    /// an area with no room for them.
    #[serde(default, skip_serializing_if = "OpLeads::are_direct")]
    pub leads: OpLeads,
}

/// A flat area taken of a copy.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlatTaken {
    /// The face: its outline and its holes.
    pub curves: CurvesTaken,
    /// The loops of what the part holds just over it, in the same plane.
    pub over: Vec<CurveRun>,
}

/// Which faces of its parts an operation of flat areas takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlatsOf {
    /// Every level face looking up the spindle with nothing of the part over it.
    Every,
    /// Those picked.
    Picked,
}

/// How an operation of flat areas gets down to each of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlatPasses {
    /// Level by level from the top of the stock.
    FromTop,
    /// The last level alone, what stood over it taken away before.
    Last,
}

impl FlatsRecord {
    /// Fresh flat areas `areas` cut with `tool`, with the defaults of a fresh pocket.
    #[must_use]
    pub fn of(areas: Vec<FlatTaken>, tool: &CamTool) -> FlatsRecord {
        FlatsRecord {
            areas,
            of: FlatsOf::Every,
            heights: OpHeights::DEFAULT,
            step_down: tool.step_down(),
            stepover: PocketRecord::usual_stepover(tool),
            stock_to_leave: Length::mm(0.0),
            strays: Length::mm(0.0),
            passes: FlatPasses::FromTop,
            rates: OpRates::DEFAULT,
            direction: Direction::Climb,
            entry: OpEntry::default(),
            between: qymcad_toolpath::Between::Lift,
            leads: OpLeads::default(),
        }
    }

    /// The stepover of the record as the toolpath takes it, checked against `tool` ([`Stepover::fits`]).
    ///
    /// # Errors
    ///
    /// The refusal of the cutter, of [`Stepover::new`] or of [`Stepover::fits`].
    pub fn stepover(&self, tool: &CamTool) -> Result<Stepover, InputRefusal> {
        rings_apart(self.stepover, tool)
    }

    /// How far the cutter keeps off what stands over an area: what is left on it, and how far its loops may stray.
    #[must_use]
    pub fn keeps_off(&self) -> Length {
        Length::mm(self.stock_to_leave.mm + self.strays.mm)
    }

    /// The values every cut of the areas takes with `tool` ([`JobValues`]).
    ///
    /// # Errors
    ///
    /// The refusal of the first maker that refuses.
    pub fn job_values(&self, tool: &CamTool) -> Result<JobValues, InputRefusal> {
        JobValues::of(CutAsk { tool, cutter: tool.mill()?, step_down: self.step_down, rates: self.rates })
    }

    /// Why the shape of the areas is not taken, their faces aside: no area, loops over one that do not close or cross,
    /// a reading of them that strays by less than nothing.
    pub(crate) fn shape_refused(&self) -> Option<CamRefusal> {
        if self.areas.is_empty() {
            return Some(CamRefusal::NoChain);
        }
        if !self.strays.mm.is_finite() || self.strays.mm < 0.0 {
            return Some(CamRefusal::CurvesBroken);
        }
        self.areas.iter().find_map(|area| contours_of(&area.over).and_then(|over| regions_bound(&over)).err())
    }

    /// The first value of the record the toolpath does not take with `tool`; `None` where it takes them all.
    pub(crate) fn refused(&self, tool: &CamTool) -> Option<InputRefusal> {
        let walls = |values: JobValues| values.tool.keeps_off(self.keeps_off());
        let refused = self.job_values(tool).and_then(walls).err();
        let refused = refused.or_else(|| self.stepover(tool).err()).or_else(|| self.entry.entry().err());
        refused.or_else(|| self.leads.leads().err())
    }
}
