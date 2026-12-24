//! THE DESK OF THE TRIALS: the asks waiting for the kernel, the trials running for them and the answers kept, for one
//! document. The one job owned here: when the trial of an ask may start ([`DEBOUNCE`]), which asks and which trials
//! nobody looks at any more, and how long an answer is kept.

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use qymcad_jobs::JobId;
use qymcad_ops::{ContextPath, OpRequest, SketchReadings, TrialAnswer};

use super::{DEBOUNCE, Stamp, TrialAsk, TrialDone};

/// How many asks wait on the desk at once, and how many asks a look keeps current. One round of a tool asks more than
/// one trial: the check of a rounding asks the kernel whether the node fits and the preview asks for the body of the
/// request. Reported behaviour: with one place for a waiting ask, the two asks of a rounding took it from each other
/// every frame, each starting its pause afresh, so no pause ever passed, no trial ran, and the rounding stood "being
/// checked" for good. Four hold the asks of one check and its preview with room to spare; a newer ask pushes the
/// oldest out, so the asks of a value typed over stop counting.
const ASKS: usize = 4;

/// How many answers the desk keeps. A tool in hand asks about one request at a time and a check about a node or two;
/// sixteen hold the answers of a person stepping a value back and forth without a trial again.
const KEPT: usize = 16;

/// An ask waiting for its trial to start.
#[derive(Clone, Debug)]
pub(crate) struct Waiting {
    /// What is asked.
    pub(crate) ask: TrialAsk,
    /// For which revisions.
    pub(crate) at: Stamp,
    /// When it was asked last.
    since: Instant,
    /// When its trial may start.
    starts: Starts,
}

/// When the trial of an ask waiting may start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Starts {
    /// At the next tick: nothing else was asked for [`DEBOUNCE`] before it - a region clicked, a tool taken.
    AtOnce,
    /// Once [`DEBOUNCE`] has passed: it follows another ask, as the keys of a number follow each other, or the kernel
    /// was busy with it.
    AfterPause,
}

/// The asks made last: those of one tick (a check and its preview) start alike.
#[derive(Clone, Copy, Debug)]
struct Round {
    at: Instant,
    starts: Starts,
}

impl Waiting {
    /// Whether its trial may start at `now`.
    fn is_due(&self, now: Instant) -> bool {
        match self.starts {
            Starts::AtOnce => true,
            Starts::AfterPause => now.saturating_duration_since(self.since) >= DEBOUNCE,
        }
    }
}

/// A trial running as a job.
#[derive(Clone, Debug)]
struct Running {
    id: JobId,
    ask: TrialAsk,
    at: Stamp,
}

/// Whether a look at the desk leaves the ask waiting for a trial.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Asking {
    /// A tool's check or preview: the trial starts at the next tick after a quiet desk, else after the pause.
    Remember,
    /// The edit door's own check: it reads what is known and starts nothing, since the revision it reads is about to
    /// change.
    Only,
}

/// A preview whose check passed: what the check read.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Previewed {
    /// The request.
    pub(crate) request: OpRequest,
    /// The revisions it was checked against.
    pub(crate) at: Stamp,
    /// The component worked in.
    pub(crate) context: ContextPath,
}

/// The preview checked last, and the ask of its trial.
#[derive(Clone, Debug)]
struct Passed {
    preview: Previewed,
    ask: TrialAsk,
}

/// Where the trial of a preview asked again stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrialStands {
    /// It waits for its start or runs, and the preview was checked as it is asked.
    Coming,
    /// Anything else: the preview is checked and its trial looked for.
    Unknown,
}

#[derive(Debug, Default)]
struct Desk {
    tried: VecDeque<TrialDone>,
    /// The asks waiting for their pause, oldest first, at most [`ASKS`].
    waiting: VecDeque<Waiting>,
    running: Vec<Running>,
    /// The asks looked at last, oldest first, at most [`ASKS`]: a trial running for one of them is still wanted, while
    /// it is looked at in the round of the ask that starts ([`TrialDesk::older_than`]).
    current: VecDeque<Looked>,
    /// The trial of the request the edit door applied last, while it runs: it is let finish, looked at or not, and the
    /// rebuild of that request lands the body it built ([`TrialDesk::let_go`]).
    applied: Option<JobId>,
    /// The asks made last.
    round: Option<Round>,
    /// The preview checked last whose trial had not answered.
    passed: Option<Passed>,
}

/// An ask looked at, for which revisions, and when last.
#[derive(Clone, Debug, PartialEq)]
struct Looked {
    ask: TrialAsk,
    at: Stamp,
    seen: Instant,
}

impl Desk {
    /// `looked` made the newest of the current asks.
    fn note(&mut self, looked: Looked) {
        self.current.retain(|one| one.ask != looked.ask || one.at != looked.at);
        self.current.push_back(looked);
        while self.current.len() > ASKS {
            let _oldest = self.current.pop_front();
        }
    }

    /// When the trial of an ask new at `now` may start, its round remembered.
    fn starts(&mut self, now: Instant) -> Starts {
        let starts = match self.round {
            Some(round) if round.at == now => round.starts,
            Some(round) if now.saturating_duration_since(round.at) < DEBOUNCE => Starts::AfterPause,
            Some(_) | None => Starts::AtOnce,
        };
        self.round = Some(Round { at: now, starts });
        starts
    }

    /// Whether `ask` at `at` was looked at since the last new ask: one that was not is of a value typed over.
    fn wanted(&self, ask: &TrialAsk, at: Stamp) -> bool {
        let last = self.round.map(|round| round.at);
        self.current.iter().any(|one| one.ask == *ask && one.at == at && last.is_none_or(|last| one.seen >= last))
    }

    /// Whether `running` is the trial of the request applied last.
    fn is_applied(&self, running: &Running) -> bool {
        self.applied == Some(running.id)
    }

    /// The trial `id` runs no more, and is waited for no longer where it was that of the request applied.
    fn ended(&mut self, id: JobId) {
        self.running.retain(|r| r.id != id);
        self.applied = self.applied.filter(|applied| *applied != id);
    }

    /// `ask` waiting from `since`, unless it waits already; the oldest pushed out past [`ASKS`].
    fn wait(&mut self, ask: Waiting) {
        if self.waiting.iter().any(|one| one.at == ask.at && one.ask == ask.ask) {
            return;
        }
        self.waiting.push_back(ask);
        while self.waiting.len() > ASKS {
            let _oldest = self.waiting.pop_front();
        }
    }
}

/// The trials of one document: answers kept, the ask waiting, the jobs running. Behind a lock, because a check asks
/// through `&self`.
#[derive(Debug, Default)]
pub(crate) struct TrialDesk {
    desk: Mutex<Desk>,
    /// The readings of sketch problems, remembered by the problem: the one memo the badges, the freedom and the checks
    /// of a sketch read through.
    pub(super) readings: Mutex<SketchReadings>,
}

impl TrialDesk {
    /// How many sketch problems the readings read anew ([`SketchReadings::read_anew`]).
    pub(crate) fn readings_anew(&self) -> u64 {
        self.readings.lock().unwrap_or_else(PoisonError::into_inner).read_anew()
    }

    fn desk(&self) -> MutexGuard<'_, Desk> {
        self.desk.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The answer kept for `ask` at `at`; none kept, the ask waits for a trial when `asking` remembers it.
    pub(crate) fn look(&self, ask: &TrialAsk, at: Stamp, now: Instant, asking: Asking) -> Option<TrialDone> {
        let mut desk = self.desk();
        if let Some(done) = desk.tried.iter().find(|d| d.at == at && d.ask == *ask) {
            return Some(done.clone());
        }
        if asking == Asking::Only {
            return None;
        }
        desk.note(Looked { ask: ask.clone(), at, seen: now });
        let running = desk.running.iter().any(|r| r.at == at && r.ask == *ask);
        let waits = desk.waiting.iter().any(|w| w.at == at && w.ask == *ask);
        if !running && !waits {
            let starts = desk.starts(now);
            desk.wait(Waiting { ask: ask.clone(), at, since: now, starts });
        }
        None
    }

    /// The preview `preview`, its check passed, waits for the trial of `ask`.
    pub(crate) fn passed(&self, preview: Previewed, ask: TrialAsk) {
        self.desk().passed = Some(Passed { preview, ask });
    }

    /// WHERE THE TRIAL OF A PREVIEW ASKED AGAIN STANDS: on its way where the preview `asked` makes is the one checked
    /// last and its trial waits or runs. The asks of its check are looked at with it, as the check would look at them,
    /// so none of them is let go as one of a value typed over; one typed over before is not brought back.
    pub(crate) fn stands(&self, asked: &dyn Fn() -> Previewed, now: Instant) -> TrialStands {
        let mut desk = self.desk();
        let Some(passed) = desk.passed.as_ref() else { return TrialStands::Unknown };
        let at = passed.preview.at;
        let coming = desk.running.iter().any(|r| r.at == at && r.ask == passed.ask)
            || desk.waiting.iter().any(|w| w.at == at && w.ask == passed.ask);
        if !coming || asked() != passed.preview {
            return TrialStands::Unknown;
        }
        let last = desk.round.map(|round| round.at);
        for one in desk.current.iter_mut().filter(|one| one.at == at && last.is_none_or(|last| one.seen >= last)) {
            one.seen = now;
        }
        TrialStands::Coming
    }

    /// The ask whose pause has passed at `now`, taken off the desk; an ask for revisions other than `current` is
    /// dropped, as its answer would hold for nothing shown, and so is one of a value typed over.
    pub(crate) fn due(&self, now: Instant, current: Stamp) -> Option<Waiting> {
        let mut desk = self.desk();
        let waiting = std::mem::take(&mut desk.waiting);
        desk.waiting = waiting.into_iter().filter(|w| w.at == current && desk.wanted(&w.ask, w.at)).collect();
        let ready = desk.waiting.iter().position(|w| w.is_due(now))?;
        desk.waiting.remove(ready)
    }

    /// Whether an ask waits whose trial starts at the next tick.
    pub(crate) fn starts_next(&self) -> bool {
        self.desk().waiting.iter().any(|w| w.starts == Starts::AtOnce)
    }

    /// THE TRIALS RUNNING THAT NO ASK SINCE THE LAST NEW ONE WANTS: a value typed over. Stopped as soon as the newer is
    /// asked and not when its pause is over, so the kernel is free by then.
    pub(crate) fn typed_over(&self) -> Vec<JobId> {
        let desk = self.desk();
        desk.running.iter().filter(|r| !desk.wanted(&r.ask, r.at) && !desk.is_applied(r)).map(|r| r.id).collect()
    }

    /// THE TRIALS RUNNING FOR AN ASK NO LONGER LOOKED AT, other than `ask`: the ones a newer ask stops. An ask the
    /// tool still looks at since `ask` began to wait - the check of the value whose preview starts - is wanted; an ask
    /// of a value typed over is looked at no more. Reported behaviour: 2, 3 and 4 typed into the radius of a rounding
    /// of a grid, the trial of 2 - still among the asks looked at last - ran its 15 s, holding the kernel, and the
    /// preview of 4 came after it and the trial of 3.
    pub(crate) fn older_than(&self, ask: &Waiting) -> Vec<JobId> {
        let desk = self.desk();
        let looked_since =
            |r: &Running| desk.current.iter().any(|one| one.ask == r.ask && one.at == r.at && one.seen >= ask.since);
        let wanted = |r: &Running| (r.ask == ask.ask && r.at == ask.at) || looked_since(r) || desk.is_applied(r);
        desk.running.iter().filter(|r| !wanted(r)).map(|r| r.id).collect()
    }

    /// A trial of `ask` started as job `id`.
    pub(crate) fn started(&self, id: JobId, ask: Waiting) {
        self.desk().running.push(Running { id, ask: ask.ask, at: ask.at });
    }

    /// Whether job `id` is a trial of this desk.
    pub(crate) fn owns(&self, id: JobId) -> bool {
        self.desk().running.iter().any(|r| r.id == id)
    }

    /// The trial `id` landed with `done`: kept, the oldest answer going past [`KEPT`]. A trial that found the kernel
    /// busy is not an answer: its ask waits again from `now`.
    pub(crate) fn landed(&self, id: JobId, done: TrialDone, now: Instant) {
        let mut desk = self.desk();
        desk.ended(id);
        if matches!(done.answer, TrialAnswer::Busy) {
            desk.wait(Waiting { ask: done.ask, at: done.at, since: now, starts: Starts::AfterPause });
            return;
        }
        desk.tried.retain(|d| d.ask != done.ask || d.at != done.at);
        desk.tried.push_back(done);
        while desk.tried.len() > KEPT {
            desk.tried.pop_front();
        }
    }

    /// The trial `id` ended without an answer (stopped, or unwound).
    pub(crate) fn dropped(&self, id: JobId) {
        self.desk().ended(id);
    }

    /// Every ask waiting and current let go; the trials running, to be stopped - but the trial of the request just
    /// applied, which the rebuild of that request takes its body from (stopped, the rebuild built the whole body again
    /// from nothing). The answers kept stay: a tool taken again on the same request reads them at once.
    pub(crate) fn let_go(&self) -> Vec<JobId> {
        let mut desk = self.desk();
        desk.waiting.clear();
        desk.current.clear();
        desk.running.iter().filter(|running| !desk.is_applied(running)).map(|running| running.id).collect()
    }

    /// Every trial running, the trial of the request just applied among them: what a stop of the rebuild stops, so the
    /// lock of the kernel a trial holds is let go and the stopped run takes it at once.
    pub(crate) fn every_running(&self) -> Vec<JobId> {
        self.desk().running.iter().map(|running| running.id).collect()
    }

    /// The request applied, asked as its preview asked it: a trial of it running is not stopped by the put down.
    pub(crate) fn applying(&self, ask: &TrialAsk) {
        let mut desk = self.desk();
        desk.applied = desk.running.iter().rev().find(|running| running.ask == *ask).map(|running| running.id);
    }

    /// The request applied last is taken back, or another brought back: its trial is waited for no more.
    pub(crate) fn applied_no_more(&self) {
        self.desk().applied = None;
    }
}
