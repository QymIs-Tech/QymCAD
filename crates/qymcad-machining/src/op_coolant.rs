//! WHAT COOLS THE CUT OF AN OPERATION, chosen at its tool: off, a flood or a mist. The one job owned here: the table of
//! those choices, set once beside the speeds.

use qymcad_phrase::key;
use qymcad_toolpath::Coolant;

use crate::card_fields::{Choosable, Offered};
use crate::op_choice::OpChoice;

/// THE COOLANT OF AN OPERATION, off until chosen.
pub(crate) const COOLANT: OpChoice<Coolant> = OpChoice {
    group: "coolant",
    caption: key!("cam-coolant"),
    all: &[
        Offered::new(Coolant::Off, Choosable { code: "off", word: key!("cam-coolant-off") }),
        Offered::new(Coolant::Flood, Choosable { code: "flood", word: key!("cam-coolant-flood") }),
        Offered::new(Coolant::Mist, Choosable { code: "mist", word: key!("cam-coolant-mist") }),
    ],
    usual: Coolant::Off,
};
