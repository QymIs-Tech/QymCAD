//! The seat of the drawings of exact shapes no document holds as bodies: the copy of a part an add-on keeps in a side
//! file of its section, read through the facts ([`qymcad_ops::DerivedFacts::drawn_shape`]). The one job owned here: a
//! drawing asked through a read view is noted as wanted, drawn by a job of the one job runner the next tick starts on a
//! kernel session of its own that holds no body (reading and meshing a shape takes long on a large part, and a frame
//! never waits for it), and answered from what landed, by the digest of the side file.
//!
//! The drawings of the view are kept for the life of the open document, by digest alone: a copy does not change with a
//! rebuild, and a copy taken out and brought back by undo asks the same digest again, drawn once. Those asked within a
//! length are kept as [`fine`] says.

mod fine;

use std::sync::Arc;

use qymcad_doc::SideFile;
use qymcad_jobs::{Job, JobEnd, JobId, JobKind, JobSpec, JobWatch, Stoppable};
use qymcad_kernel_port::{Fineness, RefusalReason, ShapeBytes};
use qymcad_ops::ShapeDrawn;
use qymcad_phrase::{Phrase, key};

use fine::{FineKey, FineSeat};

use crate::mesh_copy::{mesh_drawn, of_mesh};
use crate::output::JobOut;
use crate::seat::{Asked, JobOf, JobSeat, quiet_spec};
use crate::side_kernel::SideKernel;

/// The drawings asked, by the digest of the shape's bytes and how finely it is drawn.
#[derive(Default)]
pub(crate) struct DrawingsSeat {
    /// Those of the view: one of a shape.
    view: JobSeat<u128, Wanted, ShapeDrawn>,
    /// Those within a length.
    fine: FineSeat,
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

/// What the job of a drawing is made of.
pub(crate) struct Wanted {
    bytes: Arc<[u8]>,
    fineness: Fineness,
}

impl DrawingsSeat {
    /// The answer for the shape of the side file `side` drawn as finely as `fineness` asks: what landed, or that it
    /// waits; one never asked is noted as wanted.
    pub(crate) fn answer(&mut self, side: &SideFile, fineness: Fineness) -> ShapeDrawn {
        let wanted = || Wanted { bytes: Arc::clone(side.bytes()), fineness };
        // the triangles of a bare mesh are all there is of it: asked within a length it is the drawing of the view
        let fineness = if of_mesh(side.bytes()) { Fineness::View } else { fineness };
        match fineness {
            Fineness::View => match self.view.answer(side.digest(), wanted) {
                Asked::Landed(answer) => answer,
                Asked::Waiting => ShapeDrawn::Waiting,
            },
            Fineness::Within(within) => self.fine.answer(FineKey::of(side.digest(), within), wanted),
        }
    }

    /// The drawings wanted and not started, each taken as running, drawn by a session of `kernel` of its own: what the
    /// tick starts. `start` hands back the id of the job it started by its spec.
    pub(crate) fn start_wanted(
        &mut self,
        kernel: &SideKernel,
        start: &mut dyn FnMut(JobSpec, Box<dyn Job<JobOut>>) -> JobId,
    ) {
        let mut job = |wanted: &Wanted| draw_job(wanted, kernel.clone());
        self.view.start_wanted(&mut job, &mut |job| start(draw_spec(), job));
        self.fine.seat.start_wanted(&mut job, &mut |job| start(draw_spec(), job));
    }

    /// Whether a drawing waits to be started.
    pub(crate) fn wants_any(&self) -> bool {
        self.view.wants_any() || self.fine.seat.wants_any()
    }

    /// The jobs of the drawings nobody asks for any more ([`FineSeat::take_unasked`]): what the tick stops.
    pub(crate) fn take_unasked(&mut self) -> Vec<JobId> {
        self.fine.take_unasked()
    }

    /// A drawing landed as the job `id`; [`JobOf::Other`] when no drawing of the seat runs as that job.
    pub(crate) fn landed(&mut self, id: JobId, landed: ShapeLanded) -> JobOf {
        // the drawing ran on a thread of the jobs: its work is counted where the session asked for it
        qymcad_math::work::handed_over(landed.work);
        self.settle(id, landed.answer)
    }

    /// The job `id` ended without an answer; [`JobOf::Other`] when no drawing of the seat runs as that job.
    pub(crate) fn ended(&mut self, id: JobId) -> JobOf {
        self.settle(id, ShapeDrawn::Unfinished)
    }

    /// The drawing of the view of `side` let go where its job ended with nothing: asked again, it is drawn anew.
    pub(crate) fn forget_unfinished(&mut self, side: &SideFile) {
        self.view.forget_lost(&side.digest(), |answer| matches!(answer, ShapeDrawn::Unfinished));
    }

    /// The drawing running as `id` answered.
    fn settle(&mut self, id: JobId, answer: ShapeDrawn) -> JobOf {
        match self.view.settle(id, answer.clone()) {
            JobOf::Seat => JobOf::Seat,
            JobOf::Other => self.fine.seat.settle(id, answer),
        }
    }
}

/// The spec of a drawing: quiet, and stopped on the way: one within a length once nobody asks for it, one of the view -
/// kept for the document - by the end of the program alone, which would else wait for a large mesh to be split.
fn draw_spec() -> JobSpec {
    quiet_spec(JobKind::Question, Phrase::new(key!("session-draw-copy-running")), Stoppable::Yes)
}

/// The job drawing `wanted` - a bare mesh with the surfaces found in it ([`mesh_drawn`]), an exact shape
/// ([`qymcad_kernel_port::KernelSession::drawn`]) on a kernel session of its own that holds no body, so the drawing
/// holds no lock of the document; counted as [`qymcad_math::work::WorkKind::ShapeDrawn`] on the thread that draws it,
/// handed back with the drawing. One stopped on the way hands back nothing.
fn draw_job(wanted: &Wanted, kernel: SideKernel) -> Box<dyn Job<JobOut>> {
    let Wanted { bytes, fineness } = wanted;
    let bytes = Arc::clone(bytes);
    let fineness = *fineness;
    Box::new(move |watch: &JobWatch<'_>| {
        if watch.stop.asked() {
            return JobEnd::Stopped;
        }
        let qymcad_math::work::Counted { answer, work } = qymcad_math::work::counted(|| {
            qymcad_math::work::did(qymcad_math::work::WorkKind::ShapeDrawn, 1);
            let drawn = if of_mesh(&bytes) {
                mesh_drawn(&bytes, &kernel.settings.threads, watch.stop)
            } else {
                let shape = ShapeBytes::new(bytes.to_vec());
                kernel.session().drawn(&shape, fineness, watch.stop).map_err(|refused| refused.reason)
            };
            match drawn {
                Ok(drawn) => ShapeDrawn::Drawn(Arc::new(drawn)),
                Err(reason) => ShapeDrawn::Refused(reason),
            }
        });
        if matches!(answer, ShapeDrawn::Refused(RefusalReason::Stopped)) {
            return JobEnd::Stopped;
        }
        JobEnd::Finished(JobOut::Drawn(ShapeLanded { answer, work }))
    })
}
