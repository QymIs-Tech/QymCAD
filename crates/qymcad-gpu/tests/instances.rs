//! ONE CALL DRAWS A BODY WHEREVER IT STANDS: the boxes of one shape are drawn by one call over as many instances, their
//! edges on the card once, and the picture is that of boxes each of a shape of its own, and of the processor's renderer
//! but for the pixels along the edges.

use qymcad_doc::LaidRef;
use qymcad_gpu::{ChoiceAsk, choose_graphics};
use qymcad_math::{Angle, Placement, Rotation3, Unit3, Vec3};
use qymcad_raster::CpuRenderer;
use qymcad_scene::LaidBody;
use qymcad_settings::{MachineState, Samples};
use qymcad_threads::{ThreadCount, ThreadPool};

mod common;
#[path = "../../qymcad-mesh/tests/common/cube.rs"]
mod cube;
#[path = "../../qymcad-raster/tests/common/laid_scene.rs"]
mod laid_scene;
#[path = "common/row.rs"]
mod row;

use laid_scene::scene_of_laid;
use row::{EDGES, PIXELS, Row, boxes, frame};

/// How many boxes stand in the picture.
const BOXES: u32 = 5;
/// The squares along a side of a box.
const CELLS: u32 = 3;
/// The straight pieces of the edges of one box: a piece a square along each of its twelve edges.
const EDGES_OF_BOX: u32 = 12 * CELLS;
/// The most a channel of a colour may be other and the colour still count the same: a rounding of the light.
const SHADE: u8 = 8;
/// The share of the pixels the card and the processor may paint apart: the edges of faces and of lines, rounded each
/// its own way.
const APART_SHARE: f64 = 0.03;

/// `body` as the box `number` of a row across the picture, each turned by a tenth of a turn more than the one before.
fn stood(body: LaidBody, number: u32) -> LaidBody {
    let along = f64::from(number) * 11.0 - 22.0;
    let turned = Rotation3::about(Unit3::Z, Angle::degrees(36.0 * f64::from(number)));
    let world = Placement { rotation: turned, shift: Vec3 { x: along, y: -along, z: 0.0 } };
    LaidBody { item: LaidRef::new("probe", u64::from(number)), world, ..body }
}

#[test]
fn the_boxes_of_one_shape_are_drawn_by_one_call_and_their_edges_are_on_the_card_once() {
    let ask = ChoiceAsk::after(&[], &MachineState::default(), Samples::Off);
    let Ok(mut card) = choose_graphics(&common::adapters(), None, &ask).renderer() else {
        println!("PASSED OVER: no graphics card to draw with");
        return;
    };
    let row = Row { cells: CELLS, count: BOXES };
    let alike: Vec<LaidBody> = boxes(&row).into_iter().zip(0..).map(|(body, number)| stood(body, number)).collect();
    let apart: Vec<LaidBody> = (0..BOXES)
        .flat_map(|number| boxes(&Row { count: 1, ..row }).into_iter().map(move |b| stood(b, number)))
        .collect();
    let by_one = frame(&mut card, &scene_of_laid(&alike), 4.0, EDGES);
    let by_five = frame(&mut card, &scene_of_laid(&apart), 4.0, EDGES);
    assert_eq!(by_five.stats.card.body_calls, BOXES, "GUARD: boxes each of a shape of its own are a call each");
    assert_eq!(by_one.stats.card.body_calls, 1, "calls for the boxes of one shape");
    assert_eq!(by_one.stats.solid, by_five.stats.solid, "triangles drawn");
    assert_eq!(by_one.stats.edges, by_five.stats.edges, "edges drawn");
    assert_eq!(by_five.stats.card.edge_pieces, EDGES_OF_BOX * BOXES, "GUARD: every box has edges");
    assert_eq!(by_one.stats.card.edge_pieces, EDGES_OF_BOX, "the edges of one shape on the card");
    assert!(by_one.picture == by_five.picture, "one call draws other than five");
    let pool = ThreadPool::start(ThreadCount::new(2)).expect("a pool of two workers");
    let raster = frame(&mut CpuRenderer::new(pool.budget()), &scene_of_laid(&alike), 4.0, EDGES);
    let far = |card: u8, cpu: u8| card.abs_diff(cpu) > SHADE;
    let pixels = by_one.picture.pixels().iter().zip(raster.picture.pixels());
    let other = pixels.filter(|(card, cpu)| far(card.r, cpu.r) || far(card.g, cpu.g) || far(card.b, cpu.b)).count();
    let share = f64::from(u32::try_from(other).expect("a count")) / f64::from(PIXELS.width * PIXELS.height);
    assert!(share <= APART_SHARE, "the card and the processor paint {share:.3} of the pixels apart");
}
