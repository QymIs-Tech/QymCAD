//! A LINE WITH EXACT CURVES IN IT IS ROUND ON THE SCREEN AT ANY ZOOM AND LAID NO OFTENER THAN IT MUST BE: every piece
//! drawn of an arc, level or rising, stands within a pixel of the arc from the whole of it in the view to 200 times
//! nearer; a view that stands or turns lays no curve again; a curve off the screen is not laid, and one left out has
//! no place on the screen.

use std::sync::Arc;

use proptest::prelude::*;
use qymcad_curve2::{Arc2, Curve, Sweep};
use qymcad_math::work::{WorkKind, counted};
use qymcad_math::{Angle, Frame3, Point2, Point3, tol};
use qymcad_raster::{
    Dash, LaidMark, LayAsk, MarkLine, MarksAsked, OverDepth, Overlay, OverlayList, OverlayRole, PixelSize, Rise,
    RisenCurve, SmoothLine, SmoothPiece, Space, Stroke, lay_overlays,
};
use qymcad_scene::Scene;
use qymcad_view::{Camera, Projection, Scale, ScreenPoint, StandardView, orbit_of};

#[path = "common/laid_scene.rs"]
mod laid_scene;

use laid_scene::{camera, scene_of_laid};

const PIXELS: PixelSize = PixelSize { width: 640, height: 480 };

/// An arc about a centre of the plane XY from the height of the centre up by `rise`.
fn risen(centre: Point3, round: Arc2, rise: f64) -> SmoothPiece {
    let sheet = Frame3 { origin: centre, ..Frame3::WORLD };
    let curve = Curve::Round(round);
    let up = Point3 { z: rise, ..Point3::ORIGIN }.to_vec();
    let rise = Rise::Between { from: sheet.lift(curve.at(0.0)), to: sheet.lift(curve.at(1.0)) + up };
    SmoothPiece::Along(RisenCurve { sheet, curve, rise })
}

/// The solid line of `pieces`, as a list to draw.
fn list_of(pieces: Vec<SmoothPiece>) -> OverlayList {
    let stroke = Stroke { width: 1.5, dash: Dash::Solid, depth: OverDepth::OnTop };
    let line = Arc::new(SmoothLine::new(pieces));
    OverlayList::new().with(Overlay::Curves { space: Space::World, line, role: OverlayRole::PathCut, stroke })
}

/// The pieces of lines `overlays` are laid as for `camera`.
fn lines(overlays: &OverlayList, scene: &Scene, camera: &Camera) -> Vec<MarkLine> {
    let palette = qymcad_scheme::dark();
    let ask = LayAsk { overlays, scene, camera, palette: &palette, px_per_point: 1.0, marks: MarksAsked::All };
    let laid = lay_overlays(&ask);
    let line = |mark| match mark {
        LaidMark::Line(line) => Some(line),
        LaidMark::Fill(_) | LaidMark::Disc(_) | LaidMark::Text(_) => None,
    };
    laid.marks.into_iter().filter_map(line).collect()
}

/// The view from above at `zoom` pixels a millimetre, looking at `target`.
fn from_above(target: Point3, zoom: f64) -> Camera {
    Camera { orbit: orbit_of(StandardView::Top), scale: Scale::px_per_mm(zoom), ..camera(target, PIXELS) }
}

#[test]
fn an_arc_level_or_rising_strays_under_a_pixel_from_the_whole_view_to_200_times_nearer() {
    let scene = scene_of_laid(&[]);
    let centre = Point3 { x: 12.0, y: -7.0, z: 3.0 };
    let mut faults = Vec::new();
    for radius in [0.3, 5.0, 60.0] {
        for sweep in [Sweep::Whole, Sweep::Part(Angle::degrees(90.0)), Sweep::Part(Angle::degrees(-200.0))] {
            for rise in [0.0, -4.0] {
                let round = Arc2 { centre: Point2::ORIGIN, radius, start: Angle::degrees(20.0), sweep };
                let overlays = list_of(vec![risen(centre, round, rise)]);
                for zoom in [1.0, 200.0] {
                    let on_arc = Frame3 { origin: centre, ..Frame3::WORLD }.lift(Curve::Round(round).at(0.0));
                    let camera = from_above(on_arc, zoom);
                    let middle = camera.project(centre).screen;
                    let drawn = lines(&overlays, &scene, &camera);
                    let halfway = |line: &MarkLine| ScreenPoint {
                        x: f64::midpoint(line.from.at.x, line.to.at.x),
                        y: f64::midpoint(line.from.at.y, line.to.at.y),
                    };
                    let stray = drawn
                        .iter()
                        .flat_map(|line| [line.from.at, halfway(line), line.to.at])
                        .map(|at| (at.distance(middle) - radius * zoom).abs())
                        .fold(0.0, f64::max);
                    if drawn.is_empty() || stray >= 1.0 {
                        faults.push(format!(
                            "radius {radius}, {sweep:?}, rise {rise} at {zoom} px/mm: {} pieces, {stray:.2} px off",
                            drawn.len()
                        ));
                    }
                }
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_rising_arc_climbs_evenly_and_ends_where_it_is_told() {
    let round = Arc2 {
        centre: Point2::ORIGIN,
        radius: 5.0,
        start: Angle::degrees(30.0),
        sweep: Sweep::Part(Angle::degrees(240.0)),
    };
    let SmoothPiece::Along(curve) = risen(Point3::ORIGIN, round, -6.0) else { panic!("GUARD: an arc") };
    let Rise::Between { from, to } = curve.rise else { panic!("GUARD: a rising arc") };
    let points = SmoothLine::new(vec![SmoothPiece::Along(curve)]).points(tol::SAG_MAX);
    assert_eq!(points.first(), Some(&from), "its start");
    assert_eq!(points.last(), Some(&to), "its end");
    // the two ends are checked above: the share of a place on the very start is told by the rounding of its angle
    for at in &points[1..points.len() - 1] {
        let height = from.z + (to.z - from.z) * round.share_of(at.flat());
        assert!((at.z - height).abs() <= tol::WELD.mm, "a point at the height {}, not {height}", at.z);
    }
}

#[test]
fn a_view_that_stands_or_turns_lays_no_curve_again_and_one_off_the_screen_is_not_laid() {
    let scene = scene_of_laid(&[]);
    let round =
        Arc2 { centre: Point2::ORIGIN, radius: 5.0, start: Angle::ZERO, sweep: Sweep::Part(Angle::degrees(90.0)) };
    let far = Point3 { x: 5000.0, ..Point3::ORIGIN };
    let straight = SmoothPiece::Through([Point3::ORIGIN, far].into());
    let overlays = list_of(vec![risen(Point3::ORIGIN, round, 0.0), straight, risen(far, round, 0.0)]);
    let near = from_above(Point3::ORIGIN, 10.0);
    let curves = |camera: &Camera| counted(|| lines(&overlays, &scene, camera)).work.of(WorkKind::CurveDrawn);
    assert_eq!(curves(&near), 1, "the first look lays the arc on the screen alone");
    assert_eq!(curves(&near), 0, "a view that stands");
    assert_eq!(curves(&Camera { orbit: orbit_of(StandardView::Home), ..near }), 0, "a view turned");
    assert_eq!(curves(&from_above(Point3::ORIGIN, 80.0)), 1, "a view 8 times nearer lays the arc finer");
    assert_eq!(curves(&from_above(far, 80.0)), 1, "the far arc looked at");
}

proptest! {
    #[test]
    fn a_curve_left_out_has_no_place_on_the_screen(
        x in -300.0..300.0_f64,
        y in -300.0..300.0_f64,
        z in -300.0..300.0_f64,
        radius in 0.1..80.0_f64,
        rise in -40.0..40.0_f64,
        doubled in -2..8_i32,
        projection in proptest::sample::select(
            vec![Projection::Ortho, Projection::Perspective { fov: Angle::degrees(35.0) }]
        ),
    ) {
        let scene = scene_of_laid(&[]);
        let round = Arc2 { centre: Point2::ORIGIN, radius, start: Angle::ZERO, sweep: Sweep::Whole };
        let piece = risen(Point3 { x, y, z }, round, rise);
        let points = SmoothLine::new(vec![piece.clone()]).points(tol::SAG_MAX);
        let camera =
            Camera { projection, scale: Scale::px_per_mm(2.0_f64.powi(doubled)), ..camera(Point3::ORIGIN, PIXELS) };
        if lines(&list_of(vec![piece]), &scene, &camera).is_empty() {
            for at in points {
                let placed = camera.project(at);
                let before_the_eye = 1.0 + placed.depth.mm * camera.inv_d_eye() > 0.0;
                prop_assert!(!before_the_eye || !camera.viewport.contains(placed.screen), "{at:?} is on the screen");
            }
        }
    }
}
