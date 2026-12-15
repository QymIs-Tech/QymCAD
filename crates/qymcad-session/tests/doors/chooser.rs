//! THE FILE CHOOSER: wanted once, after the question about unsaved work; closed with nothing chosen it frees the
//! leaving; and it opens in the folder of the person's work - the document's own, or the last export's of THIS
//! document, never a folder of another document.

use std::path::PathBuf;

use qymcad_io::FormatId;
use qymcad_rebuild::ExportTarget;
use qymcad_session::{
    Choice, ChooserFor, ChooserStart, ChosenFile, Dirty, ExportAsk, FileOutcome, FileRequest, FilesExportAsk,
    MeshDetail, NamedBytes, NewKind, ShownNames, UnsavedAnswer,
};

use qymcad_math::Vec3;

use crate::bench::Bench;

/// A CHOOSER IS WANTED ONCE, AFTER THE QUESTION, AND NOTHING CHOSEN FREES IT: a Choose of a file to open over a dirty
/// document asks first and wants no chooser while it asks; answered "do not save", the chooser is wanted once and
/// only once; closed with nothing chosen, the leaving ends, no chooser is wanted again and the document stays as it
/// was, dirty; chosen again and answered with a file, the file opens without a second question.
#[test]
fn a_chooser_is_wanted_once_after_the_question_and_nothing_chosen_frees_it() {
    let mut bench = Bench::new("ported-chooser-once");
    let _node = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let saved = bench.folder().join("block.qcad");
    assert!(matches!(bench.session.file(FileRequest::SaveAs(saved.clone())), FileOutcome::Started(_)));
    bench.settle();
    bench.param("w", 1.0);
    let key = bench.session.read().head().key;

    let asked = bench.session.file(FileRequest::Choose(Choice::Open));
    assert!(matches!(asked, FileOutcome::Asking(_)), "{asked:?}");
    assert_eq!(bench.session.take_chooser(), None, "no chooser while the question is open");
    let _cleared = bench.session.unsaved(UnsavedAnswer::Discard);
    assert_eq!(bench.session.take_chooser(), Some(Choice::Open), "the chooser wanted after the answer");
    assert_eq!(bench.session.take_chooser(), None, "and wanted once");
    let closed = bench.session.file(FileRequest::Chosen(ChosenFile { choice: Choice::Open, path: None }));
    assert_eq!(closed, FileOutcome::Done, "nothing chosen");
    assert_eq!(bench.session.take_chooser(), None, "the leaving ended");
    assert_eq!(bench.session.read().head().key, key, "the document stays");
    assert_eq!(bench.session.read().dirty(), Dirty::Changed, "and stays dirty");

    assert!(matches!(bench.session.file(FileRequest::Choose(Choice::Open)), FileOutcome::Asking(_)));
    let _cleared = bench.session.unsaved(UnsavedAnswer::Discard);
    assert_eq!(bench.session.take_chooser(), Some(Choice::Open));
    let chosen = bench.session.file(FileRequest::Chosen(ChosenFile { choice: Choice::Open, path: Some(saved) }));
    assert!(matches!(chosen, FileOutcome::Started(_)), "the file opens without a second question: {chosen:?}");
    bench.settle();
    assert_eq!(bench.session.read().dirty(), Dirty::Clean, "the file opened");
}

/// One row of the folder a chooser opens in: what was done to the document, what the chooser is for, where it starts.
struct Row {
    what: &'static str,
    wanted: ChooserFor,
    start: ChooserStart,
}

/// THE FOLDER A CHOOSER OPENS IN: a document never saved offers no folder and no name for Save As or an export; a
/// saved one offers its own folder and its name; after an export, an export offers that export's folder first; a new
/// document does not inherit the folder of the last export of the one it replaced; opening and importing leave the
/// folder to the system.
///
/// The bare file name (`a_bare_file_name_offers_no_folder`) is not reachable through the session: every path a save
/// takes is the path the chooser answered.
#[test]
fn a_chooser_opens_in_the_folder_of_this_documents_work() {
    let mut bench = Bench::new("ported-chooser-folder");
    let _node = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let step = ChooserFor::Export { extension: "step".to_owned(), stem: None };
    let none = ChooserStart::default();
    let mut faults = Vec::new();
    let mut check = |bench: &Bench, rows: &[Row]| {
        for row in rows {
            let got = bench.session.read().chooser_start(row.wanted.clone());
            if got != row.start {
                faults.push(format!("{} / {:?}: {got:?}, expected {:?}", row.what, row.wanted, row.start));
            }
        }
    };
    check(
        &bench,
        &[
            Row { what: "never saved", wanted: ChooserFor::SaveAs, start: none.clone() },
            Row { what: "never saved", wanted: step.clone(), start: none.clone() },
            Row { what: "never saved", wanted: ChooserFor::Open, start: none.clone() },
        ],
    );
    let plate = bench.folder().join("plate");
    std::fs::create_dir_all(&plate).expect("a folder of the document");
    assert!(matches!(bench.session.file(FileRequest::SaveAs(plate.join("plate.qcad"))), FileOutcome::Started(_)));
    bench.settle();
    let own =
        |folder: &PathBuf, name: &str| ChooserStart { folder: Some(folder.clone()), file_name: Some(name.into()) };
    check(
        &bench,
        &[
            Row { what: "saved", wanted: ChooserFor::SaveAs, start: own(&plate, "plate.qcad") },
            Row { what: "saved", wanted: step.clone(), start: own(&plate, "plate.step") },
            Row {
                what: "saved, one part",
                wanted: ChooserFor::Export {
                    extension: "step".to_owned(),
                    stem: Some(qymcad_home::safe_file_stem("Torso_Head_Ear")),
                },
                start: own(&plate, "Torso_Head_Ear.step"),
            },
            Row { what: "saved", wanted: ChooserFor::Import, start: none.clone() },
        ],
    );
    let out = bench.folder().join("out");
    std::fs::create_dir_all(&out).expect("a folder of exports");
    let ask = ExportAsk {
        target: ExportTarget::Everything,
        format: FormatId::Stl,
        to: out.join("plate.stl"),
        names: ShownNames::default(),
        detail: MeshDetail::AsShown,
    };
    assert!(matches!(bench.session.file(FileRequest::Export(ask)), FileOutcome::Started(_)));
    bench.settle();
    check(&bench, &[Row { what: "after an export", wanted: step.clone(), start: own(&out, "plate.step") }]);
    let programs = bench.folder().join("programs");
    let folder = |folder: &PathBuf| ChooserStart { folder: Some(folder.clone()), file_name: None };
    let into = Row { what: "a folder after an export", wanted: ChooserFor::ExportFolder, start: folder(&out) };
    check(&bench, &[into]);
    let files = vec![NamedBytes { name: "01.nc".to_owned(), bytes: b"M30".to_vec() }];
    let ask = FilesExportAsk { files, folder: programs.clone() };
    assert!(matches!(bench.session.file(FileRequest::ExportFiles(ask)), FileOutcome::Started(_)));
    bench.settle();
    let again = Row { what: "the folder written into", wanted: ChooserFor::ExportFolder, start: folder(&programs) };
    check(&bench, &[again]);
    assert_eq!(bench.session.file(FileRequest::New(NewKind::Part)), FileOutcome::Done, "a clean document left");
    bench.settle();
    check(&bench, &[Row { what: "another document", wanted: step.clone(), start: none }]);
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
