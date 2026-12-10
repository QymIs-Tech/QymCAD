//! THE FILE OPENED LAST STAYS OPEN: a project of one block saved as `first.qcad` and of two blocks as `second.qcad`;
//! the first is opened through a named pipe that holds its bytes back until the probe lets them through - before the
//! second file is opened, or after the second was opened and landed, so the load asked first lands last. Either way
//! the document open is the second file, its path the second's, and a save leaves the first file as it was.
//! Reported behaviour: a copy of a project opened under another name saved into the file it was copied from - the
//! load of the project the program started with landed after the copy's.

#![cfg(unix)]

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use qymcad_math::Vec3;
use qymcad_session::{FileOutcome, FileRequest};

use crate::bench::{Bench, Jobs};

/// How long the probe waits for a load to land: the loads of a project of two blocks take well under a second.
const PATIENCE: Duration = Duration::from_secs(60);

/// A project of `blocks` blocks saved at `path`.
fn saved(name: &str, blocks: usize, path: &Path) {
    let mut bench = Bench::new(name);
    for k in 0..blocks {
        let side = 10.0 + 5.0 * f64::from(u32::try_from(k).expect("a few blocks"));
        bench.block(Vec3 { x: side, y: side, z: side });
    }
    assert!(matches!(bench.session.file(FileRequest::SaveAs(path.to_path_buf())), FileOutcome::Started(_)));
    bench.settle();
}

/// The document open: how many nodes it holds and the path it is saved to.
#[derive(Debug, PartialEq, Eq)]
struct OpenNow {
    nodes: usize,
    path: Option<PathBuf>,
}

/// The document open in `bench`.
fn open_now(bench: &Bench) -> OpenNow {
    let read = bench.session.read();
    OpenNow { nodes: read.doc().timeline().len(), path: read.file().path.clone() }
}

/// Ticks `bench` until `done` holds of it.
fn tick_until(bench: &mut Bench, done: impl Fn(&Bench) -> bool, what: &str) {
    let until = Instant::now() + PATIENCE;
    while !done(bench) {
        assert!(Instant::now() < until, "{what} did not happen in {PATIENCE:?}");
        let _tick = bench.session.tick(Instant::now());
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// When the load of the first file, held by the pipe, lands.
#[derive(Clone, Copy, Debug)]
enum Lands {
    /// After the second file was opened and landed: the load asked first lands last.
    AfterTheSecond,
    /// Before the second file is opened.
    BeforeTheSecond,
}

/// Lets the pipe at `pipe` give `bytes`: the load reading it has opened it, so opening it for writing does not wait.
fn give(pipe: &Path, bytes: &[u8]) {
    let mut to = fs::OpenOptions::new().write(true).open(pipe).expect("the pipe opens for writing");
    to.write_all(bytes).expect("the bytes go through the pipe");
}

/// Ticks `bench` until no job runs: the load let go lands too, as nothing.
fn every_job_ended(bench: &mut Bench) {
    let until = Instant::now() + PATIENCE;
    while !bench.session.tick(Instant::now()).running.is_empty() {
        assert!(Instant::now() < until, "the jobs did not end in {PATIENCE:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_file_opened_last_stays_open_and_takes_the_save_whichever_load_lands_last() {
    for lands in [Lands::AfterTheSecond, Lands::BeforeTheSecond] {
        let mut bench = Bench::with_jobs(&format!("opened-last-{lands:?}"), Jobs::OnWorkers);
        let folder = bench.folder();
        let first = folder.join("first.qcad");
        let second = folder.join("second.qcad");
        saved(&format!("opened-last-first-{lands:?}"), 1, &first);
        saved(&format!("opened-last-second-{lands:?}"), 2, &second);
        let wanted = {
            let mut look = Bench::new(&format!("opened-last-look-{lands:?}"));
            assert!(matches!(look.session.file(FileRequest::Open(second.clone())), FileOutcome::Started(_)));
            look.settle();
            open_now(&look).nodes
        };
        let pipe = folder.join("held.qcad");
        let made = Command::new("mkfifo").arg(&pipe).status().expect("mkfifo runs");
        assert!(made.success(), "GUARD: a named pipe is made");
        let bytes = fs::read(&first).expect("the first file");
        let first_load = bench.session.file(FileRequest::Open(pipe.clone()));
        assert!(matches!(first_load, FileOutcome::Started(_)), "GUARD {lands:?}: the first load starts");
        if matches!(lands, Lands::BeforeTheSecond) {
            give(&pipe, &bytes);
            tick_until(&mut bench, |b| open_now(b).path.as_deref() == Some(pipe.as_path()), "the first file landing");
        }
        let second_load = bench.session.file(FileRequest::Open(second.clone()));
        assert!(matches!(second_load, FileOutcome::Started(_)), "GUARD {lands:?}: the second load starts");
        if matches!(lands, Lands::AfterTheSecond) {
            tick_until(&mut bench, |b| open_now(b).path.as_deref() == Some(second.as_path()), "the second landing");
            give(&pipe, &bytes);
        }
        every_job_ended(&mut bench);
        let now = open_now(&bench);
        assert_eq!(now, OpenNow { nodes: wanted, path: Some(second.clone()) }, "{lands:?}: the second file is open");
        let before = fs::read(&first).expect("the first file");
        assert!(matches!(bench.session.file(FileRequest::Save), FileOutcome::Started(_)), "{lands:?}: saved");
        bench.settle();
        assert_eq!(before, fs::read(&first).expect("the first file"), "{lands:?}: the first file is left as it was");
    }
}
