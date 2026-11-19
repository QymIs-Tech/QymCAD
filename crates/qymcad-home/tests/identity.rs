//! The program answers to one name and keeps a person's things in one folder: the settings, the schemes, the
//! templates, the parts library and the crash reports under the one root of the person's folder; the reverse-DNS id
//! the same in the macOS bundle and the Flatpak files; the folder decided in this crate alone.

use std::fs;
use std::path::{Path, PathBuf};

use qymcad_home::{APP_ID, Folder, Home, ResourceKind};

/// EVERYTHING A PERSON'S IN ONE FOLDER on this system: the settings file and the machine file lie directly in the
/// root of the person's folder of the program, and the schemes, the templates, the parts library, the crash reports
/// and every other folder lie under it (a kind that travels with a portable program excepted). Reported behaviour:
/// on Windows the settings were kept in `AppData\Roaming\tech.qymis.cad\data` and the schemes, templates, parts and
/// crash reports in `AppData\Roaming\qymis\qymcad`.
#[test]
fn the_settings_and_every_folder_of_this_user_lie_under_one_root() {
    let Ok(home) = Home::of_this_user() else { return };
    let root = home.root().to_path_buf();
    assert_eq!(home.settings_file().parent(), Some(root.as_path()), "the settings lie apart from the program's folder");
    assert_eq!(home.machine_file().parent(), Some(root.as_path()));
    let mut folders =
        vec![Folder::Config, Folder::Data, Folder::Cache, Folder::Crashes, Folder::Reports, Folder::Autosave];
    folders.extend(ResourceKind::ALL.into_iter().filter(|&kind| !home.is_portable_for(kind)).map(Folder::Resource));
    let apart: Vec<String> = folders
        .into_iter()
        .filter(|&folder| !home.folder(folder).starts_with(&root))
        .map(|folder| format!("{folder:?} in {}", home.folder(folder).display()))
        .collect();
    assert!(apart.is_empty(), "apart from the settings in {}:\n{}", root.display(), apart.join("\n"));
}

/// The folder of the whole tree, where `packaging` lies beside `next`.
fn tree() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// EVERY PLACE THAT NAMES THE PROGRAM NAMES THE SAME ONE: the macOS bundle identifies it by [`APP_ID`], and the
/// Flatpak manifest, desktop entry and metainfo are named by it and carry it. Measured in the released tree before it
/// was one name: `tech.qymis.qym-cad` in the code, `tech.qymis.qymcad` in the macOS bundle, `tech.qymis.cad` in the
/// Flatpak manifest.
#[test]
fn the_program_is_called_the_same_thing_in_every_package() {
    let packaging = tree().join("packaging");
    let mut wrong = Vec::new();
    let mac = fs::read_to_string(packaging.join("macos/bundle.sh")).unwrap_or_default();
    if !mac.contains(&format!("<key>CFBundleIdentifier</key><string>{APP_ID}</string>")) {
        wrong.push("the macOS bundle identifies the program as something else".to_owned());
    }
    for file in [format!("{APP_ID}.yml"), format!("{APP_ID}.desktop"), format!("{APP_ID}.metainfo.xml")] {
        match fs::read_to_string(packaging.join("flatpak").join(&file)) {
            Ok(text) if text.contains(APP_ID) => {}
            Ok(_) => wrong.push(format!("packaging/flatpak/{file} does not carry {APP_ID}")),
            Err(_) => wrong.push(format!("packaging/flatpak/{file} does not read: the Flatpak files carry the id")),
        }
    }
    assert!(wrong.is_empty(), "the program answers to more than one name:\n{}", wrong.join("\n"));
}

/// Every `.rs` file under `dir`.
fn sources_under(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() && path.file_name().is_some_and(|name| name != "target") {
            sources_under(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

/// THE PROGRAM'S FOLDER IS DECIDED IN ONE PLACE: the system's folder helper is asked only in the sources of this crate.
/// A second ask elsewhere is the same decision written twice, which is how three names of the program came about.
#[test]
fn the_folder_of_the_program_is_decided_in_this_crate_alone() {
    let needle = ["ProjectDirs", "::from("].concat();
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let own = crates.join("qymcad-home").join("src");
    let mut sources = Vec::new();
    sources_under(&crates, &mut sources);
    let twice: Vec<String> = sources
        .iter()
        .filter(|path| !path.starts_with(&own))
        .filter(|path| fs::read_to_string(path).is_ok_and(|text| text.contains(&needle)))
        .map(|path| path.display().to_string())
        .collect();
    assert!(sources.len() > 100, "the sources of the crates are not found: {} files", sources.len());
    assert!(twice.is_empty(), "the program's folder is decided outside qymcad-home:\n{}", twice.join("\n"));
}
