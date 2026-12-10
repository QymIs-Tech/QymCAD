//! Asking the site: the one trait the service asks through, its network implementation, an answer given instead of the
//! network, and why an ask got nowhere.
//!
//! The service takes any [`Fetch`]: the program gives it [`HttpFetch`]; a check of the window starts the program with a
//! [`GivenAnswer`], to look at each outcome without the site.

use std::time::Duration;

use qymcad_phrase::{Arg, Key, Phrase, Said, Tone, key};

use crate::install::UserAgent;

/// Where the answer comes from. Written once and never renamed: it freezes into every binary handed out, and copies
/// installed today will keep knocking at it for years. Because the address is the program's own, where the answer
/// comes from behind it can move without stranding them.
pub const ENDPOINT: &str = "https://cad.qymis.tech/latest.json";

/// How long the whole request may take. A name that does not resolve takes as long as the system's resolver decides,
/// and the check is off the drawing thread, but a thread waiting for ever is still a thread lost.
const TIMEOUT: Duration = Duration::from_secs(10);

/// How many moves to another address are followed: `http` -> `https` and a trailing slash are the two that are
/// legitimate here.
const MAX_REDIRECTS: u32 = 2;

/// How long the answer may be. The record is a few hundred bytes; without a cap, an address that answers with
/// something endless (a captive portal, a proxy gone wrong) would be read into memory until it ran out.
const BODY_CAP: u64 = 64 * 1024;

/// Why an ask got nowhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FetchFailure {
    /// No answer within the time allowed.
    Timeout,
    /// The answer was longer than any record.
    TooBig,
    /// The answer was not the record (an error page, JSON without a tag or a page).
    NotOurRecord,
    /// The site answered with an error status.
    Http {
        /// The status code.
        status: u16,
    },
    /// No network, a name that does not resolve, a refused connection.
    Unreachable,
    /// This install cannot ask at all (inside a sandbox with no network).
    NotInThisInstall,
    /// The thread that asks could not be started.
    NoThread,
}

impl FetchFailure {
    /// The catalogue key of the failure.
    #[must_use]
    pub const fn key(self) -> Key {
        match self {
            FetchFailure::Timeout => key!("update-failure-timeout"),
            FetchFailure::TooBig => key!("update-failure-too-big"),
            FetchFailure::NotOurRecord => key!("update-failure-not-our-record"),
            FetchFailure::Http { .. } => key!("update-failure-http"),
            FetchFailure::Unreachable => key!("update-failure-unreachable"),
            FetchFailure::NotInThisInstall => key!("update-failure-not-in-this-install"),
            FetchFailure::NoThread => key!("update-failure-no-thread"),
        }
    }
}

impl Said for FetchFailure {
    fn phrase(&self) -> Phrase {
        let phrase = Phrase::new(self.key());
        match self {
            FetchFailure::Http { status } => phrase.with("status", Arg::count(*status)),
            FetchFailure::Timeout
            | FetchFailure::TooBig
            | FetchFailure::NotOurRecord
            | FetchFailure::Unreachable
            | FetchFailure::NotInThisInstall
            | FetchFailure::NoThread => phrase,
        }
    }

    fn tone(&self) -> Tone {
        match self {
            FetchFailure::Timeout
            | FetchFailure::TooBig
            | FetchFailure::NotOurRecord
            | FetchFailure::Http { .. }
            | FetchFailure::Unreachable => Tone::Warning,
            FetchFailure::NotInThisInstall => Tone::Info,
            FetchFailure::NoThread => Tone::Error,
        }
    }
}

/// A way to ask the site for the body of its answer. It blocks; the service calls it on a thread of its own, sharing
/// it with the next ask.
pub trait Fetch: Send + Sync {
    /// The body of the answer, signed with `agent`.
    ///
    /// # Errors
    /// The [`FetchFailure`] of an ask that got nowhere.
    fn latest(&self, agent: &UserAgent) -> Result<String, FetchFailure>;
}

/// The network implementation: one GET of [`ENDPOINT`].
#[derive(Clone, Copy, Debug, Default)]
pub struct HttpFetch;

impl Fetch for HttpFetch {
    fn latest(&self, agent: &UserAgent) -> Result<String, FetchFailure> {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .user_agent(agent.as_str())
            .max_redirects(MAX_REDIRECTS)
            .build();
        let client: ureq::Agent = config.into();
        let mut response = client.get(ENDPOINT).call().map_err(|error| failure_of(&error))?;
        response.body_mut().with_config().limit(BODY_CAP).read_to_string().map_err(|error| failure_of(&error))
    }
}

/// The failure a network error stands for. An `if let` chain and not a `match`: the error enum is open for new
/// variants, and every one the program does not name is "unreachable".
fn failure_of(error: &ureq::Error) -> FetchFailure {
    if let ureq::Error::StatusCode(status) = error {
        FetchFailure::Http { status: *status }
    } else if let ureq::Error::Timeout(_) = error {
        FetchFailure::Timeout
    } else if let ureq::Error::BodyExceedsLimit(_) = error {
        FetchFailure::TooBig
    } else {
        FetchFailure::Unreachable
    }
}

/// AN ANSWER GIVEN, NOT ASKED OF THE NETWORK: the body of a record or the failure of an ask, handed back to every ask
/// as it stands. What a check of the window starts the program with, to look at each outcome without the site.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GivenAnswer {
    /// What every ask gets: the body of the record, or why the ask got nowhere.
    pub body: Result<String, FetchFailure>,
}

impl Fetch for GivenAnswer {
    fn latest(&self, _agent: &UserAgent) -> Result<String, FetchFailure> {
        self.body.clone()
    }
}
