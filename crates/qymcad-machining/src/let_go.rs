//! THE WORD OF A PIECE NOTHING HOLDS: an operation cut in a piece an earlier one cut out through the stock with no tab.
//! The one job owned here: that said, by the name of the earlier operation, before Enter and on the row of the plan.

use qymcad_cam::{CamSection, OperationId};
use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Phrase, Tone, key};

use crate::named::name_of_operation;

/// WHAT IS SAID OF AN OPERATION CUT IN A PIECE the operation `by` of `section` let go of before it; `None` for one gone
/// from the plan.
pub(crate) fn said(section: &CamSection, by: OperationId) -> Option<Notice> {
    let cut = name_of_operation(section, by)?;
    let phrase = Phrase::new(key!("cam-piece-let-go")).with("cut", Arg::Phrase(Box::new(cut)));
    Some(Notice { tone: Tone::Warning, phrase })
}
