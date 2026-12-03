//! WHAT THE CARD HOLDS OF THE GEOMETRY, piece by piece, and what of a new frame's blocks it must be sent: the one job
//! owned here. A drag moves one part of a board of hundreds, or the whole board: a block stays in the frame of its
//! body and the card carries it by the placement of its piece, so a drag sends the card no piece at all.

use crate::{ChunkPlace, GpuBlocks, PieceMade, PieceOf};

/// What the card holds: each piece where it lies, how long it is and the number it was made under, in the order of
/// the blocks sent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeldPieces {
    pieces: Vec<HeldPiece>,
}

/// One piece the card holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct HeldPiece {
    of: PieceOf,
    place: ChunkPlace,
    vertices: usize,
    indices: usize,
    made: PieceMade,
}

/// What of a frame's blocks goes to the card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sending {
    /// Every piece, the buffers made anew: the pieces lie elsewhere, or are other in number or length.
    All,
    /// These pieces, by their index among the blocks' pieces, written where they lie; none when the card holds all.
    Pieces(Vec<usize>),
}

impl HeldPieces {
    /// What the card holds once `blocks` were sent.
    #[must_use]
    pub fn of(blocks: &GpuBlocks) -> HeldPieces {
        HeldPieces {
            pieces: blocks
                .pieces
                .iter()
                .map(|piece| HeldPiece {
                    of: piece.of,
                    place: piece.place,
                    vertices: piece.vertices.len(),
                    indices: piece.indices.len(),
                    made: piece.made,
                })
                .collect(),
        }
    }

    /// WHAT OF `blocks` THE CARD MUST BE SENT: every piece where the buffers it holds no longer fit them, else only
    /// the pieces made under another number, each written over its own place.
    #[must_use]
    pub fn sending(&self, blocks: &GpuBlocks) -> Sending {
        let now = HeldPieces::of(blocks);
        if now.pieces.len() != self.pieces.len() {
            return Sending::All;
        }
        let mut send = Vec::new();
        for (at, new) in now.pieces.iter().enumerate() {
            let Some(held) = self.pieces.get(at) else { return Sending::All };
            if new.place != held.place || new.vertices != held.vertices || new.indices != held.indices {
                return Sending::All;
            }
            if new.made != held.made || new.of != held.of {
                send.push(at);
            }
        }
        Sending::Pieces(send)
    }
}
