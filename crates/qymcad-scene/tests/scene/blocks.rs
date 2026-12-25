//! The blocks the graphics card takes: pieces packed into buffers without crossing a seam, every index inside its own
//! piece, the triangles out the ones the scene holds, a vertex of the mesh shared; a highlight or a step into a part or
//! a sub-assembly changes the look table and builds no block again.

use std::collections::HashSet;
use std::sync::Arc;

use qymcad_doc::{LaidRef, Visibility};
use qymcad_math::work::{WorkKind, counted};
use qymcad_math::{Placement, Point3, Span3, Vec3};
use qymcad_ops::{AssemblyOp, CloneComponent, ContextPath, OpRequest};
use qymcad_scene::{
    BlockAsk, BlockCache, BodiesSeen, BufferLimits, ChunkPlace, GpuBlocks, GpuPoint, INDEX_BYTES, ItemLook, LaidBody,
    LaidLook, LookAsk, Neighbours, Paint, Pass, PieceOf, SceneCache, SceneItem, ShowRules, VERTEX_BYTES, gpu_blocks,
};
use qymcad_settings::FaceShading;

use crate::edge_budget::block_and_shaft;
use crate::kit::{Bench, Kind, ViewAsk, held_whole};

#[path = "../../../qymcad-mesh/tests/common/cube.rs"]
mod cube;

/// The box of side 10 of `cells` squares along a side, laid as the item `number`.
pub(crate) fn laid_cube(cells: u32, number: u64) -> LaidBody {
    let key = qymcad_kernel_port::NodeKey::from_bits(7);
    let drawn = qymcad_rebuild::drawn_mesh(cube::cube(cells), key).expect("a box drawn");
    LaidBody {
        item: LaidRef::new("probe", number),
        built: drawn.built,
        kinds: drawn.faces,
        lines: drawn.lines,
        vertices: Arc::default(),
        world: Placement::IDENTITY,
        look: LaidLook::Table,
    }
}

/// Two bodies an add-on lays of one shape are laid as one block, as two bodies of the document are.
#[test]
fn two_laid_bodies_of_one_shape_are_laid_as_one_block() {
    let mut bench = Bench::new("blocks-laid-shared");
    let _node = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let mut cache = SceneCache::default();
    let _bare = bench.scene(&ViewAsk::default(), &mut cache);
    let one = laid_cube(4, 1);
    let other = LaidBody { item: LaidRef::new("probe", 2), ..one.clone() };
    let _scene = bench.scene(&ViewAsk { laid: vec![one, other], ..ViewAsk::default() }, &mut cache);
    assert_eq!(cache.stats().built, 1, "blocks laid: {:?}", cache.stats());
}

/// A block made ahead of the frame is the one the scene shows: the frame places no triangle, and the block is the one
/// it would have laid.
#[test]
fn a_block_made_ahead_is_taken_and_the_frame_places_no_triangle() {
    let bench = Bench::new("blocks-laid-ahead");
    let heavy = laid_cube(92, 1);
    assert_eq!(heavy.weight(), qymcad_scene::LaidWeight::Heavy, "GUARD: the body is heavy");
    let ask = ViewAsk { laid: vec![heavy.clone()], ..ViewAsk::default() };
    let laid = bench.scene(&ask, &mut SceneCache::default());
    let mut cache = SceneCache::default();
    cache.take(&heavy.block_ahead(None));
    let taken = counted(|| bench.scene(&ask, &mut cache));
    assert_eq!(taken.work.of(WorkKind::TrianglePlaced), 0, "the frame laid the block again");
    let triangles = |scene: &qymcad_scene::Scene| scene.items()[0].own_triangles().to_vec();
    assert_eq!(triangles(&taken.answer), triangles(&laid), "the block made ahead is another");
}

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
                indices += u64::try_from(piece.indices.len() + piece.coarse.len()).unwrap_or(u64::MAX);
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

/// THE BODIES SEEN THROUGH ARE ONE SWITCH, NOT A LOOK EACH: with [`BodiesSeen::Through`] every body of the document is
/// in the blended pass, with it off in the solid one, and the geometry on the card is the same.
#[test]
fn bodies_seen_through_are_all_ghosts_on_the_same_geometry() {
    let mut bench = Bench::new("blocks-through");
    block_and_shaft(&mut bench);
    let (mut scenes, mut cards) = (SceneCache::default(), BlockCache::default());
    let ask = BlockAsk { limits: CARD, shading: FaceShading::Smooth };
    let mut frame = |bodies| {
        let view = ViewAsk { show: ShowRules { bodies, ..ShowRules::default() }, ..ViewAsk::default() };
        gpu_blocks(&bench.scene(&view, &mut scenes), ask, &mut cards)
    };
    let solid = frame(BodiesSeen::Solid);
    let through = frame(BodiesSeen::Through);
    let passes = |blocks: &GpuBlocks| {
        let rows = blocks.pieces.iter().filter_map(|piece| blocks.looks.get(usize::try_from(piece.first_row).ok()?));
        rows.map(|look| look.pass).collect::<Vec<_>>()
    };
    assert!(!solid.pieces.is_empty() && passes(&solid).iter().all(|pass| *pass == Pass::Solid), "{:?}", passes(&solid));
    assert!(passes(&through).iter().all(|pass| *pass == Pass::Ghost), "{:?}", passes(&through));
    assert_eq!(solid.geometry, through.geometry, "the geometry on the card");
}

/// THE STEP BACK OUT OF A PART SENDS THE CARD NOTHING: a part of two bodies beside an empty one, the empty one entered
/// with its neighbours hidden, a block made in it, and the step back to the root - the first frame of the root finds
/// every piece of the first part held where it lies, built by no one; the bodies let go by a tick are let go. Reported
/// behaviour: a part made beside an engine of 248 bodies and left, the engine came back body by body.
#[test]
fn a_step_back_out_of_a_part_sends_nothing_of_what_stood_beside_it() {
    let mut bench = Bench::new("blocks-step-back");
    let root = bench.root();
    let engine = bench.component(Kind::Part, root, Placement::IDENTITY);
    bench.enter_through(&[engine]);
    block_and_shaft(&mut bench);
    let beside = bench.component(Kind::Part, root, Placement::shift(Vec3 { x: 40.0, y: 0.0, z: 0.0 }));
    let at_root = ViewAsk { context: Some(ContextPath::root()), ..ViewAsk::default() };
    let inside = ViewAsk { context: Some(ContextPath::through(vec![beside])), ..ViewAsk::default() };
    let (mut scenes, mut cards) = (SceneCache::default(), BlockCache::default());
    let ask = BlockAsk { limits: CARD, shading: FaceShading::Smooth };
    let mut frame = |bench: &Bench, view: &ViewAsk| {
        let scene = bench.scene(view, &mut scenes);
        gpu_blocks(&scene, ask, &mut cards)
    };
    let mut failures = Vec::new();
    let first = frame(&bench, &at_root);
    let mut held = held_whole(&first);
    let entered = frame(&bench, &inside);
    held.keep(&entered);
    if !entered.pieces.is_empty() || entered.resting.len() != first.pieces.len() {
        failures.push(format!("inside: {} pieces drawn, {} at rest", entered.pieces.len(), entered.resting.len()));
    }
    bench.enter_through(&[beside]);
    let _made = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let added = frame(&bench, &inside);
    held.keep(&added);
    added.pieces.iter().for_each(|piece| held.took(piece));
    let back = frame(&bench, &at_root);
    if back.pieces.len() <= first.pieces.len() {
        failures.push(format!("GUARD: back at the root {} pieces are drawn", back.pieces.len()));
    }
    let missing = back.pieces.iter().filter(|piece| !held.holds(piece)).count();
    if missing != 0 || back.stats.rebuilt != 0 {
        failures.push(format!("back at the root {missing} pieces are not on the card, {:?}", back.stats));
    }
    bench.tick(engine, Visibility::Hidden);
    let hidden = frame(&bench, &at_root);
    if !hidden.resting.is_empty() {
        failures.push(format!("a part ticked off keeps {} pieces on the card", hidden.resting.len()));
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

/// A WHOLE BODY LAID BY A WORKBENCH KEEPS ITS SHARP EDGES IN THE LIGHT, whatever it is laid as: a block of eight
/// vertices shared across its edges, as a file writes a mesh, laid as each kind of body is lit side by side - a vertex
/// for each of the three sides that meet at a corner, 24 in all, each looking along an axis. Reported behaviour: a mesh
/// from a file brought into machining was drawn with spikes of shade along every edge.
#[test]
fn a_laid_mesh_that_shares_its_vertices_is_lit_side_by_side() {
    let bench = Bench::new("blocks-laid-mesh");
    let _part = bench.part();
    let span = Span3 { min: Point3::ORIGIN, max: Point3 { x: 20.0, y: 12.0, z: 5.0 } };
    let mesh = qymcad_mesh::Mesh::cuboid(span).expect("a block");
    let built = Arc::new(qymcad_mesh::Built::new(mesh, Vec::new(), Vec::new()).expect("a body of no names"));
    let mut faults = Vec::new();
    for look in [LaidLook::Fixture, LaidLook::Stock, LaidLook::Table] {
        let body = LaidBody {
            item: LaidRef::new("laid-mesh", 0),
            built: Arc::clone(&built),
            kinds: qymcad_kernel_port::FaceKinds::default(),
            lines: Arc::default(),
            vertices: Arc::default(),
            world: Placement::IDENTITY,
            look,
        };
        let ask = ViewAsk { laid: vec![body], ..ViewAsk::default() };
        let scene = bench.scene(&ask, &mut SceneCache::default());
        let blocks =
            gpu_blocks(&scene, BlockAsk { limits: CARD, shading: FaceShading::Smooth }, &mut BlockCache::default());
        let corners: HashSet<String> = blocks
            .pieces
            .iter()
            .flat_map(|piece| piece.indices.iter().filter_map(|i| piece.vertices.get(usize::try_from(*i).ok()?)))
            .map(|vertex| format!("{:?} {:?}", vertex.at, vertex.normal))
            .collect();
        let ways: HashSet<String> = blocks
            .pieces
            .iter()
            .flat_map(|piece| piece.vertices.iter())
            .map(|vertex| format!("{:?}", vertex.normal))
            .collect();
        if corners.len() != 24 || ways.len() != 6 {
            faults.push(format!("{look:?}: {} lit corners looking {} ways", corners.len(), ways.len()));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A LAID MESH THAT CARRIES THE NORMALS OF ITS SURFACE IS LIT BY THEM, as a body the kernel meshed is: the eight
/// vertices of a block each told to look up give eight lit corners looking one way, not the twenty-four of a mesh lit
/// side by side.
#[test]
fn a_laid_mesh_that_carries_its_normals_is_lit_by_them() {
    let bench = Bench::new("blocks-laid-normals");
    let _part = bench.part();
    let span = Span3 { min: Point3::ORIGIN, max: Point3 { x: 20.0, y: 12.0, z: 5.0 } };
    let mesh = qymcad_mesh::Mesh::cuboid(span).expect("a block");
    let up = vec![qymcad_math::pack_direction(Some(qymcad_math::Unit3::Z)); mesh.vertices().len()];
    let mesh = mesh.with_normals(up).expect("a normal to a vertex");
    let built = Arc::new(qymcad_mesh::Built::new(mesh, Vec::new(), Vec::new()).expect("a body of no names"));
    let laid = LaidBody { built, ..laid_cube(1, 1) };
    let scene = bench.scene(&ViewAsk { laid: vec![laid], ..ViewAsk::default() }, &mut SceneCache::default());
    let ask = BlockAsk { limits: CARD, shading: FaceShading::Smooth };
    let blocks = gpu_blocks(&scene, ask, &mut BlockCache::default());
    let vertices: Vec<_> = blocks.pieces.iter().flat_map(|piece| piece.vertices.iter()).collect();
    assert_eq!(vertices.len(), 8, "a vertex lit more than one way is written more than once");
    let up = qymcad_math::pack_direction(Some(qymcad_math::Unit3::Z));
    assert!(vertices.iter().all(|vertex| vertex.normal == up), "{vertices:?}");
}
