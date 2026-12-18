//! HOW THE RADIUS OF THE CUTTER IS TOLD TO THE CONTROLLER along the walls of a contour, chosen at its tool: in the
//! computer, in the control, by the wear, by the wear turned round. The one job owned here: the table of those choices.

use qymcad_phrase::key;
use qymcad_toolpath::Compensation;

use crate::card_fields::{Choosable, Offered};
use crate::op_choice::OpChoice;

/// THE COMPENSATION OF A CONTOUR, in the computer until chosen.
pub(crate) const COMPENSATION: OpChoice<Compensation> = OpChoice {
    group: "compensation",
    caption: key!("cam-compensation"),
    all: &[
        Offered::new(
            Compensation::InComputer,
            Choosable { code: "in-computer", word: key!("cam-compensation-in-computer") },
        ),
        Offered::new(
            Compensation::InControl,
            Choosable { code: "in-control", word: key!("cam-compensation-in-control") },
        ),
        Offered::new(Compensation::Wear, Choosable { code: "wear", word: key!("cam-compensation-wear") }),
        Offered::new(
            Compensation::InverseWear,
            Choosable { code: "inverse-wear", word: key!("cam-compensation-inverse-wear") },
        ),
    ],
    usual: Compensation::InComputer,
};
