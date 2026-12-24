//! THE GEOMETRY OF THE SCENE ON THE CARD: the buffers its pieces lie in, and how fast they are filled. The one job
//! owned here: every frame, write of the blocks what the card does not hold and the pace lets, and say which pieces it
//! holds whole - only those are drawn.
//!
//! The geometry is uploaded again only when its identity changes ([`GeometryKey`]), and then only the pieces the card
//! does not hold where they lie ([`HeldPieces`]): a tile of a stock cut sends that tile, not the stock. Buffers made
//! anew take the pieces held out of the old ones on the card itself. Reported behaviour: with the highlight baked into
//! every vertex, the pointer over a part sent an engine of 23 million vertices (739 MB) to the card again, and the
//! window froze.

use std::collections::{HashMap, HashSet};

use qymcad_doc::ItemRef;
use qymcad_raster::CardWork;
use qymcad_scene::{
    ChunkPlace, ChunkRoom, GeometryKey, GpuBlocks, GpuPiece, HeldPieces, INDEX_BYTES, PieceMade, PieceOf, Sending,
    VERTEX_BYTES,
};

use crate::GpuDevice;
use crate::numbers::Bytes;
use crate::seen::{Seen, SeenItems};

/// HOW FAST THE GEOMETRY A SCENE BRINGS GOES TO THE CARD.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pace {
    /// All of it before the frame that shows it: a picture drawn once is whole.
    #[default]
    Whole,
    /// At most so many bytes a frame of the bodies not yet in the picture, those the camera sees first; a frame is
    /// drawn without the bodies the card does not hold and tells how much waits ([`CardWork::waiting`]). A body that
    /// was in the picture and is made anew is sent at once, over the pace: it would blink out of the picture.
    PerFrame {
        /// The bytes.
        bytes: u64,
    },
}

/// What a frame is sent of.
#[derive(Clone, Copy)]
pub(crate) struct SendAsk<'a> {
    /// The blocks of the frame.
    pub(crate) blocks: &'a GpuBlocks,
    /// What of them the camera sees.
    pub(crate) seen: &'a SeenItems,
    /// How fast they go.
    pub(crate) pace: Pace,
}

/// One buffer of vertices and its buffer of indices.
#[derive(Debug)]
pub(crate) struct Chunk {
    /// The vertices.
    pub(crate) vertices: wgpu::Buffer,
    /// The indices, local to each piece.
    pub(crate) indices: wgpu::Buffer,
}

/// How soon a piece goes, the soonest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Due {
    /// With this frame, whatever it takes.
    Now,
    /// Begun in a frame before.
    Begun,
    /// The camera sees it.
    Seen,
    /// It is past the picture.
    Later,
}

/// A piece written in part: too big for what was left of a frame.
#[derive(Clone, Copy, Debug)]
struct Underway {
    made: PieceMade,
    place: ChunkPlace,
    /// How much of it is written, its vertices first, then its triangles.
    written: ChunkRoom,
}

impl Underway {
    /// Whether it is `piece`, where it now lies.
    fn is(&self, piece: &GpuPiece) -> bool {
        self.made == piece.made && self.place == piece.place
    }
}

/// The part of a piece written by one frame.
#[derive(Clone, Copy)]
struct Stretch {
    from: ChunkRoom,
    to: ChunkRoom,
}

impl Stretch {
    /// Its beginning, as far as `bytes` reach.
    fn first(self, bytes: u64) -> Stretch {
        let Stretch { from, to: whole } = self;
        let fits = |bytes: u64, each: u64| u32::try_from(bytes / each.max(1)).unwrap_or(u32::MAX);
        let vertices = whole.vertices.saturating_sub(from.vertices).min(fits(bytes, VERTEX_BYTES));
        let mut to = ChunkRoom { vertices: from.vertices.saturating_add(vertices), ..from };
        if to.vertices == whole.vertices {
            let left = bytes.saturating_sub(u64::from(vertices) * VERTEX_BYTES);
            let indices = whole.indices.saturating_sub(from.indices).min(fits(left, INDEX_BYTES));
            to.indices = from.indices.saturating_add(indices);
        }
        Stretch { from, to }
    }

    /// The bytes it takes.
    fn bytes(self) -> u64 {
        self.to.bytes().saturating_sub(self.from.bytes())
    }
}

/// A count of a room as an index of a slice.
fn index(count: u32) -> usize {
    usize::try_from(count).unwrap_or(usize::MAX)
}

/// The bytes of one element as a size in memory.
fn size_of(bytes: u64) -> usize {
    usize::try_from(bytes).unwrap_or(0)
}

/// The buffers of the scene, laid as the blocks place their pieces.
#[derive(Debug, Default)]
pub(crate) struct SceneBuffers {
    chunks: Vec<Chunk>,
    geometry: Option<GeometryKey>,
    /// The pieces the chunks hold whole, where each lies and what it was made under.
    held: HeldPieces,
    underway: Option<Underway>,
    /// The bytes the last frame left for the ones after it.
    waiting: u64,
    /// The items drawn whole by the last frame.
    drawn: HashSet<ItemRef>,
}

impl SceneBuffers {
    /// Sends of the geometry of `ask.blocks` what the card does not hold, as fast as the pace lets.
    pub(crate) fn send(&mut self, gpu: &GpuDevice, ask: &SendAsk<'_>) -> CardWork {
        let blocks = ask.blocks;
        if self.geometry == Some(blocks.geometry) && self.waiting == 0 {
            return CardWork::default();
        }
        let mut sending = self.held.sending(blocks);
        if sending == Sending::All {
            self.lay_anew(gpu, blocks);
            sending = self.held.sending(blocks);
        }
        self.held.keep(blocks);
        let mut work = CardWork::default();
        if let Sending::Pieces(new) = sending {
            let mut new: Vec<&GpuPiece> = new.into_iter().filter_map(|at| blocks.pieces.get(at)).collect();
            let due = self.due(&new, ask);
            new.sort_by_key(|piece| due.get(&piece.made).copied().unwrap_or(Due::Later));
            let mut left = match ask.pace {
                Pace::Whole => u64::MAX,
                // a vertex a frame at the least, or a piece would never end
                Pace::PerFrame { bytes } => bytes.max(VERTEX_BYTES),
            };
            let begun = self.underway.take();
            for piece in new {
                let whole = ChunkRoom::needed_by(piece);
                let from = begun.filter(|one| one.is(piece)).map_or_else(ChunkRoom::default, |one| one.written);
                let now = due.get(&piece.made) == Some(&Due::Now);
                let rest = Stretch { from, to: whole };
                let stretch = if now { rest } else { rest.first(left) };
                self.write(gpu, piece, stretch);
                let bytes = stretch.bytes();
                work.sent = work.sent.saturating_add(bytes);
                if !now {
                    left = left.saturating_sub(bytes);
                }
                if stretch.to == whole {
                    self.held.took(piece);
                    continue;
                }
                if stretch.to != ChunkRoom::default() && self.underway.is_none() {
                    self.underway = Some(Underway { made: piece.made, place: piece.place, written: stretch.to });
                }
                work.waiting = work.waiting.saturating_add(whole.bytes().saturating_sub(stretch.to.bytes()));
            }
        }
        self.geometry = Some(blocks.geometry);
        self.waiting = work.waiting;
        self.note_drawn(blocks);
        work
    }

    /// How soon each of `new` goes: the soonest any of the places it stands in asks.
    fn due(&self, new: &[&GpuPiece], ask: &SendAsk<'_>) -> HashMap<PieceMade, Due> {
        let mut due: HashMap<PieceMade, Due> = new.iter().map(|piece| (piece.made, Due::Later)).collect();
        for piece in &ask.blocks.pieces {
            let Some(least) = due.get_mut(&piece.made) else { continue };
            let own = match (ask.pace, piece.of) {
                (Pace::Whole, _) | (Pace::PerFrame { .. }, PieceOf::Caps) => Due::Now,
                (Pace::PerFrame { .. }, PieceOf::Item(item)) if self.drawn.contains(&item) => Due::Now,
                (Pace::PerFrame { .. }, PieceOf::Item(_)) if self.underway.is_some_and(|one| one.is(piece)) => {
                    Due::Begun
                }
                (Pace::PerFrame { .. }, PieceOf::Item(item)) => match ask.seen.item(item) {
                    Seen::Out => Due::Later,
                    Seen::Small | Seen::Whole => Due::Seen,
                },
            };
            *least = own.min(*least);
        }
        due
    }

    /// Notes the items the card now holds whole: those the frame draws.
    fn note_drawn(&mut self, blocks: &GpuBlocks) {
        self.drawn.clear();
        let mut missing: HashSet<ItemRef> = HashSet::new();
        for piece in &blocks.pieces {
            if let PieceOf::Item(item) = piece.of {
                let noted = if self.held.holds(piece) { &mut self.drawn } else { &mut missing };
                noted.insert(item);
            }
        }
        self.drawn.retain(|item| !missing.contains(item));
    }

    /// Makes the buffers anew, as long as `blocks` ask, the pieces held carried into them on the card.
    fn lay_anew(&mut self, gpu: &GpuDevice, blocks: &GpuBlocks) {
        let chunks: Vec<Chunk> = blocks.rooms.iter().map(|room| chunk_of(gpu.device(), *room)).collect();
        let mut held = HeldPieces::laid(blocks);
        let mut encoder =
            gpu.device().create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("qymcad-carry") });
        for piece in &blocks.pieces {
            if held.holds(piece) {
                continue;
            }
            let Some(from) = self.held.place_of(piece.made) else { continue };
            let chunk_at = |chunks: &[Chunk], place: ChunkPlace| chunks.get(index(place.chunk)).map(Chunk::handles);
            let Some(old) = chunk_at(&self.chunks, from) else { continue };
            let Some(new) = chunk_at(&chunks, piece.place) else { continue };
            carry(&mut encoder, &Carried { old, from, new, piece });
            held.took(piece);
        }
        gpu.queue().submit(Some(encoder.finish()));
        self.chunks = chunks;
        self.held = held;
        // what of a piece was written so far lies in the buffers let go: it is begun again
        self.underway = None;
    }

    /// Writes `stretch` of a piece into the chunk that holds it: its vertices at one offset, its indices and then its
    /// coarse ones at another, the indices local to the piece and its first vertex the base vertex of the draw.
    fn write(&self, gpu: &GpuDevice, piece: &GpuPiece, stretch: Stretch) {
        let Some(chunk) = self.chunk(piece.place.chunk) else { return };
        let Stretch { from, to } = stretch;
        let queue = gpu.queue();
        let new = piece.vertices.get(index(from.vertices)..index(to.vertices)).unwrap_or_default();
        if !new.is_empty() {
            let mut vertices = Bytes::with_capacity(new.len().saturating_mul(size_of(VERTEX_BYTES)));
            for v in new {
                vertices.f32(v.at.x);
                vertices.f32(v.at.y);
                vertices.f32(v.at.z);
                vertices.u32(v.slot);
                vertices.u32(v.normal.bits);
            }
            let first = u64::from(piece.place.first_vertex) + u64::from(from.vertices);
            queue.write_buffer(&chunk.vertices, first * VERTEX_BYTES, &vertices.done());
        }
        let many = index(to.indices.saturating_sub(from.indices));
        if many > 0 {
            let mut indices = Bytes::with_capacity(many.saturating_mul(size_of(INDEX_BYTES)));
            for i in piece.indices.iter().chain(piece.coarse.iter()).skip(index(from.indices)).take(many) {
                indices.u32(*i);
            }
            let first = u64::from(piece.place.first_index) + u64::from(from.indices);
            queue.write_buffer(&chunk.indices, first * INDEX_BYTES, &indices.done());
        }
    }

    /// The chunk `chunk`.
    pub(crate) fn chunk(&self, chunk: u32) -> Option<&Chunk> {
        self.chunks.get(index(chunk))
    }

    /// Whether `piece` is drawn: one of a body only once the card holds every piece of the body, a cap of a section
    /// once it holds the cap.
    pub(crate) fn draws(&self, piece: &GpuPiece) -> bool {
        match piece.of {
            PieceOf::Item(item) => self.draws_item(item),
            PieceOf::Caps => self.held.holds(piece),
        }
    }

    /// Whether the body of `item` and its edges are drawn: not while a part of it is on its way.
    pub(crate) fn draws_item(&self, item: ItemRef) -> bool {
        self.waiting == 0 || self.drawn.contains(&item)
    }
}

impl Chunk {
    /// Its two buffers, taken by handle.
    fn handles(&self) -> Chunk {
        Chunk { vertices: self.vertices.clone(), indices: self.indices.clone() }
    }
}

/// A piece carried from the buffers it lies in into those made anew.
struct Carried<'a> {
    old: Chunk,
    from: ChunkPlace,
    new: Chunk,
    piece: &'a GpuPiece,
}

/// Copies a piece from its old place to its new one, on the card.
fn carry(encoder: &mut wgpu::CommandEncoder, carried: &Carried<'_>) {
    let Carried { old, from, new, piece } = carried;
    let room = ChunkRoom::needed_by(piece);
    let to = piece.place;
    if room.vertices > 0 {
        encoder.copy_buffer_to_buffer(
            &old.vertices,
            u64::from(from.first_vertex) * VERTEX_BYTES,
            &new.vertices,
            u64::from(to.first_vertex) * VERTEX_BYTES,
            u64::from(room.vertices) * VERTEX_BYTES,
        );
    }
    if room.indices > 0 {
        encoder.copy_buffer_to_buffer(
            &old.indices,
            u64::from(from.first_index) * INDEX_BYTES,
            &new.indices,
            u64::from(to.first_index) * INDEX_BYTES,
            u64::from(room.indices) * INDEX_BYTES,
        );
    }
}

/// The buffers of a chunk of `room`.
fn chunk_of(device: &wgpu::Device, room: ChunkRoom) -> Chunk {
    let written = wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC;
    Chunk {
        vertices: device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("qymcad-vertices"),
            size: (u64::from(room.vertices) * VERTEX_BYTES).max(4),
            usage: wgpu::BufferUsages::VERTEX | written,
            mapped_at_creation: false,
        }),
        indices: device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("qymcad-indices"),
            size: (u64::from(room.indices) * INDEX_BYTES).max(4),
            usage: wgpu::BufferUsages::INDEX | written,
            mapped_at_creation: false,
        }),
    }
}
