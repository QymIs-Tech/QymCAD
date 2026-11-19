//! Why a document file was not brought to the current schema: [`UpgradeRefusal`], said through [`Said`].

use qymcad_doc::LoadError;
use qymcad_mesh::MeshRefusal;
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

/// Why a document file was not brought to the current schema. Nothing of the file is taken when it is refused.
#[derive(Clone, Debug, PartialEq)]
pub enum UpgradeRefusal {
    /// The file was written by a newer version of the program, in a schema this build does not know.
    Newer {
        /// The schema of the file.
        schema: u32,
        /// The schema this build writes.
        current: u32,
    },
    /// The file names a schema before the earliest a step starts from: no released program wrote it.
    Older {
        /// The schema of the file.
        schema: u32,
        /// The earliest schema read.
        earliest: u32,
    },
    /// The document of the file is not text.
    NotText {
        /// The schema of the file.
        schema: u32,
    },
    /// The text is not a document of the schema the file names: damaged, or of another program.
    Unreadable {
        /// The schema of the file.
        schema: u32,
        /// What the text reader said, with the line and column it stopped at: its own words, for a person who reads
        /// the file by hand; the phrase around it says what happened.
        detail: String,
    },
    /// The records of an old document do not hang together: one names a record of the wrong kind or none.
    Broken {
        /// The schema of the file.
        schema: u32,
        /// The record that names it, by the number the file gives it.
        record: u64,
    },
    /// A mesh an old bundle stored beside its document is no mesh.
    Mesh {
        /// Why.
        refusal: MeshRefusal,
    },
    /// A text of the current schema its reader refuses.
    Document {
        /// The refusal of the document reader.
        error: LoadError,
    },
}

impl Said for UpgradeRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            UpgradeRefusal::Newer { schema, current } => Phrase::new(key!("upgrade-newer"))
                .with("schema", Arg::count(*schema))
                .with("current", Arg::count(*current)),
            UpgradeRefusal::Older { schema, earliest } => Phrase::new(key!("upgrade-older"))
                .with("schema", Arg::count(*schema))
                .with("earliest", Arg::count(*earliest)),
            UpgradeRefusal::NotText { schema } => {
                Phrase::new(key!("upgrade-not-text")).with("schema", Arg::count(*schema))
            }
            UpgradeRefusal::Unreadable { schema, detail } => Phrase::new(key!("upgrade-unreadable"))
                .with("schema", Arg::count(*schema))
                .with("detail", Arg::Text(detail.clone())),
            UpgradeRefusal::Broken { schema, record } => Phrase::new(key!("upgrade-broken"))
                .with("schema", Arg::count(*schema))
                .with("record", Arg::Text(record.to_string())),
            UpgradeRefusal::Mesh { refusal } => refusal.phrase(),
            UpgradeRefusal::Document { error } => error.phrase(),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            UpgradeRefusal::Newer { .. }
            | UpgradeRefusal::Older { .. }
            | UpgradeRefusal::NotText { .. }
            | UpgradeRefusal::Unreadable { .. }
            | UpgradeRefusal::Broken { .. }
            | UpgradeRefusal::Mesh { .. }
            | UpgradeRefusal::Document { .. } => Tone::Error,
        }
    }
}
