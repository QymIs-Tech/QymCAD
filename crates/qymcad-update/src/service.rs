//! The check running beside the program rather than in front of it.
//!
//! One small GET, and still never on the drawing thread: a window frozen at start for a resolver's timeout is a worse
//! fault than never mentioning a new version. The service is owned by the UI root and ticked once a frame; the tick
//! never blocks, and what it returns is the snapshot every reader of that frame shares (status bar, menu, window), so
//! nothing locks or polls per draw.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

use qymcad_phrase::{Key, key};
use qymcad_threads::{ServiceHandle, ServiceName, service};

use crate::fetch::{Fetch, FetchFailure};
use crate::install::{Install, UserAgent};
use crate::latest::{Fitness, Latest, ReleaseTag, parse};

/// What the check came to, as far as anything on screen is concerned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateOutcome {
    /// Nobody has asked yet.
    Idle,
    /// A thread is asking right now.
    Asking,
    /// Asked, and this build is the current one.
    UpToDate,
    /// Asked, and there is something newer.
    Found(Found),
    /// Asked and got nowhere. Kept apart from [`UpdateOutcome::UpToDate`] although both show nothing new: a person
    /// who pressed "check for updates" is owed the difference between "no updates" and "could not reach the site".
    Unreachable {
        /// Why.
        why: FetchFailure,
    },
}

impl UpdateOutcome {
    /// The catalogue key of the outcome's status words, or none while nobody has asked.
    #[must_use]
    pub const fn key(&self) -> Option<Key> {
        match self {
            UpdateOutcome::Idle => None,
            UpdateOutcome::Asking => Some(key!("update-asking")),
            UpdateOutcome::UpToDate => Some(key!("update-none")),
            UpdateOutcome::Found(_) => Some(key!("update-found")),
            UpdateOutcome::Unreachable { .. } => Some(key!("update-unreachable")),
        }
    }
}

/// A newer release, and whether the person's own version is declared unfit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// The record of the newer release.
    pub latest: Latest,
    /// Whether the version running is declared unfit.
    pub ours: Fitness,
}

/// What an ask did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    /// A thread is asking.
    Started,
    /// An answer is still on its way; a person leaning on the menu item does not start a thread per press.
    AlreadyAsking,
    /// This install cannot ask at all; the outcome says so.
    NotInThisInstall,
    /// The system would not start a thread to ask on; the outcome says so.
    NoThread,
}

/// What the asking thread sends back: the body or the failure.
struct Answer {
    body: Result<String, FetchFailure>,
}

/// The update check: one fetcher, at most one thread asking, one outcome. The service keeps the fetcher and lends the
/// asking thread a share of it, so a thread that dies or is refused by the system leaves the fetcher for the next ask,
/// as the released check started a fresh thread at the next press.
pub struct UpdateService {
    fetch: Arc<dyn Fetch>,
    install: Install,
    waiting: Option<Waiting>,
    outcome: UpdateOutcome,
}

/// An ask in flight: the channel, the version it compares against, and the service thread asking.
struct Waiting {
    answer: Receiver<Answer>,
    ours: ReleaseTag,
    asking: ServiceHandle,
}

impl UpdateService {
    /// A service that asks through `fetch` for a copy installed as `install`.
    #[must_use]
    pub fn new(fetch: Box<dyn Fetch>, install: Install) -> UpdateService {
        UpdateService { fetch: Arc::from(fetch), install, waiting: None, outcome: UpdateOutcome::Idle }
    }

    /// Ask, on a service thread of its own ([`qymcad_threads::service`]), whether a release newer than `ours` exists. The caller records the time of the
    /// ask (`qymcad_settings` machine state) only after this returns [`Asked::Started`].
    pub fn ask(&mut self, ours: &ReleaseTag) -> Asked {
        if self.waiting.is_some() {
            return Asked::AlreadyAsking;
        }
        if !self.install.may_ask() {
            self.outcome = UpdateOutcome::Unreachable { why: FetchFailure::NotInThisInstall };
            return Asked::NotInThisInstall;
        }
        let fetch = Arc::clone(&self.fetch);
        let agent = UserAgent::new(ours, self.install);
        let (sender, receiver) = std::sync::mpsc::channel();
        // One GET cannot be stopped half-way: the body never polls its stop, and its owner never waits for it.
        let started = service(ServiceName::new("update-check"), move |_stop| {
            let body = fetch.latest(&agent);
            // a receiver that has gone away (the program is closing) is not this thread's business
            let _ignored = sender.send(Answer { body });
        });
        if let Ok(asking) = started {
            self.waiting = Some(Waiting { answer: receiver, ours: ours.clone(), asking });
            self.outcome = UpdateOutcome::Asking;
            Asked::Started
        } else {
            self.outcome = UpdateOutcome::Unreachable { why: FetchFailure::NoThread };
            Asked::NoThread
        }
    }

    /// The outcome as of this frame: takes an answer that arrived, never waits for one.
    pub fn tick(&mut self) -> UpdateOutcome {
        if let Some(waiting) = &self.waiting {
            match waiting.answer.try_recv() {
                Ok(answer) => {
                    self.outcome = outcome_of(answer.body, &waiting.ours);
                    self.waiting = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    // the thread died without sending: the same news as not reaching the site
                    self.outcome = UpdateOutcome::Unreachable { why: FetchFailure::NoThread };
                    self.waiting = None;
                }
            }
        }
        self.outcome.clone()
    }
}

impl Drop for UpdateService {
    /// The program does not wait for a check still asking: its answer is no longer needed, and the GET ends by its own
    /// timeout. The thread is left to end on its own.
    fn drop(&mut self) {
        if let Some(waiting) = self.waiting.take() {
            let _left = waiting.asking.stop_and_join(Duration::ZERO);
        }
    }
}

/// What an answer means against the version running.
fn outcome_of(body: Result<String, FetchFailure>, ours: &ReleaseTag) -> UpdateOutcome {
    let latest = match body {
        Ok(text) => match parse(&text) {
            Ok(latest) => latest,
            Err(_) => return UpdateOutcome::Unreachable { why: FetchFailure::NotOurRecord },
        },
        Err(why) => return UpdateOutcome::Unreachable { why },
    };
    if latest.latest.is_newer_than(ours) {
        let fitness = latest.fitness_of(ours);
        UpdateOutcome::Found(Found { latest, ours: fitness })
    } else {
        UpdateOutcome::UpToDate
    }
}
