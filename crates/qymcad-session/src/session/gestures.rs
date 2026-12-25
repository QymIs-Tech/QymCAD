//! THE GESTURES OF THE SESSION: drags, values tried while typed and joints being edited, one step of the history each.
//! The one job owned here: a frame written into the revision shown, or held - what a drag or a turn carries by itself
//! is drawn moved and written once, when the gesture is let go.

use std::sync::Arc;

use qymcad_diag::JournalEvent;
use qymcad_doc::{Committed, HeldFrame, Refusal};
use qymcad_notice::{Notice, Source};
use qymcad_ops::{
    ApplyCtx, AssemblyOp, CarriedSketch, DragHold, FrameCtx, OpRequest, Operation as _, SketchOp, SolveOf, TrimHold,
    TrimPath, after_frames, run,
};
use qymcad_rebuild::FrameOf;

use super::{Session, done_notice, operation_name};
use crate::facts::Facts;
use crate::host::{Frames, GestureOf, OpenGesture, Transformed};
use crate::probe::{Asking, Probe};
use crate::{GestureStep, OpOutcome};

/// Whether a frame may be held where what it changes goes by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FrameWrite {
    /// Held where it can be: a frame of a gesture going on.
    HeldIfByItself,
    /// Written: the last frame of a gesture let go.
    Written,
}

/// A trim led on, and what its gesture holds of the trail.
struct Trail<'g> {
    hold: &'g mut TrimHold,
    trim: &'g TrimPath,
}

/// The trail `request` leads on from the frame before, where the gesture `open` holds one.
fn led_on<'g>(open: Option<&'g mut OpenGesture>, request: &'g OpRequest, write: FrameWrite) -> Option<Trail<'g>> {
    let OpRequest::Sketch(SketchOp::PowerTrim(trim)) = request else { return None };
    let hold = open?.trimmed.as_mut().filter(|hold| write == FrameWrite::HeldIfByItself && hold.leads_on(trim))?;
    Some(Trail { hold, trim })
}

/// What a gesture holds after `request` was run whole: a trail is held from its end on, any other request holds none.
fn held_from(request: &OpRequest, write: FrameWrite) -> Option<TrimHold> {
    let OpRequest::Sketch(SketchOp::PowerTrim(trim)) = request else { return None };
    (write == FrameWrite::HeldIfByItself).then(|| TrimHold::after(trim.clone()))
}

impl Session {
    /// A step of a gesture: the one door of drags, values tried while typed and joints being edited.
    pub fn gesture(&mut self, step: GestureStep) -> OpOutcome {
        match step {
            GestureStep::Begin(request) => {
                if self.opening() {
                    return OpOutcome::Busy;
                }
                self.drop_landing_preview();
                self.finish_following();
                let name = request.name(&self.host.history.head().view());
                self.journal.note(&JournalEvent::Operation { name: operation_name(&name) });
                let id = self.host.history.gesture_begin(name);
                let frames = if request.follows_last_frame(self.host.history.head().view()) {
                    Frames::Following
                } else {
                    Frames::FromStart
                };
                self.host.gesture = Some(OpenGesture {
                    id,
                    effect: request.effect(),
                    made: Vec::new(),
                    of: GestureOf::Tool,
                    frames,
                    hold: None,
                    transformed: None,
                    trimmed: None,
                    solve: request.solve_of(),
                    began: Arc::clone(&self.host.derived),
                    rows: request.rows_during(),
                });
                self.gesture_update(&request, FrameWrite::HeldIfByItself)
            }
            GestureStep::Update(request) => self.gesture_update(&request, FrameWrite::HeldIfByItself),
            GestureStep::Finish => {
                if let Err(refusal) = self.land_held() {
                    return OpOutcome::Refused(refusal);
                }
                let Some(open) = self.host.gesture.take() else { return OpOutcome::Unchanged };
                match self.finished(&open) {
                    Committed::Step { name, state: _ } => {
                        self.changed(open.effect);
                        self.solved_in_frame(open.solve, FrameOf::Finished);
                        self.board.say(done_notice(&name), Source::Document);
                        OpOutcome::Done { name, made: open.made }
                    }
                    Committed::Unchanged => {
                        self.host.rebuilder.follow(self.host.history.shown());
                        OpOutcome::Unchanged
                    }
                }
            }
            GestureStep::Cancel => {
                if let Some(open) = self.host.gesture.take() {
                    self.host.history.gesture_cancel(open.id);
                    self.host.rebuilder.follow(self.host.history.shown());
                }
                OpOutcome::Unchanged
            }
        }
    }

    /// Commits the gesture `open` as one step: one whose frames followed one another is first made final
    /// ([`qymcad_ops::after_frames`]).
    fn finished(&mut self, open: &OpenGesture) -> Committed {
        let host = &mut self.host;
        match open.frames {
            Frames::FromStart => host.history.gesture_finish(open.id),
            Frames::Following => {
                if let Some(hold) = &open.hold
                    && let Err(refusal) = host.history.gesture_hold(open.id, &mut |edit| hold.landed(edit))
                {
                    self.board.say(Notice::of(&refusal), Source::Document);
                }
                let Some(began) = host.history.gesture().map(|g| g.before.clone()) else {
                    return host.history.gesture_finish(open.id);
                };
                let facts = Facts::new(Arc::clone(&host.derived), host.history.head().clone());
                let settle = self.settle.reading(&facts);
                host.history.gesture_finish_after(open.id, &settle, &mut |edit| {
                    after_frames(edit, &began, &facts, open.hold.as_ref())
                })
            }
        }
    }

    /// Writes what the open gesture holds and has not written for good - a turn or a scale ([`Transformed`]), a trim
    /// led along a trail ([`TrimHold`]) - its last request run once from where the gesture began; nothing where it
    /// holds none. Refused, the gesture is cancelled: what its frames showed was never the answer of its request.
    fn land_held(&mut self) -> Result<(), Refusal> {
        let Some(open) = self.host.gesture.as_mut() else { return Ok(()) };
        let trimmed = open.trimmed.take().map(|hold| OpRequest::Sketch(SketchOp::PowerTrim(hold.last().clone())));
        let Some(request) = open.transformed.take().map(|held| held.request).or(trimmed) else { return Ok(()) };
        match self.gesture_update(&request, FrameWrite::Written) {
            OpOutcome::Refused(refusal) => {
                let _dropped = self.gesture(GestureStep::Cancel);
                Err(refusal)
            }
            OpOutcome::Done { .. } | OpOutcome::Unchanged | OpOutcome::Busy | OpOutcome::Pending => Ok(()),
        }
    }

    /// Finishes a gesture whose frames followed one another, or are held and not written, before anything else moves
    /// the history: the history would commit its last frame as it stands.
    pub(super) fn finish_following(&mut self) {
        let held = self
            .host
            .gesture
            .as_ref()
            .is_some_and(|g| g.frames == Frames::Following || g.transformed.is_some() || g.trimmed.is_some());
        if let Err(refusal) = self.land_held() {
            self.board.say(Notice::of(&refusal), Source::Document);
        }
        if held
            && let Some(open) = self.host.gesture.take()
            && let Committed::Step { name, state: _ } = self.finished(&open)
        {
            self.changed(open.effect);
            self.board.say(done_notice(&name), Source::Document);
        }
    }

    /// The whole request of the open gesture applied again to where the gesture began; a turn or a scale of what goes
    /// by itself is held instead ([`CarriedSketch::transformed`]), as `write` lets it.
    fn gesture_update(&mut self, request: &OpRequest, write: FrameWrite) -> OpOutcome {
        let host = &mut self.host;
        let Some(open) = host.gesture.as_ref() else {
            return OpOutcome::Refused(Refusal::gone_whole());
        };
        let id = open.id;
        let at = host.stamp();
        let facts = Facts::new(Arc::clone(&host.derived), host.history.head().clone());
        let probe = Probe {
            desk: &host.trials,
            at,
            now: self.clock,
            asking: Asking::Only,
            threads: &self.threads,
            settle: &self.settle,
        };
        let ctx = ApplyCtx { context: &host.context, facts: &facts, probe: &probe };
        // A TURN OR A SCALE OF CURVES NOTHING TIES TO THE REST WRITES NO FRAME: the document stays where the gesture
        // began and the view draws them as they would land; held only while no frame of the gesture has been written.
        if write == FrameWrite::HeldIfByItself && open.frames == Frames::FromStart {
            let standing = host.history.gesture().filter(|g| g.pending.key == g.before.key).map(|g| g.before.clone());
            let taken =
                standing.map_or(Ok(None), |began| CarriedSketch::transformed(request, &ctx.check_on(began.view())));
            let held = match taken {
                Ok(carried) => carried.map(|carried| Transformed { request: request.clone(), carried }),
                Err(refusal) => return OpOutcome::Refused(refusal),
            };
            let holds = held.is_some();
            if let Some(open) = host.gesture.as_mut() {
                open.transformed = held;
            }
            if holds {
                return OpOutcome::Pending;
            }
        }
        let Some(open) = host.gesture.as_ref() else {
            return OpOutcome::Refused(Refusal::gone_whole());
        };
        let follows = open.frames == Frames::Following
            && host.history.gesture().is_some_and(|g| request.follows_last_frame(g.pending.view()));
        let updated = if follows
            && let OpRequest::Sketch(SketchOp::DragPoints(drag)) = request
            && let Some(open) = host.gesture.as_mut()
        {
            // A DRAG OF SKETCH POINTS IS HELD BY ITS GESTURE, its frames following the frame before: its
            // frames keep the split of their solves and their values, and no frame is settled whole or keyed
            // (`qymcad_ops::DragHold`); they write what the request run on the frame before and settled whole wrote
            // (`tests/doors/held.rs`), but for a first point that lags behind the pointer (`qymcad_ops::DragHold`).
            // Reported behaviour: a frame of a drag of a sketch of 95 curves took 0.6 ms.
            let hold = open.hold.get_or_insert_with(|| DragHold::begin(drag));
            let frame = FrameCtx { apply: &ctx, settle: &self.settle };
            host.history.gesture_hold(id, &mut |edit| hold.frame(edit, drag, frame))
        } else if follows
            && let OpRequest::Assembly(AssemblyOp::Place(_)) = request
            && let Some(last) = host.history.gesture()
        {
            // A PLACEMENT DRAGGED IS HELD AS WELL: it writes where one component stands and no value, so its frame
            // keeps the values of the frame before, and is not settled whole, keyed over every component or worked
            // out again; the finish keys what the frames left, once (`Frames::Following`: a placement writes nothing
            // a settle lays), and the solve of the assembly in this frame moves the parts it carries.
            let values = Arc::clone(&last.pending.evaluation);
            host.history.gesture_hold(id, &mut |edit| {
                run(request, edit, &ctx).map(|applied| HeldFrame { applied, values: Arc::clone(&values) })
            })
        } else if let Some(Trail { hold, trim }) = led_on(host.gesture.as_mut(), request, write) {
            // A TRIM LED ON IS HELD BY ITS GESTURE: the frame cuts along the new end of its trail on the frame before,
            // and the finish runs the whole trail once from where the gesture began (`land_held`).
            let frame = FrameCtx { apply: &ctx, settle: &self.settle };
            host.history.gesture_hold(id, &mut |edit| hold.frame(edit, trim, frame))
        } else {
            let settle = self.settle.reading(&facts);
            let whole = host.history.gesture_update(id, &settle, &mut |edit| run(request, edit, &ctx));
            if let Some(open) = host.gesture.as_mut().filter(|_| whole.is_ok()) {
                open.trimmed = held_from(request, write);
            }
            whole
        };
        match updated {
            Ok(updated) => {
                let solve = host.gesture.as_ref().map_or(SolveOf::Run, |open| open.solve);
                if let Some(open) = host.gesture.as_mut() {
                    open.made = updated.applied.made;
                }
                host.rebuilder.follow(host.history.shown());
                self.solved_in_frame(solve, FrameOf::Going);
                OpOutcome::Pending
            }
            Err(refusal) => OpOutcome::Refused(refusal),
        }
    }

    /// The assembly of the revision shown solved in this frame and shown at once, for a gesture that changes only what
    /// the solve reads ([`SolveOf::Frame`]): a run of the rebuild per frame lands after the next frame has laid a newer
    /// revision, so a dragged mechanism stood still until the button was let go
    /// (`qymcad_rebuild::Rebuilder::moved`).
    fn solved_in_frame(&mut self, solve: SolveOf, frame: FrameOf) {
        if solve == SolveOf::Frame {
            let shown = self.host.history.shown().clone();
            self.host.derived = self.host.rebuilder.moved(&shown, qymcad_rebuild::Moved::Solve(frame));
            crate::levels::seat_level(&mut self.host);
        }
    }
}
