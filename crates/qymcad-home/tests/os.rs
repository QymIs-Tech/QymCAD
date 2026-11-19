//! The door to the operating system: one command per system opens anything, and the recording stand-in starts and
//! puts up nothing, writes down every question, and hands its answer to the chooser that asked.

use std::path::PathBuf;

use qymcad_home::{Answered, Chooser, Chosen, FileAsk, Os, OsTarget, Platform, Recording, command_for};
use qymcad_phrase::{Notice, Phrase, Tone, key};

#[test]
fn every_platform_opens_files_folders_and_pages_with_its_one_command() {
    let targets = [
        OsTarget::File { path: PathBuf::from("/x/a.qcad") },
        OsTarget::Folder { path: PathBuf::from("/x") },
        OsTarget::Page { url: "https://cad.qymis.tech/help/en/index".to_owned() },
    ];
    for platform in Platform::ALL {
        let want = match platform {
            Platform::Linux => "xdg-open",
            Platform::Windows => "explorer",
            Platform::Mac => "open",
        };
        for target in &targets {
            let command = command_for(target, platform);
            assert_eq!(command.program, want);
            assert_eq!(command.args.len(), 1, "{target:?}");
        }
    }
}

#[test]
fn a_recording_starts_nothing_and_answers_the_chooser_that_asked() {
    let os = Recording::new();
    os.open(&OsTarget::Folder { path: PathBuf::from("/x") }).unwrap();
    assert_eq!(os.opened(), vec![OsTarget::Folder { path: PathBuf::from("/x") }]);

    assert_eq!(os.answer(Chosen::Nothing), Answered::NobodyAsked);
    let ask =
        FileAsk { chooser: Chooser::Save, folder: None, file_name: Some("a.ron".to_owned()), filters: Vec::new() };
    let answer = os.choose(ask.clone());
    assert!(answer.try_recv().is_err(), "the chooser answered before the run did");
    assert_eq!(os.answer(Chosen::Path(PathBuf::from("/x/a.ron"))), Answered::Sent);
    assert_eq!(answer.try_recv().unwrap(), Chosen::Path(PathBuf::from("/x/a.ron")));
    assert_eq!(os.asked(), vec![ask]);

    let message = Notice { tone: Tone::Error, phrase: Phrase::new(key!("start-failed")) };
    os.tell(message.clone());
    assert_eq!(os.told(), vec![message]);
}
