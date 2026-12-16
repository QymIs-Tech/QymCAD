//! The words of the files: what the status line tells after a save, a save as, an open, a new part or assembly, a
//! template written or started from, an autosave and a failure of each is said with the keys of the released window's
//! catalogue and their arguments, so the person reads the same words as in the released program.

use std::time::{Duration, Instant};

use qymcad_phrase::{Arg, MessageKey};
use qymcad_session::{FileRequest, NewKind};
use qymcad_settings::{AutosaveEvery, GeneralSettings};

use crate::bench::Bench;

/// What the board told since it had told `seen` notices: each as its key and its arguments, a text argument with its
/// text, a phrase argument with its key.
fn told_since(bench: &Bench, seen: u64) -> Vec<String> {
    let read = bench.session.read();
    read.board()
        .told_since(seen)
        .map(|told| {
            let phrase = &told.notice.phrase;
            let key = match &phrase.key {
                MessageKey::Builtin(key) => key.as_str().to_owned(),
                MessageKey::Plugin(key) => key.key.clone(),
            };
            let args = phrase.args.iter().map(|arg| match &arg.value {
                Arg::Text(text) => format!("{}={text}", arg.name),
                Arg::Phrase(inner) => format!("{}=<{:?}>", arg.name, inner.key),
                Arg::Count(_) | Arg::Length(_) | Arg::Angle(_) | Arg::Number(_) | Arg::Clock(_) | Arg::List(_) => {
                    format!("{}={:?}", arg.name, arg.value)
                }
            });
            std::iter::once(key).chain(args).collect::<Vec<_>>().join(" ")
        })
        .collect()
}

/// `request` handed to the session and its jobs landed; what the board told meanwhile.
fn said_by(bench: &mut Bench, request: FileRequest) -> Vec<String> {
    let seen = bench.session.read().board().told();
    let _outcome = bench.session.file(request);
    bench.settle();
    told_since(bench, seen)
}

/// The key a line of [`told_since`] starts with.
fn keys(lines: &[String]) -> Vec<&str> {
    lines.iter().filter_map(|line| line.split(' ').next()).collect()
}

/// THE STEPS OF THE FILES SAY THE RELEASED WORDS: "Saving: X…" and "The project is saved: X" for a save and a save as,
/// "The project is loaded." for an open, "A new project." and "New assembly" for the two News, "Template written: X"
/// and "New document from the template "T"" for a template, "Auto-saving…" and "Auto-saved (hh:mm)" for an autosave.
#[test]
fn the_files_say_the_words_of_the_released_window() {
    let mut bench = Bench::new("words-of-files");
    bench.param("a", 1.0);
    let path = bench.folder().join("proj.qcad");
    let shown = path.display().to_string();

    let saved = vec![format!("io-saving-path path={shown}"), format!("io-project-saved path={shown}")];
    assert_eq!(said_by(&mut bench, FileRequest::SaveAs(path.clone())), saved, "a save as");
    bench.param("b", 1.0);
    assert_eq!(said_by(&mut bench, FileRequest::Save), saved, "a save");
    assert_eq!(said_by(&mut bench, FileRequest::Open(path)), vec!["io-project-loaded".to_owned()], "an open");
    assert_eq!(said_by(&mut bench, FileRequest::New(NewKind::Part)), vec!["g-new-project".to_owned()], "a new part");
    let assembly = said_by(&mut bench, FileRequest::New(NewKind::Assembly));
    assert_eq!(assembly, vec!["g-new-assembly".to_owned()], "a new assembly");

    let template = bench.folder().join("Bracket.qcad");
    let written = vec![format!("tpl-saved path={}", template.display())];
    assert_eq!(said_by(&mut bench, FileRequest::SaveTemplate(template.clone())), written, "a template written");
    let started = said_by(&mut bench, FileRequest::New(NewKind::FromTemplate(template)));
    assert_eq!(started, vec!["tpl-new-from name=Bracket".to_owned()], "a new document from a template");

    bench
        .session
        .settings_changed(GeneralSettings { autosave: AutosaveEvery::Seconds(60), ..GeneralSettings::default() });
    bench.param("c", 1.0);
    let seen = bench.session.read().board().told();
    let _tick = bench.session.tick(Instant::now() + Duration::from_secs(90));
    bench.settle();
    assert_eq!(keys(&told_since(&bench, seen)), vec!["io-autosaving", "io-autosaved"], "an autosave");
}

/// A FILE STEP THAT FAILED says the released words around the refusal: "Could not open the project: …", "Could not
/// open the template: …", "Could not save: …".
#[test]
fn a_failed_file_step_says_the_words_of_the_released_window() {
    let mut bench = Bench::new("words-of-failures");
    let missing = bench.folder().join("missing.qcad");
    assert_eq!(keys(&said_by(&mut bench, FileRequest::Open(missing.clone()))), vec!["io-open-error"], "an open");
    let template = said_by(&mut bench, FileRequest::New(NewKind::FromTemplate(missing)));
    assert_eq!(keys(&template), vec!["tpl-open-failed"], "a template");
    bench.param("a", 1.0);
    let nowhere = bench.folder().join("not-a-folder.txt");
    std::fs::write(&nowhere, b"a file where a folder is asked").expect("a file in the way");
    let save = said_by(&mut bench, FileRequest::SaveAs(nowhere.join("proj.qcad")));
    assert_eq!(keys(&save), vec!["io-saving-path", "io-save-error"], "a save");
}
