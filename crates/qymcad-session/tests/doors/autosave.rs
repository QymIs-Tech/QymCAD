//! The autosave: beside the file of a document with one, `<name>.autosave.qcad`, as the released program wrote it; in
//! the run's own folder for a document never saved; written when its period has passed and the document holds work
//! not written, never twice for one revision, said on the status line with the hour of the person's clock, and removed
//! by a normal Save.

use std::path::Path;
use std::time::{Duration, Instant};

use qymcad_doc::{FeatureField, FeatureValue, ValueInput, ValueKey};
use qymcad_io::{ReadLimits, read_bundle};
use qymcad_ops::{OpRequest, SetValue, ValueOp};
use qymcad_phrase::{Arg, MessageKey};
use qymcad_session::{Dialog, Dirty, FileOutcome, FileRequest, GestureStep, OpOutcome, beside};
use qymcad_settings::{AutosaveEvery, GeneralSettings};

use qymcad_math::Vec3;

use crate::bench::Bench;

/// The settings of a check: the autosave every `every`.
fn every(every: AutosaveEvery) -> GeneralSettings {
    GeneralSettings { autosave: every, ..GeneralSettings::default() }
}

/// A bench whose document has a file, and the file.
struct Saved {
    bench: Bench,
    path: std::path::PathBuf,
}

/// A bench whose document has the file `proj.qcad` in the bench's folder.
fn saved_bench(name: &str) -> Saved {
    let mut bench = Bench::new(name);
    let path = bench.folder().join("proj.qcad");
    assert!(matches!(bench.session.file(FileRequest::SaveAs(path.clone())), FileOutcome::Started(_)), "the save");
    bench.settle();
    Saved { bench, path }
}

/// One tick `ahead` of now and the jobs it started landed.
fn tick_ahead(bench: &mut Bench, ahead: Duration) {
    let _tick = bench.session.tick(Instant::now() + ahead);
    bench.settle();
}

/// When the file at `path` was last written.
fn written(path: &Path) -> std::time::SystemTime {
    std::fs::metadata(path).and_then(|m| m.modified()).expect("the file is there")
}

/// AN EDIT WRITES AN AUTOSAVE BESIDE THE FILE, it reads back as a project, the same revision is not written twice, and
/// a normal Save removes it.
#[test]
fn an_autosave_is_written_beside_the_file_once_per_revision_and_a_save_removes_it() {
    let Saved { mut bench, path } = saved_bench("autosave-beside");
    bench.session.settings_changed(every(AutosaveEvery::Seconds(60)));
    bench.param("a", 1.0);
    tick_ahead(&mut bench, Duration::from_secs(90));
    let auto = beside(&path);
    assert_eq!(auto, path.with_file_name("proj.autosave.qcad"), "the name of the autosave");
    assert_eq!(bench.session.read().autosave_file(), auto, "the autosave the session names");
    let bytes = std::fs::read(&auto).expect("the autosave was written beside the file");
    assert!(read_bundle(&bytes, &ReadLimits::STANDARD).is_ok(), "the autosave does not read as a project");
    let first = written(&auto);
    tick_ahead(&mut bench, Duration::from_secs(400));
    assert_eq!(written(&auto), first, "the same revision was written again");
    assert!(matches!(bench.session.file(FileRequest::Save), FileOutcome::Started(_)), "the save");
    bench.settle();
    assert!(!auto.exists(), "after Save the autosave is still there");
    assert!(path.is_file(), "the project was not written");
}

/// AN AUTOSAVE WAITS FOR A GESTURE TO END, BUT NOT FOR EVER: work not written and the period passed under an open
/// gesture, nothing is written beside its frames; once two periods have passed it is written though the gesture is
/// open. Reported behaviour: beside an imported engine a sketch went slow now and then - the whole bundle, its file and
/// its bodies, was written while the drawing was dragged.
#[test]
fn an_autosave_waits_for_an_open_gesture_for_one_period_more() {
    let Saved { mut bench, path } = saved_bench("autosave-gesture");
    bench.session.settings_changed(every(AutosaveEvery::Seconds(60)));
    let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 5.0 });
    let key = ValueKey::Feature(FeatureValue { node: block, field: FeatureField::Distance });
    let dragged = OpRequest::Value(ValueOp::SetValue(SetValue { key, input: ValueInput::Literal(7.0) }));
    assert_eq!(bench.session.gesture(GestureStep::Begin(dragged)), OpOutcome::Pending, "GUARD: the gesture is open");
    tick_ahead(&mut bench, Duration::from_secs(90));
    assert!(!beside(&path).exists(), "an autosave was written under the gesture after one period");
    tick_ahead(&mut bench, Duration::from_secs(130));
    assert!(beside(&path).exists(), "nothing was written though two periods have passed");
}

/// AN AUTOSAVE CARRIES THE CACHE OF ITS REVISION, as a save does:
/// a block made after the file was saved is autosaved with the derived data of the
/// head and the shape of its body, so taking it back opens from the cache instead of building the timeline again.
/// Red before: the autosave was written with no cache.
#[test]
fn an_autosave_carries_the_cache_of_its_revision() {
    let Saved { mut bench, path } = saved_bench("autosave-cache");
    bench.session.settings_changed(every(AutosaveEvery::Seconds(60)));
    let _block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 5.0 });
    tick_ahead(&mut bench, Duration::from_secs(90));
    let bytes = std::fs::read(beside(&path)).expect("the autosave was written beside the file");
    let read = read_bundle(&bytes, &ReadLimits::STANDARD).expect("the autosave reads as a project");
    let cache = read.cache.expect("the autosave carries no cache");
    let head = bench.session.read().head().key;
    assert!(
        qymcad_rebuild::Derived::from_cache(&cache.derived.bytes, &head).is_ok(),
        "the cache is of another revision"
    );
    assert_eq!(cache.blobs.blobs.len(), 1, "the shapes the cache holds");
}

/// THE STATUS LINE TELLS THE HOUR OF THE PERSON'S CLOCK when an autosave was written: "Auto-saved (14:28)" in UTC+3, not
/// the hour of UTC. The minute is read on both sides of the write, so a write across a minute passes.
#[test]
fn the_autosave_is_said_with_the_hour_of_the_persons_clock() {
    let Saved { mut bench, .. } = saved_bench("autosave-said");
    bench.session.settings_changed(every(AutosaveEvery::Seconds(60)));
    bench.param("a", 1.0);
    let before = qymcad_home::UnixSecs::now().local_hh_mm();
    tick_ahead(&mut bench, Duration::from_secs(90));
    let after = qymcad_home::UnixSecs::now().local_hh_mm();
    let read = bench.session.read();
    let said = read
        .board()
        .history()
        .map(|told| &told.notice.phrase)
        .find(|phrase| matches!(&phrase.key, MessageKey::Builtin(key) if key.as_str() == "io-autosaved"));
    let said = said.expect("the autosave was not said");
    let Some(Arg::Text(time)) = said.args.iter().find(|arg| arg.name == "time").map(|arg| &arg.value) else {
        panic!("the autosave was said without its time: {said:?}")
    };
    assert!(*time == before || *time == after, "the autosave is said at {time}, the clock read {before} .. {after}");
}

/// THE PERIOD OF THE SETTINGS IS OBEYED AND ZERO TURNS IT OFF: with ninety seconds passed, "never" writes nothing,
/// a period of 600 s writes nothing yet, a period of 60 s writes.
#[test]
fn the_autosave_period_is_obeyed_and_a_period_of_zero_turns_it_off() {
    let Saved { mut bench, path } = saved_bench("autosave-period");
    let auto = beside(&path);
    bench.param("a", 1.0);
    let mut ahead = Duration::ZERO;
    for (setting, writes) in
        [(AutosaveEvery::Never, false), (AutosaveEvery::Seconds(600), false), (AutosaveEvery::Seconds(60), true)]
    {
        bench.session.settings_changed(every(setting));
        ahead += Duration::from_secs(90);
        tick_ahead(&mut bench, ahead);
        assert_eq!(auto.exists(), writes, "{setting:?} with 90 s passed");
    }
}

/// A DOCUMENT NEVER SAVED AUTOSAVES INTO THE RUN'S OWN FOLDER, one file per run, never into a fixed file every run
/// shares.
#[test]
fn a_document_never_saved_autosaves_into_the_folder_of_its_run() {
    let mut bench = Bench::new("autosave-unsaved");
    bench.session.settings_changed(every(AutosaveEvery::Seconds(60)));
    bench.param("a", 1.0);
    tick_ahead(&mut bench, Duration::from_secs(90));
    let read = bench.session.read();
    let auto = read.autosave_file();
    let folder = read.home().folder(qymcad_home::Folder::Autosave).join(read.run().as_str());
    assert!(auto.starts_with(&folder), "{} is not in the folder of the run {}", auto.display(), folder.display());
    assert!(auto.is_file(), "the autosave of a document never saved was not written");
}

/// The run of `bench` ended without closing - the program fell - after an edit whose autosave was written beside the
/// file: the next run opens the file. Returns the next run and the file, as a bench saved there.
fn fell_after_an_edit(name: &str) -> Saved {
    let Saved { mut bench, path } = saved_bench(name);
    bench.session.settings_changed(every(AutosaveEvery::Seconds(60)));
    // the autosave is newer than the file by the clock of the disk, which counts whole seconds
    std::thread::sleep(Duration::from_millis(1100));
    bench.param("a", 1.0);
    tick_ahead(&mut bench, Duration::from_secs(90));
    assert!(beside(&path).is_file(), "setup: the autosave is written beside the file");
    let mut next = bench.next_run();
    drop(bench);
    assert!(matches!(next.session.file(FileRequest::Open(path.clone())), FileOutcome::Started(_)), "the opening");
    next.settle();
    Saved { bench: next, path }
}

/// AFTER A FALL THE NEXT RUN OFFERS THE WORK BACK: the file opened, the autosave newer than it is offered as a dialog
/// (the person's decision: an offer to open or discard, not a line of the status bar a later line overwrites), and
/// taken back it is the document with the edit, unsaved, carrying the file it belonged to.
#[test]
fn after_a_fall_the_autosave_newer_than_the_file_is_offered_and_taken_back() {
    let Saved { bench: mut next, path } = fell_after_an_edit("autosave-offered");
    let offer = next.session.read().dialogs().iter().find_map(|d| match d {
        Dialog::Recovery(offer) => Some(offer.clone()),
        Dialog::Unsaved(_) | Dialog::SeatLost(_) => None,
    });
    let Some(offer) = offer else { panic!("no offer of the autosave: {:?}", next.session.read().dialogs()) };
    assert_eq!(
        offer.manifest.document.as_deref(),
        Some(path.as_path()),
        "the offer names the file the work belongs to"
    );
    assert!(next.session.read().doc().params().is_empty(), "setup: the file opened holds no parameter");
    let _taken = next.session.file(FileRequest::Recover(offer));
    next.settle();
    let read = next.session.read();
    assert_eq!(read.doc().params().len(), 1, "the work of the autosave is not in the document taken back");
    assert_eq!(read.dirty(), Dirty::Changed, "the work taken back is not in the file: it is unsaved");
    assert_eq!(
        read.file().path.as_deref(),
        Some(path.as_path()),
        "the document taken back carries the file it belonged to"
    );
    assert!(read.dialogs().is_empty(), "the offer stays after it was answered: {:?}", read.dialogs());
}

/// AN OFFER DISCARDED IS GONE: the autosave is removed, the file opened stays as it is, and the next opening offers
/// nothing.
#[test]
fn an_autosave_discarded_is_not_offered_again() {
    let Saved { bench: mut next, path } = fell_after_an_edit("autosave-discarded");
    let offer = next.session.read().dialogs().iter().find_map(|d| match d {
        Dialog::Recovery(offer) => Some(offer.clone()),
        Dialog::Unsaved(_) | Dialog::SeatLost(_) => None,
    });
    let Some(offer) = offer else { panic!("no offer of the autosave") };
    let _gone = next.session.file(FileRequest::DiscardRecovery(offer));
    next.settle();
    assert!(next.session.read().dialogs().is_empty(), "the offer stays after it was discarded");
    assert!(next.session.read().doc().params().is_empty(), "discarding changed the document opened");
    assert!(matches!(next.session.file(FileRequest::Open(path)), FileOutcome::Started(_)), "the opening again");
    next.settle();
    assert!(
        next.session.read().dialogs().is_empty(),
        "a discarded autosave is offered again: {:?}",
        next.session.read().dialogs()
    );
}

/// AN AUTOSAVE ASKED FOR AT ONCE holds the last edit, whatever the period says and with the autosave off; asked again
/// with nothing done since, none is written; asked of a document whose work is in its file, none is written either.
#[test]
fn an_autosave_asked_for_at_once_holds_the_last_edit_whatever_the_period() {
    let mut faults = Vec::new();
    for (name, period) in [("autosave-now", AutosaveEvery::Seconds(600)), ("autosave-now-off", AutosaveEvery::Never)] {
        let Saved { mut bench, path } = saved_bench(name);
        bench.session.settings_changed(every(period));
        let auto = beside(&path);
        bench.session.autosave_now();
        bench.settle();
        if auto.is_file() {
            faults.push(format!("{period:?}: work that is in its file is autosaved"));
        }
        bench.param("a", 1.0);
        bench.session.autosave_now();
        bench.settle();
        let Ok(bytes) = std::fs::read(&auto) else {
            faults.push(format!("{period:?}: no autosave was written"));
            continue;
        };
        let held = read_bundle(&bytes, &ReadLimits::STANDARD).expect("the autosave reads");
        if held.document.params.len() != 1 {
            faults.push(format!("{period:?}: the autosave has not the last edit"));
        }
        let first = written(&auto);
        std::thread::sleep(Duration::from_millis(1100));
        bench.session.autosave_now();
        bench.settle();
        if written(&auto) != first {
            faults.push(format!("{period:?}: the same work is autosaved twice"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// AN AUTOSAVE ASKED FOR WITH NOTHING TO WRITE IS ANSWERED: with the autosave off, the edit made afterwards is not
/// written until it is asked for again.
#[test]
fn an_autosave_asked_for_with_nothing_to_write_leaves_the_next_edit_to_the_clock() {
    let Saved { mut bench, path } = saved_bench("autosave-now-clean");
    bench.session.settings_changed(every(AutosaveEvery::Never));
    bench.session.autosave_now();
    bench.settle();
    bench.param("a", 1.0);
    bench.settle();
    assert!(!beside(&path).is_file(), "an edit is autosaved with the autosave off");
}

/// AN AUTOSAVE WAITED FOR IS ON THE DISK WHEN THE CALL ENDS, no frame after it: the last edit, made while the save of
/// the one before still runs.
#[test]
fn an_autosave_waited_for_is_on_the_disk_with_no_frame_after_it() {
    let Saved { mut bench, path } = saved_bench("autosave-waited");
    bench.session.settings_changed(every(AutosaveEvery::Never));
    bench.param("a", 1.0);
    let _saving = bench.session.file(FileRequest::Save);
    bench.param("b", 2.0);
    bench.session.autosave_waited(Duration::from_secs(60));
    let bytes = std::fs::read(beside(&path)).expect("the autosave is written");
    let held = read_bundle(&bytes, &ReadLimits::STANDARD).expect("the autosave reads");
    assert_eq!(held.document.params.len(), 2, "the autosave has not the last edit");
}
