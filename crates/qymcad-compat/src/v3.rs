//! The step from schema 3 to schema 4. Schema 4 adds the side files of the sections add-ons keep in the bundle
//! (`workbenches/<code>.side/`, the copies of bodies the machining works on); the text of the document is the same in
//! both. The one job owned here: read a document of schema 3 as the document of schema 4 it is. A build of schema 3
//! refuses a file of schema 4 in words, rather than opening it and losing its side files at the next save.

use qymcad_doc::{DocumentFile, from_ron};

use crate::refusal::UpgradeRefusal;

/// The schema this step reads.
pub(crate) const FROM: u32 = 3;

/// The document of schema 4 a text of schema 3 holds: the same text, read.
pub(crate) fn to_v4(text: &str) -> Result<DocumentFile, UpgradeRefusal> {
    from_ron(text).map_err(|error| UpgradeRefusal::Document { error })
}
