//! A moment as the program stores it: whole seconds since the Unix epoch, written in UTC when a person reads it.

use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// A moment as whole seconds since 1970-01-01 UTC: what the journal, the reports, the machine state and the update
/// check store.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UnixSecs(pub u64);

impl UnixSecs {
    /// The moment of the call, by the system clock. A clock set before 1970 reads as 0.
    #[must_use]
    pub fn now() -> UnixSecs {
        UnixSecs(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs()))
    }

    /// The hours and minutes of the moment on the clock of this machine's zone, `HH:MM`: what the status line says an
    /// autosave was written at. Reported behaviour: at 14:28 in UTC+3 the line read "(11:27)".
    #[must_use]
    pub fn local_hh_mm(self) -> String {
        self.hh_mm_in(&chrono::Local)
    }

    /// The hours and minutes of the moment in `zone`, `HH:MM`.
    #[must_use]
    pub fn hh_mm_in<Z: chrono::TimeZone>(self, zone: &Z) -> String
    where
        Z::Offset: std::fmt::Display,
    {
        self.written_in(zone, "%H:%M")
    }

    /// The day of the moment in this machine's zone, `YYYY-MM-DD`: what a page printed for a person is dated by.
    #[must_use]
    pub fn local_date(self) -> String {
        self.date_in(&chrono::Local)
    }

    /// The day of the moment in `zone`, `YYYY-MM-DD`.
    #[must_use]
    pub fn date_in<Z: chrono::TimeZone>(self, zone: &Z) -> String
    where
        Z::Offset: std::fmt::Display,
    {
        self.written_in(zone, "%Y-%m-%d")
    }

    /// The moment on the clock of `zone` written by `form` ([`chrono::format::strftime`]).
    fn written_in<Z: chrono::TimeZone>(self, zone: &Z, form: &str) -> String
    where
        Z::Offset: std::fmt::Display,
    {
        let secs = i64::try_from(self.0).unwrap_or(i64::MAX);
        let at = chrono::DateTime::from_timestamp(secs, 0).unwrap_or_default();
        at.with_timezone(zone).format(form).to_string()
    }

    /// The time as `YYYY-MM-DDTHH:MM:SSZ`, in the proleptic Gregorian calendar. A moment past the last year the
    /// calendar writes (262 143) reads as the epoch.
    #[must_use]
    pub fn iso8601(self) -> String {
        let secs = i64::try_from(self.0).unwrap_or(i64::MAX);
        chrono::DateTime::from_timestamp(secs, 0).unwrap_or_default().format("%Y-%m-%dT%H:%M:%SZ").to_string()
    }
}
