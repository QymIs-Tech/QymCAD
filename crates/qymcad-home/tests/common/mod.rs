//! What the checks of this crate share: a fresh folder per check under the build's own temporary folder, and a tiny
//! resource kind whose reader can be told to refuse.

use std::fs;
use std::path::{Path, PathBuf};

use qymcad_home::{Limits, Refusal, Resource, ResourceBytes, ResourceId, ResourceKind};
use qymcad_phrase::{Phrase, key};

/// An empty folder for one check, under the build's temporary folder, never a person's.
pub(crate) fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("qymcad-home").join(name);
    if dir.exists() {
        fs::remove_dir_all(&dir).unwrap();
    }
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A note: a scheme-kind resource whose file is `id: <id>` and whose reader refuses anything else.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Note {
    pub(crate) id: String,
}

impl Resource for Note {
    const KIND: ResourceKind = ResourceKind::Scheme;
    const LIMITS: Limits = Limits { max_bytes: 64, max_entries: 1 };

    fn read(bytes: ResourceBytes) -> Result<Note, Refusal> {
        let ResourceBytes::File(bytes) = bytes else { return Err(Refusal::new(Phrase::new(key!("test-not-a-file")))) };
        let text = String::from_utf8(bytes).map_err(|_| Refusal::new(Phrase::new(key!("test-not-text"))))?;
        let id = text.trim().strip_prefix("id: ").ok_or_else(|| Refusal::new(Phrase::new(key!("test-not-a-note"))))?;
        Ok(Note { id: id.to_owned() })
    }

    fn id(&self) -> ResourceId {
        ResourceId::new(&self.id).unwrap()
    }
}

/// The bytes of a note file.
pub(crate) fn note_bytes(id: &str) -> Vec<u8> {
    format!("id: {id}").into_bytes()
}
