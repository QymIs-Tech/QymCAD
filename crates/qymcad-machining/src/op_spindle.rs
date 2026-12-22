//! THE WAY THE SPINDLE TURNS AS AN OPERATION CUTS, chosen at its tool under the coolant: clockwise (`M3`), the turn
//! of a right-hand cutter, or counter-clockwise (`M4`), each button named by its code and said whole when the pointer
//! rests on it, so the box stays as narrow as it stands by the part. The one job owned here: the table of those
//! choices and their group.

use qymcad_phrase::{Key, key};
use qymcad_toolpath::SpindleTurn;

use qymcad_tool::ModeGroup;
use qymcad_tool::kit::{KitFault, builtin};

use crate::card_fields::{Choosable, Offered};
use crate::op_choice::OpChoice;

/// THE TURN OF THE SPINDLE OF AN OPERATION, clockwise until chosen.
pub(crate) const SPINDLE_TURN: OpChoice<SpindleTurn> = OpChoice {
    group: "spindle-turn",
    caption: key!("cam-spindle-turn"),
    all: &[
        Offered::new(SpindleTurn::Clockwise, Choosable { code: "clockwise", word: key!("cam-spindle-clockwise") }),
        Offered::new(SpindleTurn::CounterClockwise, Choosable { code: "counter", word: key!("cam-spindle-counter") }),
    ],
    usual: SpindleTurn::Clockwise,
};

/// The words said of each choice of [`SPINDLE_TURN`] when the pointer rests on it, by its code.
const HINTS: [Said; 2] = [
    Said { code: "clockwise", hint: key!("cam-spindle-clockwise-hint") },
    Said { code: "counter", hint: key!("cam-spindle-counter-hint") },
];

/// The words said of a choice, by its code.
struct Said {
    code: &'static str,
    hint: Key,
}

/// THE GROUP OF [`SPINDLE_TURN`] as the spec of a tool holds it, each choice with its words said whole.
///
/// # Errors
///
/// The code of the group or of a choice is no code.
pub(crate) fn spec() -> Result<ModeGroup, KitFault> {
    let mut group = SPINDLE_TURN.spec()?;
    for choice in &mut group.choices {
        choice.hint = HINTS.iter().find(|said| said.code == choice.key.as_str()).map(|said| builtin(said.hint));
    }
    Ok(group)
}
