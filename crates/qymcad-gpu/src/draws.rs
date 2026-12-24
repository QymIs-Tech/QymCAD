//! THE CALLS THE BODIES OF A FRAME ARE DRAWN BY: the pieces of one making drawn alike, wherever each stands, are one
//! call over as many instances - a bolt standing a hundred times is drawn by one. The one job owned here: gather the
//! pieces a frame draws into calls, and write where each instance stands ([`Stands`]) for them to read.

use std::collections::HashMap;

use qymcad_math::Placement;
use qymcad_raster::CardWork;
use qymcad_scene::{ChunkPlace, GpuBlocks, GpuPiece, Pass, PieceMade, PieceOf};

use crate::GpuDevice;
use crate::numbers::Bytes;
use crate::overlays::Grown;
use crate::pipelines::INSTANCE_BYTES;
use crate::seen::{Seen, SeenItems};
use crate::sending::SceneBuffers;
use crate::upload::place;

/// Which triangles of a piece are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Detail {
    /// Its own.
    Whole,
    /// The coarse ones, over the same vertices.
    Coarse,
}

/// What the pieces of one call have in common.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Alike {
    made: PieceMade,
    detail: Detail,
    pass: Pass,
}

/// One call of the bodies: the triangles it draws and the instances it draws them at.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Call {
    /// Where the piece lies: its buffer and its first vertex.
    pub(crate) place: ChunkPlace,
    /// The pass it is of.
    pub(crate) pass: Pass,
    /// The first index in the buffer.
    pub(crate) first_index: u32,
    /// How many indices.
    pub(crate) indices: u32,
    /// The first instance.
    pub(crate) first: u32,
    /// How many instances.
    pub(crate) count: u32,
}

/// An instance of a call: its rows of the look table and where it stands.
#[derive(Clone, Copy)]
struct Stands {
    first_row: u32,
    rows: u32,
    world: Placement,
}

/// The pieces gathered into one call so far.
struct Gathered {
    call: Call,
    stands: Vec<Stands>,
}

/// What of a frame's blocks is drawn.
#[derive(Clone, Copy)]
pub(crate) struct CallsAsk<'a> {
    /// The blocks.
    pub(crate) blocks: &'a GpuBlocks,
    /// What of them the camera sees.
    pub(crate) seen: &'a SeenItems,
    /// What of them the card holds.
    pub(crate) scene: &'a SceneBuffers,
}

/// The calls of a frame and where their instances stand, on the card.
#[derive(Debug, Default)]
pub(crate) struct BodyCalls {
    calls: Vec<Call>,
    instances: Grown,
}

impl BodyCalls {
    /// Gathers the pieces of the frame the camera sees and the card holds, a small one by its coarse triangles, in the
    /// order of the first piece of each call, and writes their instances.
    pub(crate) fn write(&mut self, gpu: &GpuDevice, ask: &CallsAsk<'_>) {
        let mut gathered: Vec<Gathered> = Vec::new();
        let mut at: HashMap<Alike, usize> = HashMap::new();
        for piece in &ask.blocks.pieces {
            let seen = ask.seen.piece(piece.of);
            if seen == Seen::Out || !ask.scene.draws(piece) {
                continue;
            }
            let detail = if seen == Seen::Small && !piece.coarse.is_empty() { Detail::Coarse } else { Detail::Whole };
            let alike = Alike { made: piece.made, detail, pass: pass_of(ask.blocks, piece) };
            let next = gathered.len();
            let call = *at.entry(alike).or_insert(next);
            if call == next {
                gathered.push(Gathered { call: call_of(piece, alike), stands: Vec::new() });
            }
            if let Some(one) = gathered.get_mut(call) {
                one.stands.push(Stands { first_row: piece.first_row, rows: piece.rows, world: piece.world });
            }
        }
        let mut out = Bytes::default();
        let mut first = 0_u32;
        self.calls.clear();
        for Gathered { call, stands } in gathered {
            let count = qymcad_value::count32(stands.len());
            for Stands { first_row, rows, world } in stands {
                out.u32(first_row);
                out.u32(rows);
                place(&mut out, world);
            }
            self.calls.push(Call { first, count, ..call });
            first = first.saturating_add(count);
        }
        self.instances.write(gpu, &out.done(), INSTANCE_BYTES, "qymcad-instances");
    }

    /// The calls of `pass`, in the order they are drawn.
    pub(crate) fn of(&self, pass: Pass) -> impl Iterator<Item = &Call> {
        self.calls.iter().filter(move |call| call.pass == pass)
    }

    /// Where the instances stand, once any was written.
    pub(crate) fn instances(&self) -> Option<&wgpu::Buffer> {
        self.instances.buffer()
    }

    /// `work` with the calls of the frame counted.
    pub(crate) fn counted(&self, work: CardWork) -> CardWork {
        CardWork { body_calls: qymcad_value::count32(self.calls.len()), ..work }
    }
}

/// The pass `piece` is drawn in: the caps of a section are solid, a body goes by its look.
fn pass_of(blocks: &GpuBlocks, piece: &GpuPiece) -> Pass {
    match piece.of {
        PieceOf::Caps => Pass::Solid,
        PieceOf::Item(_) => {
            let row = usize::try_from(piece.first_row).ok().and_then(|row| blocks.looks.get(row));
            row.map_or(Pass::Solid, |row| row.pass)
        }
    }
}

/// The call that draws `piece` as `alike` says, with no instance yet.
fn call_of(piece: &GpuPiece, alike: Alike) -> Call {
    let whole = qymcad_value::count32(piece.indices.len());
    let first = piece.place.first_index;
    // the coarse indices lie after the whole ones
    let coarse = Call {
        place: piece.place,
        pass: alike.pass,
        first_index: first.saturating_add(whole),
        indices: qymcad_value::count32(piece.coarse.len()),
        first: 0,
        count: 0,
    };
    match alike.detail {
        Detail::Coarse => coarse,
        Detail::Whole => Call { first_index: first, indices: whole, ..coarse },
    }
}
