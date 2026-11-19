//! A name typed by a person never becomes a path, and a resource is found and removed by its id: every typed title
//! makes a stem that stays in its folder, every id saved lands in the kind's folder and reads back, a file renamed by
//! hand is still found by its content, and a file outside the folder is never removed.

use std::fs;

use crate::common::{Note, note_bytes, scratch};
use crate::names_in;
use qymcad_home::{Folder, Home, Resource, ResourceBytes, ResourceId, ResourceKind, ResourceShelf, safe_file_stem};
use qymcad_phrase::{MessageKey, key};

/// A title a person typed and the stem it becomes.
struct Typed {
    title: &'static str,
    stem: &'static str,
}

/// The titles of the released checks not already in `tests/files.rs`.
const TYPED: &[Typed] = &[
    Typed { title: "..", stem: "untitled" },
    Typed { title: "/", stem: "_" },
    Typed { title: "  ", stem: "untitled" },
    Typed { title: "  ...  ", stem: "untitled" },
    Typed { title: "C:\\\\windows", stem: "C___windows" },
    Typed { title: "../../elsewhere", stem: "_.._elsewhere" },
    Typed { title: "a/b", stem: "a_b" },
    Typed { title: "a/b:c*?", stem: "a_b_c__" },
    Typed { title: "\u{2026}", stem: "\u{2026}" },
    Typed { title: "my-scheme-2", stem: "my-scheme-2" },
    Typed { title: "Профиль 20\u{d7}20", stem: "Профиль 20\u{d7}20" },
    Typed { title: "Светлая (копия)", stem: "Светлая (копия)" },
];

/// EVERY TYPED TITLE MAKES A STEM THAT STAYS IN ITS FOLDER: no separator, not `..`, not hidden, never empty, and the
/// letters of every script as typed; a template is saved as a document (`.qcad`).
#[test]
fn every_typed_title_makes_a_stem_that_stays_in_its_folder() {
    let mut failures = Vec::new();
    for row in TYPED {
        let stem = safe_file_stem(row.title);
        let text = stem.as_str();
        if text != row.stem {
            failures.push(format!("{:?} -> {text:?}, expected {:?}", row.title, row.stem));
        }
        if text.contains(['/', '\\']) || text == ".." || text.starts_with('.') || text.is_empty() {
            failures.push(format!("{:?} -> {text:?} leaves its folder or hides", row.title));
        }
    }
    if ResourceKind::Template.entries().save_extension() != Some("qcad") {
        failures.push("a template is not saved as a document".to_owned());
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Ids a person typed, saved as notes.
const TYPED_IDS: &[&str] =
    &["../../etc/passwd", "a/b\\c", "..x", "\u{2026}", "Светлая (копия)", "CON", "C:\\\\windows", "my-scheme-2"];

/// EVERY ID SAVED LANDS IN THE KIND'S FOLDER AND READS BACK: one file per id, each directly in the folder, nothing
/// written above it, and a fresh shelf finds each id at the file it was saved in.
#[test]
fn every_typed_id_is_saved_inside_the_folder_and_reads_back() {
    let root = scratch("ported-shelf-typed-ids");
    let home = Home::under(root.clone());
    let folder = home.folder(Folder::Resource(Note::KIND));
    let mut shelf: ResourceShelf<Note> = ResourceShelf::load(&home, &[]);
    let mut failures = Vec::new();
    for typed in TYPED_IDS {
        let note = Note { id: (*typed).to_owned() };
        if let Err(refusal) = shelf.save(&home, note, ResourceBytes::File(note_bytes(typed))) {
            failures.push(format!("{typed:?} was refused: {:?}", refusal.phrase.key));
        }
    }
    let reloaded: ResourceShelf<Note> = ResourceShelf::load(&home, &[]);
    for typed in TYPED_IDS {
        let id = ResourceId::new(typed).unwrap();
        match reloaded.get(&id).and_then(|shelved| shelved.source.path()) {
            Some(path) if path.parent() == Some(folder.as_path()) => {}
            Some(path) => failures.push(format!("{typed:?} was saved at {}", path.display())),
            None => failures.push(format!("{typed:?} does not read back")),
        }
    }
    if names_in(&folder).len() != TYPED_IDS.len() {
        failures.push(format!("the folder holds {:?}", names_in(&folder)));
    }
    if names_in(&root) != vec![folder.file_name().unwrap().to_string_lossy().into_owned()] {
        failures.push(format!("something was written beside the folder: {:?}", names_in(&root)));
    }
    if root.join("../etc").exists() || root.join("../../etc").exists() {
        failures.push("a typed id wrote above the home".to_owned());
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A RESOURCE IS FOUND AND REMOVED BY ITS ID, NOT ITS FILE NAME: a file renamed by hand (it came by mail) is still
/// found by its content and is the one removed; a second removal is refused; a file outside the folder carrying the
/// same id is never on the shelf and never removed.
#[test]
fn a_resource_renamed_by_hand_is_found_and_removed_by_its_id_and_nothing_outside_is_touched() {
    let root = scratch("ported-shelf-by-id");
    let home = Home::under(root.clone());
    let folder = home.folder(Folder::Resource(Note::KIND));
    let outside = root.join("outside.ron");
    fs::write(&outside, note_bytes("dark-7")).unwrap();
    let mut shelf: ResourceShelf<Note> = ResourceShelf::load(&home, &[]);
    let id = shelf.save(&home, Note { id: "dark-7".into() }, ResourceBytes::File(note_bytes("dark-7"))).unwrap();
    let saved = shelf.get(&id).and_then(|shelved| shelved.source.path()).unwrap().to_path_buf();
    let by_mail = folder.join("from-a-colleague.ron");
    fs::rename(&saved, &by_mail).unwrap();

    let mut shelf: ResourceShelf<Note> = ResourceShelf::load(&home, &[]);
    assert_eq!(shelf.get(&id).and_then(|shelved| shelved.source.path()), Some(by_mail.as_path()), "found by content");
    assert!(shelf.get(&ResourceId::new("no-such").unwrap()).is_none(), "what is not there is not there");
    shelf.remove(&home, &id).unwrap();
    assert!(!by_mail.exists(), "the file removed is not the one the resource lay in");

    let refusal = shelf.remove(&home, &id).expect_err("a second removal is refused");
    assert_eq!(refusal.phrase.key, MessageKey::Builtin(key!("home-no-such-resource")));
    let mut fresh: ResourceShelf<Note> = ResourceShelf::load(&home, &[]);
    let refusal = fresh.remove(&home, &id).expect_err("a file outside the folder is not the person's resource");
    assert_eq!(refusal.phrase.key, MessageKey::Builtin(key!("home-no-such-resource")));
    assert_eq!(fs::read(&outside).unwrap(), note_bytes("dark-7"), "a file outside the folder was touched");
}
