//! THE POCKET AS A FILE KEEPS IT: its first taking under its own name, the others after it. The one job owned here: that
//! shape and its reading into the record.

use qymcad_math::Length;
use qymcad_toolpath::{Between, ClearBy, Compensation, Direction, InnerCorners};
use serde::{Deserialize, Serialize};

use crate::codec::StoredFault;
use crate::{CurvesTaken, CutsWhat, OpEntry, OpHeights, OpLeads, OpRates, PocketRecord, WindowsIn};

/// A pocket as a file keeps it: its first taking, and the others after it.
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    bottoms: Vec<Length>,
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
    #[serde(default, skip_serializing_if = "crate::entries::in_computer")]
    compensation: Compensation,
}

impl TryFrom<PocketStored> for PocketRecord {
    type Error = StoredFault;

    fn try_from(stored: PocketStored) -> Result<PocketRecord, StoredFault> {
        let PocketStored {
            curves,
            also,
            bottoms,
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
            compensation,
        } = stored;
        let curves: Vec<CurvesTaken> = std::iter::once(curves.ok_or(StoredFault::NoChains)?).chain(also).collect();
        if !bottoms.is_empty() && bottoms.len() != curves.len() {
            return Err(StoredFault::BottomsUnlike);
        }
        Ok(PocketRecord {
            curves,
            bottoms,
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
            compensation,
        })
    }
}

impl From<PocketRecord> for PocketStored {
    fn from(record: PocketRecord) -> PocketStored {
        let PocketRecord {
            curves,
            bottoms,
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
            compensation,
        } = record;
        let mut curves = curves.into_iter();
        PocketStored {
            curves: curves.next(),
            also: curves.collect(),
            bottoms,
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
            compensation,
        }
    }
}
