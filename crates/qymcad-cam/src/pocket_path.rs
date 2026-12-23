//! THE PATH OF A POCKET FROM ITS RECORD: its curves laid in its setup, those that go down to one bottom a pocket of
//! their own. The one job owned here: those pockets, read alike by the path, by the cut of the rest and by the shape a
//! run asks of the part.

use qymcad_curve2::Map2;
use qymcad_curve2::arrange::Region;
use qymcad_toolpath::{Heights, PocketJob, SpindleTurn, ToolpathWriter};

use crate::curves::regions_bound;
use crate::height_refs::heights_of;
use crate::path::{OperationParts, PathOf, takings_each};
use crate::{CamRefusal, CamTool, OpHeights, PocketRecord, SetupLaid};

/// What the path of a pocket is computed from: the record, the setup it is cut in as measured, the parts its curves
/// lie on.
#[derive(Clone, Copy, Debug)]
pub struct PocketInput<'a> {
    /// The record of the pocket.
    pub pocket: &'a PocketRecord,
    /// The tool it cuts with.
    pub tool: &'a CamTool,
    /// The setup as it stands: its stock and its zero.
    pub setup: SetupLaid,
    /// The parts the curves lie on.
    pub parts: &'a OperationParts,
    /// The way the spindle turns as it cuts: climb and conventional are told from it.
    pub turn: SpindleTurn,
}

/// THE PATH OF A POCKET: its curves laid in the XY plane of its setup, each taking from its own part and at its own
/// level, the regions they bound cleared by the 2D pocket in the order taken, each taking down to its own bottom
/// ([`PocketRecord::bottom_over`]), its heights resolved as a contour's are.
///
/// # Errors
///
/// [`CamRefusal::ChainNotOfCopy`], [`CamRefusal::ChainNotLevel`], [`CamRefusal::ChainNotClosed`] or
/// [`CamRefusal::LoopsCross`] for the curves, [`CamRefusal::NoChain`] for none, [`CamRefusal::Value`] for a value or
/// the order of the heights refused, [`CamRefusal::Pocket`] for the refusal of the strategy.
pub fn pocket_path(input: PocketInput<'_>) -> Result<PathOf, CamRefusal> {
    let mut writer: Option<ToolpathWriter> = None;
    for laid in pockets_laid(input)? {
        let job = laid.job(input)?;
        let writer = writer.get_or_insert_with(|| ToolpathWriter::new(job.feeds));
        job.toolpath_onto(writer).map_err(|pocket| CamRefusal::Pocket { pocket })?;
    }
    Ok(PathOf::moves(writer.ok_or(CamRefusal::NoChain)?.finish(), input.setup))
}

/// The curves of a pocket that go down to one bottom, laid in its setup.
pub(crate) struct PocketLaid {
    /// The regions they bound, in the order taken.
    pub(crate) regions: Vec<Region<u32>>,
    /// The heights they are cut between.
    pub(crate) heights: Heights,
}

/// THE POCKETS OF `input` LAID IN ITS SETUP, each taking from its own part and at its own level, down to its own bottom
/// ([`PocketRecord::bottom_over`]); the takings one after another between the same heights are one pocket.
///
/// # Errors
///
/// Those of [`pocket_path`] for the curves and the heights.
pub(crate) fn pockets_laid(input: PocketInput<'_>) -> Result<Vec<PocketLaid>, CamRefusal> {
    let PocketInput { pocket, setup, parts, .. } = input;
    let mut laid: Vec<PocketLaid> = Vec::new();
    for (place, taking) in takings_each(&pocket.curves, setup, parts)?.into_iter().enumerate() {
        let asked = OpHeights { bottom: pocket.bottom_over(place), ..pocket.heights };
        let heights = heights_of(asked, taking.refs).map_err(|value| CamRefusal::Value { value })?;
        let regions = regions_bound(&taking.runs)?;
        match laid.last_mut().filter(|last| last.heights.level_with(heights)) {
            Some(last) => last.regions.extend(regions),
            None => laid.push(PocketLaid { regions, heights }),
        }
    }
    if laid.is_empty() { Err(CamRefusal::NoChain) } else { Ok(laid) }
}

impl PocketLaid {
    /// Its regions laid at every map of `at`: at every copy of the operation.
    pub(crate) fn at_every(self, at: &[Map2]) -> PocketLaid {
        let regions = at.iter().flat_map(|map| self.regions.iter().map(|region| region.transformed(*map))).collect();
        PocketLaid { regions, ..self }
    }

    /// The 2D pocket the record of `input` asks over them.
    pub(crate) fn job(&self, input: PocketInput<'_>) -> Result<PocketJob<'_, u32>, CamRefusal> {
        let PocketInput { pocket, tool, turn, .. } = input;
        let value = |value| CamRefusal::Value { value };
        let values = pocket.job_values(tool).map_err(value)?;
        Ok(PocketJob {
            regions: &self.regions,
            tool: values.tool,
            heights: self.heights,
            step_down: values.step_down,
            stepover: pocket.stepover(tool).map_err(value)?,
            clearing: pocket.clearing,
            stock_to_leave: pocket.stock_to_leave,
            finish: pocket.finishing(tool).map_err(value)?,
            entry: pocket.entry.entry().map_err(value)?,
            corners: pocket.corners,
            feeds: values.feeds,
            direction: pocket.direction,
            spindle: turn,
            between: pocket.between,
            leads: pocket.leads.leads().map_err(value)?,
            compensation: pocket.compensation,
        })
    }
}
