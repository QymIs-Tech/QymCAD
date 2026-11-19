//! An empty folder for one check, under the build's temporary folder, never a person's.

use std::fs;
use std::path::{Path, PathBuf};

/// The folder `name` of the checks of the settings, emptied.
pub(crate) fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("qymcad-settings").join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir).unwrap();
    }
    fs::create_dir_all(&dir).unwrap();
    dir
}
