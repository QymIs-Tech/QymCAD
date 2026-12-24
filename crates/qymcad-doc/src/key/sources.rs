//! The embedded originals in the key of a document: a source fed exactly as its serialization feeds it, but for its
//! bytes, whose digest it carries ([`crate::FileBytes`]) - the serialization would pass over all of them again. The one
//! job owned here: that feeding. The destructuring names every field, so a field added does not compile until it is
//! fed, and the check beside holds the value equal to the digest of the serialization, bit for bit: a saved cache is
//! stamped with it.

use super::feed::{KeyHasher, feed, open_sequence, open_struct};
use crate::FileBytes;
use crate::records::{SideRec, SourceRec};

/// Feeds `source`.
pub(super) fn feed_source(source: &SourceRec, h: &mut KeyHasher) {
    let SourceRec { id, file_name, extension, bytes, side } = source;
    open_struct(h);
    feed(id, h);
    feed(file_name, h);
    feed(extension, h);
    feed_bytes(bytes, h);
    open_sequence(h);
    for file in side {
        let SideRec { name, bytes } = file;
        open_struct(h);
        feed(name, h);
        feed_bytes(bytes, h);
        h.count(SIDE_FIELDS);
    }
    h.count(side.len());
    h.count(SOURCE_FIELDS);
}

/// The fields of a source, the count its structure closes with.
const SOURCE_FIELDS: usize = 5;
/// The fields of a side file.
const SIDE_FIELDS: usize = 2;

fn feed_bytes(bytes: &FileBytes, h: &mut KeyHasher) {
    h.digested(bytes.bytes().len(), bytes.digest());
}
