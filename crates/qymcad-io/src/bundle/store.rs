//! A bundle put on the disk: the one save of a document file.
//!
//! The file is written whole or not at all, the file it replaces is kept beside it as `<name>.bak` by a rename
//! ([`write_keeping_previous`]), and an empty document is not written over a file that holds work. Reported behaviour: the program
//! held an empty document while the path was left over from the previous file, and a save erased a finished
//! project; an atomic write saves from a cut-off write, not from writing the wrong thing, and the `.bak` costs
//! milliseconds and one file on the disk.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use qymcad_home::{Kept, Refusal, write_keeping_previous};
use qymcad_threads::ThreadBudget;

use crate::bundle::package::{Writing, previous_document, write_bundle};
use crate::bundle::{Bundle, ContentWeight, content_weight};
use crate::refusal::FileRefusal;

/// Whether an empty document may be written over a file that holds work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverwriteGuard {
    /// Refuse: the save of a document a person asked for, and the autosave.
    RefuseEmptyOverFull,
    /// Write whatever the file holds: the person chose to replace it.
    Any,
}

/// What a save wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    /// How much work the written document holds.
    pub weight: ContentWeight,
    /// The bytes written.
    pub bytes: u64,
    /// Where the file it replaced was kept, where there was one.
    pub backup: Option<PathBuf>,
}

/// The file the previous content of `path` is kept in.
fn backup_of(path: &Path) -> PathBuf {
    let mut name = path.file_name().map(std::ffi::OsString::from).unwrap_or_default();
    name.push(".bak");
    path.with_file_name(name)
}

/// The bundle written to `path`, its entries compressed on `threads` ([`Writing::threads`]).
///
/// # Errors
///
/// [`FileRefusal::EmptyOverFull`] when `guard` refuses an empty document over a file that holds work (the file is
/// left as it was); [`FileRefusal::Disk`] when the file there cannot be read or the new one written (the file is then
/// as it was); a refusal of [`write_bundle`].
pub fn save_bundle(
    path: &Path,
    bundle: &Bundle,
    guard: OverwriteGuard,
    threads: Option<&ThreadBudget>,
) -> Result<Saved, FileRefusal> {
    let previous = match std::fs::read(path) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(error) => return Err(FileRefusal::Disk { refusal: Refusal::read_failed(path, &error) }),
    };
    let weight = content_weight(&bundle.document);
    if guard == OverwriteGuard::RefuseEmptyOverFull && weight.records == 0 {
        let existing = previous.as_deref().and_then(previous_document).map(|d| content_weight(&d));
        if let Some(existing) = existing.filter(|e| e.records > 0) {
            return Err(FileRefusal::EmptyOverFull { existing });
        }
    }
    let bytes = write_bundle(bundle, Writing { previous: previous.as_deref(), threads })?;
    let at = backup_of(path);
    let kept = write_keeping_previous(path, &bytes, &at).map_err(|refusal| FileRefusal::Disk { refusal })?;
    let backup = match kept {
        Kept::AsBackup => Some(at),
        Kept::Nothing => None,
    };
    Ok(Saved { weight, bytes: u64::try_from(bytes.len()).unwrap_or(u64::MAX), backup })
}
