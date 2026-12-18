//! HOW A FILE STANDS ON THE DISK against the bytes the program would write into it, and against what the program last
//! wrote there: the mark a frame reads cheaply - its length and the time it was changed, one look at the file system
//! and no byte read - the comparison of its bytes, done off the window's thread, and the ledger of the files the
//! program wrote into a folder, the digest of each kept in a hidden file of that folder. The one job owned here:
//! telling a file written from one stale, one changed outside the program and one missing, by its content, never by a
//! clock alone.

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use qymcad_math::Fnv128;

use crate::{Refusal, write_atomically};

/// The name of the ledger in a folder the program writes files into: hidden where a leading dot hides a file.
const LEDGER: &str = ".qymcad-written";

/// The largest ledger read, bytes: 64 a line (32 of digest, a space, a name of up to 30) for a thousand files. A
/// larger one is no ledger of the program's and reads as none - every file of the folder is then asked about.
const MAX_LEDGER_BYTES: u64 = 64 * 1024;

/// The hex digits of a digest at the head of a line of the ledger.
const DIGEST_DIGITS: usize = 32;

/// What a frame reads of a file to tell it changed since it was compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileMark {
    /// No file there, or nothing a file can be read from.
    Missing,
    /// A file of this length, changed at this time.
    There {
        /// Its length in bytes.
        len: u64,
        /// When it was changed, nanoseconds since the epoch; 0 where the system tells none.
        changed: u128,
    },
}

impl FileMark {
    /// The mark of the file at `path`.
    #[must_use]
    pub fn of(path: &Path) -> FileMark {
        match std::fs::metadata(path) {
            Ok(meta) if meta.is_file() => FileMark::There {
                len: meta.len(),
                changed: meta
                    .modified()
                    .ok()
                    .and_then(|at| at.duration_since(UNIX_EPOCH).ok())
                    .map_or(0, |since| since.as_nanos()),
            },
            Ok(_) | Err(_) => FileMark::Missing,
        }
    }

    /// Its bytes for the key of a value made from the file: none for a file missing.
    #[must_use]
    pub fn key_bytes(self) -> Vec<u8> {
        match self {
            FileMark::Missing => Vec::new(),
            FileMark::There { len, changed } => len.to_le_bytes().into_iter().chain(changed.to_le_bytes()).collect(),
        }
    }
}

/// How a file stands against the bytes it should hold and the ledger of its folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnDisk {
    /// It holds them.
    Same,
    /// It holds other bytes, those the program wrote there last: written before a change.
    Stale,
    /// It holds other bytes, not those the program wrote there last: changed outside the program, written by another,
    /// or written where no ledger was kept.
    Foreign,
    /// There is none.
    Missing,
}

impl OnDisk {
    /// THE FILE AT `path` AGAINST `bytes` AND `ledger`, read whole - off the window's thread, as a program runs to
    /// megabytes. A file that cannot be read is told foreign: nothing says the program wrote it.
    #[must_use]
    pub fn of(path: &Path, bytes: &[u8], ledger: &WrittenLedger) -> OnDisk {
        match std::fs::read(path) {
            Ok(held) if held == bytes => OnDisk::Same,
            Ok(held) if path.file_name().is_some_and(|name| ledger.holds(name, &held)) => OnDisk::Stale,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => OnDisk::Missing,
            Ok(_) | Err(_) => OnDisk::Foreign,
        }
    }
}

/// One file the program wrote into a folder: its name there and the digest of its bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Noted {
    name: String,
    digest: u128,
}

/// THE FILES THE PROGRAM WROTE INTO ONE FOLDER, by name, each with the digest of the bytes written last. Read from the
/// hidden file of the folder; a ledger missing or too large holds nothing, a line that does not read is passed over -
/// a file it does not hold is foreign, the safe side: the person is asked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WrittenLedger {
    noted: Vec<Noted>,
}

impl WrittenLedger {
    /// The path of the ledger of `folder`: what a frame marks ([`FileMark::of`]) to tell it changed.
    #[must_use]
    pub fn path_in(folder: &Path) -> PathBuf {
        folder.join(LEDGER)
    }

    /// THE LEDGER OF `folder`, as its file holds it; empty for none. Its lines are `<32 hex digits> <name>`.
    #[must_use]
    pub fn read(folder: &Path) -> WrittenLedger {
        let path = WrittenLedger::path_in(folder);
        let small = std::fs::metadata(&path).is_ok_and(|meta| meta.is_file() && meta.len() <= MAX_LEDGER_BYTES);
        let text = if small { std::fs::read_to_string(&path).unwrap_or_default() } else { String::new() };
        let mut ledger = WrittenLedger::default();
        for line in text.lines() {
            let Some(digest) = line.get(..DIGEST_DIGITS).and_then(|digits| u128::from_str_radix(digits, 16).ok())
            else {
                continue;
            };
            let name = line.get(DIGEST_DIGITS..).and_then(|rest| rest.strip_prefix(' '));
            if let Some(name) = name.filter(|name| !name.is_empty()) {
                ledger.put(Noted { name: name.to_owned(), digest });
            }
        }
        ledger
    }

    /// Whether the last bytes noted under `name` are `bytes`.
    fn holds(&self, name: &std::ffi::OsStr, bytes: &[u8]) -> bool {
        let digest = digest_of(bytes);
        self.noted.iter().any(|noted| std::ffi::OsStr::new(&noted.name) == name && noted.digest == digest)
    }

    /// `bytes` noted as written under `name`, over what was noted under it before; the names kept in order, so two
    /// ledgers of the same files are equal however they were noted.
    pub fn noted(&mut self, name: &str, bytes: &[u8]) {
        self.put(Noted { name: name.to_owned(), digest: digest_of(bytes) });
    }

    /// `noted` put in its place by name, over one of its name.
    fn put(&mut self, noted: Noted) {
        match self.noted.binary_search_by(|held| held.name.cmp(&noted.name)) {
            Ok(at) => self.noted[at] = noted,
            Err(at) => self.noted.insert(at, noted),
        }
    }

    /// THE LEDGER WRITTEN INTO `folder`, whole, by the one atomic write. Its lines stand in the order of the names: the
    /// same files noted give the same file.
    ///
    /// # Errors
    ///
    /// What [`write_atomically`] refuses.
    pub fn write(&self, folder: &Path) -> Result<(), Refusal> {
        let lines: Vec<String> =
            self.noted.iter().map(|noted| format!("{:032x} {}\n", noted.digest, noted.name)).collect();
        let text = lines.concat();
        write_atomically(&WrittenLedger::path_in(folder), text.as_bytes())
    }
}

/// The digest of `bytes`: the one hash of bytes of the program.
fn digest_of(bytes: &[u8]) -> u128 {
    let mut hash = Fnv128::new();
    hash.bytes(bytes);
    hash.value()
}
