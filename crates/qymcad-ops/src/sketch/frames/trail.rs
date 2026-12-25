//! THE FRAMES OF A TRIM LED ALONG A TRAIL, HELD BY THEIR GESTURE. A frame gives the whole trail led so far; the hold
//! knows how much of it the frames before have cut, so a frame cuts along what is new and leaves the rest as it
//! stands: a frame that meets no curve writes nothing, and a drag costs its cuts once instead of once a frame. What
//! the frames show is provisional - the finish of the gesture runs the last request ([`TrimHold::last`]) once from
//! where the gesture began, so the drag ends as the trim of its whole trail ends; a trail refused whole, though its
//! frames were taken, leaves the drawing as the gesture found it.

use qymcad_doc::{Edit, HeldFrame, Refusal};

use super::super::contours::ContourPass;
use super::super::cut;
use super::super::solve::{Pace, SettleLayouts, Settling, settle_sketch};
use super::{Applied, FrameCtx, changed};
use crate::TrimPath;

/// What the gesture of a trim led along a trail holds from frame to frame.
#[derive(Clone, Debug)]
pub struct TrimHold {
    /// The trail the frames have cut along; its last frame's.
    cut: TrimPath,
    /// The splits of the problems the settle of the sketch solves.
    settle: SettleLayouts,
}

impl TrimHold {
    /// The hold of a gesture whose frame before cut along the whole of `cut`.
    #[must_use]
    pub fn after(cut: TrimPath) -> TrimHold {
        TrimHold { cut, settle: SettleLayouts::default() }
    }

    /// The request of the last frame: what the finish of the gesture runs from where the gesture began.
    #[must_use]
    pub fn last(&self) -> &TrimPath {
        &self.cut
    }

    /// Whether `op` leads the trail of the frame before on: the same sketch, the trail longer or the same.
    #[must_use]
    pub fn leads_on(&self, op: &TrimPath) -> bool {
        op.sketch == self.cut.sketch && !self.cut.path.is_empty() && op.path.starts_with(&self.cut.path)
    }

    /// ONE FRAME of the trim `op`, which leads the trail of the frame before on ([`TrimHold::leads_on`]), written into
    /// `edit`, an edit of the revision of the frame before.
    ///
    /// # Errors
    ///
    /// The refusal of a cut or of the settle of the sketch: the frame is refused, the frame before stays shown.
    pub fn frame(
        &mut self,
        edit: &mut Edit<'_>,
        op: &TrimPath,
        ctx: FrameCtx<'_>,
    ) -> Result<HeldFrame<Applied>, Refusal> {
        let led = self.cut.path.len().saturating_sub(1);
        let step = TrimPath { sketch: op.sketch, path: op.path.get(led..).unwrap_or_default().to_vec() };
        let applied = cut::power_trim(edit, &step, ctx.apply.probe)?;
        let values = super::super::work::numbers(edit);
        if changed(edit, op.sketch) {
            let settling = Settling {
                evaluation: &values,
                threads: ctx.settle.budget(),
                facts: ctx.apply.facts,
                pace: Pace::Whole,
                contours: ContourPass::Frame,
            };
            settle_sketch(edit, op.sketch, settling, &mut self.settle, None)?;
        }
        self.cut = op.clone();
        Ok(HeldFrame { applied, values })
    }
}
