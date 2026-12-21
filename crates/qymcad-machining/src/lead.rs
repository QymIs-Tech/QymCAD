//! THE WORDS OF THE PLAN WHILE IT HOLDS NOTHING: the machine to choose first, while none was ever chosen, and that no
//! part is brought in yet. No steps and no buttons: the commands stand on the bar and in the menu. Reported behaviour:
//! the plan showed numbered steps with buttons of their own (Face, Cut contour, Cut pocket, Simulate, Bring part in),
//! a button broken into a column of letters. The one job owned here: those words.

use qymcad_cam::CamSection;
use qymcad_phrase::{Phrase, key};
use qymcad_tool::UiRow;

use crate::stage::Stage;

/// THE FIRST STEP OF ALL, while no machine was ever chosen: the word of it.
pub(crate) fn machine() -> Vec<UiRow> {
    vec![UiRow::Note(Phrase::new(key!("cam-lead-machine")))]
}

/// THE WORD OF A PLAN OVER `section` while it holds no part; nothing once a part is brought in.
pub(crate) fn rows(section: &CamSection) -> Vec<UiRow> {
    match Stage::of(section) {
        Stage::Empty => vec![UiRow::Note(Phrase::new(key!("cam-plan-no-parts")))],
        Stage::BroughtIn | Stage::SetUp | Stage::Planned => Vec::new(),
    }
}
