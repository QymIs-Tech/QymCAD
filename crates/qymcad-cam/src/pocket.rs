//! The 2D pocket as the document keeps it: the loops it clears between, its heights, steps and rates, and what it does
//! with the holes through its floor. The one job owned here: the shape of a pocket record and the making of its values
//! as the toolpath takes them.

use qymcad_math::Length;
use qymcad_toolpath::{ClearBy, Compensation, Direction, FinishStock, InnerCorners, InputRefusal, Stepover};
use serde::{Deserialize, Serialize};

use crate::entries::{OpEntry, OpLeads};
use crate::section::FarSide;
use crate::stored::PocketStored;
use crate::values::CutAsk;
use crate::{CamTool, CurvesTaken, CutsWhat, HeightAt, HeightFrom, JobValues, OpHeights, OpRates};

/// THE 2D POCKET as the document keeps it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "PocketStored", into = "PocketStored")]
pub struct PocketRecord {
    /// The loops it clears between: the walls, and the islands the cutter runs round, told apart by how deep each
    /// stands in the others within one taking ([`CurvesTaken::regions`]); of one part or of several, cleared in the
    /// order taken; one taking at least.
    pub curves: Vec<CurvesTaken>,
    /// How far over its own curves the bottom of each taking stands, one to a taking, where they lie at unlike levels
    /// or go down unlike depths; none where the bottom of `heights` is over the curves of them all alike
    /// ([`PocketRecord::bottom_over`]).
    pub bottoms: Vec<Length>,
    /// The four heights, each from its reference.
    pub heights: OpHeights,
    /// How deep each level cuts below the one before.
    pub step_down: Length,
    /// How far each ring stands from the one before: at most the radius of the flat of the cutter. Of an adaptive
    /// clearing, the widest the cutter takes from the side: its load.
    pub stepover: Length,
    /// By rings or adaptive.
    pub clearing: ClearBy,
    /// The material left on the walls and round the islands.
    pub stock_to_leave: Length,
    /// How much more than that the rings by the step down leave for a last one at the full depth to take; `None` for
    /// no such ring.
    pub finish: Option<Length>,
    /// The feeds and the speed.
    pub rates: OpRates,
    /// Climb or conventional.
    pub direction: Direction,
    /// What it does with the holes going down through its floor.
    pub windows: WindowsIn,
    /// All of it, or what the operations before left in it alone.
    pub cuts: CutsWhat,
    /// How the cutter goes down into the material.
    pub entry: OpEntry,
    /// What is done at the inner corners of its walls.
    pub corners: InnerCorners,
    /// How the cutter goes from one level to the next: up and down again, or back over the floor and on down.
    pub between: qymcad_toolpath::Between,
    /// How the cutter comes onto the loops along the walls and the islands and leaves them; none until asked.
    pub leads: OpLeads,
    /// Who moves the cutter off the walls by its radius: the program, or the controller along the loops of the walls.
    pub compensation: Compensation,
}

/// What a pocket does with the holes of the part going down from the face it clears: a window, a drilled hole.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WindowsIn {
    /// It passes over them.
    #[default]
    PassedOver,
    /// It goes round them, as round an island: the cutter comes up to their edges and runs over none.
    GoneRound,
}

impl WindowsIn {
    /// Whether they are passed over, which a file does not say.
    #[expect(clippy::trivially_copy_pass_by_ref, reason = "the shape `skip_serializing_if` calls")]
    pub(crate) fn passed_over(&self) -> bool {
        *self == WindowsIn::PassedOver
    }
}

/// How far apart rings laid `stepover` from one another by `tool` stand, checked against it ([`Stepover::fits`]).
pub(crate) fn rings_apart(stepover: Length, tool: &CamTool) -> Result<Stepover, InputRefusal> {
    let stepover = Stepover::new(stepover)?;
    stepover.fits(tool.mill()?)?;
    Ok(stepover)
}

impl PocketRecord {
    /// The share of the flat of the cutter a fresh pocket steps over: 0.4, under the half that clears every place of
    /// the region, the stepover a router's end mill takes in wood without chatter.
    const STEPOVER_SHARE: f64 = 0.4;

    /// The stepover a fresh pocket cut with `tool` takes: 0.4 of the width it cuts a floor level by.
    #[must_use]
    pub fn usual_stepover(tool: &CamTool) -> Length {
        CamTool::share_of(tool.level_width(), PocketRecord::STEPOVER_SHARE)
    }

    /// A fresh pocket of `curves` cut with `tool`, with the defaults of a router: the heights and the
    /// rates of their `DEFAULT`, a level of [`CamTool::step_down`] deep, the usual stepover, no stock left, climb.
    #[must_use]
    pub fn of(curves: Vec<CurvesTaken>, tool: &CamTool) -> PocketRecord {
        PocketRecord {
            curves,
            bottoms: Vec::new(),
            heights: OpHeights::DEFAULT,
            step_down: tool.step_down(),
            stepover: PocketRecord::usual_stepover(tool),
            clearing: ClearBy::Rings,
            stock_to_leave: Length::mm(0.0),
            finish: None,
            rates: OpRates::DEFAULT,
            direction: Direction::Climb,
            windows: WindowsIn::PassedOver,
            cuts: CutsWhat::Whole,
            entry: OpEntry::default(),
            corners: InnerCorners::Rounded,
            between: qymcad_toolpath::Between::Lift,
            leads: OpLeads::default(),
            compensation: Compensation::InComputer,
        }
    }

    /// The bottom of the taking of the place `place` in the record, over its own curves.
    #[must_use]
    pub fn bottom_over(&self, place: usize) -> HeightAt {
        let own = self.bottoms.get(place).map(|offset| HeightAt { from: HeightFrom::Chain, offset: *offset });
        own.unwrap_or(self.heights.bottom)
    }

    /// The takings of `on_sheet` whose bottom stood at the far side of their sheet taken to where it stands now `far`;
    /// every other taking goes as deep as it did.
    pub(crate) fn cut_through(&mut self, on_sheet: impl Fn(&CurvesTaken) -> bool, far: FarSide) {
        let mut each: Vec<HeightAt> = (0..self.curves.len()).map(|place| self.bottom_over(place)).collect();
        for (bottom, _) in each.iter_mut().zip(&self.curves).filter(|(_, curves)| on_sheet(curves)) {
            far.carry(bottom);
        }
        let Some(first) = each.first().copied() else { return };
        // a bottom from the stock is one over them all, and none of it moved
        let alike = each.iter().all(|one| *one == first);
        self.heights.bottom = first;
        self.bottoms = if alike { Vec::new() } else { each.iter().map(|one| one.offset).collect() };
    }

    /// The stepover of the record as the toolpath takes it, checked against `tool` ([`Stepover::fits`]).
    ///
    /// # Errors
    ///
    /// The refusal of the cutter, of [`Stepover::new`] or of [`Stepover::fits`].
    pub fn stepover(&self, tool: &CamTool) -> Result<Stepover, InputRefusal> {
        rings_apart(self.stepover, tool)
    }

    /// What the record leaves for its finishing pass as the toolpath takes it, checked against `tool`
    /// ([`FinishStock::fits`]); `None` for no such pass.
    ///
    /// # Errors
    ///
    /// The refusal of the cutter, of [`FinishStock::new`] or of [`FinishStock::fits`].
    pub(crate) fn finishing(&self, tool: &CamTool) -> Result<Option<FinishStock>, InputRefusal> {
        let finish = self.finish.map(FinishStock::new).transpose()?;
        finish.map_or(Ok(()), |finish| finish.fits(tool.mill()?))?;
        Ok(finish)
    }

    /// The values every cut of the pocket takes with `tool` ([`JobValues`]).
    ///
    /// # Errors
    ///
    /// The refusal of the first maker that refuses.
    pub fn job_values(&self, tool: &CamTool) -> Result<JobValues, InputRefusal> {
        JobValues::of(CutAsk { tool, cutter: tool.mill()?, step_down: self.step_down, rates: self.rates })
    }
}
