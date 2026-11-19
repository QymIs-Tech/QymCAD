//! The folders of a home: every folder lies under the root a check gives, the settings and machine files are apart,
//! and two runs never share an autosave; a `library` folder beside the executable makes the home portable.

use std::path::PathBuf;

use qymcad_home::{Folder, Home, Portability, ResourceKind, RunId, UnixSecs};

#[test]
fn every_folder_of_a_home_under_a_root_lies_under_that_root() {
    let root = PathBuf::from("/checks/home");
    let home = Home::under(root.clone());
    let mut folders =
        vec![Folder::Config, Folder::Data, Folder::Cache, Folder::Crashes, Folder::Reports, Folder::Autosave];
    folders.extend(ResourceKind::ALL.into_iter().map(Folder::Resource));
    for folder in folders {
        assert!(home.folder(folder).starts_with(&root), "{folder:?}");
    }
    assert_eq!(home.folder(Folder::Config), home.folder(Folder::Data), "one folder, not a config beside a data");
    assert_eq!(home.folder(Folder::Resource(ResourceKind::LibraryPart)), root.join("library").join("parts"));
    assert_ne!(home.settings_file(), home.machine_file());
}

/// TWO RUNS ARE NAMED APART, so each keeps the autosave of its document never saved in a folder of its own (the
/// session's `run_folder`). Reported behaviour: every running copy of the program autosaved its unnamed document
/// into one fixed file, and each overwrote the others.
#[test]
fn two_runs_started_a_second_apart_are_named_apart() {
    let started = UnixSecs(1_700_000_000);
    assert_ne!(RunId::of_this_process(started), RunId::of_this_process(UnixSecs(started.0 + 1)));
}

#[test]
fn the_folder_of_this_user_carries_the_programs_name_never_the_last_part_of_the_id() {
    let Ok(home) = Home::of_this_user() else { return };
    let root = home.root().to_string_lossy().to_lowercase();
    assert!(root.contains("qymcad"), "{root}");
    assert!(!home.root().components().any(|c| c.as_os_str() == "cad"), "{root}");
}

/// A fresh folder of the check under the build's folder of temporary files, named `name`.
fn fresh_folder(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("qymcad-home-portable").join(name);
    let _gone = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("the folder of the check");
    path
}

#[test]
fn a_library_folder_beside_the_executable_makes_the_home_portable() {
    let exe = fresh_folder("marked");
    std::fs::create_dir_all(exe.join("library")).expect("the library folder");
    let home = Home::under(fresh_folder("marked-home")).portable_if_marked(Some(exe.clone()));
    assert!(
        matches!(home.portability(), Portability::Portable { beside_exe } if *beside_exe == exe),
        "a library beside the executable left the home {:?}",
        home.portability()
    );
    assert!(home.is_portable_for(ResourceKind::LibraryPart), "the parts library of a portable home is not beside it");
}

#[test]
fn no_library_folder_beside_the_executable_leaves_the_home_installed() {
    let home = Home::under(fresh_folder("unmarked-home")).portable_if_marked(Some(fresh_folder("unmarked")));
    assert_eq!(home.portability(), &Portability::Installed, "a folder without a library made the home portable");
    assert!(!home.is_portable_for(ResourceKind::LibraryPart), "the parts library of an installed home is portable");
    let unknown = Home::under(fresh_folder("unknown-home")).portable_if_marked(None);
    assert_eq!(unknown.portability(), &Portability::Installed, "no folder known made the home portable");
}
