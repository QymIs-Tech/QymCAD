//! A LIBRARY OF RECORDS OF ONE KIND: its id, its name and its records, each under a key of its own. The one job owned
//! here: a library read from its bytes and checked, a record of it put, taken out and the library named anew - every
//! library that leaves here is checked the same way - and the text of its file.

use qymcad_home::{Limits, Refusal, Resource, ResourceBytes, ResourceId, ResourceKind};
use qymcad_phrase::{DisplayName, Said};
use qymcad_toolpath::{Holder, MaterialRecord, RecordName, ToolRecord};
use serde::{Deserialize, Serialize};

use crate::{LibraryProblem, shown_material, shown_or_key, shown_tool};

/// The format of a library file this build reads and writes: a newer one is refused in words.
const FORMAT: u32 = 1;

/// The largest library file read, bytes: the 36 cutters of the built-in library are 7 KB, so a library of a
/// thousand cutters some 200 KB; 4 MB leaves room for comments and long names.
const MAX_LIBRARY_BYTES: u64 = 4 * 1024 * 1024;

/// A record a library keeps: what a file of its kind is, and the law the record is held to.
pub trait Shelvable: Clone + std::fmt::Debug + PartialEq {
    /// The kind of the resource a library of these is.
    const KIND: ResourceKind;

    /// Why the record is none, its key `key`.
    fn wrong(&self, key: &str) -> Option<LibraryProblem>;

    /// The name of the record as shown, its key `key`.
    fn shown(&self, key: &str) -> DisplayName;

    /// The file `text` holds, not checked yet.
    ///
    /// # Errors
    ///
    /// [`LibraryProblem::NotRon`] with its place.
    fn read(text: &str) -> Result<LibraryFile<Self>, LibraryProblem>;

    /// The text of `file`.
    ///
    /// # Errors
    ///
    /// [`LibraryProblem::NotWritten`].
    fn write(file: LibraryFile<Self>) -> Result<String, LibraryProblem>;
}

/// A record of a library, by its key.
#[derive(Clone, Debug, PartialEq)]
pub struct LibraryEntry<R> {
    /// Its key within the library: what a copy in a document names it by.
    pub key: String,
    /// The record.
    pub record: R,
}

impl<R: Shelvable> LibraryEntry<R> {
    /// The name of the record as shown.
    #[must_use]
    pub fn shown(&self) -> DisplayName {
        self.record.shown(&self.key)
    }
}

/// A library as its file holds it, not checked.
#[derive(Clone, Debug, PartialEq)]
pub struct LibraryFile<R> {
    /// The format of the file.
    pub format: u32,
    /// The id.
    pub id: String,
    /// The name.
    pub name: RecordName,
    /// The records.
    pub records: Vec<LibraryEntry<R>>,
}

/// A LIBRARY OF RECORDS OF ONE KIND: its id, its name, its records each with a key of its own, every record checked.
/// Read by [`Library::parse`], begun by [`Library::new`].
#[derive(Clone, Debug, PartialEq)]
pub struct Library<R> {
    id: ResourceId,
    name: RecordName,
    records: Vec<LibraryEntry<R>>,
}

impl<R: Shelvable> Library<R> {
    /// An empty library of the id `id`, named `name`.
    #[must_use]
    pub fn new(id: ResourceId, name: RecordName) -> Library<R> {
        Library { id, name, records: Vec::new() }
    }

    /// THE LIBRARY OF `bytes`, read and checked.
    ///
    /// # Errors
    ///
    /// [`LibraryProblem`]: too big, not text, not RON, newer, a bad id or key, a key twice, a record refused.
    pub fn parse(bytes: &[u8]) -> Result<Library<R>, LibraryProblem> {
        if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_LIBRARY_BYTES {
            return Err(LibraryProblem::TooBig { limit: MAX_LIBRARY_BYTES });
        }
        let file = R::read(std::str::from_utf8(bytes).map_err(|_| LibraryProblem::NotText)?)?;
        if file.format > FORMAT {
            return Err(LibraryProblem::Newer { format: file.format });
        }
        let id = ResourceId::new(&file.id).ok_or(LibraryProblem::BadId)?;
        Library { id, name: file.name, records: file.records }.checked()
    }

    /// The library, its keys and then its records checked.
    fn checked(self) -> Result<Library<R>, LibraryProblem> {
        let mut seen: Vec<&str> = Vec::new();
        for LibraryEntry { key, .. } in &self.records {
            if qymcad_value::Code::new(key).is_err() {
                return Err(LibraryProblem::BadKey { key: key.clone() });
            }
            if seen.contains(&key.as_str()) {
                return Err(LibraryProblem::KeyTwice { key: key.clone() });
            }
            seen.push(key);
        }
        match self.records.iter().find_map(|entry| entry.record.wrong(&entry.key)) {
            Some(problem) => Err(problem),
            None => Ok(self),
        }
    }

    /// THE TEXT OF ITS FILE, which [`Library::parse`] reads back as it is; the comments of a file it was read from are
    /// not in it.
    ///
    /// # Errors
    ///
    /// [`LibraryProblem::NotWritten`].
    pub fn written(&self) -> Result<String, LibraryProblem> {
        let Library { id, name, records } = self.clone();
        R::write(LibraryFile { format: FORMAT, id: id.as_str().to_owned(), name, records })
    }

    /// THE LIBRARY WITH `entry` IN IT: in the place of the record of its key, or after the last one.
    ///
    /// # Errors
    ///
    /// The key is none, the record is refused.
    pub fn with(&self, entry: LibraryEntry<R>) -> Result<Library<R>, LibraryProblem> {
        let mut put = self.clone();
        match put.records.iter_mut().find(|held| held.key == entry.key) {
            Some(held) => *held = entry,
            None => put.records.push(entry),
        }
        put.checked()
    }

    /// The library without the record of the key `key`.
    #[must_use]
    pub fn without(&self, key: &str) -> Library<R> {
        let mut left = self.clone();
        left.records.retain(|entry| entry.key != key);
        left
    }

    /// The library named `name`.
    #[must_use]
    pub fn named(&self, name: RecordName) -> Library<R> {
        Library { name, ..self.clone() }
    }

    /// Its id.
    #[must_use]
    pub fn id(&self) -> &ResourceId {
        &self.id
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> &RecordName {
        &self.name
    }

    /// Its records, in the order of the file.
    #[must_use]
    pub fn records(&self) -> &[LibraryEntry<R>] {
        &self.records
    }

    /// The record of the key `key`.
    #[must_use]
    pub fn record(&self, key: &str) -> Option<&LibraryEntry<R>> {
        self.records.iter().find(|entry| entry.key == key)
    }
}

impl<R: Shelvable> Resource for Library<R> {
    const KIND: ResourceKind = R::KIND;
    const LIMITS: Limits = Limits { max_bytes: MAX_LIBRARY_BYTES, max_entries: 1 };

    fn read(bytes: ResourceBytes) -> Result<Library<R>, Refusal> {
        let read = match &bytes {
            ResourceBytes::File(data) => Library::parse(data),
            ResourceBytes::Folder(_) => Err(LibraryProblem::NotAFile),
        };
        read.map_err(|problem| Refusal::new(problem.phrase()))
    }

    fn id(&self) -> ResourceId {
        self.id.clone()
    }
}

/// A cutter of a library as its file writes it.
#[derive(Serialize, Deserialize)]
struct ToolRow {
    key: String,
    tool: ToolRecord,
}

/// A library of cutters as its file writes it.
#[derive(Serialize, Deserialize)]
#[serde(rename = "ToolLibrary")]
struct ToolFile {
    format: u32,
    id: String,
    name: RecordName,
    tools: Vec<ToolRow>,
}

/// A holder of a library as its file writes it.
#[derive(Serialize, Deserialize)]
struct HolderRow {
    key: String,
    holder: Holder,
}

/// A library of holders as its file writes it.
#[derive(Serialize, Deserialize)]
#[serde(rename = "HolderLibrary")]
struct HolderFile {
    format: u32,
    id: String,
    name: RecordName,
    holders: Vec<HolderRow>,
}

/// A material of a library as its file writes it.
#[derive(Serialize, Deserialize)]
struct MaterialRow {
    key: String,
    material: MaterialRecord,
}

/// A library of materials as its file writes it.
#[derive(Serialize, Deserialize)]
#[serde(rename = "MaterialLibrary")]
struct MaterialFile {
    format: u32,
    id: String,
    name: RecordName,
    materials: Vec<MaterialRow>,
}

impl Shelvable for ToolRecord {
    const KIND: ResourceKind = ResourceKind::ToolLibrary;

    fn wrong(&self, key: &str) -> Option<LibraryProblem> {
        self.refused().map(|refusal| LibraryProblem::Cutter { key: key.to_owned(), refusal })
    }

    fn shown(&self, _key: &str) -> DisplayName {
        shown_tool(self)
    }

    fn read(text: &str) -> Result<LibraryFile<ToolRecord>, LibraryProblem> {
        let ToolFile { format, id, name, tools } = of_ron(text)?;
        let records = tools.into_iter().map(|row| LibraryEntry { key: row.key, record: row.tool }).collect();
        Ok(LibraryFile { format, id, name, records })
    }

    fn write(file: LibraryFile<ToolRecord>) -> Result<String, LibraryProblem> {
        let LibraryFile { format, id, name, records } = file;
        let tools = records.into_iter().map(|entry| ToolRow { key: entry.key, tool: entry.record }).collect();
        to_ron(&ToolFile { format, id, name, tools })
    }
}

impl Shelvable for Holder {
    const KIND: ResourceKind = ResourceKind::HolderLibrary;

    fn wrong(&self, key: &str) -> Option<LibraryProblem> {
        self.refused().map(|refusal| LibraryProblem::Record { key: key.to_owned(), why: refusal.phrase() })
    }

    fn shown(&self, key: &str) -> DisplayName {
        shown_or_key(&self.name, key)
    }

    fn read(text: &str) -> Result<LibraryFile<Holder>, LibraryProblem> {
        let HolderFile { format, id, name, holders } = of_ron(text)?;
        let records = holders.into_iter().map(|row| LibraryEntry { key: row.key, record: row.holder }).collect();
        Ok(LibraryFile { format, id, name, records })
    }

    fn write(file: LibraryFile<Holder>) -> Result<String, LibraryProblem> {
        let LibraryFile { format, id, name, records } = file;
        let holders = records.into_iter().map(|entry| HolderRow { key: entry.key, holder: entry.record }).collect();
        to_ron(&HolderFile { format, id, name, holders })
    }
}

impl Shelvable for MaterialRecord {
    const KIND: ResourceKind = ResourceKind::MaterialLibrary;

    fn wrong(&self, key: &str) -> Option<LibraryProblem> {
        self.problem().map(|problem| LibraryProblem::Material { key: key.to_owned(), problem })
    }

    fn shown(&self, key: &str) -> DisplayName {
        shown_material(self, key)
    }

    fn read(text: &str) -> Result<LibraryFile<MaterialRecord>, LibraryProblem> {
        let MaterialFile { format, id, name, materials } = of_ron(text)?;
        let records = materials.into_iter().map(|row| LibraryEntry { key: row.key, record: row.material }).collect();
        Ok(LibraryFile { format, id, name, records })
    }

    fn write(file: LibraryFile<MaterialRecord>) -> Result<String, LibraryProblem> {
        let LibraryFile { format, id, name, records } = file;
        let materials =
            records.into_iter().map(|entry| MaterialRow { key: entry.key, material: entry.record }).collect();
        to_ron(&MaterialFile { format, id, name, materials })
    }
}

/// THE FILE `text` READ AS RON: what every [`Shelvable::read`] parses with, its fault placed by line and column.
///
/// # Errors
///
/// [`LibraryProblem::NotRon`].
pub fn of_ron<T: for<'de> Deserialize<'de>>(text: &str) -> Result<T, LibraryProblem> {
    ron::from_str(text)
        .map_err(|error| LibraryProblem::NotRon { line: error.span.start.line, column: error.span.start.col })
}

/// THE TEXT OF `file` IN RON, every record on lines of its own: what every [`Shelvable::write`] writes with.
///
/// # Errors
///
/// [`LibraryProblem::NotWritten`].
pub fn to_ron<T: Serialize>(file: &T) -> Result<String, LibraryProblem> {
    ron::ser::to_string_pretty(file, ron::ser::PrettyConfig::default()).map_err(|_| LibraryProblem::NotWritten)
}
