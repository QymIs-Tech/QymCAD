//! The tick of the session, once per frame: the jobs that ended land, the rebuild follows the head, a trial whose
//! pause has passed starts, the counts of surfaces the tools asked start, the autosave is written when it is due, and
//! what ended while the tick ran (a job run in place) lands before the tick answers.
//!
//! Every landing is routed by the id of its job and the host that started it: a job of a host already replaced (a
//! rebuild of the previous document, its trial, its save) lands into nothing.

use std::sync::{Arc, PoisonError};
use std::time::Instant;

use qymcad_diag::JournalEvent;
use qymcad_doc::DocRev;
use qymcad_home::UnixSecs;
use qymcad_jobs::{JobDone, JobKind, JobSpec, Landed, Presence, Stoppable};
use qymcad_notice::{Notice, Source};
use qymcad_phrase::{Arg, Phrase, Tone, key};
use qymcad_rebuild::{Derived, RebuildLanding};

use crate::Tick;
use crate::autosave::{AutosaveAsk, AutosaveManifest, Due, autosave_file, run_folder};
use crate::filejobs::{AutosaveWork, autosave_job};
use crate::files::Dialog;
use crate::kinds::count_spec;
use crate::output::JobOut;
use crate::probe::{TrialWork, trial_job};
use crate::session::Session;

/// The most a turn of the view moves on in one tick: a frame at 30 per second.
const TURN_STEP_MOST: std::time::Duration = std::time::Duration::from_millis(33);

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
            JobDone::Finished { output, kind: _ } => match output {
                JobOut::Rebuilt(rebuilt) => {
                    if let Some(ran_for) = self.host.jobs.rebuilds.remove(&id) {
                        let derived = self.host.rebuilder.land(id, RebuildLanding::Finished(rebuilt));
                        self.install(derived, ran_for);
                    }
                }
                JobOut::Loaded(loaded) => self.landed_load(id, *loaded),
                JobOut::Saved(saved) => self.landed_save(id, saved),
                JobOut::Autosaved => {
                    if self.host.jobs.autosaves.remove(&id) {
                        // the clock of the person's own zone, as the released status line told it
                        let time = Arg::Text(UnixSecs::now().local_hh_mm());
                        let phrase = Phrase::new(key!("io-autosaved")).with("time", time);
                        self.board.say(Notice { tone: Tone::Info, phrase }, Source::File);
                    }
                }
                JobOut::Trial(done) => {
                    if self.host.trials.owns(id) {
                        self.host.trials.landed(id, *done, self.clock);
                    }
                }
                JobOut::Found(offers) => {
                    for offer in offers {
                        let dialog = Dialog::Recovery(offer);
                        if !self.dialogs.contains(&dialog) {
                            self.dialogs.push(dialog);
                        }
                    }
                }
                JobOut::Forgot => {}
                JobOut::Imported(read) => {
                    if self.host.jobs.imports.remove(&id) {
                        self.landed_import(*read);
                    }
                }
                JobOut::Exported(written) => {
                    if self.host.jobs.exports.remove(&id) {
                        self.landed_export(&written);
                    }
                }
                JobOut::PartSaved(saved) => {
                    if self.host.jobs.library.remove(&id) {
                        self.landed_part_saved(&saved);
                    }
                }
                JobOut::PartRead(read) => {
                    if self.host.jobs.library.remove(&id) {
                        let _put = self.landed_part_read(*read);
                    }
                }
                JobOut::Failed(failed) => self.file_failed(id, &failed),
                JobOut::Classified(classified) => {
                    let _ours = self.host.kinds.lock().unwrap_or_else(PoisonError::into_inner).landed(id, &classified);
                }
            },
            JobDone::Unfinished(unfinished) => {
                if let Some(ran_for) = self.host.jobs.rebuilds.remove(&id) {
                    let derived = self.host.rebuilder.land(id, RebuildLanding::Unfinished(unfinished));
                    self.install(derived, ran_for);
                } else if self.host.trials.owns(id) {
                    self.host.trials.dropped(id);
                } else if self.host.kinds.lock().unwrap_or_else(PoisonError::into_inner).ended(id) {
                    // A count nobody waits for any more, or one that failed: the tool says it found nothing.
                } else {
                    let ours = self.loads.remove(&id).is_some()
                        || self.host.jobs.saves.remove(&id).is_some()
                        || self.host.jobs.templates.remove(&id)
                        || self.host.jobs.autosaves.remove(&id)
                        || self.host.jobs.imports.remove(&id)
                        || self.host.jobs.exports.remove(&id)
                        || self.host.jobs.library.remove(&id);
                    if ours {
                        self.board.say(Notice::of(&unfinished), Source::File);
                    }
                }
            }
        }
    }

    /// Installs derived data of the head and says how its rebuild, run for `ran_for`, ended; an edit whose rebuild the
    /// person stopped or that unwound is taken back ([`crate::rollback`]); an export that waited for it starts, and the
    /// projections it found unlaid are laid.
    fn install(&mut self, derived: Option<Arc<Derived>>, ran_for: DocRev) {
        let Some(derived) = derived else { return };
        self.board.rebuild_ended(derived.report());
        let ended = derived.report().ended.clone();
        self.host.derived = derived;
        crate::levels::seat_level(&mut self.host);
        self.after_rebuild(&ended, ran_for);
        self.lay_projections();
        self.name_new_bodies();
        self.export_again();
        if let Some(sketch) = self.host.sheet_wanted {
            self.face_sheet(sketch);
        }
    }

    /// Starts the trial whose pause has passed, stopping the trials of older asks.
    fn trial_tick(&mut self, now: Instant) {
        let host = &mut self.host;
        let Some(waiting) = host.trials.due(now, host.stamp()) else { return };
        for older in host.trials.older_than(&waiting) {
            // A trial that already ended is not running: there is nothing to stop, and its landing is kept.
            let _not_running = self.jobs.stop(older);
        }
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
        let jobs = &mut self.jobs;
        let mut kinds = self.host.kinds.lock().unwrap_or_else(PoisonError::into_inner);
        kinds.start_wanted(&mut |job| jobs.spawn(count_spec(), job));
    }

    /// Writes the autosave when it is due and no save or autosave of the document runs.
    fn autosave_tick(&mut self, now: Instant) {
        let host = &mut self.host;
        if !host.jobs.saves.is_empty() || !host.jobs.autosaves.is_empty() {
            return;
        }
        let head = host.history.head().clone();
        let ask = AutosaveAsk { now, head: head.key, dirty: host.dirty() };
        if host.autosave.due(ask) == Due::No {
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
