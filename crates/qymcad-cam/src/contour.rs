//! The 2D contour as the document keeps it. The one job owned here: the values of a cut along curves - its side, its
//! leads, its tabs, what it leaves - each checked by its own maker.

use qymcad_curve2::{Closure, Contour};
use qymcad_math::Length;
use qymcad_toolpath::{
    Compensation, Direction, EndMill, FinishStock, InnerCorners, InputRefusal, Leads, Stepover, Tabs, TabsSpec,
};
use serde::{Deserialize, Serialize};

use crate::entries::{OpEntry, OpLead, OpLeads};
use crate::values::{CutAsk, JobValues, OpHeights, OpRates, overcut_taken};
use crate::zero::PartPoint;
use crate::{CamTool, CurvesTaken};

/// THE 2D CONTOUR as the document keeps it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContourRecord {
    /// The curves it runs along, in the order they are cut: of one part or of several, all at one level of the setup;
    /// one at least. Loops standing in each other are told apart within one taking ([`CurvesTaken::regions`]).
    #[serde(serialize_with = "crate::codec::write_marked", deserialize_with = "crate::codec::marked")]
    pub curves: Vec<CurvesTaken>,
    /// Outside or inside their outlines, the holes in them on the other side.
    pub side: ContourSide,
    /// The four heights, each from its reference.
    pub heights: OpHeights,
    /// How deep each pass cuts below the one before.
    pub step_down: Length,
    /// The feeds and the speed.
    pub rates: OpRates,
    /// How every pass comes onto its course, at its level.
    #[serde(default, skip_serializing_if = "OpLead::is_direct")]
    pub lead_in: OpLead,
    /// How every pass goes off it.
    #[serde(rename = "leads")]
    pub lead_out: OpLead,
    /// How the cutter goes down into the material.
    #[serde(default, skip_serializing_if = "OpEntry::is_usual")]
    pub entry: OpEntry,
    /// The place every loop begins nearest to; `None`: each at the middle of its longest side.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<PartPoint>,
    /// What is done at the inner corners of its walls.
    #[serde(default, skip_serializing_if = "crate::entries::rounded")]
    pub corners: InnerCorners,
    /// Climb or conventional.
    pub direction: Direction,
    /// The tabs left along its loops; `None` for none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tabs: Option<OpTabs>,
    /// What is left on its walls; below zero it cuts past them.
    #[serde(default = "nothing", skip_serializing_if = "is_nothing")]
    pub stock_to_leave: Length,
    /// How much more than that the passes by the step down leave for a last one at the full depth to take; `None` for
    /// no such pass.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finish: Option<Length>,
    /// How far under its bottom it goes: into the board under a part cut through, so no skin is left. The bottom stays
    /// where the part ends, so a sheet as thick as it becomes is still cut through, and the tabs are as high over it.
    #[serde(default = "nothing", skip_serializing_if = "is_nothing")]
    pub overcut: Length,
    /// How the radius of the cutter is told to the controller along its walls.
    #[serde(default, skip_serializing_if = "crate::entries::in_computer")]
    pub compensation: Compensation,
    /// How the cutter goes from one level of a loop to the next: up and down again, or on round the loop.
    #[serde(default, skip_serializing_if = "crate::entries::lifted")]
    pub between: qymcad_toolpath::Between,
    /// How far apart the passes aside stand that take the stock off round what is cut outside, from the edge of the
    /// stock in; `None` for the passes along the walls alone, one kerf wide.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aside: Option<Length>,
}

/// The length a file does not say.
fn nothing() -> Length {
    Length::mm(0.0)
}

/// Whether `length` is the one a file does not say.
#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde calls it with the field by reference")]
fn is_nothing(length: &Length) -> bool {
    *length == nothing()
}

/// The tabs of a contour as the document keeps them: what holds the part in its stock once it is cut round.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpTabs {
    /// How many along each loop.
    pub count: u16,
    /// How wide each is left.
    pub width: Length,
    /// How high each stands over the bottom of the cut.
    pub height: Length,
}

impl OpTabs {
    /// The tabs offered: four of 6 mm, 1.5 mm high - what holds a part of plywood or of plastic the size of a hand and
    /// is cut away with a knife.
    pub const DEFAULT: OpTabs = OpTabs { count: 4, width: Length::mm(6.0), height: Length::mm(1.5) };
}

/// Where the cutter runs relative to the curves of a contour: outside or inside a closed chain; a chain of a sketch
/// that does not close has neither, and these are its left and its right, looking along its run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContourSide {
    /// Outside: the outline of a part; the left of a run that does not close.
    Outside,
    /// Inside: a hole, the wall of a pocket; the right of a run that does not close.
    Inside,
}

impl ContourSide {
    /// The other side: the one the cutter runs on round a hole of what is cut on this one.
    #[must_use]
    pub fn of_hole(self) -> ContourSide {
        match self {
            ContourSide::Outside => ContourSide::Inside,
            ContourSide::Inside => ContourSide::Outside,
        }
    }
}

impl ContourRecord {
    /// A fresh contour along `curves`, in their order, cut with `tool`, outside them, with the defaults of a router:
    /// the heights and the rates of their `DEFAULT`, a pass of [`CamTool::step_down`] deep, down a slope along its
    /// course and off it by an arc of half the diameter, climb.
    #[must_use]
    pub fn of(curves: Vec<CurvesTaken>, tool: &CamTool) -> ContourRecord {
        let half = tool.radius();
        ContourRecord {
            curves,
            side: ContourSide::Outside,
            heights: OpHeights::DEFAULT,
            step_down: tool.step_down(),
            rates: OpRates::DEFAULT,
            lead_in: OpLead::Direct,
            lead_out: OpLead::Arc { radius: half },
            entry: OpEntry::default(),
            start: None,
            corners: InnerCorners::Rounded,
            direction: Direction::Climb,
            tabs: None,
            stock_to_leave: Length::mm(0.0),
            finish: None,
            overcut: Length::mm(0.0),
            compensation: Compensation::InComputer,
            between: qymcad_toolpath::Between::Lift,
            aside: None,
        }
    }

    /// The values every cut of the contour takes with `tool` ([`JobValues`]).
    ///
    /// # Errors
    ///
    /// The refusal of the first maker that refuses.
    pub fn job_values(&self, tool: &CamTool) -> Result<JobValues, InputRefusal> {
        JobValues::of(CutAsk { tool, cutter: tool.mill()?, step_down: self.step_down, rates: self.rates })
    }

    /// The leads of the record as the toolpath takes them.
    ///
    /// # Errors
    ///
    /// The refusal of [`OpLead::lead`].
    pub fn leads(&self) -> Result<Leads, InputRefusal> {
        OpLeads { lead_in: self.lead_in, lead_out: self.lead_out }.leads()
    }

    /// What the record leaves for a finishing pass, as the toolpath takes it; `None` for no such pass.
    ///
    /// # Errors
    ///
    /// The refusal of [`FinishStock::new`].
    pub(crate) fn finishing(&self) -> Result<Option<FinishStock>, InputRefusal> {
        self.finish.map(FinishStock::new).transpose()
    }

    /// How far apart the passes aside of the record stand, cut by `mill`; `None` for no such passes.
    ///
    /// # Errors
    ///
    /// The refusal of [`Stepover::new`] and of [`Stepover::fits`].
    pub(crate) fn stepover_aside(&self, mill: EndMill) -> Result<Option<Stepover>, InputRefusal> {
        let Some(stepover) = self.aside.map(Stepover::new).transpose()? else { return Ok(None) };
        stepover.fits(mill).map(|()| Some(stepover))
    }

    /// Whether passes aside clear the stock to its edge round what it cuts: they are asked, and a closed run is cut
    /// outside. Inside a run and along an open one there are none, whatever is asked.
    #[must_use]
    pub fn clears_stock(&self) -> bool {
        let closed = |one: &Contour<u32>| one.closure() == Closure::Closed;
        self.aside.is_some()
            && self.side == ContourSide::Outside
            && self.curves.iter().any(|curves| curves.contours().is_ok_and(|runs| runs.iter().any(closed)))
    }

    /// The walls of the record weighed for the cutter `mill`: the first value of them the toolpath does not take.
    pub(crate) fn walls_refused(&self, mill: EndMill) -> Result<(), InputRefusal> {
        mill.keeps_off(self.stock_to_leave)?;
        self.finishing()?;
        self.stepover_aside(mill)?;
        overcut_taken(self.overcut)?;
        self.leads()?;
        self.entry.entry()?;
        self.tabs().map(|_| ())
    }

    /// The tabs of the record as the toolpath takes them, from the lowest the cutter goes: under the bottom by the
    /// overcut.
    ///
    /// # Errors
    ///
    /// The refusal of [`Tabs::new`].
    pub fn tabs(&self) -> Result<Option<Tabs>, InputRefusal> {
        let of = |OpTabs { count, width, height }| {
            Tabs::new(TabsSpec { count, width, height: Length::mm(height.mm + self.overcut.mm) })
        };
        self.tabs.map(of).transpose()
    }
}
