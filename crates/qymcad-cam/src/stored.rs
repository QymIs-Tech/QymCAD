//! THE CONTOUR AND THE POCKET AS A FILE KEEPS THEM: with the curves they run along, or with the chains and the islands
//! of edges of a copy they were kept by - version 6 and before, and version 7 before it took curves. The one job owned
//! here: those shapes and their reading into the records of now; a record is written by its curves alone.

use qymcad_curve2::Curve;
use qymcad_doc::NameId;
use qymcad_math::{Frame3, Length};
use qymcad_toolpath::{Between, ClearBy, Compensation, Direction, InnerCorners};
use serde::{Deserialize, Serialize};

use crate::codec::StoredFault;
use crate::{
    ContourRecord, ContourSide, CopyPick, CopyTaken, CurveRun, CurvesFrom, CurvesTaken, CutsWhat, OpEntry, OpHeights,
    OpLead, OpLeads, OpRates, OpTabs, PartCopyId, PartPoint, PocketRecord, WindowsIn,
};

/// One edge of a chain: the copy's name of it and its curve in the plane of the chain, in running order.
#[derive(Serialize, Deserialize)]
pub(crate) struct EdgeStored {
    name: NameId,
    curve: Curve,
}

/// A closed chain of edges of a copy: the part, the count of its bringing in, the plane of the edges in the frame of
/// the copy, and the edges in running order.
#[derive(Serialize, Deserialize)]
pub(crate) struct ChainStored {
    part: PartCopyId,
    imports: u32,
    plane: Frame3,
    edges: Vec<EdgeStored>,
}

/// An island of a pocket: its edges in running order, in the plane of the outline.
#[derive(Serialize, Deserialize)]
pub(crate) struct IslandStored {
    edges: Vec<EdgeStored>,
}

impl ChainStored {
    /// The curves the chain and the islands inside it are.
    pub(crate) fn curves(self, islands: Vec<IslandStored>) -> CurvesTaken {
        let ChainStored { part, imports, plane, edges } = self;
        let mut names: Vec<NameId> = Vec::new();
        let mut runs: Vec<CurveRun> = Vec::new();
        for edges in std::iter::once(edges).chain(islands.into_iter().map(|island| island.edges)) {
            names.extend(edges.iter().map(|edge| edge.name));
            runs.push(CurveRun { curves: edges.into_iter().map(|edge| edge.curve).collect() });
        }
        CurvesTaken { part, plane, runs, from: CurvesFrom::Copy(CopyTaken { imports, picked: CopyPick::Edges(names) }) }
    }
}

/// A contour as a file keeps it: by its curves, by its chains, or by its one chain.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ContourStored {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    curves: Option<Vec<CurvesTaken>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    chains: Option<Vec<ChainStored>>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::codec::bare")]
    chain: Option<ChainStored>,
    side: ContourSide,
    heights: OpHeights,
    step_down: Length,
    rates: OpRates,
    #[serde(default, skip_serializing_if = "OpLead::is_direct")]
    lead_in: OpLead,
    #[serde(rename = "leads")]
    lead_out: OpLead,
    #[serde(default, skip_serializing_if = "OpEntry::is_usual")]
    entry: OpEntry,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    start: Option<PartPoint>,
    #[serde(default, skip_serializing_if = "crate::entries::rounded")]
    corners: InnerCorners,
    direction: Direction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tabs: Option<OpTabs>,
    #[serde(default = "nothing", skip_serializing_if = "is_nothing")]
    stock_to_leave: Length,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    finish: Option<Length>,
    #[serde(default = "nothing", skip_serializing_if = "is_nothing")]
    overcut: Length,
    #[serde(default, skip_serializing_if = "crate::entries::in_computer")]
    compensation: Compensation,
    #[serde(default, skip_serializing_if = "crate::entries::lifted")]
    between: Between,
}

/// The length a file of before a length was kept means.
fn nothing() -> Length {
    Length::mm(0.0)
}

/// Whether `length` is the one a file does not say.
#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde calls it with the field by reference")]
fn is_nothing(length: &Length) -> bool {
    *length == nothing()
}

impl TryFrom<ContourStored> for ContourRecord {
    type Error = StoredFault;

    fn try_from(stored: ContourStored) -> Result<ContourRecord, StoredFault> {
        let ContourStored {
            curves,
            chains,
            chain,
            side,
            heights,
            step_down,
            rates,
            lead_in,
            lead_out,
            entry,
            start,
            corners,
            direction,
            tabs,
            stock_to_leave,
            finish,
            overcut,
            compensation,
            between,
        } = stored;
        let of_chain = |chain: ChainStored| chain.curves(Vec::new());
        let curves = match (curves, chains, chain) {
            (Some(curves), None, None) => curves,
            (None, Some(chains), None) => chains.into_iter().map(of_chain).collect(),
            (None, None, Some(chain)) => vec![of_chain(chain)],
            (None, None, None) | (Some(_), Some(_), _) | (Some(_), _, Some(_)) | (_, Some(_), Some(_)) => {
                return Err(StoredFault::NoChains);
            }
        };
        Ok(ContourRecord {
            curves,
            side,
            heights,
            step_down,
            rates,
            lead_in,
            lead_out,
            entry,
            start,
            corners,
            direction,
            tabs,
            stock_to_leave,
            finish,
            overcut,
            compensation,
            between,
        })
    }
}

impl From<ContourRecord> for ContourStored {
    fn from(record: ContourRecord) -> ContourStored {
        let ContourRecord {
            curves,
            side,
            heights,
            step_down,
            rates,
            lead_in,
            lead_out,
            entry,
            start,
            corners,
            direction,
            tabs,
            stock_to_leave,
            finish,
            overcut,
            compensation,
            between,
        } = record;
        ContourStored {
            curves: Some(curves),
            chains: None,
            chain: None,
            side,
            heights,
            step_down,
            rates,
            lead_in,
            lead_out,
            entry,
            start,
            corners,
            direction,
            tabs,
            stock_to_leave,
            finish,
            overcut,
            compensation,
            between,
        }
    }
}

/// A pocket as a file keeps it: by its curves, or by its outline and the islands inside it.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PocketStored {
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::codec::bare",
        serialize_with = "crate::codec::write_bare"
    )]
    curves: Option<CurvesTaken>,
    /// The takings after the first; written only where there are any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    also: Vec<CurvesTaken>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::codec::bare")]
    outline: Option<ChainStored>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    islands: Vec<IslandStored>,
    heights: OpHeights,
    step_down: Length,
    stepover: Length,
    #[serde(default, skip_serializing_if = "crate::entries::by_rings")]
    clearing: ClearBy,
    stock_to_leave: Length,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    finish: Option<Length>,
    rates: OpRates,
    direction: Direction,
    #[serde(default, skip_serializing_if = "WindowsIn::passed_over")]
    windows: WindowsIn,
    #[serde(default, skip_serializing_if = "CutsWhat::is_whole")]
    cuts: CutsWhat,
    #[serde(default, skip_serializing_if = "OpEntry::is_usual")]
    entry: OpEntry,
    #[serde(default, skip_serializing_if = "crate::entries::rounded")]
    corners: InnerCorners,
    #[serde(default, skip_serializing_if = "crate::entries::lifted")]
    between: Between,
    #[serde(default, skip_serializing_if = "OpLeads::are_direct")]
    leads: OpLeads,
}

impl TryFrom<PocketStored> for PocketRecord {
    type Error = StoredFault;

    fn try_from(stored: PocketStored) -> Result<PocketRecord, StoredFault> {
        let PocketStored {
            curves,
            also,
            outline,
            islands,
            heights,
            step_down,
            stepover,
            clearing,
            stock_to_leave,
            finish,
            rates,
            direction,
            windows,
            cuts,
            entry,
            corners,
            between,
            leads,
        } = stored;
        let first = match (curves, outline) {
            (Some(curves), None) if islands.is_empty() => curves,
            (None, Some(outline)) if also.is_empty() => outline.curves(islands),
            (Some(_) | None, _) => return Err(StoredFault::NoChains),
        };
        let curves = std::iter::once(first).chain(also).collect();
        Ok(PocketRecord {
            curves,
            heights,
            step_down,
            stepover,
            clearing,
            stock_to_leave,
            finish,
            rates,
            direction,
            windows,
            cuts,
            entry,
            corners,
            between,
            leads,
        })
    }
}

impl From<PocketRecord> for PocketStored {
    fn from(record: PocketRecord) -> PocketStored {
        let PocketRecord {
            curves,
            heights,
            step_down,
            stepover,
            clearing,
            stock_to_leave,
            finish,
            rates,
            direction,
            windows,
            cuts,
            entry,
            corners,
            between,
            leads,
        } = record;
        let mut curves = curves.into_iter();
        PocketStored {
            curves: curves.next(),
            also: curves.collect(),
            outline: None,
            islands: Vec::new(),
            heights,
            step_down,
            stepover,
            clearing,
            stock_to_leave,
            finish,
            rates,
            direction,
            windows,
            cuts,
            entry,
            corners,
            between,
            leads,
        }
    }
}
