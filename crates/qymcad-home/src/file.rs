//! The one file-name rule and the one write of a person's file.
//!
//! A title a person typed becomes a file name only through [`safe_file_stem`], so no title (`../x`, `CON`, `a/b`) can
//! name a file outside its folder or one the system refuses. A file is written only through [`write_atomically`] (a
//! folder through [`write_folder_atomically`]): the new content goes to a temporary file beside the target, is flushed
//! to the disk and then renamed over the target, so a crash or a full disk leaves the old file whole, never half of
//! the new one.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Component, Path, PathBuf};

use qymcad_phrase::{Arg, Phrase, key};

use crate::Refusal;
use crate::refusal::with_path;

/// The longest stem in characters. File systems allow 255 bytes for a whole name; 120 characters of up to two bytes
/// each leave room for an extension and a `-999` that makes a name free.
const MAX_STEM_CHARS: usize = 120;

/// The stem a title with nothing usable in it becomes: `untitled` for a resource, `part` for a part of the library,
/// as the released library named a part saved with no title.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmptyStem {
    /// `untitled`.
    Untitled,
    /// `part`.
    Part,
}

impl EmptyStem {
    /// The stem itself.
    fn stem(self) -> &'static str {
        match self {
            EmptyStem::Untitled => "untitled",
            EmptyStem::Part => "part",
        }
    }
}

/// Characters no file name may hold on one of the three systems, besides the control characters.
const FORBIDDEN: &[char] = &['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

/// Names Windows reserves for devices, whatever the extension after them.
const DEVICE_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1", "LPT2",
    "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// How many temporary names a write tries before it gives up. A name is taken only by another write of the same
/// target in the same process at the same moment; a handful covers any real concurrency.
const TEMP_TRIES: u32 = 64;

/// A file name without extension that cannot leave its folder: no separator, no `..`, no character a system refuses,
/// no device name, not empty. Made only by [`safe_file_stem`].
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FileStem(String);

impl FileStem {
    /// The stem as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The stem with a number after it (`name-2`), for a name that is taken.
    #[must_use]
    pub fn numbered(&self, number: u32) -> FileStem {
        FileStem(format!("{}-{number}", self.0))
    }

    /// The name of the file of this stem and `extension`, the extension without its dot.
    #[must_use]
    pub fn with_extension(&self, extension: &str) -> String {
        format!("{}.{extension}", self.0)
    }
}

/// The file stem for a title: every forbidden or control character becomes `_`, leading and trailing dots and spaces
/// go, a device name gets a `_` before it, the result is cut to 120 characters, and an empty result is `untitled`.
/// Letters of every script stay as typed: a person names a file in their own language.
#[must_use]
pub fn safe_file_stem(title: &str) -> FileStem {
    safe_file_stem_or(title, EmptyStem::Untitled)
}

/// The file stem for a title as [`safe_file_stem`] makes it, an empty result named by `empty`.
#[must_use]
pub fn safe_file_stem_or(title: &str, empty: EmptyStem) -> FileStem {
    let replaced: String =
        title.chars().map(|c| if FORBIDDEN.contains(&c) || c.is_control() { '_' } else { c }).collect();
    let trimmed = replaced.trim_matches(|c: char| c == '.' || c.is_whitespace());
    let cut: String = trimmed.chars().take(MAX_STEM_CHARS).collect();
    let cut = cut.trim_end_matches(|c: char| c == '.' || c.is_whitespace());
    if cut.is_empty() {
        return FileStem(empty.stem().to_owned());
    }
    let device = cut.split('.').next().is_some_and(|base| DEVICE_NAMES.iter().any(|d| base.eq_ignore_ascii_case(d)));
    if device { FileStem(format!("_{cut}")) } else { FileStem(cut.to_owned()) }
}

/// Write `bytes` as the whole content of `path`, creating its folder: the old file stays whole until the new one is
/// complete on the disk.
///
/// # Errors
///
/// A refusal naming the path when the folder cannot be created or the file cannot be written or renamed; the target is
/// then as it was and no temporary file is left behind.
pub fn write_atomically(path: &Path, bytes: &[u8]) -> Result<(), Refusal> {
    write_replacing(path, bytes, None).map(|_kept| ())
}

/// Write `bytes` as the whole content of `path` as [`write_atomically`] does, the file it replaces kept as `backup`
/// by a rename: the new file is complete on the disk before the old one moves, and when
/// the new one cannot take its place the old one goes back. A path holding a folder or anything but a file is not
/// moved, so a write to the wrong place stays an error. A rename keeps the old file without writing it again.
///
/// # Errors
///
/// As [`write_atomically`]; the target is then as it was.
pub fn write_keeping_previous(path: &Path, bytes: &[u8], backup: &Path) -> Result<Kept, Refusal> {
    write_replacing(path, bytes, Some(backup))
}

/// Whether the file a write replaced was kept as its backup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kept {
    /// It was: the backup holds it.
    AsBackup,
    /// There was none, it was no file, or it could not be moved: no backup was made.
    Nothing,
}

/// THE ONE WRITE OF A PERSON'S FILE: the new content to a temporary file beside the target, flushed, the old file moved
/// to `backup` where one is asked, then the new file renamed over the target; the old one goes back when the new one
/// cannot take its place.
fn write_replacing(path: &Path, bytes: &[u8], backup: Option<&Path>) -> Result<Kept, Refusal> {
    let Some(folder) = path.parent() else {
        return Err(Refusal::at(with_path(key!("home-no-parent"), path), path));
    };
    fs::create_dir_all(folder).map_err(|error| Refusal::write_failed(folder, &error))?;
    let temp = temp_file(path)?;
    let written = write_and_flush(&temp, bytes).and_then(|()| {
        let kept = match backup {
            Some(backup) if fs::metadata(path).is_ok_and(|m| m.is_file()) && fs::rename(path, backup).is_ok() => {
                Kept::AsBackup
            }
            Some(_) | None => Kept::Nothing,
        };
        fs::rename(&temp, path).map(|()| kept).inspect_err(|_| {
            // the new file did not take its place: the old one goes back, or it would only have been hidden
            if let (Kept::AsBackup, Some(backup)) = (kept, backup) {
                let _back = fs::rename(backup, path);
            }
        })
    });
    written.map_err(|error| {
        // The temporary file is ours and holds nothing a person made; failing to remove it changes nothing they see,
        // and the refusal that matters is the write's.
        let _ = fs::remove_file(&temp);
        Refusal::write_failed(path, &error)
    })
}

/// MAKE A FOLDER OF THE PERSON'S where it is missing, with the folders above it, so the system can show it: the folder
/// of a kind of resource is made by its first writer, and a folder shown before anything was written stands empty.
/// A folder that stands is left as it is.
///
/// # Errors
///
/// A refusal naming the folder when it cannot be made (no right to write there, a file in its place).
pub fn made_folder(folder: &Path) -> Result<(), Refusal> {
    fs::create_dir_all(folder).map_err(|error| Refusal::write_failed(folder, &error))
}

/// Write a folder resource: every file of `files` (names `/`-separated, relative) under `folder`, which is replaced
/// whole. The files are written into a temporary folder beside the target, which is then renamed into place; the old
/// folder is removed only after the new one stands.
///
/// # Errors
///
/// A refusal when a name inside would leave the folder (`..`, an absolute path), or when writing or renaming fails;
/// the old folder is then as it was.
pub fn write_folder_atomically(folder: &Path, files: &BTreeMap<String, Vec<u8>>) -> Result<(), Refusal> {
    let Some(parent) = folder.parent() else {
        return Err(Refusal::at(with_path(key!("home-no-parent"), folder), folder));
    };
    fs::create_dir_all(parent).map_err(|error| Refusal::write_failed(parent, &error))?;
    let temp = temp_folder(folder, "new")?;
    if let Err(refusal) = fill_folder(&temp, files) {
        // Leftovers of a failed write are ours; the refusal that matters is the one that stopped it.
        let _ = fs::remove_dir_all(&temp);
        return Err(refusal);
    }
    let old = if folder.exists() {
        let old = temp_folder(folder, "old")?;
        fs::rename(folder, &old).map_err(|error| Refusal::write_failed(folder, &error))?;
        Some(old)
    } else {
        None
    };
    if let Err(error) = fs::rename(&temp, folder) {
        if let Some(old) = &old {
            // Put the old folder back; if even that fails, the old content stays in the hidden folder beside the
            // target, not lost, and the refusal still says the write failed.
            let _ = fs::rename(old, folder);
        }
        return Err(Refusal::write_failed(folder, &error));
    }
    match old {
        Some(old) => fs::remove_dir_all(&old).map_err(|error| Refusal::remove_failed(&old, &error)),
        None => Ok(()),
    }
}

/// Write every file of a folder resource under `root`, refusing names that would leave it.
fn fill_folder(root: &Path, files: &BTreeMap<String, Vec<u8>>) -> Result<(), Refusal> {
    fs::create_dir_all(root).map_err(|error| Refusal::write_failed(root, &error))?;
    for (name, bytes) in files {
        let relative = Path::new(name);
        let inside = relative.components().all(|part| matches!(part, Component::Normal(_)));
        if !inside || name.contains('\\') {
            return Err(Refusal::new(
                Phrase::new(key!("home-name-leaves-folder")).with("name", Arg::Text(name.clone())),
            ));
        }
        let path = relative.components().fold(root.to_path_buf(), |path, part| path.join(part));
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| Refusal::write_failed(parent, &error))?;
        }
        write_and_flush(&path, bytes).map_err(|error| Refusal::write_failed(&path, &error))?;
    }
    Ok(())
}

/// Create a new file, write it whole and flush it to the disk.
fn write_and_flush(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = OpenOptions::new().write(true).create(true).truncate(true).open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// A fresh hidden file name beside `path`, created empty so no other write takes it.
fn temp_file(path: &Path) -> Result<PathBuf, Refusal> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let folder = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let mut last = None;
    for attempt in 0..TEMP_TRIES {
        let temp = folder.join(format!(".{name}.{}.{attempt}.tmp", std::process::id()));
        match OpenOptions::new().write(true).create_new(true).open(&temp) {
            Ok(_) => return Ok(temp),
            Err(error) => last = Some(error),
        }
    }
    Err(match last {
        Some(error) => Refusal::write_failed(path, &error),
        None => Refusal::at(Phrase::new(key!("home-no-free-name")), path),
    })
}

/// A fresh hidden folder name beside `folder`, for the new content (`new`) or the old one set aside (`old`).
fn temp_folder(folder: &Path, purpose: &str) -> Result<PathBuf, Refusal> {
    let name = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let parent = folder.parent().map(Path::to_path_buf).unwrap_or_default();
    for attempt in 0..TEMP_TRIES {
        let temp = parent.join(format!(".{name}.{purpose}.{}.{attempt}", std::process::id()));
        if !temp.exists() {
            return Ok(temp);
        }
    }
    Err(Refusal::at(Phrase::new(key!("home-no-free-name")), folder))
}
