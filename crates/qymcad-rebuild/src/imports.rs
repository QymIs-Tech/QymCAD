//! THE SOLIDS OF AN EMBEDDED EXACT FILE, read once for as long as the document holds the file. An import node reads
//! the embedded bytes of its STEP or IGES file through the kernel; every rebuild of the document made that read again
//! (the file parsed, every solid written as shape bytes and meshed for a display the pass throws away): on the
//! sample of a part cut from an imported body, 3 nodes, the read was most of a full rebuild of 400 ms. The scheduler
//! keeps what a read gave ([`ImportReads`]), and the next pass takes the shape bytes from it.
//!
//! A read is kept for the very buffer it was made from: the document shares the bytes of an embedded file between
//! its revisions, undo steps and copies ([`qymcad_doc::SourceRec::bytes`]), so the same buffer is the same file, and
//! the shape bytes a read of it gives are the same each time. A buffer only the keeper still holds is let go.

use std::sync::{Arc, Mutex, PoisonError};

use qymcad_kernel_port::{ExactFormat, ShapeBytes};

/// The reads of embedded exact files kept for the passes of one scheduler.
#[derive(Debug, Default)]
pub struct ImportReads {
    kept: Mutex<Vec<KeptRead>>,
}

/// One read kept: the buffer read, its format, and the shape bytes of its solids in the order of the file.
#[derive(Debug)]
struct KeptRead {
    bytes: Arc<[u8]>,
    format: ExactFormat,
    solids: Arc<[ShapeBytes]>,
}

/// An embedded file as a pass reads it: its buffer and its format.
#[derive(Clone, Copy)]
pub(crate) struct ImportFile<'f> {
    pub(crate) bytes: &'f Arc<[u8]>,
    pub(crate) format: ExactFormat,
}

impl ImportReads {
    /// The solids a read of `file` gave before, if one was kept.
    pub(crate) fn kept(&self, file: ImportFile<'_>) -> Option<Arc<[ShapeBytes]>> {
        let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        kept.iter()
            .find(|k| k.format == file.format && Arc::ptr_eq(&k.bytes, file.bytes))
            .map(|k| Arc::clone(&k.solids))
    }

    /// Keeps the solids a read of `file` gave, letting go of every buffer only the keeper still holds.
    pub(crate) fn keep(&self, file: ImportFile<'_>, solids: Arc<[ShapeBytes]>) {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        kept.retain(|k| Arc::strong_count(&k.bytes) > 1);
        kept.retain(|k| !(k.format == file.format && Arc::ptr_eq(&k.bytes, file.bytes)));
        kept.push(KeptRead { bytes: Arc::clone(file.bytes), format: file.format, solids });
    }
}

#[cfg(test)]
mod tests;
