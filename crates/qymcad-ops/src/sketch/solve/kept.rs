//! What the solves of each sketch keep from run to run, shared by the clones of the settle that holds them.

use qymcad_doc::{Id, SketchRec};
use qymcad_math::Latest;

use super::SettleLayouts;

/// WHAT THE SOLVES OF EACH SKETCH KEEP FROM RUN TO RUN: the splits of its problems ([`SettleLayouts`]), so a part a
/// step does not touch is answered from what it solved to before, bit for bit (`qymcad-solver` `kept_layout.rs`),
/// instead of solved again: a constraint laid among 4 096 rectangles solves the part it ties, not the 4 096. Shared by
/// the clones of the settle that holds it (the session's one); a gesture's frames keep their own ([`crate::DragHold`]).
#[derive(Clone, Debug, Default)]
pub(crate) struct KeptSettles {
    layouts: LayoutsBySketch,
    /// The sketches the settles left standing solved, for the rebuild ([`super::SolvedMarks`]).
    marks: super::SolvedMarks,
}

/// WHAT THE SOLVES KEEP, BY SKETCH, shared by the clones: at most [`SETTLES_KEPT`] sketches, the one solved longest ago
/// let go, so a sketch deleted or of another document keeps no stores alive past them.
#[derive(Clone, Default)]
pub(super) struct LayoutsBySketch {
    held: std::sync::Arc<std::sync::Mutex<Latest<KeptSettle, SETTLES_KEPT>>>,
    remembering: Remembering,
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

/// How many sketches [`LayoutsBySketch`] keeps the solves of: the sketch a person works in and those beside it a change
/// reaches, as the readings of the checks keep theirs.
const SETTLES_KEPT: usize = 8;

impl std::fmt::Debug for LayoutsBySketch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let held = self.held.lock().map_or(0, |held| held.count());
        write!(f, "LayoutsBySketch({held} sketches)")
    }
}

impl KeptSettles {
    /// Solves that keep nothing from run to run, nor does the rebuild that reads their marks.
    pub(crate) fn nothing() -> KeptSettles {
        let layouts = LayoutsBySketch { remembering: Remembering::Nothing, ..LayoutsBySketch::default() };
        KeptSettles { marks: super::SolvedMarks::over(layouts.clone()), layouts }
    }

    /// The sketches the settles left standing solved, shared with the rebuild; none marked for solves that keep
    /// nothing, as a whole path answers.
    pub(crate) fn marks(&self) -> Option<&super::SolvedMarks> {
        (self.layouts.remembering == Remembering::Kept).then_some(&self.marks)
    }

    /// The marks shared with the rebuild, empty for solves that keep nothing.
    pub(crate) fn shared_marks(&self) -> super::SolvedMarks {
        self.marks.clone()
    }

    /// `run` with what the settles of `sketch` keep ([`LayoutsBySketch::holding`]).
    pub(in crate::sketch) fn holding<R>(&self, sketch: Id<SketchRec>, run: impl FnOnce(&mut SettleLayouts) -> R) -> R {
        self.layouts.holding(sketch, run)
    }
}

impl LayoutsBySketch {
    /// `run` with what the solves of `sketch` keep, taken out for as long and put back: no lock is held while it runs,
    /// so a trial on another thread that asks for the same sketch meanwhile starts from nothing and answers the same.
    pub(super) fn holding<R>(&self, sketch: Id<SketchRec>, run: impl FnOnce(&mut SettleLayouts) -> R) -> R {
        let mut layouts = self.take(sketch);
        let answer = run(&mut layouts);
        self.put(sketch, layouts);
        answer
    }

    /// What the solves of `sketch` kept, taken out while it is solved; nothing kept is a fresh start.
    fn take(&self, sketch: Id<SketchRec>) -> SettleLayouts {
        if self.remembering == Remembering::Nothing {
            return SettleLayouts::default();
        }
        let mut held = self.held.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        held.take(|kept| kept.sketch == sketch).map(|kept| kept.layouts).unwrap_or_default()
    }

    /// What the solves of `sketch` keep now, the latest, in place of what another thread put back meanwhile; the one
    /// solved longest ago let go past [`SETTLES_KEPT`].
    fn put(&self, sketch: Id<SketchRec>, layouts: SettleLayouts) {
        if self.remembering == Remembering::Nothing {
            return;
        }
        let mut held = self.held.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let _before = held.take(|kept| kept.sketch == sketch);
        held.keep(KeptSettle { sketch, layouts });
    }
}
