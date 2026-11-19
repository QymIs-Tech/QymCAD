//! A DOCUMENT IS DATED ONCE, BY ITS BIRTH: a new document carries the second it was started, the file saved holds it,
//! a second save a second later leaves it as it was, and the file opened in a later run reads it back. The released
//! program stamped the date once and never on an autosave; a date that moved with each write would say when the file
//! was last written, which the system already says.

use std::time::Duration;

use qymcad_home::UnixSecs;
use qymcad_math::Vec3;
use qymcad_session::{FileOutcome, FileRequest};

use crate::bench::Bench;

#[test]
fn a_document_is_dated_once_by_its_birth_and_the_date_stays_through_saves_and_opening() {
    let UnixSecs(before) = UnixSecs::now();
    let mut first = Bench::new("born");
    let UnixSecs(after) = UnixSecs::now();
    let born = first.session.read().doc().meta().created.map(|at| at.unix_seconds);
    let block = first.block(Vec3 { x: 20.0, y: 20.0, z: 5.0 });
    let path = first.folder().join("born.qcad");
    assert!(matches!(first.session.file(FileRequest::SaveAs(path.clone())), FileOutcome::Started(_)));
    first.settle();
    std::thread::sleep(Duration::from_millis(1100));
    first.height(block, 6.0);
    assert!(matches!(first.session.file(FileRequest::Save), FileOutcome::Started(_)));
    first.settle();
    let after_saves = first.session.read().doc().meta().created.map(|at| at.unix_seconds);
    let bench = first.opened_next_run(path);
    let opened = bench.session.read().doc().meta().created.map(|at| at.unix_seconds);
    let in_time = born.is_some_and(|at| {
        (i64::try_from(before).unwrap_or(0)..=i64::try_from(after).unwrap_or(i64::MAX)).contains(&at)
    });
    assert!(in_time, "a new document started between {before} and {after} is dated {born:?}");
    assert_eq!(after_saves, born, "a second save a second later moved the date");
    assert_eq!(opened, born, "the file opened reads another date");
}
