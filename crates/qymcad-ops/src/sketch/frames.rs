//! THE FRAMES OF A DRAG OF SKETCH POINTS, HELD BY THEIR GESTURE. A drag is one edit: its frames work on what the
//! gesture holds from frame to frame ([`DragHold`]) - the split of the problems the frame solves
//! ([`qymcad_solver::sketch::KeptLayout`]) and the values of the document - and the history shows what each frame
//! wrote without a settle of the whole document, an evaluation or a key ([`qymcad_doc::History::gesture_hold`]). The
//! finish of the gesture makes one step of it as every drag does ([`super::after_frames`] and the settle of a run).
//!
//! A frame writes what the frame of a gesture that follows the frame before wrote through the door of every run
//! ([`crate::run`] and [`crate::OpsSettle::following`]): the check of the request, the drag with the points held, and
//! the settle of the sketch dragged - its solve, its driven copies, the contours round the curves that moved; but where
//! the first point lags behind the pointer, held by its constraints, the others go by the step of the pointer, which
//! only the gesture knows ([`super::items::DragDoors::led`]). What it
//! leaves out is what a drag cannot change. The values: a drag moves points and radii, which no value reads, so they
//! are the values of the frame before. The counts a value drives ([`super::counts`]): the sides of a polygon are laid
//! again when their number differs from its count, the copies of a pattern when its record or the maps its values give
//! differ from the revision before - all of it records and values, none of which a drag writes. The other sketches: the
//! drag writes only the sketch dragged, and with the values unchanged no other sketch is touched. Reported behaviour: a
//! frame of a drag of a sketch of 95 curves took 0.6 ms against 0.1 ms in the released program, which held a drag the
//! same way.
//!
//! A drag of curves nothing ties to the rest ([`super::shifted`]) writes no frame at all: the hold keeps how far they
//! went, the view draws them moved, and the finish of the gesture writes it ([`DragHold::landed`]).

mod trail;

pub use trail::TrimHold;

use std::collections::BTreeMap;
use std::sync::Arc;

use qymcad_curve2::Curve;
use qymcad_doc::{Edit, EntityRec, HeldFrame, Id, Refusal, SketchRec};
use qymcad_solver::sketch::KeptLayout;

use super::contours::{ContourPass, Found};
use super::shifted::{CarriedSketch, Carry};
use super::solve::{Pace, SettleLayouts, Settling, settle_sketch};
use super::translate::KeptProblem;
use crate::{Applied, ApplyCtx, DragPoints, OpsSettle, SketchOp, SolveAnswer};

/// What the gesture of a drag of sketch points holds from frame to frame.
#[derive(Clone, Debug)]
pub struct DragHold {
    /// The sketch dragged.
    sketch: Id<SketchRec>,
    /// The split of the problem the drag solves with the points held.
    drag: KeptLayout,
    /// The splits of the problems the settle of the sketch solves.
    settle: SettleLayouts,
    /// The problem the drag of the frame before put to the solver, patched to the next.
    problem: KeptProblem,
    /// The radius of every circle and arc of the sketch as the gesture began: what a frame holds a round to; `None`
    /// before the first frame reads them.
    radii: Option<BTreeMap<Id<EntityRec>, f64>>,
    /// The last frame written, for where it led the first point to ([`super::items::DragDoors::led`]).
    led: Option<DragPoints>,
    /// Whether what the drag grips goes by itself, and how far it has.
    carry: Carrying,
}

/// Whether a drag carries what it grips by itself.
#[derive(Clone, Debug)]
enum Carrying {
    /// No frame has asked yet.
    Unasked,
    /// It does not, or no more: its frames are written.
    No,
    /// It does: its frames write nothing, and how far they went is written at the end ([`Carry::write`]).
    Whole(Carry),
}

/// What a frame reads besides the hold: the context of the run and the settle of every run, for its thread budget.
#[derive(Clone, Copy)]
pub struct FrameCtx<'a> {
    /// The context of the run: the facts of the latest derived data and the probe of the check.
    pub apply: &'a ApplyCtx<'a>,
    /// The settle of every run of the edit door.
    pub settle: &'a OpsSettle,
}

impl DragHold {
    /// The hold of a drag of the points of `op`'s sketch.
    #[must_use]
    pub fn begin(op: &DragPoints) -> DragHold {
        DragHold {
            sketch: op.sketch,
            drag: KeptLayout::default(),
            settle: SettleLayouts::default(),
            problem: KeptProblem::default(),
            radii: None,
            led: None,
            carry: Carrying::Unasked,
        }
    }

    /// ONE FRAME of the drag `op`, written into `edit`, an edit of the revision of the frame before: what it wrote and
    /// the values of the document it leaves.
    ///
    /// # Errors
    ///
    /// The refusal of the check of the request, of the drag or of the settle of the sketch: the frame is refused, the
    /// frame before stays shown.
    pub fn frame(
        &mut self,
        edit: &mut Edit<'_>,
        op: &DragPoints,
        ctx: FrameCtx<'_>,
    ) -> Result<HeldFrame<Applied>, Refusal> {
        if op.sketch != self.sketch {
            // what the drag carried of the sketch it leaves is written first, and let go only once the frame stands
            self.land(edit)?;
            let mut next = DragHold::begin(op);
            let framed = next.framed(edit, op, ctx)?;
            *self = next;
            return Ok(framed);
        }
        let before = self.carry.clone();
        let framed = self.framed(edit, op, ctx);
        if framed.is_err() {
            self.carry = before;
        }
        framed
    }

    /// The frame `op` of the sketch the hold is of ([`DragHold::frame`]); refused, it leaves `carry` led on.
    fn framed(
        &mut self,
        edit: &mut Edit<'_>,
        op: &DragPoints,
        ctx: FrameCtx<'_>,
    ) -> Result<HeldFrame<Applied>, Refusal> {
        let request = SketchOp::DragPoints(op.clone());
        if let Some(refusal) = super::check::refusal(&request, &ctx.apply.check_on(edit.view().as_view())) {
            return Err(refusal);
        }
        let values = Arc::clone(&edit.base().evaluation);
        self.carry(edit, op)?;
        if let Carrying::Whole(_) = self.carry {
            return Ok(HeldFrame { applied: Applied::in_place(), values });
        }
        let floor = self.radii.get_or_insert_with(|| {
            edit.base().view().sketch(op.sketch).map(super::items::round_radii).unwrap_or_default()
        });
        let threads = ctx.settle.budget();
        let drag = &mut self.drag;
        let kept = &mut self.problem;
        let doors = super::items::DragDoors {
            solve: &mut |problem, led| {
                SolveAnswer::Solved(drag.solve(problem, &crate::probe::drag_request(threads, led)))
            },
            problem: &mut |sketch, evaluation| kept.problem(sketch, evaluation),
            preparing: &mut self.settle.preparing,
            floor,
            led: self.led.as_ref().filter(|last| last.grip == op.grip).map(|last| last.to),
        };
        let applied = super::items::drag_solving(edit, op, &values, doors)?;
        if changed(edit, op.sketch) {
            let settling = Settling {
                evaluation: &values,
                threads,
                facts: ctx.apply.facts,
                pace: Pace::Whole,
                contours: ContourPass::Frame,
            };
            settle_sketch(edit, op.sketch, settling, &mut self.settle, None)?;
            self.led = Some(op.clone());
        }
        // a reference dimension reads where its points stand: the frame shows what it measures now, as the run does
        // (a reference held 23.324 in the frame and 24.698 after the run)
        let measures = edit.view().sketch(op.sketch).is_some_and(|s| {
            s.constraints.iter().any(|c| c.dimension.as_ref().is_some_and(|d| d.mode == qymcad_doc::DimMode::Driven))
        });
        let values = if measures { super::work::numbers(edit) } else { values };
        Ok(HeldFrame { applied, values })
    }
}

impl DragHold {
    /// What the drag has carried of its sketch, and how far, with nothing written yet; `None` for a drag whose frames
    /// are written.
    #[must_use]
    pub fn carried(&self) -> Option<CarriedSketch> {
        match &self.carry {
            Carrying::Whole(carry) => Some(carry.carried()),
            Carrying::Unasked | Carrying::No => None,
        }
    }

    /// THE LAST FRAME of a gesture let go: how far the drag carried what it grips written into `edit`, an edit of the
    /// revision of the frame before, with the values that revision holds - a shift moves no value.
    ///
    /// # Errors
    ///
    /// The refusal of a sketch gone.
    pub fn landed(&self, edit: &mut Edit<'_>) -> Result<HeldFrame<()>, Refusal> {
        let values = Arc::clone(&edit.base().evaluation);
        self.land(edit)?;
        Ok(HeldFrame { applied: (), values })
    }

    /// Writes how far the drag has carried what it grips, when it does ([`Carry::write`]).
    fn land(&self, edit: &mut Edit<'_>) -> Result<(), Refusal> {
        match &self.carry {
            Carrying::Whole(carry) => carry.write(edit),
            Carrying::Unasked | Carrying::No => Ok(()),
        }
    }

    /// The carry led by the frame `op`: asked of the first frame, led on by those that grip the same points, and
    /// written where one grips others, whose frames are written from there on.
    fn carry(&mut self, edit: &mut Edit<'_>, op: &DragPoints) -> Result<(), Refusal> {
        self.carry = match &self.carry {
            Carrying::Unasked => {
                let whole = edit.view().sketch(op.sketch).and_then(|sketch| Carry::of(sketch, op));
                whole.map_or(Carrying::No, Carrying::Whole)
            }
            Carrying::No => Carrying::No,
            Carrying::Whole(carry) => {
                if let Some(led) = carry.led(op) {
                    Carrying::Whole(led)
                } else {
                    carry.write(edit)?;
                    Carrying::No
                }
            }
        };
        Ok(())
    }

    /// What the whole pass of the contours finds in `sketch` (its contours set aside), where the last frame found it
    /// there: what the finish of the gesture finds the contours from.
    pub(crate) fn found_for(&self, sketch: &SketchRec, relaid: &BTreeMap<Id<EntityRec>, Curve>) -> Option<&[Found]> {
        if sketch.id != self.sketch {
            return None;
        }
        self.settle.found_for(sketch, relaid)
    }
}

/// Whether the sketch `id` of the edit is not what it was in the revision the edit was opened on: what the settle of a
/// run solves ([`super::solve`]'s sketches touched), asked of the one sketch a drag writes.
fn changed(edit: &Edit<'_>, id: Id<SketchRec>) -> bool {
    match (edit.base().view().sketch(id), edit.view().sketch(id)) {
        (Some(was), Some(now)) => was != now,
        (None, Some(now)) => !now.entities.is_empty() || !now.constraints.is_empty(),
        (Some(_) | None, None) => false,
    }
}
