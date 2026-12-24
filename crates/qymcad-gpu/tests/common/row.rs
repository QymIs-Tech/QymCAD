//! Boxes in a row and a frame of them, for the checks that count what the card is given.

use std::sync::Arc;

use qymcad_doc::LaidRef;
use qymcad_math::{Placement, Point3, Vec3};
use qymcad_raster::{
    Canvas, DrawResult, DrawStats, EdgeLook, FaceLook, FloorLook, FrameInput, Grid, NoLetters, OverlayList, Picture,
    PixelSize, Renderer,
};
use qymcad_scene::{LaidBody, LaidLook, Scene, SegmentBudget};
use qymcad_settings::{FaceShading, GhostAlpha};
use qymcad_view::{Camera, Scale};

use crate::cube;
use crate::laid_scene::camera;

/// The pixels of a frame.
pub(crate) const PIXELS: PixelSize = PixelSize { width: 320, height: 240 };

/// A row of boxes of side 10, one mesh, a metre apart along X.
pub(crate) struct Row {
    /// How many squares each has along a side.
    pub(crate) cells: u32,
    /// How many there are.
    pub(crate) count: u32,
}

/// The boxes of the row.
pub(crate) fn boxes(row: &Row) -> Vec<LaidBody> {
    let key = qymcad_kernel_port::NodeKey::from_bits(7);
    let drawn = qymcad_rebuild::drawn_mesh(cube::cube(row.cells), key).expect("a box drawn");
    (0..row.count)
        .map(|number| LaidBody {
            item: LaidRef::new("probe", u64::from(number)),
            built: Arc::clone(&drawn.built),
            kinds: drawn.faces.clone(),
            lines: Arc::clone(&drawn.lines),
            vertices: Arc::clone(&drawn.vertices),
            world: Placement::shift(Vec3 { x: f64::from(number) * 1000.0, y: 0.0, z: 0.0 }),
            look: LaidLook::Table,
        })
        .collect()
}

/// A frame drawn: what it did, and its picture.
pub(crate) struct Frame {
    pub(crate) stats: DrawStats,
    pub(crate) picture: Picture,
}

/// The edges a frame draws within its budget, none picked.
pub(crate) const EDGES: EdgeLook<'static> = EdgeLook::On { picked: &[], budget: SegmentBudget::FRAME };

/// `scene` with its `edges` drawn by `card` looking at the first box of a row at `zoom` points a millimetre.
pub(crate) fn frame(card: &mut dyn Renderer, scene: &Scene, zoom: f64, edges: EdgeLook<'_>) -> Frame {
    let middle = Point3 { x: 5.0, y: 5.0, z: 5.0 };
    let camera = Camera { scale: Scale::px_per_mm(zoom), ..camera(middle, PIXELS) };
    let palette = qymcad_scheme::dark();
    let input = FrameInput {
        scene,
        camera: &camera,
        overlays: &OverlayList::new(),
        palette: &palette,
        floor: FloorLook { grid: Grid::Hidden, canvas: Canvas::Viewport },
        faces: FaceLook { shading: FaceShading::Smooth, ghost: GhostAlpha::default() },
        edges,
        pixels: PIXELS,
        letters: &NoLetters,
    };
    let DrawResult::Drawn(stats) = card.draw(&input) else { panic!("the frame is not drawn") };
    Frame { stats, picture: card.read_back(PIXELS).expect("the picture of the frame") }
}
