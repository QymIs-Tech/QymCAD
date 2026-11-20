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

/// A name typed into the chooser of Save As, and the file it must land in.
struct Named {
    /// What the person typed.
    typed: &'static str,
    /// The file on the disk.
    lands: &'static str,
}

/// THE FILE OF A PROJECT IS A `.qcad` FILE WHATEVER NAME WAS TYPED: a name with no extension, or another one, gets
/// `.qcad` after the whole name, as the professional programs name it; a name ending in `.qcad`, in any case, stays
/// as it is. The file lands under that name, nothing lands under the name typed, the next run opens it, and a Save
/// after an edit writes the same file. Reported behaviour: Save and Save As wrote the project under the bare name,
/// and the file was not known as a project after.
#[test]
fn a_project_saved_under_any_name_is_a_qcad_file_that_opens_and_saves_again() {
    let table = [
        Named { typed: "chosen", lands: "chosen.qcad" },
        Named { typed: "chosen.qcad", lands: "chosen.qcad" },
        Named { typed: "chosen.QCAD", lands: "chosen.QCAD" },
        Named { typed: "chosen.step", lands: "chosen.step.qcad" },
        Named { typed: "filter.v2", lands: "filter.v2.qcad" },
        Named { typed: "chosen.", lands: "chosen.qcad" },
    ];
    for (row, named) in table.iter().enumerate() {
        let mut bench = Bench::new(&format!("save-named-{row}"));
        bench.param("a", 1.0);
        let typed = bench.folder().join(named.typed);
        let lands = bench.folder().join(named.lands);
        let asked = bench.session.file(FileRequest::SaveAs(typed.clone()));
        assert!(matches!(asked, FileOutcome::Started(_)), "{}: the Save As", named.typed);
        bench.settle();
        assert!(lands.is_file(), "{}: {} is written", named.typed, named.lands);
        assert!(typed == lands || !typed.exists(), "{}: nothing is written under the name typed", named.typed);
        assert_eq!(bench.session.read().file().path.as_deref(), Some(lands.as_path()), "{}: the file", named.typed);
        let mut next = bench.opened_next_run(lands.clone());
        assert_eq!(next.session.read().file().path.as_deref(), Some(lands.as_path()), "{}: opened", named.typed);
        next.param("b", 2.0);
        assert!(matches!(next.session.file(FileRequest::Save), FileOutcome::Started(_)), "{}: the Save", named.typed);
        next.settle();
        assert_eq!(next.session.read().dirty(), qymcad_session::Dirty::Clean, "{}: saved", named.typed);
        assert_eq!(next.session.read().file().path.as_deref(), Some(lands.as_path()), "{}: the same file", named.typed);
    }
}

/// A TEMPLATE SAVED UNDER ANY NAME IS A `.qcad` FILE: the same names as a project, through Save Template.
#[test]
fn a_template_saved_under_any_name_is_a_qcad_file() {
    let table = [
        Named { typed: "plate", lands: "plate.qcad" },
        Named { typed: "plate.qcad", lands: "plate.qcad" },
        Named { typed: "plate.step", lands: "plate.step.qcad" },
    ];
    for (row, named) in table.iter().enumerate() {
        let mut bench = Bench::new(&format!("template-named-{row}"));
        bench.param("a", 1.0);
        let typed = bench.folder().join(named.typed);
        let lands = bench.folder().join(named.lands);
        let asked = bench.session.file(FileRequest::SaveTemplate(typed.clone()));
        assert!(matches!(asked, FileOutcome::Started(_)), "{}: the Save Template", named.typed);
        bench.settle();
        assert!(lands.is_file(), "{}: {} is written", named.typed, named.lands);
        assert!(typed == lands || !typed.exists(), "{}: nothing is written under the name typed", named.typed);
    }
}

/// A NAME TYPED WITHOUT ITS EXTENSION WRITES OVER NO FILE UNASKED: the chooser asked about writing over `chosen`, not
/// over `chosen.qcad`; where that file is there already the Save As is refused in words, the file stays as it was,
/// and the document keeps no file. Chosen by its full name, the file is written over, as the chooser confirmed it.
#[test]
fn a_name_typed_without_its_extension_writes_over_no_file_unasked() {
    let mut bench = Bench::new("save-named-taken");
    bench.param("a", 1.0);
    let taken = bench.folder().join("chosen.qcad");
    std::fs::write(&taken, b"kept").expect("a file there already");
    let asked = bench.session.file(FileRequest::SaveAs(bench.folder().join("chosen")));
    assert!(matches!(asked, FileOutcome::Refused(_)), "the bare name over a file there: {asked:?}");
    bench.settle();
    assert_eq!(std::fs::read(&taken).expect("the file"), b"kept", "the file there stays as it was");
    assert_eq!(bench.session.read().file().path, None, "the document keeps no file");
    let full = bench.session.file(FileRequest::SaveAs(taken.clone()));
    assert!(matches!(full, FileOutcome::Started(_)), "the full name: {full:?}");
    bench.settle();
    assert_ne!(std::fs::read(&taken).expect("the file"), b"kept", "chosen by its full name, it is written over");
}
