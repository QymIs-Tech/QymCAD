//! A PIECE OF THE SCENE KEEPS ITS PLACE AMONG THE BUFFERS OF THE CARD: a stock cut tile by tile sends the card the
//! tiles cut and no other; whatever grows, shrinks, comes and goes, the buffers written as they are told hold the
//! triangles of the scene laid anew; and a tile cut lays the edges of the bodies beside it no second time.

use std::collections::BTreeMap;
use std::sync::Arc;

use proptest::collection::vec;
use proptest::prelude::{Strategy, any, prop_assert, prop_oneof};
use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};
use qymcad_doc::{ItemRef, LaidRef, NameId};
use qymcad_math::{Placement, Point2, Vec3};
use qymcad_mesh::{Built, Floors, HeightField, Mesh};
use qymcad_scene::{
    BlockAsk, BlockCache, BufferLimits, GpuBlocks, GpuPiece, GpuVertex, HeldPieces, INDEX_BYTES, LaidBody, LaidLook,
    PieceOf, SceneCache, Sending, VERTEX_BYTES, gpu_blocks,
};
use qymcad_settings::FaceShading;
use qymcad_value::CellSide;

use crate::kit::{Bench, ViewAsk};

/// The ordinary limit of one buffer of a card: 256 MB.
const CARD: BufferLimits = BufferLimits { max_buffer_bytes: 268_435_456 };

/// A tile of a stock: how many cells it steps over, and what tells its heights from those of another cut.
#[derive(Clone, Copy, Debug)]
struct Cut {
    cells: u8,
    tone: u8,
}

impl Cut {
    /// The tile as a body: a row of cells, each a step off the one beside it, so its triangles grow with its cells.
    fn built(self) -> Arc<Built<NameId>> {
        let step = |at: u8| 1.0 + f32::from(at % 5) + f32::from(self.tone) / 512.0;
        let heights: Vec<f32> = (0..self.cells).map(step).collect();
        let field = HeightField {
            heights: &heights,
            stride: heights.len(),
            columns: heights.len(),
            rows: 1,
            cell: CellSide::UNIT,
            corner: Point2::ORIGIN,
            far: Point2 { x: 1000.0, y: 1000.0 },
            bottom: 0.0,
            floors: Floors::Flat,
        };
        let mesh = Mesh::of_heights(&field).expect("a row of heights");
        Arc::new(Built::new(mesh, Vec::new(), Vec::new()).expect("a body of no names"))
    }
}

/// The tiles of a stock by their numbers.
#[derive(Default)]
struct Stock {
    tiles: BTreeMap<u64, Arc<Built<NameId>>>,
}

impl Stock {
    /// The view with the tiles laid in it.
    fn ask(&self) -> ViewAsk {
        let body = |number: u64, built: &Arc<Built<NameId>>| LaidBody {
            item: LaidRef::new("tile", number),
            built: Arc::clone(built),
            kinds: qymcad_kernel_port::FaceKinds::default(),
            lines: Arc::default(),
            vertices: Arc::default(),
            world: Placement::IDENTITY,
            look: LaidLook::Stock,
        };
        ViewAsk { laid: self.tiles.iter().map(|(number, built)| body(*number, built)).collect(), ..ViewAsk::default() }
    }
}

/// The vertices and the indices of one buffer.
struct Buffer {
    vertices: Vec<GpuVertex>,
    indices: Vec<u32>,
}

/// What was written so far as the blocks told it: the buffers of a card, read back.
#[derive(Default)]
struct Written {
    buffers: Vec<Buffer>,
    held: HeldPieces,
}

/// How much a frame wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wrote {
    /// Every piece into buffers made anew.
    All,
    /// These bytes over buffers that stand.
    Bytes(u64),
}

/// What a piece draws: the corners of its triangles.
#[derive(Debug, PartialEq)]
struct DrawnPiece {
    of: PieceOf,
    corners: Vec<GpuVertex>,
}

/// A place of a buffer as an index of its elements.
fn at(place: u32) -> usize {
    usize::try_from(place).expect("a place of a buffer")
}

/// The bytes of the vertices and the indices of `piece`.
fn bytes(piece: &GpuPiece) -> u64 {
    let count = |many: usize| u64::try_from(many).expect("a count");
    count(piece.vertices.len()) * VERTEX_BYTES + count(piece.indices.len()) * INDEX_BYTES
}

impl Written {
    /// Writes of `blocks` what is to be sent, each piece where it lies.
    fn send(&mut self, blocks: &GpuBlocks) -> Wrote {
        let sending = self.held.sending(blocks);
        self.held = HeldPieces::of(blocks);
        let pieces: Vec<&GpuPiece> = match &sending {
            Sending::All => {
                let empty = |room: &qymcad_scene::ChunkRoom| Buffer {
                    vertices: vec![GpuVertex::default(); at(room.vertices)],
                    indices: vec![0; at(room.indices)],
                };
                self.buffers = blocks.rooms.iter().map(empty).collect();
                blocks.pieces.iter().collect()
            }
            Sending::Pieces(told) => told.iter().filter_map(|number| blocks.pieces.get(*number)).collect(),
        };
        for piece in &pieces {
            let buffer = self.buffers.get_mut(at(piece.place.chunk)).expect("the buffer of a piece");
            let vertices = buffer.vertices.iter_mut().skip(at(piece.place.first_vertex));
            assert!(vertices.len() >= piece.vertices.len(), "a piece past the end of its buffer: {:?}", piece.place);
            vertices.zip(piece.vertices.iter()).for_each(|(held, new)| *held = *new);
            let indices = buffer.indices.iter_mut().skip(at(piece.place.first_index));
            assert!(indices.len() >= piece.indices.len(), "a piece past the end of its buffer: {:?}", piece.place);
            indices.zip(piece.indices.iter()).for_each(|(held, new)| *held = *new);
        }
        match sending {
            Sending::All => Wrote::All,
            Sending::Pieces(_) => Wrote::Bytes(pieces.into_iter().map(bytes).sum()),
        }
    }

    /// What the draws of `blocks` read out of the buffers, in their order.
    fn drawn(&self, blocks: &GpuBlocks) -> Vec<DrawnPiece> {
        let read = |piece: &GpuPiece| {
            let buffer = self.buffers.get(at(piece.place.chunk)).expect("the buffer of a piece");
            let indices = buffer.indices.iter().skip(at(piece.place.first_index)).take(piece.indices.len());
            let corner = |index: &u32| buffer.vertices.get(at(piece.place.first_vertex) + at(*index)).copied();
            DrawnPiece { of: piece.of, corners: indices.filter_map(corner).collect() }
        };
        blocks.pieces.iter().map(read).collect()
    }
}

/// What the pieces of `blocks` draw by their own vertices, wherever they lie.
fn own_triangles(blocks: &GpuBlocks) -> Vec<DrawnPiece> {
    let own = |piece: &GpuPiece| DrawnPiece {
        of: piece.of,
        corners: piece.indices.iter().filter_map(|index| piece.vertices.get(at(*index)).copied()).collect(),
    };
    blocks.pieces.iter().map(own).collect()
}

/// A CUT OF THREE TILES OF A HUNDRED SENDS THE CARD THOSE THREE: a cutter crosses the stock three times, every tile it
/// touches growing by six steps - each frame sends no more than the bytes of the tiles it cut, and the buffers are made
/// anew only as the whole stock outgrows them, 5 frames of the 100. Reported behaviour: a simulation played went by
/// jerks, a tile grown moving every tile laid after it.
#[test]
fn a_cut_of_three_tiles_of_a_hundred_sends_the_card_those_three() {
    let bench = Bench::new("places-cut");
    let _part = bench.part();
    let ask = BlockAsk { limits: CARD, shading: FaceShading::Smooth };
    let mut stock = Stock::default();
    let mut cells = [4_u8; 100];
    for number in 0..100 {
        stock.tiles.insert(number, Cut { cells: 4, tone: 0 }.built());
    }
    let mut scenes = SceneCache::default();
    let mut cards = BlockCache::default();
    let mut written = Written::default();
    let first = written.send(&gpu_blocks(&bench.scene(&stock.ask(), &mut scenes), ask, &mut cards));
    assert_eq!(first, Wrote::All, "the first frame has no buffer to write over");
    let mut whole = 0;
    let mut faults = Vec::new();
    for frame in 0..100_u8 {
        let cut = [frame, (frame + 1) % 100, (frame + 10) % 100];
        for number in cut {
            let steps = cells.get_mut(usize::from(number)).expect("a tile of the hundred");
            *steps += 6;
            stock.tiles.insert(u64::from(number), Cut { cells: *steps, tone: frame }.built());
        }
        let blocks = gpu_blocks(&bench.scene(&stock.ask(), &mut scenes), ask, &mut cards);
        let tiles = cut.map(|number| PieceOf::Item(ItemRef::Laid(LaidRef::new("tile", u64::from(number)))));
        let own: u64 = blocks.pieces.iter().filter(|piece| tiles.contains(&piece.of)).map(bytes).sum();
        match written.send(&blocks) {
            Wrote::All => whole += 1,
            Wrote::Bytes(sent) if sent == own && own > 0 => {}
            Wrote::Bytes(sent) => faults.push(format!("frame {frame}: {sent} bytes sent, the tiles cut take {own}")),
        }
        if written.drawn(&blocks) != own_triangles(&blocks) {
            faults.push(format!("frame {frame}: the buffers draw other triangles than the scene holds"));
        }
    }
    if whole > 8 {
        faults.push(format!("the buffers were made anew in {whole} frames of 100"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// One change of a stock.
#[derive(Clone, Copy, Debug)]
enum Change {
    /// The tile laid, or cut anew: grown or shrunk.
    Laid { tile: u64, cut: Cut },
    /// The tile cut away whole.
    Gone { tile: u64 },
}

/// A change of one of twelve tiles.
fn change() -> impl Strategy<Value = Change> {
    let laid = (0..12_u64, 1..=60_u8, any::<u8>());
    prop_oneof![
        3 => laid.prop_map(|(tile, cells, tone)| Change::Laid { tile, cut: Cut { cells, tone } }),
        1 => (0..12_u64).prop_map(|tile| Change::Gone { tile }),
    ]
}

/// WHATEVER GROWS, SHRINKS, COMES AND GOES, THE BUFFERS HOLD THE SCENE: up to thirty frames of one to four changes,
/// among buffers a tile fills several of, a few tiles fill and no tile fills - after every frame what the draws read
/// out of the buffers is what the scene laid anew draws, and no buffer is past the limit of the card.
#[test]
fn whatever_grows_shrinks_comes_and_goes_the_buffers_draw_the_scene_laid_anew() {
    let bench = Bench::new("places-changes");
    let _part = bench.part();
    let config = Config { cases: 24, failure_persistence: None, ..Config::default() };
    let mut runner = TestRunner::new_with_rng(config, TestRng::deterministic_rng(RngAlgorithm::ChaCha));
    let checked = runner.run(&vec(vec(change(), 1..=4), 1..=30), |frames| {
        for max_buffer_bytes in [4_000, 40_000, CARD.max_buffer_bytes] {
            let ask = BlockAsk { limits: BufferLimits { max_buffer_bytes }, shading: FaceShading::Flat };
            let mut stock = Stock::default();
            let mut scenes = SceneCache::default();
            let mut cards = BlockCache::default();
            let mut written = Written::default();
            for (frame, changes) in frames.iter().enumerate() {
                for change in changes {
                    match *change {
                        Change::Laid { tile, cut } => drop(stock.tiles.insert(tile, cut.built())),
                        Change::Gone { tile } => drop(stock.tiles.remove(&tile)),
                    }
                }
                let scene = bench.scene(&stock.ask(), &mut scenes);
                let blocks = gpu_blocks(&scene, ask, &mut cards);
                let _wrote = written.send(&blocks);
                let anew = gpu_blocks(&scene, ask, &mut BlockCache::default());
                prop_assert!(
                    written.drawn(&blocks) == own_triangles(&anew),
                    "{max_buffer_bytes} bytes, frame {frame}: the buffers draw other triangles than the scene"
                );
                let past = blocks.rooms.iter().find(|room| {
                    u64::from(room.vertices) * VERTEX_BYTES > max_buffer_bytes
                        || u64::from(room.indices) * INDEX_BYTES > max_buffer_bytes
                });
                prop_assert!(past.is_none(), "{max_buffer_bytes} bytes, frame {frame}: a buffer of {past:?}");
            }
        }
        Ok(())
    });
    if let Err(fault) = checked {
        panic!("{fault}");
    }
}

/// A TILE CUT LAYS NO EDGE AGAIN: a block of the CAD beside a stock of tiles, which have no edges - a tile cut, one
/// more laid and one cut away leave what the edges are laid from the same; a second block does not.
#[test]
fn a_tile_cut_leaves_the_edges_of_the_bodies_beside_it_as_they_were_laid() {
    let mut bench = Bench::new("places-edges");
    let _block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let mut scenes = SceneCache::default();
    let mut stock = Stock::default();
    for tile in 0..4 {
        stock.tiles.insert(tile, Cut { cells: 4, tone: 0 }.built());
    }
    let laid = bench.scene(&stock.ask(), &mut scenes).edge_source();
    let mut faults = Vec::new();
    let mut compare = |stock: &Stock, what: &str| {
        if bench.scene(&stock.ask(), &mut scenes).edge_source() != laid {
            faults.push(format!("{what}: the edges are laid again"));
        }
    };
    stock.tiles.insert(1, Cut { cells: 9, tone: 1 }.built());
    compare(&stock, "a tile cut");
    stock.tiles.insert(7, Cut { cells: 5, tone: 2 }.built());
    compare(&stock, "a tile laid");
    stock.tiles.remove(&2);
    compare(&stock, "a tile cut away");
    let _second = bench.block(Vec3 { x: 40.0, y: 10.0, z: 5.0 });
    if bench.scene(&stock.ask(), &mut scenes).edge_source() == laid {
        faults.push("a second block: its edges are not laid".to_owned());
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// TWO BODIES OF ONE BLOCK ARE TOLD APART BY WHOSE THEIR EDGES ARE: a body put in the place of its twin leaves the
/// block as it is, and its edges are laid again under its own name - a run of edges is placed by the body it is of.
/// Reported behaviour: the edges of a twin were drawn where no body stood.
#[test]
fn the_edges_of_a_twin_put_in_the_place_of_the_other_are_laid_under_its_own_name() {
    let bench = Bench::new("places-twins");
    let one = crate::blocks::laid_cube(4, 1);
    let twin = LaidBody { item: LaidRef::new("probe", 2), ..one.clone() };
    let mut scenes = SceneCache::default();
    let mut source = |body: &LaidBody| {
        bench.scene(&ViewAsk { laid: vec![body.clone()], ..ViewAsk::default() }, &mut scenes).edge_source()
    };
    let laid = source(&one);
    assert!(source(&one) == laid, "the same body lays its edges again");
    assert!(source(&twin) != laid, "the edges laid are still those of the body gone");
}
