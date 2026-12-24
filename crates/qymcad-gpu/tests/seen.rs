//! WHAT THE CAMERA DOES NOT SEE IS NOT DRAWN, AND WHAT IT SEES SMALL IS DRAWN COARSER, the picture the same: the
//! triangles a frame drew are counted, and the picture is held against that of the scene of the bodies in view alone.

use qymcad_gpu::{ChoiceAsk, choose_graphics};
use qymcad_raster::EdgeLook;
use qymcad_settings::{MachineState, Samples};

mod common;
#[path = "../../qymcad-mesh/tests/common/cube.rs"]
mod cube;
#[path = "../../qymcad-raster/tests/common/laid_scene.rs"]
mod laid_scene;
#[path = "common/row.rs"]
mod row;

use laid_scene::scene_of_laid;
use row::{EDGES, Row, boxes, frame};

/// The most pixels that may be other where a small body is drawn coarser: those of its outline and its edges.
const MOST_PIXELS_OTHER: usize = 60;

#[test]
fn bodies_out_of_the_view_are_not_drawn_and_a_small_one_is_drawn_by_fewer_triangles() {
    let adapters = common::adapters();
    let ask = ChoiceAsk::after(&[], &MachineState::default(), Samples::Off);
    let Ok(mut card) = choose_graphics(&adapters, None, &ask).renderer() else {
        println!("PASSED OVER: no graphics card to draw with");
        return;
    };
    let row = boxes(&Row { cells: 90, count: 8 });
    let alone = frame(&mut card, &scene_of_laid(&row[..1]), 10.0, EDGES);
    let among = frame(&mut card, &scene_of_laid(&row), 10.0, EDGES);
    assert!(alone.stats.solid > 0, "GUARD: the box is drawn");
    assert_eq!(among.stats.solid, alone.stats.solid, "triangles of bodies out of the view are drawn");
    assert!(among.picture == alone.picture, "the picture changed with bodies out of the view");
    // the box of ten millimetres on ten points
    let small = frame(&mut card, &scene_of_laid(&row[..1]), 1.0, EdgeLook::Off);
    assert!(small.stats.solid * 2 <= alone.stats.solid, "{} of {}", small.stats.solid, alone.stats.solid);
    let light = frame(&mut card, &scene_of_laid(&boxes(&Row { cells: 1, count: 1 })), 1.0, EdgeLook::Off);
    let pixels = small.picture.pixels().iter().zip(light.picture.pixels());
    let other = pixels.filter(|(coarse, whole)| coarse != whole).count();
    assert!(other <= MOST_PIXELS_OTHER, "{other} pixels of the small box are other than the whole box draws");
}
