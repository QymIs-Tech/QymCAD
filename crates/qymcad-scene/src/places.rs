//! WHERE THE PIECES OF THE SCENE LIE AMONG THE BUFFERS OF THE CARD, from one call to the next. The one job owned here:
//! a piece drawn as it was stays where it lay, and one made anew lies over its own place while the place holds it - so
//! a stock being cut sends the card the tiles cut, not those laid after them.
//!
//! A scene laid the first time is laid end to end, nothing spared: a scene that stands wastes no memory of the card. A
//! piece that outgrew its place, and a buffer that outgrew its length, are given half as much again. A place let go is
//! given to the next piece it holds; no piece lies there and nothing draws it, as a draw reads the indices of its piece
//! and no further. Where more than half of what is laid holds nothing drawn, every piece is laid anew.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, HashMap};

use crate::gpu::ChunkRoom;
use crate::{ChunkPlace, GpuPiece, PieceMade, PieceOf};

/// How many times what is drawn the places laid may take before every piece is laid anew. Twice stands clear of the
/// half as much again a place is given ([`ChunkRoom::roomy`]), so a scene just laid anew is never laid anew again.
const MOST_LAID: u64 = 2;

/// Whose place it is: the same from call to call, where the making of the piece ([`PieceMade`]) is another each time
/// it is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct PlaceOf {
    of: PieceOf,
    part: u32,
}

impl PlaceOf {
    /// Whose place `piece` takes.
    fn of(piece: &GpuPiece) -> PlaceOf {
        PlaceOf { of: piece.of, part: piece.made.part }
    }
}

/// How much a piece is given where it is laid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fit {
    /// As much as it takes.
    Tight,
    /// Half as much again: it outgrew a place before and will again.
    Roomy,
}

/// What is to be given room, and the most one buffer holds.
#[derive(Clone, Copy, Debug)]
struct Within {
    needs: ChunkRoom,
    most: ChunkRoom,
}

impl Fit {
    /// The room given to `within.needs`.
    fn given(self, within: Within) -> ChunkRoom {
        match self {
            Fit::Tight => within.needs,
            Fit::Roomy => within.needs.roomy(within.most),
        }
    }
}

/// What a piece was laid as in the last call.
#[derive(Clone, Copy, Debug)]
struct Stood {
    made: PieceMade,
    fit: Fit,
}

/// A place: where it begins, how much it holds and how much of it is drawn.
#[derive(Clone, Copy, Debug)]
struct Lot {
    place: ChunkPlace,
    room: ChunkRoom,
    drawn: ChunkRoom,
}

/// A buffer: how much of it is given out as places, and how long it is.
#[derive(Clone, Copy, Debug, Default)]
struct Chunk {
    laid: ChunkRoom,
    room: ChunkRoom,
}

/// A piece with no place yet.
#[derive(Clone, Copy, Debug)]
struct Homeless {
    made: PieceMade,
    needs: ChunkRoom,
    fit: Fit,
}

/// THE PLACES OF THE PIECES, kept from call to call.
#[derive(Debug, Default)]
pub(crate) struct Places {
    /// The place of each making: the pieces of one making are the same contents and lie in one place.
    lots: BTreeMap<PieceMade, Lot>,
    stood: HashMap<PlaceOf, Stood>,
    free: Vec<Lot>,
    chunks: Vec<Chunk>,
    /// The most one buffer holds.
    most: ChunkRoom,
}

impl Places {
    /// Gives each of `pieces` its place among buffers holding `most`.
    pub(crate) fn place(&mut self, pieces: &mut [GpuPiece], most: ChunkRoom) {
        if !pieces.iter().any(|piece| self.stood.contains_key(&PlaceOf::of(piece))) {
            // nothing of the last scene is drawn: another scene, laid as the first one
            *self = Places::default();
        }
        self.most = most;
        self.lay(pieces);
        if self.is_wasteful() {
            self.lots.clear();
            self.free.clear();
            self.chunks.clear();
            self.lay(pieces);
        }
        for piece in pieces {
            if let Some(lot) = self.lots.get(&piece.made) {
                piece.place = lot.place;
            }
        }
    }

    /// How long each buffer is.
    pub(crate) fn rooms(&self) -> Vec<ChunkRoom> {
        self.chunks.iter().map(|chunk| chunk.room).collect()
    }

    /// Finds a place for the making of each of `pieces`: the one it lies in, the one the piece had where that holds it,
    /// one let go, or a new one at the end.
    fn lay(&mut self, pieces: &[GpuPiece]) {
        let stood = std::mem::take(&mut self.stood);
        let mut before = std::mem::take(&mut self.lots);
        // first what is drawn as it was, or a copy changed would lie over the place the others still draw
        for piece in pieces {
            if let Some(lot) = before.remove(&piece.made) {
                self.lots.insert(piece.made, lot);
            }
        }
        let homeless = self.housed(pieces, &stood, &mut before);
        self.free.extend(before.into_values());
        for one in homeless {
            if !self.lots.contains_key(&one.made) {
                let room = one.fit.given(Within { needs: one.needs, most: self.most });
                let lot = self.let_go(room).unwrap_or_else(|| self.appended(room));
                self.lots.insert(one.made, Lot { drawn: one.needs, ..lot });
            }
        }
        let fit = if stood.is_empty() { Fit::Tight } else { Fit::Roomy };
        let most = self.most;
        for chunk in self.chunks.iter_mut().filter(|chunk| !chunk.room.holds(chunk.laid)) {
            chunk.room = fit.given(Within { needs: chunk.laid, most });
        }
    }

    /// Each of `pieces` with no place taken into the one it had in the last call, out of those `before`, where that
    /// holds it; those with none, their old places let go. What every piece is laid as is noted for the next call.
    fn housed(
        &mut self,
        pieces: &[GpuPiece],
        stood: &HashMap<PlaceOf, Stood>,
        before: &mut BTreeMap<PieceMade, Lot>,
    ) -> Vec<Homeless> {
        let mut homeless = Vec::new();
        for piece in pieces {
            let of = PlaceOf::of(piece);
            let last = stood.get(&of).copied();
            let mut fit = last.map_or(Fit::Tight, |last| last.fit);
            if let Entry::Vacant(place) = self.lots.entry(piece.made) {
                let needs = ChunkRoom::needed_by(piece);
                match last.and_then(|last| before.remove(&last.made)) {
                    Some(own) if own.room.holds(needs) => {
                        place.insert(Lot { drawn: needs, ..own });
                    }
                    outgrown => {
                        fit = if outgrown.is_some() { Fit::Roomy } else { fit };
                        self.free.extend(outgrown);
                        homeless.push(Homeless { made: piece.made, needs, fit });
                    }
                }
            }
            self.stood.insert(of, Stood { made: piece.made, fit });
        }
        homeless
    }

    /// The smallest place let go that holds `room`, taken.
    fn let_go(&mut self, room: ChunkRoom) -> Option<Lot> {
        let holding = self.free.iter().enumerate().filter(|(_, lot)| lot.room.holds(room));
        let least = holding.min_by_key(|(_, lot)| u64::from(lot.room.vertices) + u64::from(lot.room.indices));
        let at = least.map(|(at, _)| at)?;
        Some(self.free.swap_remove(at))
    }

    /// A new place of `room` after the last, in a new buffer where the last one does not hold it. A piece bigger than
    /// an empty buffer is laid in one of its own rather than lost.
    fn appended(&mut self, room: ChunkRoom) -> Lot {
        let last = self.chunks.last().filter(|chunk| self.most.holds(chunk.laid.with(room))).copied();
        if last.is_none() {
            self.chunks.push(Chunk::default());
        }
        let first = last.unwrap_or_default().laid;
        if let Some(chunk) = self.chunks.last_mut() {
            chunk.laid = first.with(room);
        }
        let chunk = qymcad_value::count32(self.chunks.len().saturating_sub(1));
        let place = ChunkPlace { chunk, first_vertex: first.vertices, first_index: first.indices };
        Lot { place, room, drawn: ChunkRoom::default() }
    }

    /// Whether the places laid take more than [`MOST_LAID`] times what is drawn, of vertices or of indices.
    fn is_wasteful(&self) -> bool {
        let wastes = |count: fn(ChunkRoom) -> u32| {
            let laid: u64 = self.chunks.iter().map(|chunk| u64::from(count(chunk.laid))).sum();
            let drawn: u64 = self.lots.values().map(|lot| u64::from(count(lot.drawn))).sum();
            laid > drawn.saturating_mul(MOST_LAID)
        };
        wastes(|room| room.vertices) || wastes(|room| room.indices)
    }
}
