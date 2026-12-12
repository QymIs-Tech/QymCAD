//! The seat of the drawings of exact shapes no document holds as bodies: the copy of a part an add-on keeps in a side
//! file of its section ([`SessionView::drawn_shape`](crate::SessionView::drawn_shape)). The one job owned here: a
//! drawing asked through a read view is noted as wanted, drawn by a job of the one job runner the next tick starts on a
//! kernel session of its own that holds no body (reading and meshing a shape takes long on a large part, and a frame
//! never waits for it), and answered from what landed, by the digest of the side file.
//!
//! The drawings are kept for the life of the open document, by digest alone: a copy does not change with a rebuild,
//! and a copy taken out and brought back by undo asks the same digest again, drawn once.

use std::collections::BTreeMap;
use std::sync::Arc;

use qymcad_jobs::{Job, JobEnd, JobId, JobKind, JobSpec, JobWatch, Presence, Stoppable};
use qymcad_kernel_port::{Drawn, RefusalReason, ShapeBytes};
use qymcad_phrase::{Phrase, key};

use crate::output::JobOut;
use crate::side_kernel::SideKernel;

/// What the seat answers of one shape.
#[derive(Clone, Debug, PartialEq)]
pub enum ShapeDrawn {
    /// Drawn: shared by every frame that shows it.
    Drawn(Arc<Drawn>),
    /// Asked; drawn by a job of the next tick, or running now.
    Waiting,
    /// The kernel did not draw it, for this reason.
    Refused(RefusalReason),
    /// Its job ended without an answer: the shape is not drawn in this run.
    Unfinished,
}

/// Where a drawing stands.
enum DrawState {
    /// Asked, waiting for the next tick to start it: the bytes of the shape.
    Wanted(Arc<[u8]>),
    /// Running as this job.
    Running(JobId),
    /// Landed.
    Answered(ShapeDrawn),
}

/// The drawings asked, by the digest of the shape's bytes.
#[derive(Default)]
pub(crate) struct DrawingsSeat {
    asked: BTreeMap<u128, DrawState>,
}

/// Whose a job that ended is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum JobOf {
    /// A drawing of the seat: it is settled.
    Seat,
    /// No drawing of the seat runs as it.
    Other,
}

/// A drawing landed: the shape drawn, or the kernel's refusal; the job it ran as tells which shape it answers. It
/// carries the work its job did on its own thread, counted on the thread it lands on.
#[derive(Debug)]
pub(crate) struct ShapeLanded {
    answer: ShapeDrawn,
    work: qymcad_math::work::WorkDone,
}

impl ShapeLanded {
    /// The kernel's refusal to draw the shape, said to the person once as it lands: a copy missing from the view is
    /// told, not left to be guessed.
    pub(crate) fn refused(&self) -> Option<&RefusalReason> {
        match &self.answer {
            ShapeDrawn::Refused(reason) => Some(reason),
            ShapeDrawn::Drawn(_) | ShapeDrawn::Waiting | ShapeDrawn::Unfinished => None,
        }
    }
}

impl DrawingsSeat {
    /// The answer for the shape of `bytes` under `digest`: what landed, or that it waits; a shape never asked is noted
    /// as wanted.
    pub(crate) fn answer(&mut self, digest: u128, bytes: &Arc<[u8]>) -> ShapeDrawn {
        match self.asked.get(&digest) {
            Some(DrawState::Answered(answer)) => answer.clone(),
            Some(DrawState::Wanted(_) | DrawState::Running(_)) => ShapeDrawn::Waiting,
            None => {
                self.asked.insert(digest, DrawState::Wanted(Arc::clone(bytes)));
                ShapeDrawn::Waiting
            }
        }
    }

    /// The drawings wanted and not started, each taken as running, drawn by a session of `kernel` of its own: what the
    /// tick starts. `start` hands back the id of the job it started.
    pub(crate) fn start_wanted(&mut self, kernel: &SideKernel, start: &mut dyn FnMut(Box<dyn Job<JobOut>>) -> JobId) {
        for state in self.asked.values_mut() {
            let DrawState::Wanted(bytes) = state else { continue };
            let job = draw_job(Arc::clone(bytes), kernel.clone());
            *state = DrawState::Running(start(job));
        }
    }

    /// Whether a drawing waits to be started.
    pub(crate) fn wants_any(&self) -> bool {
        self.asked.values().any(|state| matches!(state, DrawState::Wanted(_)))
    }

    /// A drawing landed as the job `id`; [`JobOf::Other`] when no drawing of the seat runs as that job.
    pub(crate) fn landed(&mut self, id: JobId, landed: ShapeLanded) -> JobOf {
        // the drawing ran on a thread of the jobs: its work is counted where the session asked for it
        qymcad_math::work::took_over(landed.work);
        self.settle(id, landed.answer)
    }

    /// The job `id` ended without an answer; [`JobOf::Other`] when no drawing of the seat runs as that job.
    pub(crate) fn ended(&mut self, id: JobId) -> JobOf {
        self.settle(id, ShapeDrawn::Unfinished)
    }

    /// The drawing running as `id` answered `answer`.
    fn settle(&mut self, id: JobId, answer: ShapeDrawn) -> JobOf {
        let found =
            self.asked.values_mut().find(|state| matches!(state, DrawState::Running(running) if *running == id));
        match found {
            Some(state) => {
                *state = DrawState::Answered(answer);
                JobOf::Seat
            }
            None => JobOf::Other,
        }
    }
}

/// The spec of a drawing: quiet, run to its end (a drawing is short beside a rebuild and is kept for the document).
pub(crate) fn draw_spec() -> JobSpec {
    JobSpec {
        kind: JobKind::Question,
        presence: Presence::Quiet,
        label: Phrase::new(key!("session-draw-copy-running")),
        stoppable: Stoppable::No,
    }
}

/// The job drawing the shape of `bytes` ([`qymcad_kernel_port::KernelSession::drawn`]) on a kernel session of its own
/// that holds no body, so the drawing holds no lock of the document; counted as
/// [`qymcad_math::work::WorkKind::ShapeDrawn`] on the thread that draws it, handed back with the drawing.
fn draw_job(bytes: Arc<[u8]>, kernel: SideKernel) -> Box<dyn Job<JobOut>> {
    Box::new(move |_watch: &JobWatch<'_>| {
        let qymcad_math::work::Counted { answer, work } = qymcad_math::work::counted(|| {
            qymcad_math::work::did(qymcad_math::work::WorkKind::ShapeDrawn, 1);
            match kernel.session().drawn(&ShapeBytes::new(bytes.to_vec())) {
                Ok(drawn) => ShapeDrawn::Drawn(Arc::new(drawn)),
                Err(refused) => ShapeDrawn::Refused(refused.reason),
            }
        });
        JobEnd::Finished(JobOut::Drawn(ShapeLanded { answer, work }))
    })
}
