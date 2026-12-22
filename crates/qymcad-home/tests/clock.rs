//! A moment as a person reads it: the hours and minutes and the day on the clock of a zone (ahead of UTC, behind it and
//! across midnight both ways), and the date and time written in UTC as the calendar has it.

use qymcad_home::UnixSecs;

/// A zone `hours` east of UTC.
fn east(hours: i32) -> chrono::FixedOffset {
    chrono::FixedOffset::east_opt(hours * 3600).expect("an offset within a day")
}

/// "hh:mm" follows the zone it is asked in. Reported behaviour: at 14:28 in UTC+3 the autosave line read
/// "Auto-saved (11:27)" - the hour of UTC.
#[test]
fn the_clock_is_read_in_the_zone_asked() {
    let at_11_27 = UnixSecs(1_791_286_020); // 2026-10-06T11:27:00Z
    let at_23_30 = UnixSecs(1_791_329_400); // 2026-10-06T23:30:00Z
    assert_eq!(at_11_27.hh_mm_in(&chrono::Utc), "11:27");
    assert_eq!(at_11_27.hh_mm_in(&east(3)), "14:27");
    assert_eq!(at_11_27.hh_mm_in(&east(-5)), "06:27");
    assert_eq!(at_23_30.hh_mm_in(&east(3)), "02:30");
    assert_eq!(at_11_27.hh_mm_in(&east(-12)), "23:27");
    assert_eq!(at_11_27.local_hh_mm(), at_11_27.hh_mm_in(&chrono::Local), "the zone of this machine");
}

/// The day follows the zone it is asked in: over midnight eastwards and westwards, a leap day, the end of a year.
#[test]
fn the_day_is_read_in_the_zone_asked() {
    let at_23_30 = UnixSecs(1_791_329_400); // 2026-10-06T23:30:00Z
    assert_eq!(at_23_30.date_in(&chrono::Utc), "2026-10-06");
    assert_eq!(at_23_30.date_in(&east(3)), "2026-10-07");
    assert_eq!(at_23_30.date_in(&east(-12)), "2026-10-06");
    let at_new_year = UnixSecs(1_735_689_599); // 2024-12-31T23:59:59Z
    assert_eq!(at_new_year.date_in(&east(1)), "2025-01-01");
    assert_eq!(UnixSecs(1_709_208_000).date_in(&chrono::Utc), "2024-02-29");
    assert_eq!(UnixSecs(0).date_in(&east(-1)), "1969-12-31");
    assert_eq!(at_23_30.local_date(), at_23_30.date_in(&chrono::Local), "the zone of this machine");
}

/// The epoch, the last second of its day and the next day, two leap days, the last second of a year.
#[test]
fn a_moment_is_written_as_its_date_and_time() {
    assert_eq!(UnixSecs(0).iso8601(), "1970-01-01T00:00:00Z");
    assert_eq!(UnixSecs(86_399).iso8601(), "1970-01-01T23:59:59Z");
    assert_eq!(UnixSecs(86_400).iso8601(), "1970-01-02T00:00:00Z");
    assert_eq!(UnixSecs(1_709_208_000).iso8601(), "2024-02-29T12:00:00Z");
    assert_eq!(UnixSecs(951_782_400).iso8601(), "2000-02-29T00:00:00Z");
    assert_eq!(UnixSecs(1_735_689_599).iso8601(), "2024-12-31T23:59:59Z");
}
