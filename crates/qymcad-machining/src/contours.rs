//! A 2D contour of the Machining's section as a request names it: the chain picked on a copy, the depth from the top
//! of the stock, the cutter's diameter and the step down in their fields, the side in its switch. The one job owned
//! here: a request on a contour read into the record it asks ([`qymcad_cam::ContourRecord`]) and the setup it is cut in
//! - the one reading the operation of the section and the preview of the tool "Contour" make.

use qymcad_cam::{ContourRecord, ContourSide, HeightAt, HeightFrom, OpLeads, SetupId};
use qymcad_doc::Refusal;
use qymcad_math::Length;
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_tool::{Lit, SectionRequest, SlotValue};

use crate::chain::{ChainRead, chain_of};
use crate::section::{told, typed};

/// The slot the faces or the edges of the chain are put in.
pub(crate) const CHAIN: &str = "chain";
/// The field of the depth, from the top of the stock down to the bottom of the cut.
pub(crate) const DEPTH: &str = "depth";
/// The field of the cutter's diameter.
pub(crate) const DIAMETER: &str = "diameter";
/// The field of the step down of a pass.
pub(crate) const STEP: &str = "step-down";
/// The switch that cuts inside the chain rather than outside it.
pub(crate) const INSIDE: &str = "inside";

/// Why a request on a contour names nothing the CAM can take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ContourSaid {
    /// The part of the chain is in no setup yet.
    NoSetup,
    /// A value is typed as a formula over names: the tool works it out before it asks.
    NotNumber,
}

impl Said for ContourSaid {
    fn phrase(&self) -> Phrase {
        match self {
            ContourSaid::NoSetup => Phrase::new(key!("cam-contour-no-setup")),
            ContourSaid::NotNumber => Phrase::new(key!("cam-contour-not-number")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            ContourSaid::NoSetup | ContourSaid::NotNumber => Tone::Refusal,
        }
    }
}

impl ContourAsked {
    /// The operation the contour asked is, before it is made: unnamed, in its setup.
    pub(crate) fn operation(&self) -> qymcad_cam::CamOperation {
        let kind = qymcad_cam::OperationKind::Contour(self.record.clone());
        qymcad_cam::CamOperation { setup: self.setup, name: None, kind }
    }
}

/// A contour as a request asks it: the setup it is cut in, and its record.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ContourAsked {
    /// The setup of the part the chain lies on: the last one made of it.
    pub(crate) setup: SetupId,
    /// The record.
    pub(crate) record: ContourRecord,
}

/// THE CONTOUR `request` ASKS: the chain its picks make on a copy ([`chain_of`]), cut in the last setup of that part;
/// outside the chain, or inside where its switch is on; the cutter of the diameter typed (6 mm untyped) with a step
/// down and arc leads of half of it unless a step is typed; down from the top of the stock by the depth typed, to the
/// chain where none is. The rest of the record is the defaults of a fresh contour.
///
/// # Errors
///
/// The picks make no chain, its part is in no setup, a value is a formula over names.
pub(crate) fn contour_asked(request: &SectionRequest, read: ChainRead<'_>) -> Result<ContourAsked, Refusal> {
    let picks: Vec<SlotValue> =
        request.picks.iter().filter(|put| put.slot.as_str() == CHAIN).map(|put| put.value).collect();
    let chain = chain_of(&picks, read)?;
    let setup = read.section.setups_of(chain.part).last().ok_or_else(|| told(&ContourSaid::NoSetup))?;
    let mut record = ContourRecord::of(chain);
    if let Some(diameter) = typed(request, DIAMETER, &ContourSaid::NotNumber)? {
        record.cutter.size.diameter = Length::mm(diameter);
    }
    let half = Length::mm(record.cutter.size.diameter.mm / 2.0);
    record.step_down = typed(request, STEP, &ContourSaid::NotNumber)?.map_or(half, Length::mm);
    record.leads = OpLeads::Arc { radius: half };
    if let Some(depth) = typed(request, DEPTH, &ContourSaid::NotNumber)? {
        record.heights.bottom = HeightAt { from: HeightFrom::StockTop, offset: Length::mm(-depth) };
    }
    let inside = request.switches.iter().any(|switch| switch.key.as_str() == INSIDE && switch.is == Lit::On);
    record.side = if inside { ContourSide::Inside } else { ContourSide::Outside };
    Ok(ContourAsked { setup, record })
}
