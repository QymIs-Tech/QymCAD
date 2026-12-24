//! WHAT THE CARD HOLDS OF THE GEOMETRY, piece by piece, and what of a new frame's blocks it must be sent: the one job
//! owned here. A piece keeps its place from frame to frame ([`GpuPiece::place`]) and stands in
//! the frame of its body, carried by its placement: a body dragged sends the card nothing, a tile of a stock cut sends
//! that tile, wherever the pieces after it lie.

use std::collections::{HashMap, HashSet};

use crate::{ChunkPlace, ChunkRoom, GpuBlocks, GpuPiece, PieceMade};

/// What the card holds: how long its buffers are and where the pieces of each making lie in them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeldPieces {
    rooms: Vec<ChunkRoom>,
    places: HashMap<PieceMade, ChunkPlace>,
}

/// What of a frame's blocks goes to the card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sending {
    /// Every piece, the buffers made anew: they are other in number or in length.
    All,
    /// These pieces, by their index among the blocks' pieces, written where they lie, one for all of one making; none
    /// when the card holds all.
    Pieces(Vec<usize>),
}

impl HeldPieces {
    /// What the card holds once `blocks` were sent.
    #[must_use]
    pub fn of(blocks: &GpuBlocks) -> HeldPieces {
        HeldPieces {
            rooms: blocks.rooms.clone(),
            places: blocks.pieces.iter().map(|piece| (piece.made, piece.place)).collect(),
        }
    }

    /// WHAT OF `blocks` THE CARD MUST BE SENT: every piece where its buffers are not the ones they are laid in, else
    /// only the pieces it does not hold where they lie.
    #[must_use]
    pub fn sending(&self, blocks: &GpuBlocks) -> Sending {
        if self.rooms != blocks.rooms {
            return Sending::All;
        }
        let mut told: HashSet<PieceMade> = HashSet::new();
        let mut is_new =
            |piece: &GpuPiece| self.places.get(&piece.made) != Some(&piece.place) && told.insert(piece.made);
        let pieces = blocks.pieces.iter().enumerate();
        Sending::Pieces(pieces.filter(|(_, piece)| is_new(piece)).map(|(at, _)| at).collect())
    }
}
