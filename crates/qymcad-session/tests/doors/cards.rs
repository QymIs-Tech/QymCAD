//! THE CARD OF WORK IN FLIGHT SAYS WHAT THE RELEASED CARD SAID: a file brought in is "Importing STL..." by its format
//! and the person may let it go, as a file being opened; a file let go leaves nothing running, nothing landed, and says
//! so, and its reading stops on the way. A rebuild of one block among four runs quietly under
//! "Rebuilding 1 node(s)..."; a rebuild of everything holds the window under "Rebuilding the model".

use std::time::Instant;

use qymcad_jobs::{JobId, JobKind, Presence};
use qymcad_math::Vec3;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_session::{FileOutcome, FileRequest, ImportFrom, Slate};

use crate::bench::{Bench, Jobs};
use crate::import::block_stl;

/// The job `id` among the work the window shows, its kind and what its card says.
fn shown(bench: &Bench, id: JobId) -> Option<Shown> {
    bench
        .session
        .read()
        .running()
        .into_iter()
        .find(|job| job.id == id)
        .map(|job| Shown { kind: job.kind, label: job.label })
}

/// What a card showed of a file being read and of it let go.
struct Seen {
    card: Option<Shown>,
    dropped: bool,
    after_drop: Option<Shown>,
}

/// A job as the window shows it.
#[derive(Debug, PartialEq)]
struct Shown {
    kind: JobKind,
    label: Phrase,
}

#[test]
fn a_file_brought_in_is_carded_by_its_format_and_let_go_leaves_nothing() {
    let mut bench = Bench::with_jobs("card-import", Jobs::OnWorkers);
    let file = block_stl(&bench.folder());
    let before = bench.session.read().state().key;
    let seen = {
        // the workers held, the file waits to be read while the card is read and the file let go
        let _hold = bench.hold_workers();
        let FileOutcome::Started(id) = bench.session.file(crate::bench::import_of(ImportFrom::File(file))) else {
            panic!("the import did not start")
        };
        Seen { card: shown(&bench, id), dropped: bench.session.drop_read(id), after_drop: shown(&bench, id) }
    };
    let said = bench.said().join("; ");
    bench.settle();
    let Seen { card, dropped, after_drop } = seen;
    let want = Shown {
        kind: JobKind::Import,
        label: Phrase::new(key!("g-import-mesh")).with("format", Arg::Text("STL".to_owned())),
    };
    assert_eq!(card, Some(want), "the card of a mesh brought in");
    assert!(dropped, "the import running was not let go");
    assert_eq!(after_drop, None, "the import let go still shows");
    assert!(said.contains("in-import-cancelled"), "the import let go says nothing: {said}");
    assert!(bench.session.read().pending().is_none(), "the file let go waits for an answer");
    assert_eq!(bench.session.read().state().key, before, "the file let go landed");
}

/// What the pipe below is written by, bytes.
#[cfg(unix)]
const PIPE_PIECE: usize = 1 << 20;
/// How many pieces it is written at most: past any one step of a reading.
#[cfg(unix)]
const PIPE_PIECES: usize = 128;

/// THE READING OF A FILE LET GO STOPS ON THE WAY: a STEP file given through a pipe is read as it is written, and let
/// go, its reader closes the pipe, which the writer hears as a broken one before all of it is written. Reported
/// behaviour: Cancel of an import left the file read to its end, the memory and the kernel held for as long.
#[cfg(unix)]
#[test]
fn a_file_let_go_while_it_is_read_is_read_no_further() {
    use std::io::Write as _;

    let mut bench = Bench::with_jobs("card-import-stop", Jobs::OnWorkers);
    let path = bench.folder().join("long.step");
    let made = std::process::Command::new("mkfifo").arg(&path).status().expect("mkfifo runs");
    assert!(made.success(), "GUARD: no pipe was made");
    let before = bench.session.read().state().key;
    let FileOutcome::Started(id) = bench.session.file(crate::bench::import_of(ImportFrom::File(path.clone()))) else {
        panic!("the import did not start")
    };
    // the pipe opens once its reader does
    let mut pipe = std::fs::OpenOptions::new().write(true).open(&path).expect("the pipe opens");
    let piece = vec![b' '; PIPE_PIECE];
    pipe.write_all(&piece).expect("GUARD: the file is being read");
    assert!(bench.session.drop_read(id), "the import running was not let go");
    let broken = (0..PIPE_PIECES).find(|_| pipe.write_all(&piece).is_err());
    drop(pipe);
    bench.settle();
    assert!(broken.is_some(), "the file let go was read to its end, {PIPE_PIECES} pieces past the Cancel");
    assert_eq!(bench.session.read().state().key, before, "the file let go landed");
}

#[test]
fn a_file_being_opened_may_be_let_go_and_leaves_the_document_as_it_was() {
    let mut first = Bench::with_jobs("card-load", Jobs::OnWorkers);
    let _block = first.block(Vec3 { x: 20.0, y: 20.0, z: 5.0 });
    let path = first.folder().join("block.qcad");
    assert!(matches!(first.session.file(FileRequest::SaveAs(path.clone())), FileOutcome::Started(_)));
    first.settle();
    let mut bench = first.next_run();
    let seen = {
        let _hold = bench.hold_workers();
        let FileOutcome::Started(id) = bench.session.file(FileRequest::Open(path)) else {
            panic!("the open did not start")
        };
        Seen { card: shown(&bench, id), dropped: bench.session.drop_read(id), after_drop: shown(&bench, id) }
    };
    bench.settle();
    let Seen { card, dropped, after_drop } = seen;
    let kind = card.map(|job| job.kind);
    assert_eq!(kind, Some(JobKind::Load), "GUARD: the file being opened shows");
    assert!(dropped, "the file being opened was not let go");
    assert_eq!(after_drop, None, "the file let go still shows");
    assert_eq!(bench.session.read().slate(), Slate::Blank, "the file let go was opened");
}

/// A rebuild in flight as the window shows it: how it is present and what it says.
#[derive(Debug, PartialEq)]
struct Rebuilding {
    presence: Presence,
    label: Phrase,
}

/// Which rebuild a row asks for.
#[derive(Clone, Copy, Debug)]
enum Asked {
    /// The height of the last of four blocks.
    LastBlock,
    /// Everything built again.
    Everything,
}

/// A row: the rebuild asked for and how it must show.
struct Row {
    asked: Asked,
    want: Rebuilding,
}

#[test]
fn a_rebuild_is_quiet_for_a_few_nodes_and_holds_the_window_for_the_model() {
    let quiet = Phrase::new(key!("io-rebuilding-quiet")).with("n", Arg::count(1));
    let rows = [
        Row { asked: Asked::LastBlock, want: Rebuilding { presence: Presence::Quiet, label: quiet } },
        Row {
            asked: Asked::Everything,
            want: Rebuilding { presence: Presence::Loud, label: Phrase::new(key!("io-rebuilding")) },
        },
    ];
    let mut failures = Vec::new();
    for Row { asked, want } in rows {
        let mut bench = Bench::with_jobs(&format!("card-rebuild-{asked:?}"), Jobs::OnWorkers);
        let blocks: Vec<_> = (1..=4).map(|k| bench.block(Vec3 { x: 10.0 * f64::from(k), y: 20.0, z: 5.0 })).collect();
        bench.settle();
        match asked {
            Asked::LastBlock => bench.height(blocks[3], 6.0),
            Asked::Everything => bench.session.rebuild_everything(),
        }
        let got = {
            let _hold = bench.hold_workers();
            let _started = bench.session.tick(Instant::now());
            let running = bench.session.read().running();
            running
                .into_iter()
                .find(|job| job.kind == JobKind::Rebuild)
                .map(|job| Rebuilding { presence: job.presence, label: job.label })
        };
        bench.settle();
        if got.as_ref() != Some(&want) {
            failures.push(format!("{asked:?}: the rebuild shows {got:?}, not {want:?}"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn a_leaving_answered_save_waits_for_its_write_and_says_so_until_it_lands() {
    let mut bench = Bench::with_jobs("card-save-wait", Jobs::OnWorkers);
    let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 5.0 });
    let path = bench.folder().join("block.qcad");
    assert!(matches!(bench.session.file(FileRequest::SaveAs(path)), FileOutcome::Started(_)));
    bench.settle();
    bench.height(block, 6.0);
    bench.settle();
    let before = bench.session.read().save_waited_for();
    let waited = {
        let _hold = bench.hold_workers();
        let asked = bench.session.file(FileRequest::New(qymcad_session::NewKind::Part));
        assert!(matches!(asked, FileOutcome::Asking(_)), "GUARD: leaving dirty work asks first: {asked:?}");
        let _saving = bench.session.unsaved(qymcad_session::UnsavedAnswer::Save);
        bench.session.read().save_waited_for().map(|job| Shown { kind: job.kind, label: job.label })
    };
    bench.settle();
    let after = bench.session.read().save_waited_for();
    let want = Shown { kind: JobKind::Save, label: Phrase::new(key!("io-saving")) };
    assert!(before.is_none(), "a save is waited for before any leaving: {before:?}");
    assert_eq!(waited, Some(want), "the leaving answered Save does not wait for its write");
    assert!(after.is_none(), "the leaving still waits after the write landed: {after:?}");
}
