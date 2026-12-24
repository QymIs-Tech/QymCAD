//! The key of the scene moves exactly with what is drawn: the same inputs give the last scene back, a change of the
//! model, of what is edited, of the selection, of the section or of the scheme makes it again; a part moved or turned
//! keeps its block and stands by its placement, and a drag sends the card no vertex.

use std::sync::Arc;

use qymcad_doc::{AnyId, ItemRef};
use qymcad_math::{Angle, Placement, Plane, Point3, Rotation3, Unit3, Vec3};
use qymcad_ops::ContextPath;
use qymcad_scene::{
    Answer, BlockAsk, BlockCache, BlockStats, BufferLimits, Editing, ItemLook, LookAsk, SceneCache, SectionPlane,
    gpu_blocks,
};
use qymcad_settings::FaceShading;

use crate::kit::{Bench, Kind, Rect, ViewAsk};

/// The block of the checks: 20 x 20 x 10 mm.
const BLOCK: Vec3 = Vec3 { x: 20.0, y: 20.0, z: 10.0 };

/// The card's limit of a buffer: 256 MB.
const CARD: BufferLimits = BufferLimits { max_buffer_bytes: 268_435_456 };

/// One state of the view after the one before it.
struct Step {
    name: &'static str,
    ask: ViewAsk,
}

/// The part ticked off and on, and a change of the model (a second block), make it again too.
#[test]
fn the_scene_is_made_again_exactly_when_an_input_changes() {
    let mut bench = Bench::new("keys-inputs");
    let block = bench.block(BLOCK);
    let sketch = bench.sketch();
    bench.rect(sketch, Rect { centre: qymcad_math::Point2::ORIGIN, half: qymcad_math::Vec2 { x: 2.0, y: 2.0 } });
    let section = SectionPlane { plane: Plane { origin: Point3::ORIGIN, normal: Unit3::X } };
    let steps = vec![
        Step { name: "the start", ask: ViewAsk::default() },
        Step { name: "a sketch opened", ask: ViewAsk { editing: Editing::Sketch(sketch), ..ViewAsk::default() } },
        Step { name: "the sketch closed", ask: ViewAsk::default() },
        Step {
            name: "the block's node reopened",
            ask: ViewAsk { editing: Editing::Feature(block), ..ViewAsk::default() },
        },
        Step { name: "the node closed", ask: ViewAsk::default() },
        Step {
            name: "the block selected",
            ask: ViewAsk {
                looks: vec![ItemLook { item: Bench::item(block), ask: LookAsk::Hot }],
                ..ViewAsk::default()
            },
        },
        Step {
            name: "the sketch selected in the tree",
            ask: ViewAsk {
                looks: vec![ItemLook { item: ItemRef::Record(AnyId::Sketch(sketch)), ask: LookAsk::Hot }],
                ..ViewAsk::default()
            },
        },
        Step { name: "a section", ask: ViewAsk { section: Some(section), ..ViewAsk::default() } },
        Step { name: "the light scheme", ask: ViewAsk { palette: qymcad_scheme::light(), ..ViewAsk::default() } },
        Step { name: "back to the start", ask: ViewAsk::default() },
    ];
    let mut cache = SceneCache::default();
    let mut failures = Vec::new();
    let mut last = None;
    for step in &steps {
        let made = bench.scene(&step.ask, &mut cache);
        if cache.stats().answer != Answer::Made {
            failures.push(format!("{}: the scene was not made again ({:?})", step.name, cache.stats().answer));
        }
        if last.as_ref().is_some_and(|l: &Arc<qymcad_scene::Scene>| l.key() == made.key()) {
            failures.push(format!("{}: the key did not move", step.name));
        }
        let again = bench.scene(&step.ask, &mut cache);
        if cache.stats().answer != Answer::Cached || !Arc::ptr_eq(&made, &again) {
            failures.push(format!("{}: asked again, the scene was made anew", step.name));
        }
        last = Some(made);
    }
    // the tick of the part, seen from the root: the scene is made again hidden and again shown, never the last one
    // given back (seen from inside the part, a part hidden still shows what is in it, as an assembly stepped into does)
    let part = bench.part();
    let from_root = ViewAsk { context: Some(ContextPath::root()), ..ViewAsk::default() };
    let shown = bench.scene(&from_root, &mut cache);
    bench.tick(part, qymcad_doc::Visibility::Hidden);
    let hidden = bench.scene(&from_root, &mut cache);
    if cache.stats().answer != Answer::Made || hidden.key() == shown.key() {
        failures.push("the part ticked off: the last scene was given back".to_owned());
    }
    // the key moves with every step, so what the scene holds is read too: the block gone hidden, back shown
    if hidden.item(Bench::item(block)).is_some() {
        failures.push("the part ticked off: its block is still in the scene".to_owned());
    }
    bench.tick(part, qymcad_doc::Visibility::Shown);
    let again = bench.scene(&from_root, &mut cache);
    if again.item(Bench::item(block)).is_none() {
        failures.push("the part ticked on again: its block is not in the scene".to_owned());
    }
    let before = bench.scene(&ViewAsk::default(), &mut cache);
    let _second = bench.block(BLOCK);
    let after = bench.scene(&ViewAsk::default(), &mut cache);
    if cache.stats().answer != Answer::Made || after.key() == before.key() {
        failures.push("a change of the model: the last scene was given back".to_owned());
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// One move of the second part.
struct Move {
    name: &'static str,
    placement: Placement,
}

/// Where the second part stands: turned about Z through the origin, then shifted along X.
#[derive(Clone, Copy, Debug)]
struct Stand {
    turn_deg: f64,
    along_x: f64,
}

impl Stand {
    /// The placement of the stand.
    fn placement(self) -> Placement {
        let rotation = Rotation3::about(Unit3::Z, Angle::degrees(self.turn_deg));
        Placement { rotation, shift: Vec3 { x: self.along_x, y: 0.0, z: 0.0 } }
    }
}

/// A PART MOVED OR TURNED KEEPS ITS BLOCK AND STANDS BY ITS PLACEMENT: two blocks at the root, the second led 5 mm
/// along X, turned by the noise of a solve and turned by 10 deg - each time both blocks of the card are taken
/// ready-made, no vertex is written, and the piece of the second stands where the part stands. Reported behaviour: the
/// sample frame dragged whole placed every triangle of it again on every frame.
#[test]
fn a_part_moved_or_turned_keeps_its_block_and_stands_by_its_placement() {
    let mut bench = Bench::new("keys-moved");
    let root = bench.root();
    let first = bench.component(Kind::Part, root, Placement::IDENTITY);
    let second = bench.component(Kind::Part, root, Placement::shift(Vec3 { x: 40.0, y: 0.0, z: 0.0 }));
    for part in [first, second] {
        bench.enter_through(&[part]);
        let _block = bench.block(BLOCK);
    }
    let at_root = ViewAsk { context: Some(ContextPath::root()), ..ViewAsk::default() };
    let ask = BlockAsk { limits: CARD, shading: FaceShading::Smooth };
    let mut scenes = SceneCache::default();
    let mut cards = BlockCache::default();
    let start = gpu_blocks(&bench.scene(&at_root, &mut scenes), ask, &mut cards);
    let stand = |turn_deg: f64| Stand { turn_deg, along_x: 50.0 }.placement();
    let moves = [
        Move { name: "led 5 mm along X", placement: Stand { turn_deg: 0.0, along_x: 45.0 }.placement() },
        Move { name: "turned by the noise of a solve", placement: stand(2.9e-8) },
        Move { name: "turned by 10 deg", placement: stand(10.0) },
    ];
    let vertices = |b: &qymcad_scene::GpuBlocks| b.pieces.iter().map(|p| p.vertices.to_vec()).collect::<Vec<_>>();
    let mut failures = Vec::new();
    for step in &moves {
        bench.place(second, step.placement);
        let blocks = gpu_blocks(&bench.scene(&at_root, &mut scenes), ask, &mut cards);
        if blocks.stats != (BlockStats { rebuilt: 0, reused: 2 }) || vertices(&blocks) != vertices(&start) {
            failures.push(format!("{}: the blocks were {:?}, or their vertices changed", step.name, blocks.stats));
        }
        if !blocks.pieces.iter().any(|piece| piece.world == step.placement) {
            failures.push(format!("{}: no piece stands where the part stands", step.name));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A STEP OF A DRAG SENDS THE CARD NO VERTEX, WHATEVER THE NUMBER OF PARTS: an assembly of 1, 8 and 40 blocks in a
/// row, the last led 5 mm along X and then turned by 10 deg - the card holding the blocks before is sent no piece, and
/// the moved part's piece alone stands elsewhere, by its placement; a part added is past the end of the buffers, every
/// piece is sent. Reported behaviour: a board of hundreds of parts dragged by one part slowed to a crawl while orbiting
/// stayed smooth: each step sent the whole board to the card.
#[test]
fn a_step_of_a_drag_sends_the_card_no_vertex_whatever_the_number_of_parts() {
    use qymcad_scene::{HeldPieces, Sending};
    let mut failures = Vec::new();
    for parts in [1_u32, 8, 40] {
        let mut bench = Bench::new(&format!("keys-sent-{parts}"));
        let root = bench.root();
        let mut laid = Vec::new();
        for at in 0..parts {
            let shift = Vec3 { x: 40.0 * f64::from(at), y: 0.0, z: 0.0 };
            let part = bench.component(Kind::Part, root, Placement::shift(shift));
            bench.enter_through(&[part]);
            let _block = bench.block(BLOCK);
            laid.push(part);
        }
        let Some(last) = laid.last().copied() else { continue };
        let at_root = ViewAsk { context: Some(ContextPath::root()), ..ViewAsk::default() };
        let ask = BlockAsk { limits: CARD, shading: FaceShading::Smooth };
        let mut scenes = SceneCache::default();
        let mut cards = BlockCache::default();
        let mut before = gpu_blocks(&bench.scene(&at_root, &mut scenes), ask, &mut cards);
        let mut held = HeldPieces::of(&before);
        let far = 40.0 * f64::from(parts.saturating_sub(1));
        let placements = [
            Stand { turn_deg: 0.0, along_x: far + 5.0 }.placement(),
            Stand { turn_deg: 10.0, along_x: far + 5.0 }.placement(),
        ];
        for placement in placements {
            bench.place(last, placement);
            let blocks = gpu_blocks(&bench.scene(&at_root, &mut scenes), ask, &mut cards);
            // the pieces that now stand elsewhere: the moved part's, read off their placements
            let moved: Vec<usize> = (0..blocks.pieces.len())
                .filter(|at| {
                    let now = blocks.pieces.get(*at).map(|piece| piece.world);
                    let was = before.pieces.get(*at).map(|piece| piece.world);
                    now != was
                })
                .collect();
            let sent = held.sending(&blocks);
            if moved.len() != 1 || sent != Sending::Pieces(Vec::new()) {
                failures.push(format!("{parts} parts: the moved pieces {moved:?}, sent {sent:?}"));
            }
            held = HeldPieces::of(&blocks);
            before = blocks;
        }
        let added = bench.component(Kind::Part, root, Placement::shift(Vec3 { x: -40.0, y: 0.0, z: 0.0 }));
        bench.enter_through(&[added]);
        let _block = bench.block(BLOCK);
        let blocks = gpu_blocks(&bench.scene(&at_root, &mut scenes), ask, &mut cards);
        let sent = held.sending(&blocks);
        if sent != Sending::All {
            failures.push(format!("{parts} parts and one added: sent {sent:?}, not every piece"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
