//! The private samples of the tree: documents that cannot be given out, read by the checks where this machine has
//! them. Their folder, one of them by name, and every document under a folder. The probes of the session, the
//! compatibility, the operations and the window mount this one file by its path; a check whose sample is not here says
//! so in one line, `PASSED OVER: ...`, and passes over.

use std::fs;
use std::path::{Path, PathBuf};

/// The folder of the private samples: `QYMCAD_SAMPLES` where it is set, else `private/samples` of the tree.
pub(crate) fn samples_folder() -> PathBuf {
    std::env::var_os("QYMCAD_SAMPLES")
        .map_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../private/samples"), PathBuf::from)
}

/// The private sample `name` - its path under the folder of the samples, `from-778e2bb/a.qcad` - or `None` where it
/// is not there, said as passed over.
#[expect(clippy::print_stdout, reason = "a check passed over says so on the output of the run")]
pub(crate) fn sample(name: &str) -> Option<PathBuf> {
    let folder = samples_folder();
    let path = folder.join(name);
    if path.is_file() {
        return Some(path);
    }
    println!("PASSED OVER: the private sample {name} is not in {}", folder.display());
    None
}

/// Every private sample document (see [`documents_under`]), or `None` where the folder of the samples is not there,
/// said as passed over.
#[expect(clippy::print_stdout, reason = "a check passed over says so on the output of the run")]
pub(crate) fn every_sample() -> Option<Vec<PathBuf>> {
    let folder = samples_folder();
    if folder.is_dir() {
        return Some(documents_under(&folder));
    }
    println!("PASSED OVER: the private samples are not in {}", folder.display());
    None
}

/// Every document under `folder` and its folders: the `.qcad` files, whatever the case of the extension, autosaves left
/// out, sorted; none where the folder is not.
pub(crate) fn documents_under(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![folder.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for path in entries.filter_map(Result::ok).map(|entry| entry.path()) {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("qcad")) && !name.contains(".autosave") {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}
