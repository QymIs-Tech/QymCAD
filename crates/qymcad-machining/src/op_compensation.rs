//! HOW THE RADIUS OF THE CUTTER IS TOLD TO THE CONTROLLER along the walls of a contour and of a pocket, chosen at
//! its tool: in the computer, in the control, by the wear, by the wear turned round. The one job owned here: the table
//! of those choices and what the contract of either makes of each.

use qymcad_phrase::{Key, key};
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{ModeCase, ModeOutcome, Outcome, RefusalKind};
use qymcad_toolpath::Compensation;

use crate::card_fields::{Choosable, Offered};
use crate::op_choice::OpChoice;

/// THE COMPENSATION OF A CONTOUR AND OF THE WALLS OF A POCKET, in the computer until chosen.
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

/// WHAT THE CONTRACT OF A CUT ALONG WALLS MAKES OF EACH: in the computer, what `made` says; told to the controller, a
/// fresh cut is refused by `no_lead`, for it goes in with no lead and the compensation goes on along one.
///
/// # Errors
///
/// A code is no code.
pub(crate) fn cases(made: &Outcome, no_lead: Key) -> Result<Vec<ModeCase>, KitFault> {
    let in_computer = COMPENSATION.key_of(Compensation::InComputer)?;
    let mut cases = COMPENSATION.cases(made)?;
    for case in cases.iter_mut().filter(|case| case.mode.choice != in_computer) {
        case.outcome = ModeOutcome::Refuses(RefusalKind::Said(builtin(no_lead)));
    }
    Ok(cases)
}
