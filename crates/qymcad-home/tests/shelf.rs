//! The shelf contract over a temporary home: built-ins first, the person's files after, conflicts marked and never
//! dropped, every unreadable file rejected with words, saves that never overwrite another file, removals that never
//! touch a built-in.

mod common;

use std::fs;
use std::path::Path;

use common::{Note, note_bytes, scratch};
use qymcad_home::{
    BuiltIn, Conflict, Folder, Home, Resource, ResourceBytes, ResourceId, ResourceKind, ResourceName, ResourceShelf,
    Source,
};
use qymcad_phrase::{Key, MessageKey};

#[path = "shelf/shelf_names.rs"]
mod shelf_names;
#[path = "shelf/writes.rs"]
mod writes;

/// The names of the entries directly in `folder`, sorted.
pub(crate) fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .expect("the folder reads")
        .map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// A built-in resource: its name on the shelf and the id its note carries.
#[derive(Clone, Copy)]
struct Shipped<'a> {
    name: &'a str,
    id: &'a str,
}

fn built_in(shipped: Shipped<'_>) -> BuiltIn {
    BuiltIn { name: ResourceName::new(shipped.name).unwrap(), bytes: ResourceBytes::File(note_bytes(shipped.id)) }
}

fn id(text: &str) -> ResourceId {
    ResourceId::new(text).unwrap()
}

fn key_of(why: &qymcad_phrase::Phrase) -> Key {
    let MessageKey::Builtin(key) = why.key else { panic!("a plugin key in a refusal of the home crate") };
    key
}

/// A user file and what the shelf makes of it.
struct Row {
    file: &'static str,
    content: &'static [u8],
    want: Want,
}

/// What a file becomes on the shelf.
enum Want {
    Taken { id: &'static str, conflict: Expect },
    Rejected { key: &'static str },
    Unseen,
}

/// The conflict a taken file is marked with.
enum Expect {
    Clean,
    WithBuiltIn,
    WithUser { other: &'static str },
}

const ROWS: &[Row] = &[
    Row { file: "a-mine.ron", content: b"id: mine", want: Want::Taken { id: "mine", conflict: Expect::Clean } },
    Row { file: "b-dark.ron", content: b"id: dark", want: Want::Taken { id: "dark", conflict: Expect::WithBuiltIn } },
    Row {
        file: "c-mine-again.ron",
        content: b"id: mine",
        want: Want::Taken { id: "mine", conflict: Expect::WithUser { other: "a-mine.ron" } },
    },
    Row { file: "d-broken.ron", content: b"not a note", want: Want::Rejected { key: "test-not-a-note" } },
    Row { file: "e-not-text.ron", content: &[0xff, 0xfe, 0x00], want: Want::Rejected { key: "test-not-text" } },
    Row {
        file: "f-huge.ron",
        content: b"id: huge                                                                                  x",
        want: Want::Rejected { key: "home-too-big" },
    },
    Row { file: "g-other.txt", content: b"id: other", want: Want::Unseen },
    Row { file: ".hidden.ron", content: b"id: hidden", want: Want::Unseen },
];

#[test]
fn every_user_file_is_taken_marked_or_rejected_and_built_ins_come_first() {
    let root = scratch("shelf-table");
    let home = Home::under(root.clone());
    let folder = home.folder(Folder::Resource(ResourceKind::Scheme));
    fs::create_dir_all(&folder).unwrap();
    for row in ROWS {
        fs::write(folder.join(row.file), row.content).unwrap();
    }
    let shelf: ResourceShelf<Note> = ResourceShelf::load(
        &home,
        &[built_in(Shipped { name: "dark", id: "dark" }), built_in(Shipped { name: "bad", id: "" })],
    );

    assert_eq!(shelf.items[0].source, Source::BuiltIn, "the built-in comes first");
    assert_eq!(shelf.items[0].item.id, "dark");
    assert!(shelf.rejected.iter().any(|r| r.path == Path::new("bad")), "a built-in that does not read is listed");

    for row in ROWS {
        let path = folder.join(row.file);
        let shelved = shelf.items.iter().find(|s| s.source.path() == Some(path.as_path()));
        let rejected = shelf.rejected.iter().find(|r| r.path == path);
        match &row.want {
            Want::Taken { id: want_id, conflict } => {
                let shelved = shelved.unwrap_or_else(|| panic!("{} is not on the shelf", row.file));
                assert_eq!(shelved.item.id, *want_id, "{}", row.file);
                let want = match conflict {
                    Expect::Clean => Conflict::None,
                    Expect::WithBuiltIn => Conflict::SameIdAsBuiltIn,
                    Expect::WithUser { other } => Conflict::SameIdAsUser { other: folder.join(other) },
                };
                assert_eq!(shelved.conflict, want, "{}", row.file);
            }
            Want::Rejected { key } => {
                let rejected = rejected.unwrap_or_else(|| panic!("{} is not rejected", row.file));
                assert_eq!(key_of(&rejected.why).as_str(), *key, "{}", row.file);
            }
            Want::Unseen => assert!(shelved.is_none() && rejected.is_none(), "{} was looked at", row.file),
        }
    }

    assert_eq!(shelf.get(&id("dark")).unwrap().source, Source::BuiltIn, "the built-in is the one used");
    assert_eq!(shelf.get(&id("mine")).unwrap().source.path(), Some(folder.join("a-mine.ron").as_path()));
}

#[test]
fn a_save_writes_a_file_that_reads_back_and_never_overwrites_another() {
    let root = scratch("shelf-save");
    let home = Home::under(root);
    let folder = home.folder(Folder::Resource(ResourceKind::Scheme));
    fs::create_dir_all(&folder).unwrap();
    // A file whose stem is the new id's but whose content is another resource: the save must not take its name.
    fs::write(folder.join("fresh.ron"), note_bytes("someone-else")).unwrap();
    let mut shelf: ResourceShelf<Note> = ResourceShelf::load(&home, &[built_in(Shipped { name: "dark", id: "dark" })]);

    let saved = shelf.save(&home, Note { id: "fresh".into() }, ResourceBytes::File(note_bytes("fresh"))).unwrap();
    assert_eq!(saved, id("fresh"));
    assert_eq!(fs::read(folder.join("fresh.ron")).unwrap(), note_bytes("someone-else"), "the other file is kept");
    assert_eq!(fs::read(folder.join("fresh-2.ron")).unwrap(), note_bytes("fresh"));

    // A second save of the same id rewrites its own file.
    shelf.save(&home, Note { id: "fresh".into() }, ResourceBytes::File(b"id: fresh ".to_vec())).unwrap();
    assert_eq!(fs::read(folder.join("fresh-2.ron")).unwrap(), b"id: fresh ".to_vec());
    assert!(!folder.join("fresh-3.ron").exists());

    let reloaded: ResourceShelf<Note> = ResourceShelf::load(&home, &[]);
    assert!(reloaded.get(&id("fresh")).is_some(), "what was saved reads back");
}

/// A save the shelf refuses, and the key it says.
struct Refused {
    item: &'static str,
    bytes: &'static [u8],
    key: &'static str,
}

const REFUSED: &[Refused] = &[
    Refused { item: "dark", bytes: b"id: dark", key: "home-built-in-kept" },
    Refused { item: "one", bytes: b"id: two", key: "home-bytes-not-the-item" },
    Refused { item: "one", bytes: b"garbage", key: "test-not-a-note" },
    Refused {
        item: "big",
        bytes: b"id: big                                                                                     x",
        key: "home-too-big",
    },
];

#[test]
fn every_refused_save_says_why_and_writes_nothing() {
    let root = scratch("shelf-refused");
    let home = Home::under(root);
    let folder = home.folder(Folder::Resource(ResourceKind::Scheme));
    let mut shelf: ResourceShelf<Note> = ResourceShelf::load(&home, &[built_in(Shipped { name: "dark", id: "dark" })]);
    for row in REFUSED {
        let refusal = shelf
            .save(&home, Note { id: row.item.into() }, ResourceBytes::File(row.bytes.to_vec()))
            .expect_err(row.key);
        assert_eq!(key_of(&refusal.phrase).as_str(), row.key);
    }
    assert!(!folder.exists() || fs::read_dir(&folder).unwrap().next().is_none(), "a refused save wrote a file");
}

/// A file brought in from outside the folders, in order, and the key of its refusal; none for one taken.
struct Imported {
    /// What the file holds; none for a path with no file.
    bytes: Option<&'static [u8]>,
    refused: Option<&'static str>,
}

const IMPORTED: &[Imported] = &[
    Imported { bytes: Some(b"id: fresh"), refused: None },
    Imported { bytes: Some(b"id: fresh "), refused: Some("home-import-id-held") },
    Imported { bytes: Some(b"id: dark"), refused: Some("home-built-in-kept") },
    Imported { bytes: Some(b"garbage"), refused: Some("test-not-a-note") },
    Imported {
        bytes: Some(b"id: big                                                                                     x"),
        refused: Some("home-too-big"),
    },
    Imported { bytes: None, refused: Some("home-read-failed") },
    Imported { bytes: Some(b"id: other"), refused: None },
];

#[test]
fn a_file_imported_is_written_into_the_folder_and_every_refused_one_names_its_path_and_writes_nothing() {
    let root = scratch("shelf-import");
    let home = Home::under(root.join("home"));
    let outside = root.join("outside");
    fs::create_dir_all(&outside).unwrap();
    let folder = home.folder(Folder::Resource(ResourceKind::Scheme));
    let mut shelf: ResourceShelf<Note> = ResourceShelf::load(&home, &[built_in(Shipped { name: "dark", id: "dark" })]);
    let mut taken = Vec::new();
    for (place, row) in IMPORTED.iter().enumerate() {
        let path = outside.join(format!("brought-{place}.ron"));
        if let Some(bytes) = row.bytes {
            fs::write(&path, bytes).unwrap();
        }
        let before = if folder.exists() { names_in(&folder) } else { Vec::new() };
        match (shelf.import(&home, &path), row.refused) {
            (Ok(id), None) => taken.push(id),
            (Err(refusal), Some(key)) => {
                assert_eq!(key_of(&refusal.phrase).as_str(), key, "row {place}");
                assert_eq!(refusal.path.as_deref(), Some(path.as_path()), "row {place}: the refusal names no path");
                assert_eq!(names_in(&folder), before, "row {place}: a refused import wrote a file");
            }
            (outcome, wanted) => panic!("row {place}: {outcome:?}, wanted the refusal {wanted:?}"),
        }
    }
    assert_eq!(taken, vec![id("fresh"), id("other")]);
    let reloaded: ResourceShelf<Note> = ResourceShelf::load(&home, &[]);
    for one in &taken {
        assert!(reloaded.get(one).is_some(), "{one:?} imported is not read back from the folder");
    }
}

#[test]
fn a_removal_takes_the_persons_file_and_never_a_built_in() {
    let root = scratch("shelf-remove");
    let home = Home::under(root);
    let folder = home.folder(Folder::Resource(ResourceKind::Scheme));
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("dark.ron"), note_bytes("dark")).unwrap();
    let mut shelf: ResourceShelf<Note> = ResourceShelf::load(&home, &[built_in(Shipped { name: "dark", id: "dark" })]);
    assert_eq!(shelf.items[1].conflict, Conflict::SameIdAsBuiltIn);

    shelf.remove(&home, &id("dark")).unwrap();
    assert!(!folder.join("dark.ron").exists(), "the person's file in conflict is removed");
    let refusal = shelf.remove(&home, &id("dark")).unwrap_err();
    assert_eq!(key_of(&refusal.phrase).as_str(), "home-built-in-kept");
    let refusal = shelf.remove(&home, &id("nothing")).unwrap_err();
    assert_eq!(key_of(&refusal.phrase).as_str(), "home-no-such-resource");
    assert_eq!(shelf.items.len(), 1);
}

#[test]
fn a_portable_home_reads_and_writes_the_library_beside_the_program_only() {
    let root = scratch("shelf-portable");
    let beside = root.join("program");
    let home = Home::under(root.join("user")).portable_beside(beside.clone());
    assert_eq!(home.folder(Folder::Resource(ResourceKind::LibraryPart)), beside.join("library").join("parts"));
    assert_eq!(home.folder(Folder::Resource(ResourceKind::Scheme)), root.join("user").join("schemes"));
    assert!(home.is_portable_for(ResourceKind::LibraryCategory));
    assert!(!home.is_portable_for(ResourceKind::Template));
}

#[test]
fn a_note_reads_the_same_through_both_readers() {
    let name = ResourceName::new("x").unwrap();
    let plain = Note::read(ResourceBytes::File(note_bytes("x"))).unwrap();
    let named = Note::read_named(&name, ResourceBytes::File(note_bytes("x"))).unwrap();
    assert_eq!(plain, named);
}
