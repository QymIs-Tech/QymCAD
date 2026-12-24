//! A KEPT LIST STANDS WHERE ITS MARKS STAND WHATEVER FRAMES CAME BETWEEN: a card keeps the instances of the marks over
//! everything while a frame leaves them to the window, and a view come back draws them where it drew them before.

use std::sync::Arc;

use qymcad_curve2::{Arc2, Curve, Sweep};
use qymcad_gpu::{ChoiceAsk, choose_graphics};
use qymcad_math::{Angle, Frame3, Point2, Point3};
use qymcad_raster::{
    Canvas, Dash, DrawResult, EdgeLook, FaceLook, FloorLook, FrameInput, Grid, NoLetters, OverDepth, Overlay,
    OverlayList, OverlayRole, Picture, PixelSize, Renderer, Rise, RisenCurve, SmoothLine, SmoothPiece, Space, Stroke,
};
use qymcad_scene::Scene;
use qymcad_settings::{FaceShading, GhostAlpha, MachineState, Samples};
use qymcad_view::{Camera, Scale, StandardView, orbit_of};

mod common;
#[path = "../../qymcad-raster/tests/common/laid_scene.rs"]
mod laid_scene;

use laid_scene::{camera, scene_of_laid};

const PIXELS: PixelSize = PixelSize { width: 320, height: 240 };

/// Where the arc of the check stands: 60 mm from the middle of the world, so one drawn from the wrong place is seen.
const CENTRE: Point3 = Point3 { x: 60.0, y: 0.0, z: 0.0 };

const OVER: Stroke = Stroke { width: 2.0, dash: Dash::Solid, depth: OverDepth::OnTop };

/// A kept list of one arc of radius 20 about [`CENTRE`], over everything.
fn arc_kept() -> Overlay {
    let sheet = Frame3 { origin: CENTRE, ..Frame3::WORLD };
    let sweep = Sweep::Part(Angle::degrees(170.0));
    let curve = Curve::Round(Arc2 { centre: Point2::ORIGIN, radius: 20.0, start: Angle::ZERO, sweep });
    let curve = RisenCurve { sheet, curve, rise: Rise::Flat };
    let line = Arc::new(SmoothLine::new(vec![SmoothPiece::Along(curve)]));
    let arc = Overlay::Curves { space: Space::World, line, role: OverlayRole::PathCut, stroke: OVER };
    Overlay::standing(&Arc::new(OverlayList::new().with(arc)))
}

/// `overlays` drawn by `card` from above, looking at [`CENTRE`] at `zoom` pixels a millimetre.
fn drawn(card: &mut dyn Renderer, scene: &Scene, overlays: &OverlayList, zoom: f64) -> Picture {
    let camera = Camera { orbit: orbit_of(StandardView::Top), scale: Scale::px_per_mm(zoom), ..camera(CENTRE, PIXELS) };
    let palette = qymcad_scheme::dark();
    let input = FrameInput {
        scene,
        camera: &camera,
        overlays,
        palette: &palette,
        floor: FloorLook { grid: Grid::Hidden, canvas: Canvas::Viewport },
        faces: FaceLook { shading: FaceShading::Smooth, ghost: GhostAlpha::default() },
        edges: EdgeLook::Off,
        pixels: PIXELS,
        letters: &NoLetters,
    };
    let result = card.draw(&input);
    assert!(matches!(result, DrawResult::Drawn(_)), "the frame is not drawn: {result:?}");
    card.read_back(PIXELS).expect("the picture of the frame")
}

#[test]
fn a_list_left_to_the_window_at_another_zoom_is_drawn_where_it_was_when_the_view_comes_back() {
    let adapters = common::adapters();
    let ask = ChoiceAsk::after(&[], &MachineState::default(), Samples::Off);
    let Ok(mut card) = choose_graphics(&adapters, None, &ask).renderer() else {
        println!("PASSED OVER: no graphics card to draw with");
        return;
    };
    let scene = scene_of_laid(&[]);
    let kept = arc_kept();
    let alone = OverlayList::new().with(kept.clone());
    // a mark the window paints before the list leaves the marks over everything of the list to the window
    let points = [CENTRE, Point3 { x: 70.0, ..CENTRE }].into();
    let of_the_window = Overlay::Lines { space: Space::World, points, role: OverlayRole::Selected, stroke: OVER };
    let under_window = OverlayList::new().with(of_the_window).with(kept);
    let bare = drawn(&mut card, &scene, &OverlayList::new(), 2.0);
    let first = drawn(&mut card, &scene, &alone, 2.0);
    assert_ne!(first, bare, "GUARD: the arc is drawn");
    let _nearer = drawn(&mut card, &scene, &under_window, 40.0);
    let back = drawn(&mut card, &scene, &alone, 2.0);
    assert!(back == first, "the arc is drawn elsewhere once the view is back");
}
