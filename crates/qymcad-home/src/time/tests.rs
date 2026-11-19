//! The time of day said in the zone it is asked in.

use super::UnixSecs;

/// "hh:mm" follows the zone it is asked in: ahead of UTC, behind it, and across midnight both ways. Reported
/// behaviour: at 14:28 in UTC+3 the autosave line read "Auto-saved (11:27)" - the hour of UTC.
#[test]
fn the_clock_is_read_in_the_zone_asked() {
    let hour = |h: i32| chrono::FixedOffset::east_opt(h * 3600).expect("an offset within a day");
    let at_11_27 = UnixSecs(1_791_286_020); // 2026-10-06T11:27:00Z
    let at_23_30 = UnixSecs(1_791_329_400); // 2026-10-06T23:30:00Z
    assert_eq!(at_11_27.hh_mm_in(&chrono::Utc), "11:27");
    assert_eq!(at_11_27.hh_mm_in(&hour(3)), "14:27");
    assert_eq!(at_11_27.hh_mm_in(&hour(-5)), "06:27");
    assert_eq!(at_23_30.hh_mm_in(&hour(3)), "02:30");
    assert_eq!(at_11_27.hh_mm_in(&hour(-12)), "23:27");
}

/// The moment is written in UTC as the calendar has it: the epoch, the last second of its day and the next day, a leap
/// day, the last second of a year.
#[test]
fn a_moment_is_written_as_its_date_and_time() {
    assert_eq!(UnixSecs(0).iso8601(), "1970-01-01T00:00:00Z");
    assert_eq!(UnixSecs(86_399).iso8601(), "1970-01-01T23:59:59Z");
    assert_eq!(UnixSecs(86_400).iso8601(), "1970-01-02T00:00:00Z");
    assert_eq!(UnixSecs(1_709_208_000).iso8601(), "2024-02-29T12:00:00Z");
    assert_eq!(UnixSecs(951_782_400).iso8601(), "2000-02-29T00:00:00Z");
    assert_eq!(UnixSecs(1_735_689_599).iso8601(), "2024-12-31T23:59:59Z");
}
