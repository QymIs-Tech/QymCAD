//! The sections of the document an add-on keeps: one per add-on code, bytes the document never reads. The one job owned
//! here: a section is kept byte for byte, whether its add-on is on, off or absent, so a document opened without the
//! add-on and saved again hands the section back as it was read.
//!
//! The bytes are opaque here: the add-on's own codec reads and writes them (`qymcad-tool`), and the one door that
//! changes them is an operation of the document run through [`crate::History::run`], so a change of a section is an
//! undo step like any other. The bundle stores each section as a file of its own (`workbenches/<code>.ron`).

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::Serialize;

use qymcad_value::Code;

/// The sections of a document by the code of the add-on that keeps each.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Sections {
    map: BTreeMap<Code, Arc<[u8]>>,
}

impl Sections {
    /// The sections of `map`.
    #[must_use]
    pub fn of(map: BTreeMap<Code, Arc<[u8]>>) -> Sections {
        Sections { map }
    }

    /// The bytes of the section of `code`, as stored.
    #[must_use]
    pub fn get(&self, code: &Code) -> Option<&[u8]> {
        self.map.get(code).map(AsRef::as_ref)
    }

    /// The codes of every section held, in order.
    pub fn codes(&self) -> impl Iterator<Item = &Code> {
        self.map.keys()
    }

    /// The sections as a map, for the file.
    #[must_use]
    pub fn map(&self) -> &BTreeMap<Code, Arc<[u8]>> {
        &self.map
    }

    /// Puts `bytes` as the section of `code`, replacing what it held.
    pub fn put(&mut self, code: Code, bytes: Arc<[u8]>) {
        self.map.insert(code, bytes);
    }

    /// Takes the section of `code` away; what it held, if it held anything.
    pub fn remove(&mut self, code: &Code) -> Option<Arc<[u8]>> {
        self.map.remove(code)
    }
}
