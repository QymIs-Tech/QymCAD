//! Files a read file names beside itself - the buffers of a `.gltf`, the material library of an OBJ - and the one
//! rule for their names.
//!
//! Reported behaviour: a glTF buffer URI was joined to the file's folder as it stood, so `../../home/.ssh/key` or
//! an absolute path read any file the person could read. A [`RelativeName`] is made only from a name that stays in
//! the folder: no root, no drive, no `..`, percent escapes decoded first so `%2e%2e` is caught too.

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::Arc;

use qymcad_doc::SideRec;

use crate::refusal::{FileRefusal, SideWhy};

/// A name of a side file that stays in the folder of the file naming it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelativeName {
    parts: Vec<String>,
}

impl RelativeName {
    /// The name a file writes (a URI path of glTF, a word of OBJ), percent escapes decoded.
    ///
    /// # Errors
    ///
    /// [`FileRefusal::SideFile`] with [`SideWhy::Outside`] for an empty name, a name with a root or a drive, or one
    /// that steps out through `..`; with [`SideWhy::Missing`] for a URI of another scheme.
    pub fn new(written: &str) -> Result<RelativeName, FileRefusal> {
        let outside = || FileRefusal::SideFile { name: written.to_owned(), why: SideWhy::Outside };
        let decoded = percent_decoded(written).ok_or_else(outside)?;
        if decoded.contains(':') {
            // a drive (`C:`) or a scheme (`http:`): not a file beside this one
            return Err(outside());
        }
        if decoded.is_empty() || decoded.starts_with('/') || decoded.starts_with('\\') {
            return Err(outside());
        }
        let mut parts = Vec::new();
        for part in decoded.split(['/', '\\']) {
            match part {
                "" | "." => {}
                ".." => return Err(outside()),
                other => parts.push(other.to_owned()),
            }
        }
        if parts.is_empty() {
            return Err(outside());
        }
        Ok(RelativeName { parts })
    }

    /// The name, its parts joined by `/`.
    #[must_use]
    pub fn written(&self) -> String {
        self.parts.join("/")
    }

    /// The parts of the name, folder by folder.
    #[must_use]
    pub fn parts(&self) -> &[String] {
        &self.parts
    }
}

/// `%XX` escapes decoded; `None` for an escape that is not two hex digits or bytes that are not UTF-8.
fn percent_decoded(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while let Some(&byte) = bytes.get(at) {
        if byte == b'%' {
            let hex = text.get(at + 1..at + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            at += 3;
        } else {
            out.push(byte);
            at += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Where a reader finds the side files of the file it reads.
pub trait SideFiles {
    /// The bytes of the side file `name`.
    ///
    /// # Errors
    ///
    /// [`FileRefusal::SideFile`] with [`SideWhy::Missing`] when there is no such file.
    fn read(&self, name: &RelativeName) -> Result<Vec<u8>, FileRefusal>;
}

/// No side files: bytes read from a bundle's embedded original, or a check. Every side file is missing.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoSideFiles;

impl SideFiles for NoSideFiles {
    fn read(&self, name: &RelativeName) -> Result<Vec<u8>, FileRefusal> {
        Err(FileRefusal::SideFile { name: name.written(), why: SideWhy::Missing })
    }
}

/// The side files in the folder of a file on the disk.
#[derive(Clone, Debug)]
pub struct FolderSide {
    folder: PathBuf,
}

impl FolderSide {
    /// The side files of the files in `folder`.
    #[must_use]
    pub fn new(folder: PathBuf) -> FolderSide {
        FolderSide { folder }
    }
}

impl SideFiles for FolderSide {
    fn read(&self, name: &RelativeName) -> Result<Vec<u8>, FileRefusal> {
        let mut path = self.folder.clone();
        for part in name.parts() {
            path.push(part);
        }
        std::fs::read(&path).map_err(|_| FileRefusal::SideFile { name: name.written(), why: SideWhy::Missing })
    }
}

/// The files an embedded original read beside itself when it came in ([`SideRec`]), read again by their names: the
/// original reads as it did then, with no folder beside it.
#[derive(Clone, Copy, Debug)]
pub struct EmbeddedSide<'a> {
    /// The files, as the source keeps them.
    pub files: &'a [SideRec],
}

impl SideFiles for EmbeddedSide<'_> {
    fn read(&self, name: &RelativeName) -> Result<Vec<u8>, FileRefusal> {
        let written = name.written();
        self.files
            .iter()
            .find(|file| file.name == written)
            .map(|file| file.bytes.to_vec())
            .ok_or(FileRefusal::SideFile { name: written, why: SideWhy::Missing })
    }
}

/// The side files a reader read through `from`, kept as they were read: what a file brought in embeds beside itself,
/// so the rebuild reads it again from the document alone. Reported behaviour: a glTF whose buffers are files of their
/// own came in, and its bodies failed at the next rebuild, which had only the glTF.
pub struct KeptSide<'a> {
    from: &'a dyn SideFiles,
    read: RefCell<Vec<SideRec>>,
}

impl<'a> KeptSide<'a> {
    /// Keeps what is read through `from`.
    #[must_use]
    pub fn new(from: &'a dyn SideFiles) -> KeptSide<'a> {
        KeptSide { from, read: RefCell::new(Vec::new()) }
    }

    /// The side files read, each once, in the order first read.
    #[must_use]
    pub fn into_read(self) -> Vec<SideRec> {
        self.read.into_inner()
    }
}

impl SideFiles for KeptSide<'_> {
    fn read(&self, name: &RelativeName) -> Result<Vec<u8>, FileRefusal> {
        let bytes = self.from.read(name)?;
        let written = name.written();
        let mut read = self.read.borrow_mut();
        if !read.iter().any(|file| file.name == written) {
            read.push(SideRec { name: written, bytes: Arc::from(bytes.as_slice()) });
        }
        Ok(bytes)
    }
}
