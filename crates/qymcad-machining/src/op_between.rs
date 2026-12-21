//! HOW THE CUTTER GOES FROM ONE LEVEL OF A CUT TO THE NEXT, chosen at the tool of a cut that takes it down in levels:
//! up to the retract plane and down again, or on down without rising - round a loop, back over the floor of the level
//! cut to where it began. The one job owned here: the table of those choices.

use qymcad_phrase::key;
use qymcad_toolpath::Between;

use crate::card_fields::{Choosable, Offered};
use crate::op_choice::OpChoice;

/// THE WAY BETWEEN LEVELS OF A CUT, up and down again until chosen.
pub(crate) const BETWEEN: OpChoice<Between> = OpChoice {
    group: "between",
    caption: key!("cam-between"),
    all: &[
        Offered::new(Between::Lift, Choosable { code: "lift", word: key!("cam-between-lift") }),
        Offered::new(Between::StayDown, Choosable { code: "stay-down", word: key!("cam-between-stay-down") }),
    ],
    usual: Between::Lift,
};
