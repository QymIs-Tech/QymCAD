//! What the program tells the person outside a field, and the one door it goes through.
//!
//! - [`Notice`]: a [`Phrase`] with its [`Tone`]. The tone belongs to the code that produced the message
//!   ([`Notice::of`] takes both from a [`Said`] value), never to the place that shows it.
//! - [`NoticeBoard`]: the one door, [`NoticeBoard::say`]. It keeps the notices of the person's latest action ordered by
//!   tone, so a lower tone said later in the same action never hides a higher one; the line of the last rebuild,
//!   which has its own source and needs no ownership by equality; and a bounded history for the faults window.
//! - [`node_notice`]: the one rule of what a node of the tree says, over its [`NodeHealth`].
//! - [`rebuild_said`]: the one rule of what the end of a rebuild says, whichever way it ended, read from the
//!   rebuild's own [`qymcad_rebuild::RebuildReport`].
//! - [`faults`]: every fault of the document and of its rebuild with its notice, remembered per document content and
//!   revision of the derived data in a [`FaultCache`].
//!
//! Words and looks are made at the edge: the words crate turns a phrase into text in the person's language, the UI
//! turns a tone into a colour and an icon. Nothing here knows either.

mod board;
mod faults;
mod rebuild;

pub use qymcad_phrase::Notice;

pub use board::{EventNo, HISTORY_LIMIT, NoticeBoard, Told};
pub use faults::{FaultCache, FaultRow, FaultSource, faults, grounded_inside_moving};
pub use rebuild::rebuild_said;

/// Who says a notice. The board files a notice by it: the rebuild has its own line, everything else belongs to the
/// person's latest action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Source {
    /// An operation on the document: applied, refused, undone.
    Document,
    /// The tool in hand, outside its own plate (a tool's own words go to its plate, not to the board).
    Tool,
    /// The rebuild of derived data: its end, whichever way it ended.
    Rebuild,
    /// Reading or writing a file: open, save, import, export, autosave.
    File,
    /// A window or dialog of the program: settings, schemes, icons, help.
    Window,
    /// The program itself: start, update, a crash caught.
    Program,
    /// The tool in hand saying what the step it applied came to ("Moved", "The pattern is created"): its words take
    /// the place of the document's word of that step said in the same action ("Done: Move"), as the released sketch
    /// said its own words where a step of the timeline said "Done".
    Step,
}

impl Source {
    /// Every source, for a table test over all of them.
    pub const ALL: [Source; 7] =
        [Source::Document, Source::Tool, Source::Rebuild, Source::File, Source::Window, Source::Program, Source::Step];
}

/// What a node of the tree says, as worked out from the document and its rebuild: the error that keeps it from being
/// built, and the warning of a build that went not wholly as asked (edges dropped, a reference found by place).
///
/// The tree row, the properties, the faults window and the session all read a node through [`node_notice`], so a
/// node is red or yellow in one place exactly when it is in every other.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NodeHealth {
    /// Why the node is not built, when it is not.
    pub error: Option<Notice>,
    /// What went not wholly as asked, when the node is built.
    pub warning: Option<Notice>,
}

/// The one notice a node shows: the heavier of its two, the error when both weigh the same, nothing for a node with
/// neither. The tone is the notice's own: a slot never recolours what it holds.
#[must_use]
pub fn node_notice(state: &NodeHealth) -> Option<Notice> {
    match (&state.error, &state.warning) {
        (Some(error), Some(warning)) => {
            if warning.tone > error.tone {
                Some(warning.clone())
            } else {
                Some(error.clone())
            }
        }
        (Some(only), None) | (None, Some(only)) => Some(only.clone()),
        (None, None) => None,
    }
}
