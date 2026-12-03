//! What the solves of each sketch keep from run to run, shared by the clones of the settle that holds them.

use qymcad_doc::{Id, SketchRec};

use super::SettleLayouts;

/// WHAT THE SOLVES OF EACH SKETCH KEEP FROM RUN TO RUN: the splits of its problems ([`SettleLayouts`]), so a part a
/// step does not touch is answered from what it solved to before, bit for bit (`qymcad-solver` `kept_layout.rs`),
/// instead of solved again: a constraint laid among 4 096 rectangles solves the part it ties, not the 4 096. Shared by
/// the clones of the settle that holds it (the session's one); a gesture's frames keep their own ([`crate::DragHold`]).
/// At most [`SETTLES_KEPT`] sketches are kept, the one solved longest ago let go, so a sketch deleted or of another
/// document keeps no stores alive past them.
#[derive(Clone, Default)]
pub(crate) struct KeptSettles {
    by_sketch: std::sync::Arc<std::sync::Mutex<std::collections::VecDeque<KeptSettle>>>,
    remembering: Remembering,
    /// The sketches the settles left standing solved, for the rebuild ([`super::SolvedMarks`]).
    marks: super::SolvedMarks,
}

/// Whether the solves keep anything from run to run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Remembering {
    /// The splits of the last sketches, their problems and their regions.
    #[default]
    Kept,
    /// Nothing: every sketch solved and its contours found from nothing, the whole path the kept one answers as.
    Nothing,
}

/// What the solves of one sketch keep.
struct KeptSettle {
    sketch: Id<SketchRec>,
    layouts: SettleLayouts,
}

/// How many sketches [`KeptSettles`] keeps the solves of: the sketch a person works in and those beside it a change
/// reaches, as the readings of the checks keep theirs.
const SETTLES_KEPT: usize = 8;

impl std::fmt::Debug for KeptSettles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let held = self.by_sketch.lock().map_or(0, |held| held.len());
        write!(f, "KeptSettles({held} sketches)")
    }
}

impl KeptSettles {
    /// Solves that keep nothing from run to run.
    pub(crate) fn nothing() -> KeptSettles {
        KeptSettles { remembering: Remembering::Nothing, ..KeptSettles::default() }
    }

    /// The sketches the settles left standing solved, shared with the rebuild; none marked for solves that keep
    /// nothing, as a whole path answers.
    pub(crate) fn marks(&self) -> Option<&super::SolvedMarks> {
        (self.remembering == Remembering::Kept).then_some(&self.marks)
    }

    /// The marks shared with the rebuild, empty for solves that keep nothing.
    pub(crate) fn shared_marks(&self) -> super::SolvedMarks {
        self.marks.clone()
    }

    /// What the solves of `sketch` kept, taken out while it is solved; nothing kept is a fresh start.
    pub(super) fn take(&self, sketch: Id<SketchRec>) -> SettleLayouts {
        if self.remembering == Remembering::Nothing {
            return SettleLayouts::default();
        }
        let mut held = self.by_sketch.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let at = held.iter().position(|kept| kept.sketch == sketch);
        at.and_then(|at| held.remove(at)).map(|kept| kept.layouts).unwrap_or_default()
    }

    /// What the solves of `sketch` keep now, the latest; the one solved longest ago let go past [`SETTLES_KEPT`].
    pub(super) fn put(&self, sketch: Id<SketchRec>, layouts: SettleLayouts) {
        if self.remembering == Remembering::Nothing {
            return;
        }
        let mut held = self.by_sketch.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        held.push_back(KeptSettle { sketch, layouts });
        while held.len() > SETTLES_KEPT {
            let _oldest = held.pop_front();
        }
    }
}
