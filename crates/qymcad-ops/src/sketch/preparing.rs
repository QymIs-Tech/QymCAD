//! THE PREPARING OF A SKETCH FOR A SOLVE and what it remembers from step to step: the index of the constraints and the
//! rectangles, each caught up through the logs of the stores. The one job owned here: a sketch made ready the same way
//! for a settle, for a check and for the copy of the rebuild, bit for bit what the preparing with nothing remembered
//! makes of it.

use qymcad_doc::{ConstraintRec, Id, SketchPointRec, SketchRec};

use super::caught::Caught;
use super::index::ConstraintIndex;
use super::rect::{KeptRects, SizeRead};
use super::touch::touchings_follow;

/// What the preparing of one sketch remembers; nothing remembered is the whole path.
#[derive(Clone, Debug, Default)]
pub(super) struct KeptPreparing {
    index: Option<Caught<ConstraintRec, ConstraintIndex>>,
    rects: KeptRects,
}

impl KeptPreparing {
    /// `sketch` PREPARED FOR A SOLVE: the centres of its rectangles in their middles, its touchings followed.
    pub(super) fn prepare(&mut self, sketch: &mut SketchRec) {
        let named = ConstraintIndex::caught_up(&mut self.index, sketch).named();
        self.rects.centres_to_middle(sketch, named);
        touchings_follow(sketch, &mut self.index);
    }

    /// The points a solve of the sketch of `size` holds for a size ([`KeptRects::held_for_size`]).
    pub(super) fn held_for_size(&mut self, size: SizeRead<'_>) -> Vec<Id<SketchPointRec>> {
        let named = ConstraintIndex::caught_up(&mut self.index, size.now).named();
        self.rects.held_for_size(size, named)
    }

    /// The index of the constraints remembered, for a reader that catches it up itself.
    pub(super) fn index(&mut self) -> &mut Option<Caught<ConstraintRec, ConstraintIndex>> {
        &mut self.index
    }
}
