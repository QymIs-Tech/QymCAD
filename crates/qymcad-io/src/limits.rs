//! How much one file may make: pieces placed, triangles, curves and the bytes of one package entry, and the counter a
//! reader spends them from.
//!
//! The depth a reader follows is the program's ([`qymcad_value::Limits`]); the fan-out is counted here, because depth
//! alone does not bound it. Reported behaviour: a DXF INSERT of 65,536 x 65,536 copies, a glTF node tree of two
//! children per level 64 levels deep, and an IGES 412 array of 2^32 positions each passed every depth limit and froze
//! the window or ran the memory out. Every placement and every curve spends from one budget per read, and the read
//! is refused at the first one past it.

use qymcad_value::Limits;

use crate::refusal::{CountWhat, FileRefusal};

/// The most placements a file makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PieceLimit {
    /// The most.
    pub most: u64,
}

/// The most triangles a mesh file brings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TriangleLimit {
    /// The most.
    pub most: u64,
}

/// The most curves a drawing brings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CurveLimit {
    /// The most.
    pub most: u64,
}

/// The most bytes one package entry unpacks to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ByteLimit {
    /// The most.
    pub most: u64,
}

/// The limits of one read. [`ReadLimits::STANDARD`] in the program; a check lowers them to reach a refusal with a
/// small file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadLimits {
    /// Placements.
    pub pieces: PieceLimit,
    /// Triangles.
    pub triangles: TriangleLimit,
    /// Curves.
    pub curves: CurveLimit,
    /// Bytes of one package entry.
    pub entry: ByteLimit,
}

impl ReadLimits {
    /// The limits of the program, each with its reason at [`Limits`].
    pub const STANDARD: ReadLimits = ReadLimits {
        pieces: PieceLimit { most: Limits::MAX_FILE_PIECES },
        triangles: TriangleLimit { most: Limits::MAX_FILE_TRIANGLES },
        curves: CurveLimit { most: Limits::MAX_FILE_CURVES },
        entry: ByteLimit { most: Limits::MAX_ENTRY_BYTES },
    };
}

/// What one read has spent of its limits.
#[derive(Clone, Debug)]
pub(crate) struct Budget {
    limits: ReadLimits,
    pieces: u64,
    triangles: u64,
    curves: u64,
}

impl Budget {
    /// A fresh budget.
    pub(crate) fn new(limits: &ReadLimits) -> Budget {
        Budget { limits: *limits, pieces: 0, triangles: 0, curves: 0 }
    }

    /// One more placement.
    pub(crate) fn piece(&mut self) -> Result<(), FileRefusal> {
        self.pieces = self.pieces.saturating_add(1);
        if self.pieces > self.limits.pieces.most {
            return Err(FileRefusal::TooMany { what: CountWhat::Pieces, limit: self.limits.pieces.most });
        }
        Ok(())
    }

    /// `count` more triangles.
    pub(crate) fn triangles(&mut self, count: usize) -> Result<(), FileRefusal> {
        self.triangles = self.triangles.saturating_add(u64::try_from(count).unwrap_or(u64::MAX));
        if self.triangles > self.limits.triangles.most {
            return Err(FileRefusal::TooMany { what: CountWhat::Triangles, limit: self.limits.triangles.most });
        }
        Ok(())
    }

    /// One more curve.
    pub(crate) fn curve(&mut self) -> Result<(), FileRefusal> {
        self.curves = self.curves.saturating_add(1);
        if self.curves > self.limits.curves.most {
            return Err(FileRefusal::TooMany { what: CountWhat::Curves, limit: self.limits.curves.most });
        }
        Ok(())
    }

    /// The most bytes one entry may unpack to.
    pub(crate) fn entry_bytes(&self) -> u64 {
        self.limits.entry.most
    }
}
