//! The blocks the graphics card takes, as plain data: indexed vertices per item, the table of looks beside them, and
//! where each piece lies among the buffers the card's limit allows. The one job owned here is "the scene as the card
//! takes it, made again only where it changed"; uploading it is the graphics crate's.
//!
//! Measured on an assembly of 138 bodies and 463 878 vertices (a release build): rebuilding every block took 30-48 ms,
//! once a frame while a part was dragged. The vertices of a piece stand in the frame of its body, carried on the card
//! by the placement of the piece ([`GpuPiece::world`]): a block whose mesh and section in the frame of the body are
//! the same is taken ready-made wherever the body now stands, and a drag of a whole assembly sends the card no
//! vertex.

use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use qymcad_doc::ItemRef;
use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Angle, PackedDirection, Placement, Point3, Unit3, Vec3, pack_direction};
use qymcad_mesh::{Bvh, Mesh, Triangle3};
use qymcad_settings::FaceShading;
use qymcad_threads::{ThreadBudget, map_on};

use crate::block::{BlockTriangle, BodyBlock, Clipped};
use crate::coarse::coarse_of;
use crate::places::Places;
use crate::{Fill, LookRow, Paint, Pass, Scene, SceneItem, SectionPlane, section_caps};

/// A point as the card takes it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct GpuPoint {
    /// X, mm.
    pub x: f32,
    /// Y, mm.
    pub y: f32,
    /// Z, mm.
    pub z: f32,
}

/// One vertex as the card takes it: where it stands in the frame of its piece ([`GpuPiece::world`]), which row of its
/// item's looks it reads, and its normal for smooth shading.
///
/// The row is local to the item (0 its own colour, `k` the colour `k - 1` of its faces); the piece gives the card the
/// item's first row. Reported behaviour: a block kept under its old row number sent the card to another body's row
/// after a step into a subassembly reordered the scene, and the parts inside stayed lit as if selected.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct GpuVertex {
    /// The position in the frame of its piece.
    pub at: GpuPoint,
    /// The row of the item's looks, from its first.
    pub slot: u32,
    /// The normal at the vertex for smooth shading, in the frame of its piece; none in flat shading, where the fragment
    /// takes the face's own normal from the derivatives of the position.
    pub normal: PackedDirection,
}

/// The bytes of a vertex.
pub const VERTEX_BYTES: u64 = 20;
/// The bytes of an index.
pub const INDEX_BYTES: u64 = 4;

/// The most vertices and indices one part of a block holds. An indexed draw reads one buffer, so a part must fit in
/// one; the smallest limit of a buffer met in practice is 256 MB, and 4.19 million vertices of 20 bytes (84 MB) and
/// 16.7 million indices of 4 (67 MB) stay well inside it on any device. A body bigger than that is cut into parts.
const PART_VERTICES: u32 = 1 << 22;
/// The companion of [`PART_VERTICES`]: a mesh has about twice as many triangles as vertices.
const PART_INDICES: u32 = 1 << 24;

/// The crease below which the corners of a mesh body share their light: a fillet stays round, an edge sharp.
const CREASE_DEG: f64 = 30.0;

/// The limit of one buffer of the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BufferLimits {
    /// The largest buffer, in bytes. Reported behaviour: an engine of 23 million vertices in one buffer of 739 358 112
    /// bytes against a limit of 268 435 456, and the program died on opening it.
    pub max_buffer_bytes: u64,
}

/// What the blocks are asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockAsk {
    /// The card's limit of a buffer.
    pub limits: BufferLimits,
    /// Smooth or flat shading: smooth carries a normal in every vertex.
    pub shading: FaceShading,
}

/// Where a piece lies among the card's buffers: which one, and from which vertex and index. The offset of the vertices
/// is the base vertex of the draw, so the indices stay local to the piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChunkPlace {
    /// The buffer.
    pub chunk: u32,
    /// The first vertex in it.
    pub first_vertex: u32,
    /// The first index in it.
    pub first_index: u32,
}

/// How many vertices and indices: what a piece takes, what a place holds, how long a buffer is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ChunkRoom {
    /// The vertices.
    pub vertices: u32,
    /// The indices.
    pub indices: u32,
}

impl ChunkRoom {
    /// The most a part takes, on a card of any limit past it.
    const MOST: ChunkRoom = ChunkRoom { vertices: PART_VERTICES, indices: PART_INDICES };

    /// The room of a buffer of the card's limit: vertices and indices apart, since a closed mesh carries about six
    /// indices per vertex and the indices fill their buffer first.
    fn of(limits: BufferLimits) -> ChunkRoom {
        let cap = |per: u64| qymcad_value::count32(limits.max_buffer_bytes / per.max(1)).max(3);
        ChunkRoom { vertices: cap(VERTEX_BYTES).min(PART_VERTICES), indices: cap(INDEX_BYTES).min(PART_INDICES) }
    }

    /// The room `piece` takes: its vertices, its triangles and its coarse ones.
    #[must_use]
    pub fn needed_by(piece: &GpuPiece) -> ChunkRoom {
        ChunkRoom {
            vertices: qymcad_value::count32(piece.vertices.len()),
            indices: qymcad_value::count32(piece.indices.len().saturating_add(piece.coarse.len())),
        }
    }

    /// The bytes it takes on the card.
    #[must_use]
    pub fn bytes(self) -> u64 {
        u64::from(self.vertices) * VERTEX_BYTES + u64::from(self.indices) * INDEX_BYTES
    }

    /// Whether `other` fits in it, by its vertices and by its indices.
    pub(crate) fn holds(self, other: ChunkRoom) -> bool {
        other.vertices <= self.vertices && other.indices <= self.indices
    }

    /// This room and `other` one after the other.
    pub(crate) fn with(self, other: ChunkRoom) -> ChunkRoom {
        ChunkRoom {
            vertices: self.vertices.saturating_add(other.vertices),
            indices: self.indices.saturating_add(other.indices),
        }
    }

    /// Half as much again, up to `most`; never less than itself. Measured on a stock of 100 tiles cut three a frame for
    /// 2400 frames: the buffers were made anew 26 times with a half spared, 30 with a quarter, and nearly every other
    /// frame with a whole, which alone is the waste the places are laid anew at ([`crate::places`]).
    pub(crate) fn roomy(self, most: ChunkRoom) -> ChunkRoom {
        let half = self.with(ChunkRoom { vertices: self.vertices / 2, indices: self.indices / 2 });
        ChunkRoom {
            vertices: half.vertices.min(most.vertices).max(self.vertices),
            indices: half.indices.min(most.indices).max(self.indices),
        }
    }
}

/// What a piece draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PieceOf {
    /// An item of the scene.
    Item(ItemRef),
    /// The caps of the section.
    Caps,
}

/// One piece of the scene for the card.
#[derive(Clone, Debug, PartialEq)]
pub struct GpuPiece {
    /// What it draws.
    pub of: PieceOf,
    /// The vertices.
    pub vertices: Arc<[GpuVertex]>,
    /// The triangles, as indices into the vertices.
    pub indices: Arc<[u32]>,
    /// The triangles it is drawn by where it is small on the screen ([`crate::coarse_within`]): indices into the same
    /// vertices, laid on the card after [`GpuPiece::indices`]. Empty where the piece is light enough whole.
    pub coarse: Arc<[u32]>,
    /// The first row of the look table its vertices read.
    pub first_row: u32,
    /// How many rows from the first.
    pub rows: u32,
    /// Where it lies among the buffers.
    pub place: ChunkPlace,
    /// Where its vertices stand in the world: an item's are in the frame of its body, carried by this placement on
    /// the card; the caps' are in the world. Not part of what the piece was made under, so a body moved sends the
    /// card no vertex.
    pub world: Placement,
    /// What its vertices and indices were made under: the same, the same contents, so a piece the card holds under it
    /// is not sent again ([`crate::HeldPieces`]).
    pub made: PieceMade,
}

/// What the contents of a piece were made under: the number of the block entry made, and which of its parts the piece
/// is - a body past the room of a buffer is laid in several parts of one entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PieceMade {
    /// The number of the entry made.
    pub entry: u64,
    /// The part of the entry, from 0.
    pub part: u32,
}

/// What a call of [`gpu_blocks`] did with the blocks of the items.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct BlockStats {
    /// Made again.
    pub rebuilt: u32,
    /// Taken ready-made, moved or not.
    pub reused: u32,
}

/// The identity of the geometry the pieces hold: the card uploads again exactly when it changes. A change of look
/// (a highlight, a ghost, a colour) leaves it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GeometryKey {
    /// The digest of the pieces.
    pub digest: u64,
}

/// The scene as the card takes it.
#[derive(Clone, Debug, PartialEq)]
pub struct GpuBlocks {
    /// The pieces, in the order of the scene's items, the caps last.
    pub pieces: Vec<GpuPiece>,
    /// The pieces of the bodies at rest: drawn by nothing, their places kept on the card for the step back.
    pub resting: Vec<GpuPiece>,
    /// How long each buffer is, by [`ChunkPlace::chunk`]: the places of the pieces and the room spared after them.
    pub rooms: Vec<ChunkRoom>,
    /// The table of looks, one row per item and per colour of its faces, the caps' row last; rewritten every frame,
    /// bytes and not megabytes.
    pub looks: Vec<LookRow>,
    /// What was made again.
    pub stats: BlockStats,
    /// The identity of the geometry: the same, nothing to send; another, the pieces the card does not hold are sent
    /// ([`crate::HeldPieces`]).
    pub geometry: GeometryKey,
}

impl GpuBlocks {
    /// Every piece with a place among the buffers: those drawn, then those at rest.
    pub fn laid(&self) -> impl Iterator<Item = &GpuPiece> {
        self.pieces.iter().chain(&self.resting)
    }
}

/// The blocks made before, by item. Owned by the viewport, passed by `&mut`.
#[derive(Debug, Default)]
pub struct BlockCache {
    entries: BTreeMap<ItemRef, Entry>,
    caps: Option<CapsEntry>,
    made: u64,
    /// Where the pieces lie among the buffers.
    places: Places,
    /// The threads the entries made in one call are made on; none makes them on the calling thread.
    threads: Option<ThreadBudget>,
}

impl BlockCache {
    /// An empty cache making the entries of a scene on `threads`, side by side.
    #[must_use]
    pub fn on(threads: ThreadBudget) -> BlockCache {
        BlockCache { threads: Some(threads), ..BlockCache::default() }
    }
}

/// The parts of one item's block and what they were made from.
#[derive(Debug)]
struct Entry {
    block: Arc<BodyBlock>,
    slots: Arc<[u8]>,
    shading: FaceShading,
    /// Shared by the items of one mesh in one look of its faces: a part standing a hundred times is laid once.
    parts: Arc<[Part]>,
    made: u64,
}

/// How an entry stands in the scene.
struct EntryStands {
    item: ItemRef,
    /// The first row of the look table its vertices read.
    first_row: u32,
    /// How many rows from the first.
    rows: u32,
    world: Placement,
}

impl Entry {
    /// Lays its parts after `pieces`, with no place yet.
    fn lay(&self, stands: &EntryStands, pieces: &mut Vec<GpuPiece>) {
        pieces.extend(self.parts.iter().enumerate().map(|(at, part)| GpuPiece {
            of: PieceOf::Item(stands.item),
            vertices: Arc::clone(&part.vertices),
            indices: Arc::clone(&part.indices),
            coarse: Arc::clone(&part.coarse),
            first_row: stands.first_row,
            rows: stands.rows,
            place: ChunkPlace { chunk: 0, first_vertex: 0, first_index: 0 },
            world: stands.world,
            made: PieceMade { entry: self.made, part: qymcad_value::count32(at) },
        }));
    }
}

/// The caps made before and what they were made from.
#[derive(Debug)]
struct CapsEntry {
    blocks: Vec<Arc<BodyBlock>>,
    /// Where each item stands: its block stays as the body moves, the caps of the section go with it.
    worlds: Vec<Placement>,
    passes: Vec<Pass>,
    section: SectionPlane,
    part: Part,
    made: u64,
}

/// THE PARTS OF A BLOCK LAID AHEAD OF THE FRAME THAT DRAWS IT, every triangle in the body's own colour, in the buffers
/// of a card of no limit under that of a part: a card of less lays its own.
#[derive(Clone, Debug)]
pub(crate) struct CardParts {
    shading: FaceShading,
    parts: Arc<[Part]>,
}

impl CardParts {
    /// The parts of `block`, the block of a body of `mesh`, shaded as `shading` says; its normals worked on `threads`.
    pub(crate) fn of(mesh: &Mesh, triangles: &[BlockTriangle], look: CardLook<'_>) -> CardParts {
        let CardLook { shading, threads } = look;
        let laying = Laying { shading, room: ChunkRoom::MOST, threads };
        CardParts { shading, parts: parts_of(&LaidOnCard { mesh, triangles, slots: &[] }, &laying).into() }
    }

    /// These parts for `item`, where they are what it would be laid as.
    fn for_item(&self, item: &SceneItem, laying: &Laying<'_>) -> Option<Arc<[Part]>> {
        let same =
            self.shading == laying.shading && laying.room == ChunkRoom::MOST && item.colours().slots().is_empty();
        same.then(|| Arc::clone(&self.parts))
    }
}

/// How the parts of a block are laid ahead: shaded, and on which threads.
#[derive(Clone, Copy)]
pub(crate) struct CardLook<'a> {
    /// Smooth or flat.
    pub(crate) shading: FaceShading,
    /// The threads the normals are worked on, where there are any.
    pub(crate) threads: Option<&'a ThreadBudget>,
}

/// One part of a block.
#[derive(Clone, Debug)]
struct Part {
    vertices: Arc<[GpuVertex]>,
    indices: Arc<[u32]>,
    coarse: Arc<[u32]>,
}

/// A point for the card.
fn gpu_point(p: Point3) -> GpuPoint {
    GpuPoint { x: qymcad_math::single(p.x), y: qymcad_math::single(p.y), z: qymcad_math::single(p.z) }
}

/// THE BLOCKS OF THE SCENE for the card: every item's block taken ready-made wherever it stands, or made again, the
/// caps of the section, the look table, and each piece placed among buffers within the card's limit.
#[must_use]
pub fn gpu_blocks(scene: &Scene, ask: BlockAsk, cache: &mut BlockCache) -> GpuBlocks {
    let room = ChunkRoom::of(ask.limits);
    let mut making = Making { stats: BlockStats::default(), made: cache.made, room, shading: ask.shading };
    let mut looks: Vec<LookRow> = Vec::new();
    let mut pieces: Vec<GpuPiece> = Vec::new();
    let mut digest = DefaultHasher::new();
    let mut live = entries_of(scene, &mut making, cache);
    for item in scene.items() {
        let first_row = qymcad_value::count32(looks.len());
        let look = item.look();
        looks.push(LookRow { tint: look.tint, paint: look.paint, pass: look.pass, fill: Fill::Shaded });
        for colour in item.colours().colours() {
            looks.push(LookRow { tint: *colour, paint: look.paint, pass: look.pass, fill: Fill::Shaded });
        }
        let rows = item.colours().rows();
        let Some(entry) = live.get(&item.item()) else { continue };
        entry.made.hash(&mut digest);
        entry.lay(&EntryStands { item: item.item(), first_row, rows, world: item.world() }, &mut pieces);
    }
    let mut resting: Vec<GpuPiece> = Vec::new();
    for rest in &scene.resting {
        let entry = cache.entries.remove(&rest.item);
        if let Some(entry) = entry.filter(|old| Arc::ptr_eq(&old.block, &rest.block) && old.shading == ask.shading) {
            let stands = EntryStands { item: rest.item, first_row: 0, rows: 0, world: Placement::IDENTITY };
            entry.lay(&stands, &mut resting);
            live.insert(rest.item, entry);
        }
    }
    cache.entries = live;
    cache.made = making.made;
    if let Some(section) = scene.section() {
        let MadePart { part: caps, made: caps_made } = caps_part(scene, section, cache);
        let cap = scene.cap_look();
        let first_row = qymcad_value::count32(looks.len());
        looks.push(LookRow { tint: cap.tint, paint: Paint::Plain, pass: Pass::Solid, fill: Fill::Flat });
        caps_made.hash(&mut digest);
        if !caps.indices.is_empty() {
            pieces.push(GpuPiece {
                of: PieceOf::Caps,
                vertices: caps.vertices,
                indices: caps.indices,
                coarse: caps.coarse,
                first_row,
                rows: 1,
                place: ChunkPlace { chunk: 0, first_vertex: 0, first_index: 0 },
                world: Placement::IDENTITY,
                made: PieceMade { entry: caps_made, part: 0 },
            });
        }
    } else {
        cache.caps = None;
    }
    // a piece at rest keeps its place as one drawn does: the pieces are placed together
    let drawn = pieces.len();
    pieces.append(&mut resting);
    cache.places.place(&mut pieces, room);
    let resting = pieces.split_off(drawn);
    let rooms = cache.places.rooms();
    rooms.hash(&mut digest);
    for piece in &pieces {
        piece.place.hash(&mut digest);
    }
    GpuBlocks { pieces, resting, rooms, looks, stats: making.stats, geometry: GeometryKey { digest: digest.finish() } }
}

/// What making the blocks of one call carries along.
struct Making {
    /// What was made again.
    stats: BlockStats,
    /// The number of the last entry made.
    made: u64,
    /// How much one buffer holds.
    room: ChunkRoom,
    /// Smooth or flat.
    shading: FaceShading,
}

impl Making {
    /// The number of the next entry made.
    fn next(&mut self) -> u64 {
        self.made = self.made.saturating_add(1);
        self.made
    }
}

/// THE ENTRIES OF THE ITEMS of `scene`: each taken as `cache` holds it, or made again - the ones to make side by side
/// on its threads, one for all the items of one mesh in one look of its faces.
fn entries_of(scene: &Scene, making: &mut Making, cache: &mut BlockCache) -> BTreeMap<ItemRef, Entry> {
    let mut live: BTreeMap<ItemRef, Entry> = BTreeMap::new();
    let mut missing: Vec<Missing<'_>> = Vec::new();
    // the places among them of the items over one hierarchy: the looks of the faces of one mesh are few
    let mut over: HashMap<*const Bvh, Vec<usize>> = HashMap::new();
    for item in scene.items() {
        if let Some(old) = cache.entries.remove(&item.item()).filter(|old| stands(old, item, making.shading)) {
            making.stats.reused = making.stats.reused.saturating_add(1);
            live.insert(item.item(), old);
            continue;
        }
        let places = over.entry(Arc::as_ptr(&item.block().tree)).or_default();
        did(WorkKind::BodySought, places.len());
        let same = |at: &usize| missing.get(*at).is_some_and(|one| one.first.same_contents(item));
        if let Some(one) = places.iter().copied().find(same).and_then(|at| missing.get_mut(at)) {
            one.more.push(item);
        } else {
            places.push(missing.len());
            missing.push(Missing { first: item, more: Vec::new() });
        }
    }
    let shading = making.shading;
    let laying = Laying { shading, room: making.room, threads: cache.threads.as_ref() };
    let items: Vec<&SceneItem> = missing.iter().map(|one| one.first).collect();
    // a heavy mesh has its normals worked on every thread; beside others it takes the threads left
    let made: Vec<Arc<[Part]>> = map_on(cache.threads.as_ref(), &items, 1, |item| {
        let ahead = item.block().card.as_ref().and_then(|card| card.for_item(item, &laying));
        ahead.unwrap_or_else(|| parts_of(&LaidOnCard::of(item), &laying).into())
    });
    for (one, parts) in missing.into_iter().zip(made) {
        let ahead = one.first.block().card.as_ref().is_some_and(|card| Arc::ptr_eq(&card.parts, &parts));
        if !ahead {
            did(WorkKind::VertexWritten, parts.iter().map(|part| part.vertices.len()).sum());
        }
        let number = making.next();
        for item in std::iter::once(one.first).chain(one.more) {
            making.stats.rebuilt = making.stats.rebuilt.saturating_add(1);
            let entry = Entry {
                block: Arc::clone(item.shared_block()),
                slots: Arc::clone(item.colours().shared_slots()),
                shading,
                parts: Arc::clone(&parts),
                made: number,
            };
            live.insert(item.item(), entry);
        }
    }
    live
}

/// What the parts of an item are laid with.
struct Laying<'a> {
    shading: FaceShading,
    room: ChunkRoom,
    /// The threads its normals are worked on.
    threads: Option<&'a ThreadBudget>,
}

/// An item whose entry is to be made, and the others that take the same.
struct Missing<'s> {
    first: &'s SceneItem,
    more: Vec<&'s SceneItem>,
}

/// Whether the entry `old` stands for `item`: its block and the look of its faces the same, wherever the body now is.
fn stands(old: &Entry, item: &SceneItem, shading: FaceShading) -> bool {
    // the table of the colours of faces taken from the memory of the scene is the same table: told by its address
    let slots = item.colours().shared_slots();
    let same_slots = Arc::ptr_eq(&old.slots, slots) || *old.slots == **slots;
    Arc::ptr_eq(&old.block, item.shared_block()) && same_slots && old.shading == shading
}

/// What the parts of a block are laid from.
struct LaidOnCard<'a> {
    /// The mesh of its body.
    mesh: &'a Mesh,
    /// Its triangles, as the section leaves them.
    triangles: &'a [BlockTriangle],
    /// The slot of the colour of each triangle of the mesh; empty for the body's own.
    slots: &'a [u8],
}

impl LaidOnCard<'_> {
    /// What `item` is laid from.
    fn of(item: &SceneItem) -> LaidOnCard<'_> {
        let (mesh, triangles) = (item.built().mesh(), item.own_triangles());
        LaidOnCard { mesh, triangles, slots: item.colours().slots() }
    }
}

/// The normals of the corners of a body's triangles, in its own frame, for smooth shading: the surface's own at the
/// vertices of a mesh that carries them (the kernel lays a body face by face, so a sharp edge is never smoothed), the
/// corners smoothed within the crease for a mesh that carries none, whatever laid it - a file, a copy a workbench
/// keeps, a clamp, a cutter: it shares its vertices across sharp edges too. Reported behaviour: a mesh from a file
/// brought into machining was drawn with spikes of shade along its edges.
fn corner_normals(mesh: &Mesh, laying: &Laying<'_>) -> Vec<Option<Unit3>> {
    match laying.shading {
        FaceShading::Flat => Vec::new(),
        FaceShading::Smooth if mesh.normals().is_empty() => {
            mesh.corner_normals(Angle::degrees(CREASE_DEG), laying.threads)
        }
        FaceShading::Smooth => {
            let at = mesh.vertex_normals();
            let corners = mesh.triangles().iter().flat_map(|triangle| triangle.corners);
            corners.map(|c| usize::try_from(c.get()).ok().and_then(|i| at.get(i)).copied().flatten()).collect()
        }
    }
}

/// A part being filled.
struct Filling {
    vertices: Vec<GpuVertex>,
    indices: Vec<u32>,
    /// Where each vertex of the mesh was written in this part, with the row and normal it was written with.
    written: Vec<Option<Written>>,
}

/// A vertex of the mesh written into a part.
#[derive(Clone, Copy)]
struct Written {
    at: u32,
    slot: u32,
    normal: PackedDirection,
}

/// The parts of one block: its triangles, a vertex of the mesh written once and shared by every whole triangle of one
/// row and one normal; the pieces of cut triangles bring vertices of their own.
fn parts_of(laid: &LaidOnCard<'_>, laying: &Laying<'_>) -> Vec<Part> {
    let LaidOnCard { mesh, triangles, slots } = *laid;
    let normals = corner_normals(mesh, laying);
    let room = laying.room;
    let mut parts: Vec<Part> = Vec::new();
    let mut filling = Filling { vertices: Vec::new(), indices: Vec::new(), written: vec![None; mesh.vertices().len()] };
    for triangle in triangles {
        if qymcad_value::count32(filling.vertices.len()).saturating_add(3) > room.vertices
            || qymcad_value::count32(filling.indices.len()).saturating_add(3) > room.indices
        {
            parts.push(close(&mut filling, room));
        }
        let index = usize::try_from(triangle.from.get()).unwrap_or(usize::MAX);
        let slot = u32::from(slots.get(index).copied().unwrap_or(0));
        let normal_at =
            |k: usize| -> Option<Unit3> { normals.get(index.saturating_mul(3).saturating_add(k)).copied().flatten() };
        match triangle.clip {
            Clipped::Whole => {
                let Some(source) = mesh.triangles().get(index) else { continue };
                for (k, corner) in source.corners.iter().enumerate() {
                    let packed = pack_direction(normal_at(k));
                    let vertex = usize::try_from(corner.get()).unwrap_or(usize::MAX);
                    let at = match filling.written.get(vertex).copied().flatten() {
                        Some(w) if w.slot == slot && w.normal == packed => w.at,
                        Some(_) | None => {
                            let at = qymcad_value::count32(filling.vertices.len());
                            filling.vertices.push(GpuVertex {
                                at: gpu_point(triangle.corners.corners[k]),
                                slot,
                                normal: packed,
                            });
                            if let Some(place) = filling.written.get_mut(vertex) {
                                *place = Some(Written { at, slot, normal: packed });
                            }
                            at
                        }
                    };
                    filling.indices.push(at);
                }
            }
            Clipped::Cut => {
                let local = mesh.placed(triangle.from);
                for p in triangle.corners.corners {
                    let n = local.and_then(|t| blended(&t, p, &normal_at));
                    let at = qymcad_value::count32(filling.vertices.len());
                    filling.vertices.push(GpuVertex { at: gpu_point(p), slot, normal: pack_direction(n) });
                    filling.indices.push(at);
                }
            }
        }
    }
    if !filling.indices.is_empty() {
        parts.push(close(&mut filling, room));
    }
    parts
}

/// The normal at a point of a triangle from the normals of its corners, weighed by the point's barycentric weights.
fn blended(triangle: &Triangle3, p: Point3, normal_at: &dyn Fn(usize) -> Option<Unit3>) -> Option<Unit3> {
    let [a, b, c] = triangle.corners;
    let whole = (b - a).cross(c - a);
    let area = whole.dot(whole);
    if area <= 0.0 {
        return normal_at(0);
    }
    let weight = |u: Point3, v: Point3| (v - u).cross(p - u).dot(whole) / area;
    let weights = [weight(b, c), weight(c, a), weight(a, b)];
    let mut sum = Vec3::ZERO;
    for (k, w) in weights.into_iter().enumerate() {
        if let Some(n) = normal_at(k) {
            sum += n.get() * w.max(0.0);
        }
    }
    sum.unit().or_else(|| normal_at(0))
}

/// The part filled so far, and a new one begun: its vertices are its own. It has coarse triangles where a buffer of
/// `room` holds them beside its own.
fn close(filling: &mut Filling, room: ChunkRoom) -> Part {
    filling.written.iter_mut().for_each(|w| *w = None);
    let vertices = std::mem::take(&mut filling.vertices);
    let indices = std::mem::take(&mut filling.indices);
    let coarse = coarse_of(&vertices, &indices);
    let both = qymcad_value::count32(indices.len().saturating_add(coarse.len()));
    let coarse = if both <= room.indices { coarse } else { Vec::new() };
    Part { vertices: vertices.into(), indices: indices.into(), coarse: coarse.into() }
}

/// The caps of the section as one part: every triangle of a cap wound both ways, so the cut is seen from either side,
/// not indexed (a cap shares nothing). Taken ready-made while the blocks, the passes and the plane are the same.
fn caps_part(scene: &Scene, section: SectionPlane, cache: &mut BlockCache) -> MadePart {
    let blocks: Vec<Arc<BodyBlock>> = scene.items().iter().map(|i| Arc::clone(i.shared_block())).collect();
    let passes: Vec<Pass> = scene.items().iter().map(|i| i.look().pass).collect();
    let worlds: Vec<Placement> = scene.items().iter().map(SceneItem::world).collect();
    if let Some(entry) = &cache.caps
        && entry.section == section
        && entry.passes == passes
        && entry.worlds == worlds
        && entry.blocks.len() == blocks.len()
        && entry.blocks.iter().zip(&blocks).all(|(a, b)| Arc::ptr_eq(a, b))
    {
        return MadePart { part: entry.part.clone(), made: entry.made };
    }
    let mut vertices: Vec<GpuVertex> = Vec::new();
    for cap in section_caps(scene, &section) {
        for triangle in &cap.triangles {
            let [a, b, c] = triangle.corners;
            for p in [a, b, c, a, c, b] {
                vertices.push(GpuVertex { at: gpu_point(p), slot: 0, normal: PackedDirection::default() });
            }
        }
    }
    let indices: Vec<u32> = (0..qymcad_value::count32(vertices.len())).collect();
    let part = Part { vertices: vertices.into(), indices: indices.into(), coarse: Arc::default() };
    cache.made = cache.made.saturating_add(1);
    cache.caps = Some(CapsEntry { blocks, worlds, passes, section, part: part.clone(), made: cache.made });
    MadePart { part, made: cache.made }
}

/// A part and the number it was made under.
struct MadePart {
    part: Part,
    made: u64,
}
