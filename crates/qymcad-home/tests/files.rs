//! The file-name rule and the atomic writes: no title leaves its folder, a written file is whole, a folder is replaced
//! whole, and no temporary file stays behind.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use qymcad_home::{safe_file_stem, write_atomically, write_folder_atomically};
use qymcad_phrase::MessageKey;

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("qymcad-home").join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir).unwrap();
    }
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A title and the stem it becomes.
struct Stem {
    title: &'static str,
    stem: &'static str,
}

const STEMS: &[Stem] = &[
    Stem { title: "Bracket", stem: "Bracket" },
    Stem { title: "Кронштейн 20x20", stem: "Кронштейн 20x20" },
    Stem { title: "../../etc/passwd", stem: "_.._etc_passwd" },
    Stem { title: "a/b\\c", stem: "a_b_c" },
    Stem { title: "what?*<>|\":", stem: "what_______" },
    Stem { title: "  .hidden.  ", stem: "hidden" },
    Stem { title: "", stem: "untitled" },
    Stem { title: "...", stem: "untitled" },
    Stem { title: "tab\there", stem: "tab_here" },
    Stem { title: "CON", stem: "_CON" },
    Stem { title: "nul.txt", stem: "_nul.txt" },
    Stem { title: "console", stem: "console" },
];

#[test]
fn every_title_becomes_a_stem_that_cannot_leave_its_folder() {
    for row in STEMS {
        let stem = safe_file_stem(row.title);
        assert_eq!(stem.as_str(), row.stem, "{:?}", row.title);
        assert!(!stem.as_str().contains(['/', '\\']), "{:?}", row.title);
        assert_ne!(stem.as_str(), "..");
    }
    let long = "x".repeat(500);
    assert_eq!(safe_file_stem(&long).as_str().chars().count(), 120);
}

#[test]
fn an_atomic_write_replaces_the_file_whole_and_leaves_no_temporary_file() {
    let dir = scratch("atomic-file");
    let path = dir.join("deep").join("settings.ron");
    write_atomically(&path, b"first").unwrap();
    write_atomically(&path, b"second").unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"second");
    let names: Vec<String> = fs::read_dir(dir.join("deep"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, vec!["settings.ron".to_owned()]);
}

#[test]
fn a_folder_write_replaces_the_folder_whole_and_refuses_names_that_leave_it() {
    let dir = scratch("atomic-folder");
    let target = dir.join("pack");
    let first = BTreeMap::from([("a.svg".to_owned(), b"a".to_vec()), ("sub/b.svg".to_owned(), b"b".to_vec())]);
    write_folder_atomically(&target, &first).unwrap();
    let second = BTreeMap::from([("c.svg".to_owned(), b"c".to_vec())]);
    write_folder_atomically(&target, &second).unwrap();
    assert!(!target.join("a.svg").exists(), "the old content stayed");
    assert_eq!(fs::read(target.join("c.svg")).unwrap(), b"c");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1, "a temporary folder stayed beside the target");

    for name in ["../escape.svg", "/abs.svg", "a\\b.svg"] {
        let refusal =
            write_folder_atomically(&target, &BTreeMap::from([(name.to_owned(), b"x".to_vec())])).expect_err(name);
        let MessageKey::Builtin(key) = refusal.phrase.key else { panic!("plugin key") };
        assert_eq!(key.as_str(), "home-name-leaves-folder", "{name}");
        assert_eq!(fs::read(target.join("c.svg")).unwrap(), b"c", "a refused write touched the folder");
    }
    assert!(!dir.join("escape.svg").exists());
}
