//! The schema of the document file and the steps that bring a file of an earlier schema to it.
//!
//! A document file carries the number of its schema ([`SCHEMA`] is the current one). A change of what a saved file
//! means raises the number and adds one step here: a module `v<n>` that reads the shapes schema `n` wrote, as types of
//! its own copied from the build that wrote them, and makes the document of schema `n + 1`. [`upgrade`] is the one
//! door: the bundle reader hands it the text of the document and the number the bundle names, and it runs the steps
//! in order up to [`SCHEMA`]. A file of a newer schema is refused in words, never guessed at.
//!
//! What a step finds no place for in the current schema is listed in the [`UpgradeNote`] it returns - which kind of
//! record and how many - so the person is told once, on opening, what was left out; nothing is dropped in silence.
//! Derived data an old file kept beside the document (meshes, faces, rebuild errors) is not carried into the document:
//! the rebuild makes it again from the converted document. The meshes and faces of its bodies are read by
//! [`kept_body`] under the names of this build ([`KeptNames`], made by the step), so the file shows them the moment it
//! opens, as the released program did, while the rebuild runs.

mod kept;
mod note;
mod refusal;
mod v2;
mod v3;

pub use kept::{KeptBody, KeptFace, KeptFiles, KeptNames, kept_body};
pub use note::{LeftOut, LeftWhat, UpgradeNote};
pub use refusal::UpgradeRefusal;
pub use v2::stored_mesh;

use qymcad_doc::{DocumentFile, from_ron};

/// The schema of the document files this build writes. Raised by one with every change of what a saved file means,
/// together with the step from the schema before it.
pub const SCHEMA: u32 = 4;

/// The earliest schema a step starts from: files of schema 2 were written by the released program; nothing earlier
/// was ever given out.
pub const EARLIEST: u32 = 2;

/// A document file of the current schema, and what bringing it there did.
#[derive(Clone, Debug, PartialEq)]
pub struct Upgraded {
    /// The document, in the current schema. Not yet checked: the reader of the document checks it as it checks any
    /// file.
    pub file: DocumentFile,
    /// What the steps did, when the file was of an earlier schema; `None` for a file of the current one.
    pub note: Option<UpgradeNote>,
    /// The names the bodies an earlier schema kept beside its document are shown under ([`kept_body`]); `None` for a
    /// file of the current one, whose cache is its own.
    pub kept: Option<KeptNames>,
}

/// THE ONE DOOR: the text of a document of schema `schema`, brought to [`SCHEMA`] step by step. A file of the current
/// schema is read as it is; a file of an earlier one runs every step from its number up.
///
/// # Errors
///
/// [`UpgradeRefusal::Newer`] for a schema past [`SCHEMA`], [`UpgradeRefusal::Older`] for one before [`EARLIEST`],
/// [`UpgradeRefusal::NotText`] for bytes that are no text, [`UpgradeRefusal::Unreadable`] for a text the shapes of its
/// schema do not read, [`UpgradeRefusal::Broken`] for an old document whose records do not hang together, and
/// [`UpgradeRefusal::Document`] for a text of the current schema its reader refuses.
pub fn upgrade(document: &[u8], schema: u32) -> Result<Upgraded, UpgradeRefusal> {
    if schema > SCHEMA {
        return Err(UpgradeRefusal::Newer { schema, current: SCHEMA });
    }
    if schema < EARLIEST {
        return Err(UpgradeRefusal::Older { schema, earliest: EARLIEST });
    }
    let text = core::str::from_utf8(document).map_err(|_| UpgradeRefusal::NotText { schema })?;
    if schema == SCHEMA {
        let file = from_ron(text).map_err(|error| UpgradeRefusal::Document { error })?;
        return Ok(Upgraded { file, note: None, kept: None });
    }
    // schema 2 -> 3 -> 4; schema 3 -> 4 alone: the text of a document of schema 3 is the document of schema 4
    if schema == v3::FROM {
        let file = v3::to_v4(text)?;
        return Ok(Upgraded {
            file,
            note: Some(UpgradeNote { from: schema, to: SCHEMA, left_out: Vec::new() }),
            kept: None,
        });
    }
    let v3 = v2::to_v3(text)?;
    Ok(Upgraded {
        file: v3.file,
        note: Some(UpgradeNote { from: schema, to: SCHEMA, left_out: v3.left_out }),
        kept: Some(v3.kept),
    })
}
