//! THE NOTES OF THE DISK IMAGE: one per language of `i18n/`, each leading to "Open Anyway", a new language bringing
//! its own and a language without one stopping the build.

use super::{
    Deps, Seal, Signer, bundle, disk_image, file_name, image, languages, repo_i18n, said, sandbox, written_notes,
};
use std::fs;

/// THE FIRST LAUNCH GOES THROUGH SYSTEM SETTINGS. With a signature that verifies, macOS refuses the first
/// launch and then offers "Open Anyway" under Privacy & Security; the notes lead there. Reported behaviour:
/// the notes sent the reader to Terminal and `xattr -cr`, the way round a broken signature, now outdated.
#[test]
fn the_notes_lead_to_open_anyway_not_to_a_terminal() {
    let dir = sandbox("notes", Deps::Rpath, Seal::Holds);
    let out = bundle(&dir, Signer::AdHoc);
    assert!(out.status.success(), "the script refused:\n{}", said(&out));

    let en = fs::read_to_string(dir.join("dist/README/README.txt")).expect("the English note is written");
    for step in ["Privacy & Security", "Open Anyway", "Applications"] {
        assert!(en.contains(step), "the English note does not name {step:?}:\n{en}");
    }
    // The other three are named and written in alphabets this file does not spell out, so each is held to the
    // English one's shape: the same four steps, Touch ID, the menu path written with `->`, and the system's
    // button names in English beside its own words - the note's language says nothing of the system's.
    let notes: Vec<String> =
        written_notes(&dir).iter().map(|p| fs::read_to_string(p).expect("a note is readable")).collect();
    assert_eq!(notes.len(), languages(&repo_i18n()).len(), "a note per language of the program");
    for text in &notes {
        for step in ["  1. ", "  2. ", "  3. ", "  4. ", "Touch ID", " -> ", "Privacy & Security", "Open Anyway"] {
            assert!(text.contains(step), "a note lacks {step:?}:\n{text}");
        }
        assert!(
            !text.contains("xattr") && !text.contains("Terminal"),
            "a note still sends the reader to a terminal:\n{text}"
        );
        // The disk image is the one package, so the note installs from it and names no archive.
        assert!(
            text.contains("(.dmg)") && !text.contains(".zip"),
            "a note does not install from the disk image alone:\n{text}"
        );
        assert!(
            text.contains("Apple Silicon") && !text.contains("{ $"),
            "a note was written with its processor left unsaid:\n{text}"
        );
    }
}

/// EVERY LANGUAGE OF THE PROGRAM CARRIES ITS NOTE. The first launch is refused on every mac, and a person who
/// reads only their own language must find the steps in it: each folder of `i18n/` holds one note for the disk
/// image in its `macos/`, named in its own language, with the processor left to the script. No two languages
/// share a name - the notes lie side by side in one folder.
#[test]
fn every_language_has_a_note_for_the_disk_image() {
    let found = languages(&repo_i18n());
    assert!(found.len() >= 4, "i18n/ holds {} languages", found.len());
    let mut names = Vec::new();
    for language in &found {
        assert_eq!(
            language.notes.len(),
            1,
            "i18n/{}/macos/ must hold one note, it holds {:?}",
            language.code,
            language.notes
        );
        let text = fs::read_to_string(&language.notes[0]).expect("the note is readable");
        assert!(
            text.contains("{ $machine }"),
            "i18n/{}/macos/ does not name the processor through {{ $machine }}:\n{text}",
            language.code
        );
        names.push(file_name(&language.notes[0]));
    }
    let mut unique = names.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), names.len(), "two languages name their notes alike: {names:?}");
}

/// THE FOLDER OF NOTES HOLDS ONE PER LANGUAGE, named as the language names it. The window shows one folder
/// however many languages there are; what is inside it is what `i18n/` holds, note for note.
#[test]
fn the_readme_folder_holds_a_note_per_language() {
    let dir = sandbox("readme", Deps::Rpath, Seal::Holds);
    let out = bundle(&dir, Signer::AdHoc);
    assert!(out.status.success(), "the script refused:\n{}", said(&out));

    let mut held: Vec<String> =
        image(&dir).lines().filter_map(|l| l.strip_prefix("f README/")).map(str::to_string).collect();
    held.sort();
    let mut wanted: Vec<String> =
        languages(&repo_i18n()).iter().flat_map(|l| l.notes.iter().map(|n| file_name(n))).collect();
    wanted.sort();
    assert_eq!(held, wanted, "the README folder of the image is not the notes of i18n/");
}

/// A NEW LANGUAGE BRINGS ITS NOTE BY ITSELF. A translation that adds `i18n/<code>/macos/<name>.txt` finds its note
/// in the image with the processor written in, and nothing in the script, the layout or the picture is edited.
#[test]
fn a_language_added_to_i18n_brings_its_note() {
    let dir = sandbox("new_language", Deps::Rpath, Seal::Holds);
    let note = "QymCAD - macOS ({ $machine }).\n\nAbra la imagen de disco (.dmg).\n";
    fs::create_dir_all(dir.join("i18n/es/macos")).expect("the sandbox is writable");
    fs::write(dir.join("i18n/es/macos/LÉAME.txt"), note).expect("the note is written");
    let out = bundle(&dir, Signer::AdHoc);
    assert!(out.status.success(), "the script refused:\n{}", said(&out));

    assert!(
        image(&dir).lines().any(|l| l == "f README/LÉAME.txt"),
        "the new language's note is not in the image:\n{}",
        image(&dir)
    );
    let text = fs::read_to_string(dir.join("dist/README/LÉAME.txt")).expect("the new note is written");
    assert_eq!(
        text, "QymCAD - macOS (Apple Silicon).\n\nAbra la imagen de disco (.dmg).\n",
        "the note did not come over as written, with the processor in"
    );
}

/// A LANGUAGE WITHOUT ITS NOTE STOPS THE BUILD, in words. A release with a language whose reader finds nothing
/// to read is the one the notes exist to prevent; so is a language with two, of which the window shows both.
#[test]
fn a_language_without_one_note_is_refused() {
    let dir = sandbox("no_note", Deps::Rpath, Seal::Holds);
    fs::create_dir_all(dir.join("i18n/es")).expect("the sandbox is writable");
    let out = bundle(&dir, Signer::AdHoc);
    assert!(!out.status.success(), "a language without a note was packed:\n{}", said(&out));
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("i18n/es/"),
        "the refusal did not name the language:\n{}",
        said(&out)
    );
    assert!(!disk_image(&dir).exists(), "a disk image was made with a language left unexplained");
}
