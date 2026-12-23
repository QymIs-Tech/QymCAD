//! THE FLOOR IS KEPT WHILE THE VIEW STANDS: a frame of the camera, the size and the colours of an earlier one takes its
//! floor ready-made; a camera moved or a size changed works it out again, a camera come back to one of the last few
//! takes it ready-made again, and a hidden floor is neither. Counted from what the renderer says it did, not timed.

use qymcad_math::Point3;
use qymcad_raster::{
    Canvas, CpuRenderer, DrawResult, EdgeLook, FaceLook, FloorDrawn, FloorLook, FrameInput, Grid, NoLetters,
    OverlayList, PixelSize, Renderer,
};
use qymcad_settings::{FaceShading, GhostAlpha};
use qymcad_threads::{ThreadCount, ThreadPool};

#[path = "common/laid_scene.rs"]
mod laid_scene;

use laid_scene::{camera, scene_of_laid};

/// A frame of the table: what the view does and how its floor must be had.
struct Frame {
    what: &'static str,
    target: Point3,
    pixels: PixelSize,
    grid: Grid,
    want: FloorDrawn,
}

#[test]
fn the_floor_is_kept_while_the_view_stands_and_made_again_when_it_moves() {
    let small = PixelSize { width: 64, height: 48 };
    let wide = PixelSize { width: 80, height: 48 };
    let moved = Point3 { x: 40.0, y: 0.0, z: 0.0 };
    let frames = [
        Frame {
            what: "the first frame",
            target: Point3::ORIGIN,
            pixels: small,
            grid: Grid::Shown,
            want: FloorDrawn::Made,
        },
        Frame {
            what: "the view standing",
            target: Point3::ORIGIN,
            pixels: small,
            grid: Grid::Shown,
            want: FloorDrawn::Kept,
        },
        Frame { what: "the camera moved", target: moved, pixels: small, grid: Grid::Shown, want: FloorDrawn::Made },
        Frame {
            what: "the camera back",
            target: Point3::ORIGIN,
            pixels: small,
            grid: Grid::Shown,
            want: FloorDrawn::Kept,
        },
        Frame {
            what: "the view widened",
            target: Point3::ORIGIN,
            pixels: wide,
            grid: Grid::Shown,
            want: FloorDrawn::Made,
        },
        Frame {
            what: "the floor hidden",
            target: Point3::ORIGIN,
            pixels: wide,
            grid: Grid::Hidden,
            want: FloorDrawn::Hidden,
        },
    ];
    let pool = ThreadPool::start(ThreadCount::new(2)).expect("a pool of two workers");
    let mut renderer = CpuRenderer::new(pool.budget());
    let scene = scene_of_laid(&[]);
    let palette = qymcad_scheme::dark();
    let overlays = OverlayList::new();
    let mut failures = Vec::new();
    for frame in &frames {
        let camera = camera(frame.target, frame.pixels);
        let input = FrameInput {
            scene: &scene,
            camera: &camera,
            overlays: &overlays,
            palette: &palette,
            floor: FloorLook { grid: frame.grid, canvas: Canvas::Viewport },
            faces: FaceLook { shading: FaceShading::Smooth, ghost: GhostAlpha::default() },
            edges: EdgeLook::Off,
            pixels: frame.pixels,
            letters: &NoLetters,
        };
        match renderer.draw(&input) {
            DrawResult::Drawn(stats) if stats.floor == frame.want => {}
            other @ (DrawResult::Drawn(_) | DrawResult::Refused(_)) => {
                failures.push(format!("{}: {other:?}, the floor not {:?}", frame.what, frame.want));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// THE EMPTY VIEW IS CLEARED TO THE BACKGROUND OF THE SCHEME IT IS DRAWN IN: an empty scene drawn with no floor on the
/// view's canvas, in the dark scheme and in the light one, is the background colour of that scheme at every pixel, and
/// the two differ - the canvas asks the scheme, it does not hold a grey of its own.
#[test]
fn the_empty_view_is_cleared_to_the_background_of_its_scheme() {
    let pool = ThreadPool::start(ThreadCount::new(2)).expect("a pool of two workers");
    let mut renderer = CpuRenderer::new(pool.budget());
    let scene = scene_of_laid(&[]);
    let overlays = OverlayList::new();
    let pixels = PixelSize { width: 32, height: 24 };
    let camera = camera(Point3::ORIGIN, pixels);
    let mut seen = Vec::new();
    let mut failures = Vec::new();
    for palette in [qymcad_scheme::dark(), qymcad_scheme::light()] {
        let input = FrameInput {
            scene: &scene,
            camera: &camera,
            overlays: &overlays,
            palette: &palette,
            floor: FloorLook { grid: Grid::Hidden, canvas: Canvas::Viewport },
            faces: FaceLook { shading: FaceShading::Smooth, ghost: GhostAlpha::default() },
            edges: EdgeLook::Off,
            pixels,
            letters: &NoLetters,
        };
        let want = palette.colour(qymcad_scheme::Role::ViewportBg);
        match renderer.draw(&input) {
            DrawResult::Drawn(_) => {}
            DrawResult::Refused(refused) => failures.push(format!("{}: refused {refused:?}", palette.id())),
        }
        let Some(picture) = renderer.read_back(pixels) else {
            failures.push(format!("{}: no picture read back", palette.id()));
            continue;
        };
        let off = picture.pixels().iter().filter(|p| p.r != want.r || p.g != want.g || p.b != want.b).count();
        if off != 0 {
            failures.push(format!("{}: {off} pixels not the background {want:?}", palette.id()));
        }
        seen.push(want);
    }
    if seen.windows(2).any(|pair| pair[0] == pair[1]) {
        failures.push(format!("the dark and the light scheme clear the view alike: {seen:?}"));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
