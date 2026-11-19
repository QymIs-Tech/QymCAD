//! A SAVE IS HONEST AND NEVER DESTROYS WORK: a failed write keeps the document dirty and says so; a write marks clean
//! exactly the revision it wrote, so an edit made while it ran stays dirty; a second save waits for the first; an
//! empty document never lands over a file holding work, and the file replaced is kept beside.

use std::fs;

use qymcad_phrase::Tone;
use qymcad_session::{Dirty, FileOutcome, FileRequest, NewKind};

use qymcad_math::Vec3;

use crate::bench::{Bench, Jobs};

/// The block every check saves: a square of 20 extruded 10.
const BLOCK: Vec3 = Vec3 { x: 20.0, y: 20.0, z: 10.0 };

/// Whether the board said something in the tone of an error or a refusal since the bench began.
fn said_a_failure(bench: &Bench) -> bool {
    bench.session.read().board().history().any(|told| matches!(told.notice.tone, Tone::Error | Tone::Refusal))
}

/// A WRITE THAT FAILS KEEPS THE DOCUMENT DIRTY AND SAYS SO: the file asked for lies under a plain file, where no
/// folder can be; after the job the document is dirty, the board says a failure, and no file is written.
#[test]
fn a_write_that_fails_keeps_the_document_dirty_and_says_so() {
    let mut bench = Bench::new("ported-save-fails");
    let _node = bench.block(BLOCK);
    let plain = bench.folder().join("not-a-folder");
    fs::write(&plain, b"a plain file").expect("a plain file");
    let path = plain.join("block.qcad");
    let _started = bench.session.file(FileRequest::SaveAs(path.clone()));
    bench.settle();
    assert_eq!(bench.session.read().dirty(), Dirty::Changed, "the work is not in a file");
    assert!(said_a_failure(&bench), "the failure is said: {:?}", bench.said());
    assert!(!path.exists(), "no file is written");
    assert_eq!(bench.session.file(FileRequest::Save), FileOutcome::NeedsPath, "the document has still no file");
}

/// A WRITE MARKS CLEAN THE REVISION IT WROTE: a parameter laid while the write is held on the workers leaves the
/// document dirty after the write lands; the file holds the revision before the parameter, as a later run opening it
/// reads; a successful save with nothing laid meanwhile leaves it clean.
#[test]
fn a_write_marks_clean_the_revision_it_wrote() {
    let mut bench = Bench::with_jobs("ported-save-snapshot", Jobs::OnWorkers);
    let _node = bench.block(BLOCK);
    let written = bench.session.read().head().key;
    let path = bench.folder().join("block.qcad");
    let hold = bench.hold_workers();
    assert!(matches!(bench.session.file(FileRequest::SaveAs(path.clone())), FileOutcome::Started(_)));
    bench.param("during", 1.0);
    drop(hold);
    bench.settle();
    assert_eq!(bench.session.read().dirty(), Dirty::Changed, "the parameter laid during the write is not in the file");
    let later = bench.opened_next_run(path.clone());
    assert_eq!(later.session.read().head().key, written, "the file holds the revision the write was asked for");
    assert!(matches!(bench.session.file(FileRequest::Save), FileOutcome::Started(_)));
    bench.settle();
    assert_eq!(bench.session.read().dirty(), Dirty::Clean, "a write with nothing laid meanwhile");
}

/// A SECOND SAVE WAITS FOR THE FIRST: a document with a file saved twice while the first write is held - the second
/// is queued, not started beside it; both land and the document is clean with its file written.
#[test]
fn a_second_save_waits_for_the_first() {
    let mut bench = Bench::with_jobs("ported-save-queued", Jobs::OnWorkers);
    let _node = bench.block(BLOCK);
    let path = bench.folder().join("block.qcad");
    assert!(matches!(bench.session.file(FileRequest::SaveAs(path.clone())), FileOutcome::Started(_)));
    bench.settle();
    bench.param("a", 1.0);
    let hold = bench.hold_workers();
    assert!(matches!(bench.session.file(FileRequest::Save), FileOutcome::Started(_)), "the first save");
    bench.param("b", 2.0);
    assert_eq!(bench.session.file(FileRequest::Save), FileOutcome::Queued, "the second save");
    drop(hold);
    bench.settle();
    assert_eq!(bench.session.read().dirty(), Dirty::Clean, "both landed, the second wrote the last revision");
    assert!(path.is_file());
}

/// AN EMPTY DOCUMENT NEVER LANDS OVER WORK, AND THE FILE REPLACED IS KEPT BESIDE: a block saved; a new empty assembly
/// saved over its file is refused in words and the file is byte for byte as it was; an empty assembly saved where no
/// file is, and saved again over that empty file, is written; a second save of work keeps the file it replaced as
/// `<name>.bak`, which holds the first save's bytes.
#[test]
fn an_empty_document_never_lands_over_work_and_the_file_replaced_is_kept() {
    let mut bench = Bench::new("ported-save-guard");
    let _node = bench.block(BLOCK);
    let path = bench.folder().join("block.qcad");
    assert!(matches!(bench.session.file(FileRequest::SaveAs(path.clone())), FileOutcome::Started(_)));
    bench.settle();
    let first = fs::read(&path).expect("the first save");
    bench.param("w", 40.0);
    assert!(matches!(bench.session.file(FileRequest::Save), FileOutcome::Started(_)));
    bench.settle();
    let mut kept = path.clone().into_os_string();
    kept.push(".bak");
    assert_eq!(fs::read(&kept).ok().as_deref(), Some(first.as_slice()), "the file replaced is kept beside");
    let full = fs::read(&path).expect("the second save");

    assert_eq!(bench.session.file(FileRequest::New(NewKind::Assembly)), FileOutcome::Done, "a new empty assembly");
    bench.settle();
    let _refused = bench.session.file(FileRequest::SaveAs(path.clone()));
    bench.settle();
    assert_eq!(fs::read(&path).ok().as_deref(), Some(full.as_slice()), "the file of work is as it was");
    assert!(said_a_failure(&bench), "the refusal is said: {:?}", bench.said());

    let empty = bench.folder().join("empty.qcad");
    for pass in ["where no file is", "over the empty file"] {
        let _started = bench.session.file(FileRequest::SaveAs(empty.clone()));
        bench.settle();
        assert!(empty.is_file(), "an empty assembly saved {pass}");
        assert_eq!(bench.session.read().dirty(), Dirty::Clean, "{pass}");
    }
}
