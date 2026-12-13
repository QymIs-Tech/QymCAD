//! THE LIBRARIES OF CUTTERS AND OF MATERIALS A MACHINING READS: a library of cutters and a library of materials, each a
//! RON file of records keyed within it, read at the boundary and checked record by record by the one law of
//! `qymcad-toolpath` ([`ToolRecord::refused`], [`MaterialRecord::problem`]); the built-in ones baked in. The one job
//! owned here: the shape of a library file, its parse and its check, and the built-in libraries.
//!
//! - [`ToolLibrary`], [`ToolEntry`], [`built_in_tool_libraries`]: the cutters.
//! - [`MaterialLibrary`], [`MaterialEntry`], [`built_in_material_libraries`]: the materials.
//! - [`LibraryProblem`]: why a file is no library, said.
//! - [`described`] and the `shown` names of a library and its records: the names a person reads.

mod names;

pub use names::{described, made_of, shown_tool};

use include_dir::{Dir, include_dir};
use qymcad_home::{BuiltIn, Limits, Refusal, Resource, ResourceBytes, ResourceId, ResourceKind};
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};
use qymcad_toolpath::{InputRefusal, MaterialProblem, MaterialRecord, RecordName, ToolRecord};
use serde::Deserialize;

/// The built-in libraries of cutters, embedded at build time. Read only.
static BUILT_IN_TOOLS: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/libraries/tools");

/// The built-in libraries of materials, embedded at build time. Read only.
static BUILT_IN_MATERIALS: Dir<'static> = include_dir!("$CARGO_MANIFEST_DIR/libraries/materials");

/// The format of a library file this build reads: a newer one is refused in words.
const FORMAT: u32 = 1;

/// The largest library file read, bytes: the 17 cutters of the built-in library are 4.2 KB, so a library of a
/// thousand cutters some 245 KB; 4 MB leaves room for comments and long names.
const MAX_LIBRARY_BYTES: u64 = 4 * 1024 * 1024;

/// The built-in libraries of cutters as the resource engine takes them.
#[must_use]
pub fn built_in_tool_libraries() -> Vec<BuiltIn> {
    BuiltIn::all_in(&BUILT_IN_TOOLS, ResourceKind::ToolLibrary)
}

/// The built-in libraries of materials as the resource engine takes them.
#[must_use]
pub fn built_in_material_libraries() -> Vec<BuiltIn> {
    BuiltIn::all_in(&BUILT_IN_MATERIALS, ResourceKind::MaterialLibrary)
}

/// Why a file is no library.
#[derive(Clone, Debug, PartialEq)]
pub enum LibraryProblem {
    /// A folder was given where a library is one file.
    NotAFile,
    /// The file is larger than any library.
    TooBig {
        /// The largest library file read, bytes.
        limit: u64,
    },
    /// The file is not text.
    NotText,
    /// The text is not a library in RON.
    NotRon {
        /// The line of the fault, from 1.
        line: usize,
        /// The column of the fault, from 1.
        column: usize,
    },
    /// The file is of a newer format than this build reads.
    Newer {
        /// The format of the file.
        format: u32,
    },
    /// The id is empty, holds a control character, or has spaces at its ends.
    BadId,
    /// A key of a record is no key: lower-case letters, digits and dashes, up to 64.
    BadKey {
        /// The key as written.
        key: String,
    },
    /// Two records of the library have one key.
    KeyTwice {
        /// The key.
        key: String,
    },
    /// The sizes of a cutter are no cutter.
    Cutter {
        /// The key of the cutter.
        key: String,
        /// Why.
        refusal: InputRefusal,
    },
    /// A material does not read.
    Material {
        /// The key of the material.
        key: String,
        /// Why.
        problem: MaterialProblem,
    },
}

impl Said for LibraryProblem {
    fn phrase(&self) -> Phrase {
        match self {
            LibraryProblem::NotAFile => Phrase::new(key!("tooling-not-a-file")),
            LibraryProblem::TooBig { limit } => Phrase::new(key!("tooling-too-big")).with("limit", Arg::count(*limit)),
            LibraryProblem::NotText => Phrase::new(key!("tooling-not-text")),
            LibraryProblem::NotRon { line, column } => {
                Phrase::new(key!("tooling-not-ron")).with("line", Arg::count(*line)).with("column", Arg::count(*column))
            }
            LibraryProblem::Newer { format } => Phrase::new(key!("tooling-newer")).with("format", Arg::count(*format)),
            LibraryProblem::BadId => Phrase::new(key!("tooling-bad-id")),
            LibraryProblem::BadKey { key } => Phrase::new(key!("tooling-bad-key")).with("key", Arg::Text(key.clone())),
            LibraryProblem::KeyTwice { key } => {
                Phrase::new(key!("tooling-key-twice")).with("key", Arg::Text(key.clone()))
            }
            LibraryProblem::Cutter { key, refusal } => Phrase::new(key!("tooling-cutter-refused"))
                .with("key", Arg::Text(key.clone()))
                .with("why", Arg::Phrase(Box::new(refusal.phrase()))),
            LibraryProblem::Material { key, problem } => Phrase::new(key!("tooling-material-unread"))
                .with("key", Arg::Text(key.clone()))
                .with("why", Arg::Phrase(Box::new(problem.phrase()))),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            LibraryProblem::NotAFile
            | LibraryProblem::TooBig { .. }
            | LibraryProblem::NotText
            | LibraryProblem::NotRon { .. }
            | LibraryProblem::Newer { .. }
            | LibraryProblem::BadId
            | LibraryProblem::BadKey { .. }
            | LibraryProblem::KeyTwice { .. }
            | LibraryProblem::Cutter { .. }
            | LibraryProblem::Material { .. } => Tone::Error,
        }
    }
}

/// A cutter of a library, by its key.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ToolEntry {
    /// Its key within the library: what a copy in a document names it by.
    pub key: String,
    /// The cutter.
    pub tool: ToolRecord,
}

/// A material of a library, by its key.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct MaterialEntry {
    /// Its key within the library.
    pub key: String,
    /// The material.
    pub material: MaterialRecord,
}

/// A library of cutters as its file writes it.
#[derive(Deserialize)]
#[serde(rename = "ToolLibrary")]
struct ToolFile {
    format: u32,
    id: String,
    name: RecordName,
    tools: Vec<ToolEntry>,
}

/// A library of materials as its file writes it.
#[derive(Deserialize)]
#[serde(rename = "MaterialLibrary")]
struct MaterialFile {
    format: u32,
    id: String,
    name: RecordName,
    materials: Vec<MaterialEntry>,
}

/// A LIBRARY OF CUTTERS: its id, its name, its cutters each with a key of its own, every cutter checked. Made only by
/// [`ToolLibrary::parse`].
#[derive(Clone, Debug, PartialEq)]
pub struct ToolLibrary {
    id: ResourceId,
    name: RecordName,
    tools: Vec<ToolEntry>,
}

impl ToolLibrary {
    /// THE LIBRARY OF `bytes`, read and checked.
    ///
    /// # Errors
    ///
    /// [`LibraryProblem`]: too big, not text, not RON, newer, a bad id or key, a key twice, a cutter refused.
    pub fn parse(bytes: &[u8]) -> Result<ToolLibrary, LibraryProblem> {
        let file: ToolFile = ron_of(bytes)?;
        let id = checked_head(file.format, &file.id)?;
        keys_checked(file.tools.iter().map(|entry| entry.key.as_str()))?;
        let refused = file.tools.iter().find_map(|entry| {
            entry.tool.refused().map(|refusal| LibraryProblem::Cutter { key: entry.key.clone(), refusal })
        });
        if let Some(problem) = refused {
            return Err(problem);
        }
        Ok(ToolLibrary { id, name: file.name, tools: file.tools })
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

    /// Its cutters, in the order of the file.
    #[must_use]
    pub fn tools(&self) -> &[ToolEntry] {
        &self.tools
    }
}

/// A LIBRARY OF MATERIALS: its id, its name, its materials each with a key of its own, every material checked. Made
/// only by [`MaterialLibrary::parse`].
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialLibrary {
    id: ResourceId,
    name: RecordName,
    materials: Vec<MaterialEntry>,
}

impl MaterialLibrary {
    /// THE LIBRARY OF `bytes`, read and checked.
    ///
    /// # Errors
    ///
    /// [`LibraryProblem`]: too big, not text, not RON, newer, a bad id or key, a key twice, a material that does not
    /// read.
    pub fn parse(bytes: &[u8]) -> Result<MaterialLibrary, LibraryProblem> {
        let file: MaterialFile = ron_of(bytes)?;
        let id = checked_head(file.format, &file.id)?;
        keys_checked(file.materials.iter().map(|entry| entry.key.as_str()))?;
        let unread = file.materials.iter().find_map(|entry| {
            entry.material.problem().map(|problem| LibraryProblem::Material { key: entry.key.clone(), problem })
        });
        if let Some(problem) = unread {
            return Err(problem);
        }
        Ok(MaterialLibrary { id, name: file.name, materials: file.materials })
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

    /// Its materials, in the order of the file.
    #[must_use]
    pub fn materials(&self) -> &[MaterialEntry] {
        &self.materials
    }
}

/// The file of `bytes` read as RON, within the size of a library.
fn ron_of<T: for<'de> Deserialize<'de>>(bytes: &[u8]) -> Result<T, LibraryProblem> {
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_LIBRARY_BYTES {
        return Err(LibraryProblem::TooBig { limit: MAX_LIBRARY_BYTES });
    }
    let text = std::str::from_utf8(bytes).map_err(|_| LibraryProblem::NotText)?;
    ron::from_str(text)
        .map_err(|error| LibraryProblem::NotRon { line: error.span.start.line, column: error.span.start.col })
}

/// The format and the id of a library, checked: a format this build reads, an id that is one.
fn checked_head(format: u32, id: &str) -> Result<ResourceId, LibraryProblem> {
    if format > FORMAT {
        return Err(LibraryProblem::Newer { format });
    }
    ResourceId::new(id).ok_or(LibraryProblem::BadId)
}

/// The keys of the records of a library, checked: each a code, each once.
fn keys_checked<'a>(keys: impl Iterator<Item = &'a str>) -> Result<(), LibraryProblem> {
    let mut seen: Vec<&str> = Vec::new();
    for key in keys {
        if qymcad_value::Code::new(key).is_err() {
            return Err(LibraryProblem::BadKey { key: key.to_owned() });
        }
        if seen.contains(&key) {
            return Err(LibraryProblem::KeyTwice { key: key.to_owned() });
        }
        seen.push(key);
    }
    Ok(())
}

/// The refusal of the resource engine of a problem of a library.
fn refused(problem: &LibraryProblem) -> Refusal {
    Refusal::new(problem.phrase())
}

/// The bytes of a library file, refused as a folder.
fn file_bytes(bytes: &ResourceBytes) -> Result<&[u8], LibraryProblem> {
    match bytes {
        ResourceBytes::File(data) => Ok(data),
        ResourceBytes::Folder(_) => Err(LibraryProblem::NotAFile),
    }
}

impl Resource for ToolLibrary {
    const KIND: ResourceKind = ResourceKind::ToolLibrary;
    const LIMITS: Limits = Limits { max_bytes: MAX_LIBRARY_BYTES, max_entries: 1 };

    fn read(bytes: ResourceBytes) -> Result<ToolLibrary, Refusal> {
        file_bytes(&bytes).and_then(ToolLibrary::parse).map_err(|problem| refused(&problem))
    }

    fn id(&self) -> ResourceId {
        self.id.clone()
    }
}

impl Resource for MaterialLibrary {
    const KIND: ResourceKind = ResourceKind::MaterialLibrary;
    const LIMITS: Limits = Limits { max_bytes: MAX_LIBRARY_BYTES, max_entries: 1 };

    fn read(bytes: ResourceBytes) -> Result<MaterialLibrary, Refusal> {
        file_bytes(&bytes).and_then(MaterialLibrary::parse).map_err(|problem| refused(&problem))
    }

    fn id(&self) -> ResourceId {
        self.id.clone()
    }
}
