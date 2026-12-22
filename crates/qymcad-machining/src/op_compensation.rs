//! HOW THE RADIUS OF THE CUTTER IS TOLD TO THE CONTROLLER along the walls of a contour, chosen at its tool: in the
//! computer, in the control, by the wear, by the wear turned round. The one job owned here: the table of those choices
//! and what the contract of a contour makes of each.

use qymcad_phrase::key;
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{ModeCase, ModeOutcome, Outcome, RefusalKind};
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

/// WHAT THE CONTRACT OF A CONTOUR MAKES OF EACH: in the computer, what `made` says; told to the controller, a fresh
/// contour is refused, for it goes in with no lead and the compensation goes on along one.
///
/// # Errors
///
/// A code is no code.
pub(crate) fn cases(made: &Outcome) -> Result<Vec<ModeCase>, KitFault> {
    let in_computer = COMPENSATION.key_of(Compensation::InComputer)?;
    let mut cases = COMPENSATION.cases(made)?;
    for case in cases.iter_mut().filter(|case| case.mode.choice != in_computer) {
        let no_lead = RefusalKind::Said(builtin(key!("toolpath-profile-compensation-needs-lead")));
        case.outcome = ModeOutcome::Refuses(no_lead);
    }
    Ok(cases)
}
