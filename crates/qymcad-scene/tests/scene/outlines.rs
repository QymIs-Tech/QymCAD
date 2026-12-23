//! THE OUTLINE OF A CLOSED CONTOUR IS FOUND BY THE WELD ITS SKETCH CLOSED IT BY: a square of 10 drawn as four lines, the
//! last coming back to (0.0002, 0) beside the corner at the origin. The sketch closes the contour by the weld of its
//! regions (`tol::SKETCH_WELD`); the scene finds its outline among the regions of the same curves, welded alike, and
//! draws its fill. Welded by the finer weld of a planar arrangement, the four lines made no region and the contour the
//! sketch called closed had no outline in the view.

use std::sync::Arc;

use qymcad_doc::{AnyId, ContourClosure, ContourRec, Id, ItemRef, SketchRec};
use qymcad_math::work::{WorkDone, WorkKind, counted};
use qymcad_math::{Angle, Length, Placement, Point2, tol};
use qymcad_ops::{LineBy, Shape, Spot};
use qymcad_pick::space::{FacesSeen, SpaceScene, pick_space};
use qymcad_pick::{Hit, PickScope, PointerAt, ReachTable, WantKind, Wants};
use qymcad_scene::{BoundsOf, DocCurves, Scene, SceneCache, SceneSketch, SketchCurves, scene_bounds};
use qymcad_select::Modifiers;
use qymcad_settings::PickPrecision;
use qymcad_view::{Camera, Projection, Scale, SceneExtent, ScreenPoint, ScreenRect, StandardView, orbit_of};

use crate::kit::{Bench, Circle, ViewAsk};

#[test]
fn a_contour_closed_across_a_gap_of_two_tenths_of_a_micron_has_its_outline_in_the_view() {
    let mut bench = Bench::new("scene-outline-gap");
    let sketch = bench.sketch();
    let corners = [
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: 10.0, y: 0.0 },
        Point2 { x: 10.0, y: 10.0 },
        Point2 { x: 0.0, y: 10.0 },
        Point2 { x: 0.0002, y: 0.0 },
    ];
    for side in corners.windows(2) {
        let _line = bench.draw(sketch, Shape::Line(LineBy { from: Spot::At(side[0]), to: Spot::At(side[1]) }));
    }
    bench.settle();
    let held = bench.sketch_held(sketch);
    let closed: Vec<&ContourRec> = held.contours.iter().filter(|c| c.closure == ContourClosure::Closed).collect();
    assert_eq!(closed.len(), 1, "GUARD: the sketch closes the square across the gap");
    let read = bench.session.read();
    let outlines = DocCurves::new(read.derived()).outlines(&held, &closed);
    assert!(outlines.iter().all(Option::is_some), "the closed contour has no outline in the view: {outlines:?}");
}

/// A REGION IS CUT INTO TRIANGLES ONCE: an L with a square inside it, its region asked again, is cut the
/// first time alone, and covers the L less the square; asked at a finer sag it is
/// cut again.
#[test]
fn a_region_of_a_contour_is_cut_once_for_a_sag() {
    let mut bench = Bench::new("scene-region-once");
    let sketch = bench.sketch();
    let bend = [
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: 20.0, y: 0.0 },
        Point2 { x: 20.0, y: 10.0 },
        Point2 { x: 10.0, y: 10.0 },
        Point2 { x: 10.0, y: 20.0 },
        Point2 { x: 0.0, y: 20.0 },
    ];
    let hole =
        [Point2 { x: 3.0, y: 3.0 }, Point2 { x: 5.0, y: 3.0 }, Point2 { x: 5.0, y: 6.0 }, Point2 { x: 3.0, y: 6.0 }];
    for ring in [bend.as_slice(), hole.as_slice()] {
        for (k, from) in ring.iter().enumerate() {
            let to = ring[(k + 1) % ring.len()];
            let _line = bench.draw(sketch, Shape::Line(LineBy { from: Spot::At(*from), to: Spot::At(to) }));
        }
    }
    bench.settle();
    let scene = bench.scene(&ViewAsk::default(), &mut SceneCache::default());
    let shown = scene.sketch(sketch).expect("the sketch is shown");
    let ring = shown.contours.iter().find(|c| c.parent.is_none()).expect("the L").id;
    let asked = |of: &SceneSketch, sag: Length| counted(|| of.region(ring, sag));
    let first = asked(shown, tol::SAG_MAX);
    let turn = |c: [Point2; 3]| (c[1] - c[0]).cross(c[2] - c[0]) / 2.0;
    let covered: f64 = first.answer.iter().map(|piece| turn(piece.corners)).sum();
    assert!((covered - 294.0).abs() < 1e-9, "the region covers {covered}, not the 294 of the L less its hole");
    let cut = |work: WorkDone| work.of(WorkKind::CornerTried);
    assert!(cut(first.work) > 0, "GUARD: the first asking cuts");
    let again = asked(shown, tol::SAG_MAX);
    assert_eq!(cut(again.work), 0, "asked again it is cut again");
    assert_eq!(again.answer, first.answer);
    assert!(cut(asked(shown, Length::mm(tol::SAG_MAX.mm / 2.0)).work) > 0, "another sag is cut for itself");
}

/// A sketch of `n` by `n` circles of radius 2 standing 10 apart, the scene it is shown in, and the sketch.
fn circles(n: u32) -> Circles {
    let mut bench = Bench::new(&format!("scene-circles-{n}"));
    let sketch = bench.sketch();
    for k in 0..n * n {
        let centre = Point2 { x: 10.0 * f64::from(k % n), y: 10.0 * f64::from(k / n) };
        bench.circle(sketch, Circle { centre, radius: 2.0 });
    }
    bench.settle();
    let scene = bench.scene(&ViewAsk::default(), &mut SceneCache::default());
    Circles { scene, sketch }
}

struct Circles {
    scene: Arc<Scene>,
    sketch: Id<SketchRec>,
}

/// THE BOX OF A SKETCH LAYS ONLY THE CURVES AT ITS RIM: 12 by 12 circles are boxed as they reach, and lay no more of
/// themselves than the rim holds, 4 (n - 1). Reported behaviour: a drawing of 3 236 curves was laid whole twice a frame
/// for the few at its rim.
#[test]
fn the_box_of_a_sketch_lays_only_the_curves_at_its_rim() {
    for n in [3_u32, 12] {
        let drawn = circles(n);
        let which = [ItemRef::Record(AnyId::Sketch(drawn.sketch))];
        let boxed = counted(|| scene_bounds(&drawn.scene, BoundsOf::Selected(&which)));
        let span = boxed.answer.expect("the sketch has a box");
        let far = 10.0 * f64::from(n - 1) + 2.0;
        let corners = [(span.min.x, -2.0), (span.min.y, -2.0), (span.max.x, far), (span.max.y, far)];
        // the polyline of a circle stands within its sag of the circle
        assert!(corners.iter().all(|(got, want)| (got - want).abs() <= tol::SAG_MAX.mm), "{n}: {span:?}");
        let laid = boxed.work.of(WorkKind::CurveBounded);
        assert!(laid <= u64::from(4 * (n - 1)), "{n} by {n} circles laid {laid} of them");
    }
}

/// A CONTOUR FAR FROM THE POINTER IS NOT LAID TO BE PICKED: over 3 by 3 circles and over 12 by 12, by both ways of
/// looking, the pointer in a circle, by its edge outside it and between circles takes that circle, that circle and
/// none; the points projected are as many over the many as over the few.
#[test]
fn a_contour_far_from_the_pointer_costs_its_pick_nothing() {
    /// Where the pointer stands off the centre of a circle, mm along X, and whether it takes the circle.
    struct Row {
        off: f64,
        takes: Taken,
    }
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Taken {
        TheCircle,
        Nothing,
    }
    let rows = [
        Row { off: 0.0, takes: Taken::TheCircle },
        Row { off: 2.2, takes: Taken::TheCircle },
        Row { off: 5.0, takes: Taken::Nothing },
    ];
    let wants = Wants { kinds: vec![WantKind::Contour], scope: PickScope::AnyVisible };
    let reach = ReachTable { precision: PickPrecision::Normal };
    let few = circles(3);
    let many = circles(12);
    for projection in [Projection::Ortho, Projection::Perspective { fov: Angle::degrees(45.0) }] {
        for row in &rows {
            let mut projected = Vec::new();
            for drawn in [&few, &many] {
                let shown = drawn.scene.sketch(drawn.sketch).expect("the sketch is shown");
                let centre = Point2 { x: 10.0, y: 10.0 };
                let scale = Scale::px_per_mm(5.0);
                let camera = Camera {
                    frame: Placement::IDENTITY,
                    orbit: orbit_of(StandardView::Home),
                    target: shown.lift(centre),
                    scale,
                    framed_at: scale,
                    projection,
                    viewport: ScreenRect {
                        min: ScreenPoint { x: 0.0, y: 0.0 },
                        max: ScreenPoint { x: 800.0, y: 600.0 },
                    },
                    scene: SceneExtent::Unmeasured,
                };
                let space = SpaceScene {
                    scene: &drawn.scene,
                    camera: &camera,
                    layouts: &[],
                    sketch: None,
                    faces: FacesSeen::Front,
                };
                let at = camera.project(shown.lift(Point2 { x: centre.x + row.off, y: centre.y })).screen;
                let pointer = PointerAt { screen: at, modifiers: Modifiers::NONE };
                let got = counted(|| pick_space(&space, pointer, &wants, &reach));
                let inner = shown.contours.iter().find(|c| c.outline.contains(centre)).expect("the circle").id;
                let taken = match got.answer {
                    Some(Hit::Contour { contour, .. }) if contour == inner => Taken::TheCircle,
                    None => Taken::Nothing,
                    Some(other) => panic!("{projection:?}, {} off: {other:?}", row.off),
                };
                assert_eq!(taken, row.takes, "{projection:?}, {} off", row.off);
                projected.push(got.work.of(WorkKind::PointProjected));
            }
            assert_eq!(projected[0], projected[1], "{projection:?}, {} off: more contours, more laid", row.off);
        }
    }
}
