//! Saving: a Save asked while a Save As of a document never saved still runs goes to the file the Save As writes, as
//! the released program took the path at once; it waits for the running write instead of asking for a name again.

use qymcad_session::{FileOutcome, FileRequest};

use crate::bench::{Bench, Jobs};

/// SAVE WHILE SAVE AS RUNS: the document has no file yet, the person chose one and pressed Save again before the write
/// landed. Reported behaviour: the second Save asked for a name again
/// (`NeedsPath`), where the released program queued it to the file just chosen.
#[test]
fn a_save_while_save_as_runs_waits_for_it_and_writes_the_same_file() {
    let mut bench = Bench::with_jobs("save-while-save-as", Jobs::OnWorkers);
    bench.param("a", 1.0);
    let path = bench.folder().join("chosen.qcad");
    let hold = bench.hold_workers();
    assert!(matches!(bench.session.file(FileRequest::SaveAs(path.clone())), FileOutcome::Started(_)), "the Save As");
    assert_eq!(bench.session.file(FileRequest::Save), FileOutcome::Queued, "the Save asked while the Save As runs");
    drop(hold);
    bench.settle();
    let read = bench.session.read();
    assert_eq!(read.file().path.as_deref(), Some(path.as_path()), "the document's file");
    assert_eq!(read.dirty(), qymcad_session::Dirty::Clean, "the document after both writes");
    assert!(path.is_file(), "the file is written");
}
