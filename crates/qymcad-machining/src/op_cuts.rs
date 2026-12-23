//! WHAT OF ITS PLACE A CUT TAKES, chosen at the tool of a pocket and of a roughing: all of it, or the rest - what the
//! operations before it in its setup left. The one job owned here: the table of those choices.

use qymcad_cam::CutsWhat;
use qymcad_phrase::key;

use crate::card_fields::{Choosable, Offered};
use crate::op_choice::OpChoice;

/// WHAT IS CUT, all of it until the rest is chosen.
pub(crate) const CUTS: OpChoice<CutsWhat> = OpChoice {
    group: "cuts-what",
    caption: key!("cam-cuts-what"),
    all: &[
        Offered::new(CutsWhat::Whole, Choosable { code: "whole", word: key!("cam-cuts-whole") }),
        Offered::new(CutsWhat::Rest, Choosable { code: "rest", word: key!("cam-cuts-rest") }),
    ],
    usual: CutsWhat::Whole,
};
