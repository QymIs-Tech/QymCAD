//! The time a released file wrote, read as seconds since the epoch.

use super::unix_seconds;

/// The written time reads as the same second the era arithmetic of the calendar gave: the epoch, a second before it, a
/// leap day of a year divisible by four and of one divisible by 400, the last second of a year; what follows the
/// seconds is not read, and a text that is not a date reads as none.
#[test]
fn a_written_time_reads_as_its_second() {
    assert_eq!(unix_seconds("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(unix_seconds("1969-12-31T23:59:59Z"), Some(-1));
    assert_eq!(unix_seconds("2024-02-29T12:00:00Z"), Some(1_709_208_000));
    assert_eq!(unix_seconds("2000-02-29T00:00:00Z"), Some(951_782_400));
    assert_eq!(unix_seconds("2023-12-31T23:59:59Z"), Some(1_704_067_199));
    assert_eq!(unix_seconds(" 2024-12-31T23:59:59.250Z "), Some(1_735_689_599));
    assert_eq!(unix_seconds("2024-02-30T00:00:00Z"), None, "no such day");
    assert_eq!(unix_seconds("yesterday"), None);
}
