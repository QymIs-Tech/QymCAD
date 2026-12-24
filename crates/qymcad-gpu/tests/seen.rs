//! WHAT THE CAMERA DOES NOT SEE IS NOT DRAWN, AND WHAT IT SEES SMALL IS DRAWN COARSER, the picture the same: the
//! triangles a frame drew are counted, and the picture is held against that of the scene of the bodies in view alone.

use std::sync::Arc;

use qymcad_doc::LaidRef;
use qymcad_gpu::{ChoiceAsk, choose_graphics};
use qymcad_math::{Placement, Point3, Vec3};
use qymcad_raster::{
    Canvas, DrawResult, DrawStats, EdgeLook, FaceLook, FloorLook, FrameInput, Grid, NoLetters, OverlayList, Picture,
    PixelSize, Renderer,
};
use qymcad_scene::{LaidBody, LaidLook};
use qymcad_settings::{FaceShading, GhostAlpha, MachineState, Samples};
use qymcad_view::{Camera, Scale};

mod common;
#[path = "../../qymcad-mesh/tests/common/cube.rs"]
mod cube;
#[path = "../../qymcad-raster/tests/common/laid_scene.rs"]
mod laid_scene;

use laid_scene::{camera, scene_of_laid};

const PIXELS: PixelSize = PixelSize { width: 320, height: 240 };

/// The most pixels that may be other where a small body is drawn coarser: those of its outline and its edges.
const MOST_PIXELS_OTHER: usize = 60;

/// A row of boxes of side 10, one mesh, a metre apart along X.
struct Row {
    /// How many squares each has along a side.
    cells: u32,
    /// How many there are.
    count: u32,
}

/// The boxes of the row.
fn boxes(row: &Row) -> Vec<LaidBody> {
    let key = qymcad_kernel_port::NodeKey::from_bits(7);
    let drawn = qymcad_rebuild::drawn_mesh(cube::cube(row.cells), key).expect("a box drawn");
    (0..row.count)
        .map(|number| LaidBody {
            item: LaidRef::new("probe", u64::from(number)),
            built: Arc::clone(&drawn.built),
            kinds: drawn.faces.clone(),
            lines: Arc::clone(&drawn.lines),
            vertices: Arc::default(),
            world: Placement::shift(Vec3 { x: f64::from(number) * 1000.0, y: 0.0, z: 0.0 }),
            look: LaidLook::Table,
        })
        .collect()
}

/// A frame drawn: what it did, and its picture.
struct Frame {
    stats: DrawStats,
    picture: Picture,
}

/// `bodies` drawn by `card` looking at the first of them at `zoom` points a millimetre.
fn frame(card: &mut dyn Renderer, bodies: &[LaidBody], zoom: f64) -> Frame {
    let middle = Point3 { x: 5.0, y: 5.0, z: 5.0 };
    let camera = Camera { scale: Scale::px_per_mm(zoom), ..camera(middle, PIXELS) };
    let palette = qymcad_scheme::dark();
    let scene = scene_of_laid(bodies);
    let input = FrameInput {
        scene: &scene,
        camera: &camera,
        overlays: &OverlayList::new(),
        palette: &palette,
        floor: FloorLook { grid: Grid::Hidden, canvas: Canvas::Viewport },
        faces: FaceLook { shading: FaceShading::Smooth, ghost: GhostAlpha::default() },
        edges: EdgeLook::Off,
        pixels: PIXELS,
        letters: &NoLetters,
    };
    let DrawResult::Drawn(stats) = card.draw(&input) else { panic!("the frame is not drawn") };
    Frame { stats, picture: card.read_back(PIXELS).expect("the picture of the frame") }
}

#[test]
fn bodies_out_of_the_view_are_not_drawn_and_a_small_one_is_drawn_by_fewer_triangles() {
    let adapters = common::adapters();
    let ask = ChoiceAsk::after(&[], &MachineState::default(), Samples::Off);
    let Ok(mut card) = choose_graphics(&adapters, None, &ask).renderer() else {
        println!("PASSED OVER: no graphics card to draw with");
        return;
    };
    let row = boxes(&Row { cells: 90, count: 8 });
    let alone = frame(&mut card, &row[..1], 10.0);
    let among = frame(&mut card, &row, 10.0);
    assert!(alone.stats.solid > 0, "GUARD: the box is drawn");
    assert_eq!(among.stats.solid, alone.stats.solid, "triangles of bodies out of the view are drawn");
    assert!(among.picture == alone.picture, "the picture changed with bodies out of the view");
    // the box of ten millimetres on ten points
    let small = frame(&mut card, &row[..1], 1.0);
    assert!(small.stats.solid * 2 <= alone.stats.solid, "{} of {}", small.stats.solid, alone.stats.solid);
    let light = frame(&mut card, &boxes(&Row { cells: 1, count: 1 }), 1.0);
    let pixels = small.picture.pixels().iter().zip(light.picture.pixels());
    let other = pixels.filter(|(coarse, whole)| coarse != whole).count();
    assert!(other <= MOST_PIXELS_OTHER, "{other} pixels of the small box are other than the whole box draws");
}
