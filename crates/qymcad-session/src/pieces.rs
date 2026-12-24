//! The files embedded in a document, as the rebuild reads them ([`EmbeddedFiles`]): the rebuild reads no file format
//! itself, and the session hands it the program's one mesh reader and its one table of formats.

use std::sync::{Arc, Mutex, PoisonError};

use qymcad_doc::{SourceItem, SourceRec};
use qymcad_io::{EmbeddedSide, ReadLimits, format_of_extension, read_mesh};
use qymcad_kernel_port::ExactFormat;
use qymcad_mesh::Mesh;
use qymcad_rebuild::EmbeddedFiles;

/// The mesh reader of the program, over the embedded originals of a document.
///
/// A piece is numbered by its place among the nodes of the file's tree that carry a piece, a repeated piece counted
/// again at every node that repeats it: the order the landing of a mesh file numbers its pieces in
/// ([`qymcad_io::MeshTree::numbered_pieces`]). An embedded file is read whole once, with the side files it keeps, and
/// its pieces kept for the very buffer read, as [`qymcad_rebuild`] keeps the reads of exact files: the document shares
/// an embedded file's bytes between its revisions, undo steps and copies, so the same buffer is the same file. A buffer
/// only the keeper still holds is let go. Measured on a glTF of 400 pieces built again from nothing in a debug build:
/// 1.54 s with the file read whole for every piece asked, 41 ms with its pieces kept.
#[derive(Debug, Default)]
pub(crate) struct FilePieces {
    read: Mutex<Vec<ReadFile>>,
}

/// The pieces of one embedded mesh file, by their number, kept for the buffer they were read from.
#[derive(Debug)]
struct ReadFile {
    bytes: Arc<[u8]>,
    pieces: Arc<[Mesh]>,
}

impl FilePieces {
    /// The pieces of `source` read before, if they were kept.
    fn kept(&self, source: &SourceRec) -> Option<Arc<[Mesh]>> {
        let read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        read.iter().find(|r| Arc::ptr_eq(&r.bytes, source.bytes.bytes())).map(|r| Arc::clone(&r.pieces))
    }

    /// The pieces of `source`, read now and kept.
    fn read(&self, source: &SourceRec) -> Option<Arc<[Mesh]>> {
        let format = format_of_extension(&source.extension)?;
        let side = EmbeddedSide { files: &source.side };
        let tree = read_mesh(source.bytes.bytes(), format.id, &ReadLimits::STANDARD, &side).ok()?;
        let pieces: Arc<[Mesh]> = tree.numbered_pieces().into_iter().map(|found| found.piece.mesh.clone()).collect();
        let mut read = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        read.retain(|r| Arc::strong_count(&r.bytes) > 1 && !Arc::ptr_eq(&r.bytes, source.bytes.bytes()));
        read.push(ReadFile { bytes: Arc::clone(source.bytes.bytes()), pieces: Arc::clone(&pieces) });
        Some(pieces)
    }
}

impl EmbeddedFiles for FilePieces {
    fn piece(&self, source: &SourceRec, piece: SourceItem) -> Option<Mesh> {
        let pieces = match self.kept(source) {
            Some(pieces) => pieces,
            None => self.read(source)?,
        };
        pieces.get(usize::try_from(piece.index).ok()?).cloned()
    }

    fn exact_format(&self, source: &SourceRec) -> Option<ExactFormat> {
        let format = format_of_extension(&source.extension)?;
        ExactFormat::try_from(format.id).ok()
    }
}
