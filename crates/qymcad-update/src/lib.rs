//! Is there a newer version, and what should be said about it.
//!
//! A program that never says a new version exists leaves people on the one they installed: measured on this project in
//! September 2026, 470 downloads and 300 clones against 10-20 people in the chat, so nearly everyone running it is
//! reachable by nothing else. This asks one question of the program's own site; it does not download or replace
//! anything.
//!
//! - [`due`]: whether to ask at this start, from the settings' [`UpdateEvery`] and the [`CheckClock`] (a clock gone
//!   back asks).
//! - [`parse`], [`Latest`], [`ReleaseTag`]: the record of the newest release and the comparison by the date in a tag.
//! - [`Install`], [`UserAgent`]: how the copy was installed (inside Flatpak it never asks) and the request signature.
//! - [`Fetch`], [`HttpFetch`], [`GivenAnswer`]: the one way of asking, over the network or answered as given.
//! - [`UpdateService`]: one thread at most, ticked once a frame from the UI root, never from a draw function.
//!
//! [`UpdateEvery`]: qymcad_settings::UpdateEvery

mod fetch;
mod install;
mod latest;
mod policy;
mod service;

pub use fetch::{ENDPOINT, Fetch, FetchFailure, GivenAnswer, HttpFetch};
pub use install::{Install, InstallFacts, Sandbox, UserAgent};
pub use latest::{AnswerFault, Fitness, Latest, ReleaseTag, parse};
pub use policy::{CheckClock, Due, due};
pub use service::{Asked, Found, UpdateOutcome, UpdateService};
