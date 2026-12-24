//! The session of one document: the shapes it holds by [`BodyKey`] behind its one lock, the memory of its blends, and
//! the doors of the port. Every build goes through the door (`crate::door`); every question is asked of the held
//! shapes, which the bridge never changes; parallel waves take shapes away in parcels and give them back.
//!
//! OCCT's own parallel algorithms run only while a call holds the whole thread budget ([`ThreadBudget::try_whole`]);
//! otherwise the call runs on its thread alone, so the kernel's threads and the program's never compute at once
//! beyond the budget, and a result is the same on any number of threads.

mod ask;
mod parcels;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use qymcad_kernel_port::{
    Answer, BodyBlob, BodyBlobs, BodyKey, BodyOperation, DiagnosticSink, Drawn, ExactFormat, ExactTree, ExchangeError,
    ExchangeSource, ExportTree, FaceKinds, Fineness, GeomQuality, HeldAgain, InputBody, KernelRefusal, KernelSession,
    KernelSettings, Landed, LengthUnit, NameId, OpKind, Parcel, ParcelPlan, Question, RecogniseAsk, RecognisedKinds,
    RefusalReason, ShapeBytes, Stop, SurfaceKind, TrialOutcome, Work,
};
use qymcad_math::Length;
use qymcad_mesh::Built;
use qymcad_threads::{ThreadBudget, ThreadCount, Whole};

use crate::bridge::{self, Context, Lanes, Laying, Refused, Shape};
use crate::door::{self, Bodies, Run, land};
use crate::exchange;
use crate::memo::SharedMemo;
use crate::naming;

/// What a session holds behind its lock: the shapes, how many times they changed, and the last trial's result.
#[derive(Default)]
pub(crate) struct Held {
    /// The shapes, by body.
    pub(crate) shapes: HashMap<BodyKey, Shape>,
    /// How many times a shape was put, taken or dropped: a trial kept stands only while this does.
    changes: u64,
    /// THE LAST TRIAL'S RESULT, WHOLE: Enter on a preview lands the body the preview built, not a second build of it -
    /// on a plate of 400 holes rounded on its top, 0.08 s against 12.4 s built again.
    tried: Option<KeptTrial>,
}

/// A trial's result kept for the apply of the same operation on the same held shapes.
struct KeptTrial {
    /// The operation tried.
    op: BodyOperation,
    /// [`Held::changes`] when it was tried.
    changes: u64,
    /// What the door gave.
    finished: door::Finished,
}

impl Held {
    /// One change of the held shapes: a kept trial no longer stands.
    fn changed(&mut self) {
        self.changes = self.changes.wrapping_add(1);
        self.tried = None;
    }

    /// The kept trial of `op`, taken, if nothing held changed since it was tried.
    fn take_tried(&mut self, op: &BodyOperation) -> Option<door::Finished> {
        let kept = self.tried.take()?;
        (kept.changes == self.changes && kept.op == *op).then_some(kept.finished)
    }
}

/// What a session is opened with: the settings it works by, the shapes it holds, the factory's memory of blends.
struct Holding {
    settings: KernelSettings,
    held: Held,
    memo: SharedMemo,
    /// How long a build waits for the whole budget.
    patience: Duration,
}

/// The context of one call and the lease that lets OCCT's pool run for it.
pub(crate) struct Call {
    /// The context.
    pub(crate) cx: Context,
    /// The lease of the whole budget, or none; held until the call ends.
    _lease: Whole,
}

impl Call {
    /// The context of one call: OCCT's pool on only when `budget` is more than one thread and the whole of it is free
    /// or lent to the parcels of a wave (`ThreadBudget::map_lending`), the pool sized to that budget; held for the
    /// call. Waits at most `patience` for the whole budget.
    pub(crate) fn within(budget: &ThreadBudget, patience: Duration) -> Call {
        if budget.occt_share() == ThreadCount::ONE {
            return Call { cx: Context::new(Lanes::OneThread), _lease: Whole::Busy };
        }
        match budget.whole_within(patience) {
            Whole::Granted(lease) => {
                // a pool that cannot be sized now computes at the size it has: the call is the same on any number
                let _sized = bridge::fit_pool(qymcad_value::count32(budget.occt_share().get()));
                Call { cx: Context::new(Lanes::Pool), _lease: Whole::Granted(lease) }
            }
            Whole::Busy => Call { cx: Context::new(Lanes::OneThread), _lease: Whole::Busy },
        }
    }
}

/// The one implementation of [`KernelSession`].
pub(crate) struct OcctSession {
    /// How fine the display meshes are.
    quality: GeomQuality,
    /// The program's thread budget.
    budget: ThreadBudget,
    /// Where developer detail goes.
    sink: DiagnosticSink,
    /// What the session was opened with, for its parcels.
    settings: KernelSettings,
    /// The held shapes, behind the one lock.
    held: Arc<Mutex<Held>>,
    /// The outcomes of blends, the factory's: shared with every session it opened and every parcel.
    memo: SharedMemo,
    /// The holdings of the parcels out on a wave, taken back by [`KernelSession::join`].
    out: Vec<Arc<Mutex<Held>>>,
    /// How long a build waits for the whole budget: a frame for the document's own session, nothing for a parcel of a
    /// wave, whose siblings hold permits for as long as the wave runs.
    patience: Duration,
}

/// How long a build waits for the program's permits before it runs on its own thread: one frame of the view at 60 Hz,
/// the time the raster holds them for.
const BUILD_PATIENCE: Duration = Duration::from_millis(17);

/// The holding behind `held`, whatever an earlier call that unwound left in it: the shapes themselves are whole.
fn lock(held: &Mutex<Held>) -> MutexGuard<'_, Held> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

impl OcctSession {
    /// A session holding nothing, working by `settings`, keeping its blends in `memo`.
    pub(crate) fn new(settings: KernelSettings, memo: SharedMemo) -> OcctSession {
        OcctSession::holding(Holding { settings, held: Held::default(), memo, patience: BUILD_PATIENCE })
    }

    /// A session of `holding`: what it works by, what it holds, where it keeps its blends.
    fn holding(holding: Holding) -> OcctSession {
        let Holding { settings, held, memo, patience } = holding;
        OcctSession {
            quality: settings.quality,
            budget: settings.threads.clone(),
            sink: settings.diagnostics.clone(),
            settings,
            held: Arc::new(Mutex::new(held)),
            memo,
            out: Vec::new(),
            patience,
        }
    }

    /// The context of one question: it never waits for the budget, as it may be asked on the window's thread.
    fn call(&self) -> Call {
        Call::within(&self.budget, Duration::ZERO)
    }

    /// The door's run for one call, on `cx` - the context of the call hearing its stop.
    fn run<'a>(&'a self, cx: &'a Context, stop: &'a dyn Stop) -> Run<'a> {
        Run { cx, quality: self.quality, sink: &self.sink, threads: &self.budget, stop }
    }

    /// What an exchange works with, on `cx` - the context of its call.
    fn exchanging<'a>(&'a self, cx: &'a Context) -> exchange::Exchanging<'a> {
        exchange::Exchanging { cx, scratch: &self.settings.scratch, sink: &self.sink }
    }

    /// The refusal of `op`, its detail noted.
    fn refusal(&self, op: OpKind, refused: &Refused) -> KernelRefusal {
        door::refusal(&self.sink, op, refused)
    }

    /// `op` built through the door on a context of its own call hearing `stop`, the copies of bodies it made counted
    /// whether it landed or was refused.
    fn built_heard(
        &self,
        call: &Call,
        shapes: &mut HashMap<BodyKey, Shape>,
        op: &BodyOperation,
        stop: &dyn Stop,
    ) -> Result<door::Finished, KernelRefusal> {
        let hearing = bridge::Hearing { stop, tally: crate::ffi::QymWorkTally::default() };
        let heard = call.cx.hearing(&hearing);
        let built = door::build(self.run(heard.cx(), stop), Bodies { shapes, memo: &self.memo }, op);
        hearing.count_here();
        built
    }

    /// What `ask` is recognised as, found or taken from the memory. No lease of the whole budget is held for its
    /// length, which a rebuild after Enter waits for: the regions are tried for on the threads free at the moment, and
    /// the pool is taken for one trial of the faces at a time.
    fn recognised(&self, ask: &RecogniseAsk, stop: &dyn Stop) -> Result<RecognisedKinds, Refused> {
        let cx = Context::new(Lanes::OneThread);
        let asking = crate::recognise::Asking { cx: &cx, threads: &self.budget, stop };
        crate::recognise::kinds(asking, &self.memo.recognised, ask)
    }

    /// THE MESH OF A RECOGNITION IS RECOGNISED BEFORE ITS BUILD takes the budget and the shapes: under the lease of the
    /// whole of it no thread is free to try the regions on, and the shapes held for so long keep every question of the
    /// window waiting. The build takes what was found from the memory.
    fn recognised_before(&self, op: &BodyOperation, stop: &dyn Stop) -> Result<(), KernelRefusal> {
        let Work::Recognise(ask) = &op.work else { return Ok(()) };
        self.recognised(ask, stop).map(drop).map_err(|refused| self.refusal(OpKind::Recognise, &refused))
    }

    /// The drawing of the shape of `bytes`, on `cx`, as finely as `fineness` asks.
    fn drawn_on(&self, cx: &Context, bytes: &ShapeBytes, fineness: Fineness) -> Result<Drawn, KernelRefusal> {
        let read =
            bridge::read_settled_blob(cx, bytes).map_err(|refused| self.refusal(OpKind::LoadBodies, &refused))?;
        let laid = || -> Result<Drawn, Refused> {
            let faces = FaceKinds::of(&ask::face_infos(bridge::faces(cx, &read)?));
            let land::Fine { display, strays } = match fineness {
                Fineness::View => {
                    let step = land::step(cx, &read, self.quality)?;
                    // the triangles of a flat face lie on it
                    let flat = faces.surfaces().values().all(|kind| *kind == SurfaceKind::Plane);
                    let strays = if flat { Length::mm(0.0) } else { step.deflection };
                    land::Fine { display: land::display(cx, &read, Laying::anew(step))?, strays }
                }
                Fineness::Within(within) => land::display_within(cx, &read, within)?,
            };
            // the vertices named as those of a landed body are, the edges ranked with no document: a copy has none
            let meetings = land::meetings(&display.list);
            let names = naming::vertices_of_no_document(&meetings);
            Ok(Drawn {
                built: Arc::new(land::named(&display)?),
                lines: land::lines(&display).into(),
                vertices: land::vertices(&display.list, meetings, &names).into(),
                faces,
                strays,
                rounded: Length::mm(0.0),
            })
        };
        laid().map_err(|refused| self.refusal(OpKind::Tessellate, &refused))
    }

    /// The display mesh of `shape` at the session's quality.
    fn display(&self, cx: &Context, shape: &Shape) -> Result<Built<NameId>, Refused> {
        let step = land::step(cx, shape, self.quality)?;
        land::named(&land::display(cx, shape, Laying::anew(step))?)
    }
}

impl KernelSession for OcctSession {
    fn quality(&self) -> GeomQuality {
        self.quality
    }

    fn apply(&mut self, op: &BodyOperation, stop: &dyn Stop) -> Result<Landed, KernelRefusal> {
        let kept = lock(&self.held).take_tried(op);
        let finished = if let Some(finished) = kept {
            finished
        } else {
            self.recognised_before(op, stop)?;
            // a build waits for the permits a frame of the view holds before it takes the shapes, so no question of
            // the window waits on the shapes meanwhile
            let call = Call::within(&self.budget, self.patience);
            let mut held = lock(&self.held);
            self.built_heard(&call, &mut held.shapes, op, stop)?
        };
        let mut held = lock(&self.held);
        held.shapes.insert(op.body, finished.shape);
        held.changed();
        Ok(Landed {
            body: op.body,
            built: finished.built,
            names: finished.names,
            notes: finished.notes,
            read_faces: finished.read_faces,
            lines: finished.lines,
            vertices: finished.vertices,
        })
    }

    fn trial(&self, op: &BodyOperation, stop: &dyn Stop) -> Result<TrialOutcome, KernelRefusal> {
        self.recognised_before(op, stop)?;
        let call = Call::within(&self.budget, self.patience);
        let mut held = lock(&self.held);
        let finished = self.built_heard(&call, &mut held.shapes, op, stop)?;
        let outcome = TrialOutcome { built: finished.built.clone(), notes: finished.notes.clone() };
        let changes = held.changes;
        held.tried = Some(KeptTrial { op: op.clone(), changes, finished });
        Ok(outcome)
    }

    fn ask(&self, question: &Question) -> Result<Answer, KernelRefusal> {
        let call = self.call();
        let held = lock(&self.held);
        ask::answer(&ask::Asking { cx: &call.cx, shapes: &held.shapes, quality: self.quality }, question)
            .map_err(|refused| self.refusal(OpKind::Ask, &refused))
    }

    fn recognised_kinds(&self, ask: &RecogniseAsk, stop: &dyn Stop) -> Result<RecognisedKinds, KernelRefusal> {
        self.recognised(ask, stop).map_err(|refused| self.refusal(OpKind::Ask, &refused))
    }

    fn mesh(&self, body: BodyKey) -> Result<Built<NameId>, KernelRefusal> {
        let call = self.call();
        let held = lock(&self.held);
        let shape = held.shapes.get(&body).ok_or(KernelRefusal {
            op: OpKind::Tessellate,
            reason: RefusalReason::BodyNotHeld { input: InputBody::Asked },
        })?;
        self.display(&call.cx, shape).map_err(|refused| self.refusal(OpKind::Tessellate, &refused))
    }

    fn drawn(&self, shape: &ShapeBytes, fineness: Fineness, stop: &dyn Stop) -> Result<Drawn, KernelRefusal> {
        // on one thread, as a count of kinds: a drawing in the background takes no lease of the budget a rebuild waits
        // for
        let cx = Context::new(Lanes::OneThread);
        let hearing = bridge::Hearing { stop, tally: crate::ffi::QymWorkTally::default() };
        let heard = cx.hearing(&hearing);
        let drawn = self.drawn_on(heard.cx(), shape, fineness);
        hearing.count_here();
        drawn
    }

    fn hold_again(&mut self, again: HeldAgain) -> Result<(), KernelRefusal> {
        let mut held = lock(&self.held);
        let refuse = |refused: Refused| self.refusal(OpKind::Move, &refused);
        let shape = held.shapes.get(&again.of).ok_or_else(|| {
            refuse(Refused::of(RefusalReason::BodyNotHeld { input: InputBody::Source }, "again/held"))
        })?;
        let shape = shape.again().map_err(refuse)?;
        held.shapes.insert(again.body, shape);
        held.changed();
        Ok(())
    }

    fn drop_body(&mut self, body: BodyKey) {
        let mut held = lock(&self.held);
        held.shapes.remove(&body);
        held.changed();
    }

    fn split(&mut self, plan: &ParcelPlan) -> Vec<Parcel> {
        let call = self.call();
        let groups = parcels::groups(&call.cx, &lock(&self.held).shapes, plan);
        let mut out = Vec::with_capacity(groups.len());
        for group in groups {
            let mut taken = Held::default();
            {
                let mut held = lock(&self.held);
                for body in &group {
                    if let Some(shape) = held.shapes.remove(body) {
                        taken.shapes.insert(*body, shape);
                    }
                }
                held.changed();
            }
            let session = OcctSession::holding(Holding {
                settings: self.settings.clone(),
                held: taken,
                memo: self.memo.clone(),
                patience: Duration::ZERO,
            });
            self.out.push(Arc::clone(&session.held));
            out.push(Parcel::new(Box::new(session), group));
        }
        out
    }

    fn join(&mut self, done: Vec<Parcel>) {
        // the sessions of the parcels end here, and with them their hold on what they hold: a holding no session
        // shares any more is this session's again, every body a parcel built with it
        drop(done);
        let mut still_out = Vec::new();
        for holding in std::mem::take(&mut self.out) {
            match Arc::try_unwrap(holding) {
                Ok(back) => {
                    let back = back.into_inner().unwrap_or_else(PoisonError::into_inner);
                    let mut held = lock(&self.held);
                    held.shapes.extend(back.shapes);
                    held.changed();
                }
                Err(shared) => still_out.push(shared),
            }
        }
        self.out = still_out;
    }

    fn save_bodies(&self, bodies: &[BodyKey]) -> Result<BodyBlobs, KernelRefusal> {
        let call = self.call();
        let held = lock(&self.held);
        let refuse = |refused: Refused| self.refusal(OpKind::SaveBodies, &refused);
        let blobs = bodies
            .iter()
            .map(|body| {
                let shape = held.shapes.get(body).ok_or_else(|| {
                    refuse(Refused::of(RefusalReason::BodyNotHeld { input: InputBody::Asked }, "save/held"))
                })?;
                let bytes = bridge::settled_blob(&call.cx, shape).map_err(refuse)?;
                Ok(BodyBlob { body: *body, shape: bytes.clone() })
            })
            .collect::<Result<Vec<_>, KernelRefusal>>()?;
        Ok(BodyBlobs { blobs })
    }

    fn load_bodies(&mut self, blobs: &BodyBlobs) -> Result<(), KernelRefusal> {
        let call = self.call();
        // every blob read before any is held: a damaged one loads nothing
        let read = blobs
            .blobs
            .iter()
            .map(|blob| bridge::read_settled_blob(&call.cx, &blob.shape))
            .collect::<Result<Vec<_>, Refused>>()
            .map_err(|refused| self.refusal(OpKind::LoadBodies, &refused))?;
        let mut held = lock(&self.held);
        for (blob, shape) in blobs.blobs.iter().zip(read) {
            held.shapes.insert(blob.body, shape);
        }
        held.changed();
        Ok(())
    }

    fn read(&self, file: &ExchangeSource, format: ExactFormat, stop: &dyn Stop) -> Result<ExactTree, ExchangeError> {
        let call = self.call();
        let hearing = bridge::Hearing { stop, tally: crate::ffi::QymWorkTally::default() };
        let heard = call.cx.hearing(&hearing);
        let read = exchange::read(&self.exchanging(heard.cx()), file, format);
        hearing.count_here();
        read
    }

    fn write(&self, tree: &ExportTree, format: ExactFormat, unit: LengthUnit) -> Result<Vec<u8>, ExchangeError> {
        let call = self.call();
        let held = lock(&self.held);
        exchange::write(&self.exchanging(&call.cx), &held.shapes, exchange::Writing { tree, format, unit })
    }
}
