//! The blocks the graphics card takes: pieces packed into buffers without crossing a seam, every index inside its own
//! piece, the triangles out the ones the scene holds, a vertex of the mesh shared; a highlight or a step into a part or
//! a sub-assembly changes the look table and builds no block again.

use std::collections::HashSet;

use qymcad_math::work::{WorkKind, counted};
use qymcad_math::{Placement, Point3, Vec3};
use qymcad_ops::{AssemblyOp, CloneComponent, ContextPath, OpRequest};
use qymcad_scene::{
    BlockAsk, BlockCache, BufferLimits, ChunkPlace, GpuBlocks, GpuPoint, INDEX_BYTES, ItemLook, LookAsk, Neighbours,
    Paint, Pass, PieceOf, SceneCache, SceneItem, ShowRules, VERTEX_BYTES, gpu_blocks,
};
use qymcad_settings::FaceShading;

use crate::edge_budget::block_and_shaft;
use crate::kit::{Bench, Kind, ViewAsk};

/// The ordinary limit of one buffer of a card: 256 MB.
const CARD: BufferLimits = BufferLimits { max_buffer_bytes: 268_435_456 };

/// How far a corner given to the card may stand from the scene's: the card takes `f32`, 1e-7 of the 20 mm model.
const SINGLE: f64 = 1e-4;

/// The limits the packing is tried on, bytes of a buffer: from a buffer of three vertices (60 bytes) up to the
/// ordinary card, so a block bigger than a buffer, a buffer closed by its indices and a buffer closed by its vertices
/// are all met on the body of the check (some 300 vertices, some 1200 indices).
const LIMITS: [u64; 7] = [60, 240, 480, 1_000, 4_000, 40_000, 268_435_456];

/// Whether a corner given to the card stands where the scene has it.
fn same(card: GpuPoint, scene: Point3) -> bool {
    (f64::from(card.x) - scene.x).abs() < SINGLE
        && (f64::from(card.y) - scene.y).abs() < SINGLE
        && (f64::from(card.z) - scene.z).abs() < SINGLE
}

#[test]
fn pieces_pack_without_crossing_a_seam_and_give_back_the_triangles_of_the_scene() {
    let mut bench = Bench::new("blocks-pack");
    block_and_shaft(&mut bench);
    let scene = bench.scene(&ViewAsk::default(), &mut SceneCache::default());
    let mut failures = Vec::new();
    for bytes in LIMITS {
        for shading in [FaceShading::Smooth, FaceShading::Flat] {
            let at = format!("{bytes} bytes, {shading:?}");
            let ask = BlockAsk { limits: BufferLimits { max_buffer_bytes: bytes }, shading };
            let out = gpu_blocks(&scene, ask, &mut BlockCache::default());
            let room_vertices = (bytes / VERTEX_BYTES).max(3);
            let room_indices = (bytes / INDEX_BYTES).max(3);
            let mut chunk = 0_u32;
            let mut vertices = 0_u64;
            let mut indices = 0_u64;
            let mut alone = true;
            for (n, piece) in out.pieces.iter().enumerate() {
                if piece.place.chunk != chunk {
                    if piece.place.chunk != chunk + 1 {
                        failures.push(format!("{at}: piece {n} skips from buffer {chunk} to {}", piece.place.chunk));
                    }
                    chunk = piece.place.chunk;
                    vertices = 0;
                    indices = 0;
                    alone = true;
                }
                if u64::from(piece.place.first_vertex) != vertices || u64::from(piece.place.first_index) != indices {
                    failures.push(format!("{at}: piece {n} does not start where the one before it ends"));
                }
                vertices += u64::try_from(piece.vertices.len()).unwrap_or(u64::MAX);
                indices += u64::try_from(piece.indices.len()).unwrap_or(u64::MAX);
                if !alone && (vertices > room_vertices || indices > room_indices) {
                    failures.push(format!("{at}: buffer {chunk} holds {vertices} vertices and {indices} indices"));
                }
                alone = false;
                let count = piece.vertices.len();
                let past = piece.indices.iter().any(|i| !usize::try_from(*i).is_ok_and(|i| i < count));
                if piece.indices.len() % 3 != 0 || past {
                    failures.push(format!("{at}: piece {n} has an index past its {count} vertices"));
                }
            }
            for item in scene.items() {
                let pieces = out.pieces.iter().filter(|p| p.of == PieceOf::Item(item.item()));
                let out_triangles: Vec<[Option<GpuPoint>; 3]> = pieces
                    .flat_map(|p| {
                        let corner = |i: u32| usize::try_from(i).ok().and_then(|i| p.vertices.get(i)).map(|v| v.at);
                        p.indices.as_chunks::<3>().0.iter().map(move |t| [corner(t[0]), corner(t[1]), corner(t[2])])
                    })
                    .collect();
                let wanted = item.own_triangles();
                let equal = out_triangles.len() == wanted.len()
                    && out_triangles
                        .iter()
                        .zip(wanted)
                        .all(|(o, w)| o.iter().zip(w.corners.corners).all(|(c, p)| c.is_some_and(|c| same(c, p))));
                if !equal {
                    failures.push(format!(
                        "{at}: {:?} gives the card {} triangles against {} in the scene, or other ones",
                        item.item(),
                        out_triangles.len(),
                        wanted.len()
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_shared_vertex_is_written_once() {
    let mut bench = Bench::new("blocks-shared");
    block_and_shaft(&mut bench);
    let scene = bench.scene(&ViewAsk::default(), &mut SceneCache::default());
    let out = gpu_blocks(&scene, BlockAsk { limits: CARD, shading: FaceShading::Smooth }, &mut BlockCache::default());
    let mut failures = Vec::new();
    for item in scene.items() {
        let pieces: Vec<_> = out.pieces.iter().filter(|p| p.of == PieceOf::Item(item.item())).collect();
        let vertices: usize = pieces.iter().map(|p| p.vertices.len()).sum();
        let indices: usize = pieces.iter().map(|p| p.indices.len()).sum();
        let mesh = item.built().mesh().vertices().len();
        if vertices >= indices || vertices > mesh {
            failures.push(format!("{:?}: {vertices} vertices, {indices} indices, {mesh} in the mesh", item.item()));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_highlight_changes_the_look_and_not_the_geometry() {
    let mut bench = Bench::new("blocks-highlight");
    let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let mut scenes = SceneCache::default();
    let mut cards = BlockCache::default();
    let ask = BlockAsk { limits: CARD, shading: FaceShading::Smooth };
    let before = gpu_blocks(&bench.scene(&ViewAsk::default(), &mut scenes), ask, &mut cards);
    let hot = ViewAsk { looks: vec![ItemLook { item: Bench::item(block), ask: LookAsk::Hot }], ..ViewAsk::default() };
    let after = gpu_blocks(&bench.scene(&hot, &mut scenes), ask, &mut cards);
    let mut failures = Vec::new();
    if before.pieces.is_empty() || before.looks.first().map(|l| l.paint) != Some(Paint::Plain) {
        failures.push("setup: no piece, or a body painted hot with nothing selected".to_owned());
    }
    if after.geometry != before.geometry || after.stats.rebuilt != 0 {
        failures.push(format!("the geometry moved on a highlight: {:?}", after.stats));
    }
    let vertices = |b: &GpuBlocks| b.pieces.iter().map(|p| p.vertices.to_vec()).collect::<Vec<_>>();
    if vertices(&after) != vertices(&before) {
        failures.push("the vertices changed on a highlight".to_owned());
    }
    if after.looks.first().map(|l| l.paint) != Some(Paint::Hot) {
        failures.push(format!("the highlight did not reach the look table: {:?}", after.looks.first()));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn entering_a_part_changes_only_the_look_table() {
    let mut bench = Bench::new("blocks-enter-part");
    let root = bench.root();
    let first = bench.component(Kind::Part, root, Placement::IDENTITY);
    let second = bench.component(Kind::Part, root, Placement::shift(Vec3 { x: 40.0, y: 0.0, z: 0.0 }));
    for part in [first, second] {
        bench.enter_through(&[part]);
        let _block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    }
    let show = ShowRules { neighbours: Neighbours::Ghosted, ..ShowRules::default() };
    let at_root = ViewAsk { context: Some(ContextPath::root()), show, ..ViewAsk::default() };
    let inside = ViewAsk { context: Some(ContextPath::through(vec![first])), show, ..ViewAsk::default() };
    let mut scenes = SceneCache::default();
    let mut cards = BlockCache::default();
    let ask = BlockAsk { limits: CARD, shading: FaceShading::Smooth };
    let before = gpu_blocks(&bench.scene(&at_root, &mut scenes), ask, &mut cards);
    let after = gpu_blocks(&bench.scene(&inside, &mut scenes), ask, &mut cards);
    let mut failures = Vec::new();
    if before.pieces.len() < 2 || before.looks.iter().any(|l| l.pass == Pass::Ghost) {
        failures.push("setup: in the root two solid parts are wanted".to_owned());
    }
    if after.geometry != before.geometry || after.stats.rebuilt != 0 {
        failures.push(format!("a step into a part moved the geometry: {:?}", after.stats));
    }
    if !after.looks.iter().any(|l| l.pass == Pass::Ghost) {
        failures.push("the neighbouring part did not turn into a ghost".to_owned());
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn entering_a_subassembly_builds_no_block_anew() {
    let mut bench = Bench::new("blocks-enter-sub");
    let root = bench.root();
    let sub = bench.component(Kind::Assembly, root, Placement::IDENTITY);
    let inner = bench.component(Kind::Part, sub, Placement::IDENTITY);
    let outer = bench.component(Kind::Part, root, Placement::shift(Vec3 { x: 40.0, y: 0.0, z: 0.0 }));
    bench.enter_through(&[sub, inner]);
    let _inner_block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    bench.enter_through(&[outer]);
    let _outer_block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let at_root = ViewAsk { context: Some(ContextPath::root()), ..ViewAsk::default() };
    let inside = ViewAsk { context: Some(ContextPath::through(vec![sub])), ..ViewAsk::default() };
    let mut scenes = SceneCache::default();
    let mut cards = BlockCache::default();
    let ask = BlockAsk { limits: CARD, shading: FaceShading::Smooth };
    let before = gpu_blocks(&bench.scene(&at_root, &mut scenes), ask, &mut cards);
    let scene = bench.scene(&inside, &mut scenes);
    let after = gpu_blocks(&scene, ask, &mut cards);
    let mut failures = Vec::new();
    if scene.items().len() != 1 || after.pieces.len() >= before.pieces.len() {
        failures.push(format!("inside the sub-assembly {} bodies are drawn, not its own one", scene.items().len()));
    }
    if after.stats.rebuilt != 0 || after.stats.reused != 1 {
        failures.push(format!("the body that stayed was not taken ready-made: {:?}", after.stats));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A PART STANDING MANY TIMES IS LAID FOR THE CARD ONCE: with one part and with seven clones of it the vertices written
/// are the same, the pieces of every copy lie in one place of one buffer, and each copy has its own rows of looks.
#[test]
fn a_part_standing_many_times_is_written_for_the_card_once() {
    let ask = BlockAsk { limits: CARD, shading: FaceShading::Smooth };
    let written = |clones: usize| {
        let mut bench = Bench::new(&format!("blocks-clones-{clones}"));
        let source = bench.part();
        block_and_shaft(&mut bench);
        let root = bench.root();
        bench.in_root();
        for _ in 0..clones {
            let clone = CloneComponent { source, into: root };
            let _made = bench.run(&OpRequest::Assembly(AssemblyOp::Clone(clone)));
        }
        bench.settle();
        let scene = bench.scene(&ViewAsk::default(), &mut SceneCache::default());
        assert_eq!(scene.items().len(), clones + 1, "setup: the part and its clones are shown");
        let laid = counted(|| gpu_blocks(&scene, ask, &mut BlockCache::default()));
        let places: HashSet<ChunkPlace> = laid.answer.pieces.iter().map(|p| p.place).collect();
        let rows: HashSet<u32> = laid.answer.pieces.iter().map(|p| p.first_row).collect();
        assert_eq!(rows.len(), clones + 1, "a copy without rows of looks of its own");
        Laid { vertices: laid.work.of(WorkKind::VertexWritten), places: places.len() }
    };
    let alone = written(0);
    assert!(alone.vertices > 0, "GUARD: the vertices written are counted");
    assert_eq!(written(7), alone, "the clones of a part were laid again");
}

/// A PART STANDING MANY TIMES IS LAID IN THE SCENE ONCE: a part and seven clones of it are eight items over one block,
/// and each item answers for itself.
#[test]
fn a_part_standing_many_times_is_laid_in_the_scene_once() {
    let mut bench = Bench::new("blocks-scene-clones");
    let source = bench.part();
    block_and_shaft(&mut bench);
    let root = bench.root();
    bench.in_root();
    for _ in 0..7 {
        let _made = bench.run(&OpRequest::Assembly(AssemblyOp::Clone(CloneComponent { source, into: root })));
    }
    bench.settle();
    let mut scenes = SceneCache::default();
    let scene = bench.scene(&ViewAsk::default(), &mut scenes);
    let items: HashSet<_> = scene.items().iter().map(SceneItem::item).collect();
    assert_eq!(items.len(), 8, "the part and its clones, each an item of its own");
    assert_eq!(scenes.stats().built, 1, "blocks laid: {:?}", scenes.stats());
    // one clone more beside those shown takes the block they have
    bench.in_root();
    let _made = bench.run(&OpRequest::Assembly(AssemblyOp::Clone(CloneComponent { source, into: root })));
    bench.settle();
    let more = bench.scene(&ViewAsk::default(), &mut scenes);
    assert_eq!(more.items().len(), 9, "the clone made last is shown");
    assert_eq!(scenes.stats().built, 0, "blocks laid for a clone more: {:?}", scenes.stats());
}

/// What a scene cost to lay for the card.
#[derive(Debug, PartialEq, Eq)]
struct Laid {
    vertices: u64,
    places: usize,
}
