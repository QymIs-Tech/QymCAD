//! HOW A FILE STANDS ON THE DISK against the bytes the program would write into it: the mark a frame reads cheaply -
//! its
//! length and the time it was changed, one look at the file system and no byte read - and the comparison of its bytes,
//! done off the window's thread. The one job owned here: telling a file written from one that differs or is missing,
//! by its content, never by a clock alone.

use std::path::Path;
use std::time::UNIX_EPOCH;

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

/// How a file stands against the bytes it should hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnDisk {
    /// It holds them.
    Same,
    /// It holds others: written before a change, or changed by hand.
    Differs,
    /// There is none.
    Missing,
}

impl OnDisk {
    /// THE FILE AT `path` AGAINST `bytes`, read whole - off the window's thread, as a program runs to megabytes. A file
    /// that cannot be read is told as differing: it is not the one the program would write.
    #[must_use]
    pub fn of(path: &Path, bytes: &[u8]) -> OnDisk {
        match std::fs::read(path) {
            Ok(held) if held == bytes => OnDisk::Same,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => OnDisk::Missing,
            Ok(_) | Err(_) => OnDisk::Differs,
        }
    }
}
