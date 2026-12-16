//! The sections of the document an add-on keeps: one per add-on code, bytes the document never reads. The one job owned
//! here: a section is kept byte for byte, whether its add-on is on, off or absent, so a document opened without the
//! add-on and saved again hands the section back as it was read.
//!
//! A section is its main bytes and its side files: binary files of its own (the copy of a body an add-on works on),
//! each under a checked name, its digest taken once when it is made. The document's key is fed the digests of the side
//! files, never their bytes, so a touch of the sections does not hash megabytes.
//!
//! The bytes are opaque here: the add-on reads and writes them itself (`qymcad-tool`), and the one door that changes
//! them is an operation of the document run through [`crate::History::run`], so a change of a section is an undo step
//! like any other. The bundle stores the main bytes as `workbenches/<code>.ron` and each side file beside them.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Serialize, Serializer};

use qymcad_math::Fnv128;
use qymcad_value::Code;

/// The name of a side file of a section: 1 to [`SIDE_NAME_MOST`] characters of lowercase ASCII letters, digits, `-`,
/// `_` and `.`, not starting with `.`. A name is a file of the bundle, so it holds no folder and no hidden file.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct SideName(String);

/// The longest name of a side file: a file name every system keeps.
const SIDE_NAME_MOST: usize = 64;

impl SideName {
    /// The name `text`, or `None` when it is no name of a side file.
    #[must_use]
    pub fn new(text: &str) -> Option<SideName> {
        let fits = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '.');
        let good = (1..=SIDE_NAME_MOST).contains(&text.len()) && !text.starts_with('.') && text.chars().all(fits);
        good.then(|| SideName(text.to_owned()))
    }

    /// The name as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A side file of a section: its bytes and their digest, taken once when it is made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SideFile {
    bytes: Arc<[u8]>,
    digest: u128,
}

impl SideFile {
    /// The side file of `bytes`, its digest taken.
    #[must_use]
    pub fn new(bytes: Arc<[u8]>) -> SideFile {
        let mut hash = Fnv128::new();
        hash.bytes(&bytes);
        SideFile { bytes, digest: hash.value() }
    }

    /// Its bytes.
    #[must_use]
    pub fn bytes(&self) -> &Arc<[u8]> {
        &self.bytes
    }

    /// The digest of its bytes.
    #[must_use]
    pub fn digest(&self) -> u128 {
        self.digest
    }
}

/// A side file is fed to the key of the document by its digest alone.
impl Serialize for SideFile {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u128(self.digest)
    }
}

/// A side file under its name.
#[derive(Clone, Copy, Debug)]
pub struct NamedSide<'a> {
    /// The name.
    pub name: &'a SideName,
    /// The file.
    pub file: &'a SideFile,
}

/// One section: the main bytes and the side files by name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Section {
    main: Arc<[u8]>,
    side: BTreeMap<SideName, SideFile>,
}

impl Section {
    /// A section of the main bytes `main` and no side file.
    #[must_use]
    pub fn new(main: Arc<[u8]>) -> Section {
        Section { main, side: BTreeMap::new() }
    }

    /// The main bytes, shared: a reader that remembers what it read knows the same bytes by their address.
    #[must_use]
    pub fn main(&self) -> &Arc<[u8]> {
        &self.main
    }

    /// The side file of `name`, if the section holds one.
    #[must_use]
    pub fn side(&self, name: &SideName) -> Option<&SideFile> {
        self.side.get(name)
    }

    /// Every side file, in the order of their names.
    pub fn sides(&self) -> impl Iterator<Item = NamedSide<'_>> {
        self.side.iter().map(|(name, file)| NamedSide { name, file })
    }

    /// Puts `file` as the side file of `name`, replacing what it held.
    pub fn put_side(&mut self, name: SideName, file: SideFile) {
        self.side.insert(name, file);
    }

    /// The section after `change`: its main bytes, the side files it drops taken away, then the ones it puts.
    #[must_use]
    pub fn changed(&self, change: &SectionChange) -> Section {
        let mut side = self.side.clone();
        for name in &change.drop {
            side.remove(name);
        }
        for put in &change.put {
            side.insert(put.name.clone(), put.file.clone());
        }
        Section { main: Arc::clone(&change.main), side }
    }
}

/// A side file to put, under its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SidePut {
    /// The name.
    pub name: SideName,
    /// The file.
    pub file: SideFile,
}

/// What an add-on's operation makes of its section: the main bytes after it, and the side files it puts and drops.
/// The side files it names in neither stay as they were.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionChange {
    /// The main bytes after the operation.
    pub main: Arc<[u8]>,
    /// The side files put, new or replacing.
    pub put: Vec<SidePut>,
    /// The side files dropped.
    pub drop: Vec<SideName>,
}

/// The sections of a document by the code of the add-on that keeps each.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Sections {
    map: BTreeMap<Code, Section>,
}

impl Sections {
    /// The sections of `map`.
    #[must_use]
    pub fn of(map: BTreeMap<Code, Section>) -> Sections {
        Sections { map }
    }

    /// The section of `code`, as stored.
    #[must_use]
    pub fn get(&self, code: &Code) -> Option<&Section> {
        self.map.get(code)
    }

    /// The codes of every section held, in order.
    pub fn codes(&self) -> impl Iterator<Item = &Code> {
        self.map.keys()
    }

    /// The sections as a map, for the file.
    #[must_use]
    pub fn map(&self) -> &BTreeMap<Code, Section> {
        &self.map
    }

    /// The section of `code` after `change`; a document that holds none changes an empty one.
    pub fn change(&mut self, code: Code, change: &SectionChange) {
        let after = self.map.get(&code).map_or_else(|| Section::default().changed(change), |held| held.changed(change));
        self.map.insert(code, after);
    }

    /// Takes the section of `code` away; what it held, if it held anything.
    pub fn remove(&mut self, code: &Code) -> Option<Section> {
        self.map.remove(code)
    }
}
