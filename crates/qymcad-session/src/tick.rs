//! The tick of the session, once per frame: the jobs that ended land, the rebuild follows the head, a trial whose
//! pause has passed starts, the counts of surfaces the tools asked start, the autosave is written when it is due, and
//! what ended while the tick ran (a job run in place) lands before the tick answers.
//!
//! Every landing is routed by the id of its job and the host that started it: a job of a host already replaced (a
//! rebuild of the previous document, its trial, its save) lands into nothing.

use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

use qymcad_diag::JournalEvent;
use qymcad_doc::DocRev;
use qymcad_home::UnixSecs;
use qymcad_jobs::{JobDone, JobId, JobKind, JobSpec, Landed, Presence, Stoppable, Unfinished};
use qymcad_notice::{Notice, Source};
use qymcad_phrase::{Arg, Phrase, Tone, key};
use qymcad_rebuild::{Derived, RebuildLanding, Wanted};

use crate::Tick;
use crate::autosave::{AskedNow, AutosaveAsk, AutosaveManifest, Due, Hand, autosave_file, run_folder};
use crate::filejobs::{AutosaveWork, autosave_job};
use crate::files::Dialog;
use crate::kinds::count_spec;
use crate::output::JobOut;
use crate::probe::{TrialWork, trial_job};
use crate::session::Session;

/// The most a turn of the view moves on in one tick: a frame at 30 per second.
const TURN_STEP_MOST: Duration = Duration::from_millis(33);

impl Session {
    /// Once per frame. See the module documentation.
    pub fn tick(&mut self, now: Instant) -> Tick {
        // a turn of the view (to a face of the cube, home, a point looked at) moves on by the time since the last
        // tick, about 220 ms whole as the released turn ran (`tick_view_anim`); a long frame moves it one step of a
        // frame at 30 per second at most, so the turn is still seen
        let since = now.saturating_duration_since(self.clock).min(TURN_STEP_MOST);
        let view = self.host.view.tick(since);
        self.clock = now;
        let landed = self.jobs.landed();
        let count = landed.len();
        for one in landed {
            self.route(one);
        }
        // an export waiting builds the model whole, a sketch open or not: it writes the bodies as they stand
        let open = match self.host.history.scope() {
            qymcad_doc::Scope::Sketch(scope) if self.host.waiting_export.is_none() => Some(scope.sketch),
            qymcad_doc::Scope::Sketch(_) | qymcad_doc::Scope::Document => None,
        };
        self.host.rebuilder.hold(open);
        if let Some(id) = self.host.rebuilder.tick(&mut self.jobs, &self.host.kernel) {
            self.host.jobs.rebuilds.insert(id, self.host.history.shown().rev);
        }
        self.trial_tick(now);
        self.kinds_tick();
        self.drawings_tick();
        self.derived_tick(now);
        self.autosave_tick(now);
        // A job run in place ([`qymcad_jobs::RunMode::Inline`]) has ended inside the call that started it, and is not
        // running: polled only at the next tick, this tick answered "nothing landed, nothing runs" while the rebuild of
        // the head waited to land, and whoever stops ticking on that answer kept the derived data of the revision
        // before. What ended while the tick ran lands in it.
        let late = self.jobs.landed();
        let count = count + late.len();
        for one in late {
            self.route(one);
        }
        Tick { landed: count, running: self.running_wanted(), view }
    }

    /// Hands one landed job to what started it.
    pub(crate) fn route(&mut self, landed: Landed<JobOut>) {
        let Landed { id, done } = landed;
        match done {
            JobDone::Finished { output, kind: _ } => self.route_finished(id, output),
            JobDone::Unfinished(unfinished) => self.route_unfinished(id, unfinished),
        }
    }

    /// Hands a job that finished with an output to what started it.
    fn route_finished(&mut self, id: JobId, output: JobOut) {
        match output {
            JobOut::Rebuilt(rebuilt) => self.route_rebuilt(id, rebuilt),
            JobOut::Loaded(loaded) => self.landed_load(id, *loaded),
            JobOut::Saved(saved) => self.landed_save(id, saved),
            JobOut::Autosaved => self.route_autosaved(id),
            JobOut::Trial(done) => self.route_trial(id, *done),
            JobOut::Found(offers) => self.offer_recoveries(offers),
            JobOut::Forgot => {}
            JobOut::Imported(read) => self.route_imported(id, *read),
            JobOut::Exported(written) => self.route_exported(id, &written),
            JobOut::PartSaved(saved) => self.route_part_saved(id, &saved),
            JobOut::PartRead(read) => self.route_part_read(id, *read),
            JobOut::Failed(failed) => self.file_failed(id, &failed),
            JobOut::Classified(classified) => {
                let _ours = self.host.kinds.lock().unwrap_or_else(PoisonError::into_inner).landed(id, &classified);
            }
            JobOut::Drawn(landed) => {
                if let Some(reason) = landed.refused() {
                    self.board.say(Notice::of(reason), Source::Document);
                }
                let _ours = self.host.drawings.lock().unwrap_or_else(PoisonError::into_inner).landed(id, landed);
            }
            JobOut::Derived(landed) => {
                let _ours = self.host.add_on_values.lock().unwrap_or_else(PoisonError::into_inner).landed(id, landed);
            }
        }
    }

    /// A rebuild finished: its derived data landed and installed, where this session waits for it.
    fn route_rebuilt(&mut self, id: JobId, rebuilt: Box<qymcad_rebuild::Rebuilt>) {
        if let Some(ran_for) = self.host.jobs.rebuilds.remove(&id) {
            let derived = self.host.rebuilder.land(id, RebuildLanding::Finished(rebuilt));
            self.install(derived, ran_for);
        }
    }

    /// An autosave written: said with the clock of the person's own zone, as the released status line told it.
    fn route_autosaved(&mut self, id: JobId) {
        if self.host.jobs.autosaves.remove(&id) {
            let time = Arg::Text(UnixSecs::now().local_hh_mm());
            let phrase = Phrase::new(key!("io-autosaved")).with("time", time);
            self.board.say(Notice { tone: Tone::Info, phrase }, Source::File);
        }
    }

    /// A trial done, where this session still waits for it.
    fn route_trial(&mut self, id: JobId, done: crate::probe::TrialDone) {
        if self.host.trials.owns(id) {
            self.host.trials.landed(id, done, self.clock);
        }
    }

    /// The recoveries found offered, each once.
    fn offer_recoveries(&mut self, offers: Vec<crate::autosave::RecoveryOffer>) {
        for offer in offers {
            let dialog = Dialog::Recovery(offer);
            if !self.dialogs.contains(&dialog) {
                self.dialogs.push(dialog);
            }
        }
    }

    /// A file imported, where this session waits for it.
    fn route_imported(&mut self, id: JobId, read: crate::import::ImportRead) {
        if self.host.jobs.imports.remove(&id) {
            self.landed_import(read);
        }
    }

    /// An export written, where this session waits for it.
    fn route_exported(&mut self, id: JobId, written: &crate::export::Written) {
        if self.host.jobs.exports.remove(&id) {
            self.landed_export(written);
        }
    }

    /// A part saved to the library, where this session waits for it.
    fn route_part_saved(&mut self, id: JobId, saved: &crate::library::SavedPart) {
        if self.host.jobs.library.remove(&id) {
            self.landed_part_saved(saved);
        }
    }

    /// A part of the library read, where this session waits for it.
    fn route_part_read(&mut self, id: JobId, read: crate::library::PartRead) {
        if self.host.jobs.library.remove(&id) {
            let _put = self.landed_part_read(read);
        }
    }

    /// Hands a job that ended without an output to what started it.
    fn route_unfinished(&mut self, id: JobId, unfinished: Unfinished) {
        if let Some(ran_for) = self.host.jobs.rebuilds.remove(&id) {
            let derived = self.host.rebuilder.land(id, RebuildLanding::Unfinished(unfinished));
            self.install(derived, ran_for);
        } else if self.host.trials.owns(id) {
            self.host.trials.dropped(id);
        } else if self.host.kinds.lock().unwrap_or_else(PoisonError::into_inner).ended(id) {
            // A count nobody waits for any more, or one that failed: the tool says it found nothing.
        } else if self.host.drawings.lock().unwrap_or_else(PoisonError::into_inner).ended(id)
            == crate::seat::JobOf::Seat
        {
            // A drawing that failed: the add-on lays nothing for its copy in this run.
        } else if self.host.add_on_values.lock().unwrap_or_else(PoisonError::into_inner).ended(id)
            == crate::seat::JobOf::Seat
        {
            // A value that failed: the add-on shows nothing of it in this run.
        } else {
            let ours = self.loads.remove(&id).is_some() || self.host.jobs.forget(id);
            if ours {
                self.board.say(Notice::of(&unfinished), Source::File);
            }
        }
    }

    /// Installs derived data of the head and says how its rebuild, run for `ran_for`, ended; an edit whose rebuild
    /// unwound is taken back ([`crate::rollback`]), one the person stopped was taken back at the press; an export that
    /// waited for it starts, and the projections it found unlaid are laid.
    fn install(&mut self, derived: Option<Arc<Derived>>, ran_for: DocRev) {
        let Some(derived) = derived else { return };
        self.board.rebuild_ended(derived.report());
        let ended = derived.report().ended.clone();
        self.host.derived = derived;
        crate::levels::seat_level(&mut self.host);
        self.after_rebuild(&ended, ran_for);
        self.ask_seats();
        self.lay_projections();
        self.name_new_bodies();
        self.export_again();
        if let Some(sketch) = self.host.sheet_wanted {
            self.face_sheet(sketch);
        }
    }

    /// Whether a trial asked waits to be started by the next tick; while a rebuild goes, it waits for that instead.
    pub(crate) fn trial_starts_next(&self) -> bool {
        self.host.jobs.rebuilds.is_empty() && self.host.trials.starts_next()
    }

    /// Starts the trial whose time has come, stopping the trials of older asks.
    fn trial_tick(&mut self, now: Instant) {
        let over = self.host.trials.typed_over();
        self.stop_trials(over);
        // a trial waits for the rebuild going: its answer would hold for derived data about to be replaced
        if !self.host.jobs.rebuilds.is_empty() {
            return;
        }
        let host = &mut self.host;
        let Some(waiting) = host.trials.due(now, host.stamp()) else { return };
        // a body the document holds only as a blob of its bundle (opened whole from its cache) answers no trial: the
        // kernel holds no shape of it and refuses an operation on it as a body not held. Every such body is wanted
        // first; the ask is dropped meanwhile and asked again by the next look, at the revision that loaded them
        if host.rebuilder.want_blobs() == Wanted::Coming {
            return;
        }
        let older = host.trials.older_than(&waiting);
        self.stop_trials(older);
        let host = &self.host;
        let work = TrialWork {
            ask: waiting.clone(),
            head: host.history.shown().clone(),
            next_id: host.history.ids().stored_next(),
            derived: Arc::clone(&host.derived),
            context: host.context.clone(),
            settle: self.settle.clone(),
            kernel: host.kernel.clone(),
            threads: self.threads.clone(),
        };
        let spec = JobSpec {
            kind: JobKind::Trial,
            presence: Presence::Quiet,
            label: Phrase::new(key!("session-trial-running")),
            stoppable: Stoppable::Yes,
        };
        let id = self.jobs.spawn(spec, trial_job(work));
        self.host.trials.started(id, waiting);
    }

    /// Starts the counts of surfaces the tools asked since the last tick ([`crate::kinds`]).
    fn kinds_tick(&mut self) {
        let seat = Arc::clone(&self.host.kinds);
        let mut kinds = seat.lock().unwrap_or_else(PoisonError::into_inner);
        for stale in kinds.take_stale() {
            // a count that ended on its own meanwhile has nothing to stop
            let _stopped = self.jobs.stop(stale);
        }
        // a count waits for the rebuild going: a job holding a permit beside it leaves the kernel's own pool off for
        // every call of the rebuild (`ThreadBudget::whole_within`)
        if !kinds.wants_any() || !self.host.jobs.rebuilds.is_empty() {
            return;
        }
        let kernel = self.side_kernel();
        let jobs = &mut self.jobs;
        kinds.start_wanted(&kernel, &mut |job| jobs.spawn(count_spec(), job));
    }

    /// Starts the drawings of the copies the view asked since the last tick ([`crate::drawings`]); they wait for the
    /// rebuild going, as the counts do.
    fn drawings_tick(&mut self) {
        let seat = Arc::clone(&self.host.drawings);
        let mut drawings = seat.lock().unwrap_or_else(PoisonError::into_inner);
        for stale in drawings.take_unasked() {
            // a drawing that landed meanwhile has nothing to stop
            let _stopped = self.jobs.stop(stale);
        }
        if !drawings.wants_any() || !self.host.jobs.rebuilds.is_empty() {
            return;
        }
        let kernel = self.side_kernel();
        let jobs = &mut self.jobs;
        drawings.start_wanted(&kernel, &mut |spec, job| jobs.spawn(spec, job));
    }

    /// Whether a value the add-ons asked derived waits to be started by the next tick.
    pub(crate) fn derived_waits(&self) -> bool {
        self.host.add_on_values.lock().unwrap_or_else(PoisonError::into_inner).wants_any()
    }

    /// Starts the values the add-ons asked derived since the last tick ([`crate::derived`]), those nobody asks for any
    /// more let go; they hold no kernel and wait for nothing.
    fn derived_tick(&mut self, now: Instant) {
        let seat = Arc::clone(&self.host.add_on_values);
        let mut derived = seat.lock().unwrap_or_else(PoisonError::into_inner);
        derived.let_go_unasked(now);
        for stale in derived.take_forgotten() {
            // a value computed meanwhile has nothing to stop
            let _stopped = self.jobs.stop(stale);
        }
        if !derived.wants_any() {
            return;
        }
        let jobs = &mut self.jobs;
        derived.start_wanted(&mut |job| jobs.spawn(crate::derived::derive_spec(), job));
    }

    /// THE WORK NOT WRITTEN AUTOSAVED NOW, whatever the clock of the autosave says and with it off: the program may not
    /// outlive the moment, as when the card of its window is lost. A job writes it - at once, or as soon as the save or
    /// the autosave running ends; nothing is written of work that is in a file or in the last autosave already.
    pub fn autosave_now(&mut self) {
        self.host.autosave.ask();
        self.autosave_tick(self.clock);
    }

    /// [`Session::autosave_now`] WAITED FOR, at most `within`: the save or the autosave running before it lands, and its
    /// own write after that. For a moment with no frame after it, which would land them. What still runs then runs on.
    pub fn autosave_waited(&mut self, within: Duration) {
        let until = Instant::now() + within;
        self.autosave_now();
        while let Some(id) = self.host.jobs.saves.keys().chain(&self.host.jobs.autosaves).next().copied() {
            let left = until.saturating_duration_since(Instant::now());
            let Some(done) = self.jobs.wait(id, left) else { return };
            self.route(Landed { id, done });
            self.autosave_tick(self.clock);
        }
    }

    /// Writes the autosave when it is due and no save, autosave or rebuild of the document runs: its job holds a
    /// permit, which leaves the kernel's own pool off for the rebuild. One asked for at once waits for no rebuild.
    fn autosave_tick(&mut self, now: Instant) {
        let host = &mut self.host;
        let rebuilding = host.autosave.asked() == AskedNow::ByTheClock && !host.jobs.rebuilds.is_empty();
        if !host.jobs.saves.is_empty() || !host.jobs.autosaves.is_empty() || rebuilding {
            return;
        }
        let head = host.history.head().clone();
        let hand = if host.history.gesture().is_some() { Hand::Moving } else { Hand::Still };
        let ask = AutosaveAsk { now, head: head.key, dirty: host.dirty(), hand };
        if host.autosave.due(ask) == Due::No {
            host.autosave.answered();
            return;
        }
        let folder = run_folder(&self.home, &self.run);
        let file = autosave_file(&self.home, &self.run, host.file.path.as_deref());
        let manifest = AutosaveManifest {
            run: self.run.as_str().to_owned(),
            document: host.file.path.clone(),
            autosave: file.clone(),
            key: head.key,
            written: UnixSecs::now(),
        };
        host.autosave.started(head.key, now);
        let work = AutosaveWork {
            threads: self.threads.clone(),
            folder,
            file: file.clone(),
            ids: host.history.ids().clone(),
            producer: self.producer.clone(),
            manifest,
            state: head,
            cache: host.cache_work(),
            opened_in: host.context.active(),
        };
        let spec = JobSpec {
            kind: JobKind::Autosave,
            presence: Presence::Quiet,
            label: Phrase::new(key!("io-autosaving")),
            stoppable: Stoppable::No,
        };
        self.board.say(Notice { tone: Tone::Info, phrase: Phrase::new(key!("io-autosaving")) }, Source::File);
        let id = self.jobs.spawn(spec, autosave_job(work));
        self.host.jobs.autosaves.insert(id);
        self.journal.note(&JournalEvent::Document { path: self.host.file.path.clone(), autosave: Some(file) });
    }
}
