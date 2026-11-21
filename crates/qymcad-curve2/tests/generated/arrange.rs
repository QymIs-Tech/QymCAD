//! The regions of generated scenes of crossing lines, arcs, circles and polygons, at scales from 0.05 mm to 5 m: every region is a closed loop
//! running counter-clockwise round a finite area no larger than the scene's box, the regions of a piece tile its
//! outline, nothing is refused, and the answer is the same asked twice and with the curves given in reverse order;
//! with a wide circle round the scene, beside it or holding it near its rim, every whole circle still bounds a region
//! and every hole is smaller than its region.

use core::f64::consts::{PI, TAU};

use proptest::prelude::{Just, Strategy, prop_assert, prop_assert_eq, prop_oneof, proptest};
use qymcad_curve2::arrange::{Pieces, Regions, TaggedCurve, regions, walked};
use qymcad_curve2::{Arc2, Closure, Contour, Curve, Segment2, Sweep};
use qymcad_math::{Angle, Box2, Point2, Vec2, tol};

use crate::strategies::config;

/// A point of a scene: within 50 mm of the origin, so the curves cross often.
fn spot() -> impl Strategy<Value = Point2> {
    (-50.0..50.0_f64, -50.0..50.0_f64).prop_map(|c| Point2 { x: c.0, y: c.1 })
}

/// The curves of one shape of a scene: a line, an arc or circle, or the sides of a triangle or a square.
fn piece() -> impl Strategy<Value = Vec<Curve>> {
    let line = (spot(), spot()).prop_map(|l| vec![Curve::Line(Segment2 { from: l.0, to: l.1 })]);
    let round =
        (spot(), 1.0..40.0_f64, -PI..PI, prop_oneof![Just(None), (0.2..TAU - 0.2).prop_map(Some)]).prop_map(|a| {
            let sweep = a.3.map_or(Sweep::Whole, |s| Sweep::Part(Angle::radians(s)));
            vec![Curve::Round(Arc2 { centre: a.0, radius: a.1, start: Angle::radians(a.2), sweep })]
        });
    let polygon = (spot(), 2.0..40.0_f64, -PI..PI, 3_u32..=4).prop_map(|p| {
        let corners: Vec<Point2> = (0..p.3)
            .map(|k| {
                let turn = p.2 + TAU * f64::from(k) / f64::from(p.3);
                p.0 + Vec2::at_heading(Angle::radians(turn)) * p.1
            })
            .collect();
        (0..corners.len())
            .map(|k| Curve::Line(Segment2 { from: corners[k], to: corners[(k + 1) % corners.len()] }))
            .collect()
    });
    prop_oneof![2 => line, 2 => round, 2 => polygon]
}

/// A scene of one to six shapes, each curve tagged by its place.
fn scene() -> impl Strategy<Value = Vec<TaggedCurve<u32>>> {
    proptest::collection::vec(piece(), 1..=6).prop_map(|pieces| {
        pieces.into_iter().flatten().zip(0_u32..).map(|c| TaggedCurve { curve: c.0, tag: c.1 }).collect()
    })
}

/// A scene at a scale from tiny to metres: the scene's 50 mm made 0.05 mm, 1 mm, 50 mm or 5 m, as the released probe
/// drew its sketches. A scene a curve of which does not scale is rejected, so proptest counts it, not dropped from the
/// scene in silence.
fn scene_at_any_scale() -> impl Strategy<Value = Vec<TaggedCurve<u32>>> {
    let factors = prop_oneof![Just(0.001), Just(0.02), Just(1.0), Just(100.0)];
    (scene(), factors).prop_filter_map("every curve of the scene scales", |(drawn, factor)| {
        drawn
            .into_iter()
            .map(|c| c.curve.scaled(Point2::ORIGIN, factor).map(|curve| TaggedCurve { curve, tag: c.tag }))
            .collect()
    })
}

/// Where a wide circle stands to a scene.
#[derive(Clone, Copy, Debug)]
enum Stand {
    /// Round it, about the origin.
    Round,
    /// Beside it: its lowest point this far over the top of the scene's 50 mm.
    Beside(f64),
    /// Holding it near its rim: its lowest point this far under the bottom of the scene's 50 mm.
    Holding(f64),
}

/// A wide circle of a scene.
#[derive(Clone, Copy, Debug)]
struct Wide {
    radius: f64,
    stand: Stand,
}

/// A scene with a circle round it (about the origin, 0.1 m to 300 m across), beside it (up to 10 m across: the largest
/// radius a dimension takes) or holding it near its rim (up to 100 m across, as two clicks draw it), the gap a share of
/// the circle's touch distance (a thousandth of its radius) or plain millimetres: curves of one drawing at sizes up to
/// a hundred thousand times apart.
fn scene_with_a_wide_circle() -> impl Strategy<Value = Vec<TaggedCurve<u32>>> {
    let round = (100.0..3.0e5_f64).prop_map(|radius| Wide { radius, stand: Stand::Round });
    let near = |radius: f64| {
        let touch = 1e-3 * radius;
        prop_oneof![(-3.0..3.0_f64).prop_map(move |share| share * touch), -10.0..60.0_f64]
    };
    let beside = (100.0..1.0e4_f64)
        .prop_flat_map(move |radius| near(radius).prop_map(move |gap| Wide { radius, stand: Stand::Beside(gap) }));
    let holding = (100.0..1.0e5_f64)
        .prop_flat_map(move |radius| near(radius).prop_map(move |gap| Wide { radius, stand: Stand::Holding(gap) }));
    (scene(), prop_oneof![round, beside, holding]).prop_map(|drawn| {
        let mut curves = drawn.0;
        let Wide { radius, stand } = drawn.1;
        let centre = match stand {
            Stand::Round => Point2::ORIGIN,
            Stand::Beside(gap) => Point2 { x: 0.0, y: 50.0 + gap + radius },
            Stand::Holding(gap) => Point2 { x: 0.0, y: radius - 50.0 - gap },
        };
        let wide = Arc2 { centre, radius, start: Angle::ZERO, sweep: Sweep::Whole };
        let tag = u32::try_from(curves.len()).unwrap_or(u32::MAX);
        curves.push(TaggedCurve { curve: Curve::Round(wide), tag });
        curves
    })
}

/// The area of the box of the scene's curves.
fn box_area(curves: &[TaggedCurve<u32>]) -> f64 {
    let b = Box2::of_points(curves.iter().flat_map(|c| c.curve.polyline(tol::SAG_MIN)));
    let size = b.size();
    size.x * size.y
}

/// What the faces thinner than the weld may leave of the outlines uncovered: a face is no region where its area is under
/// the weld times its length, while the outline round it holds it - 1.1e-5 mm^2 at a corner of a triangle 0.044 mm wide
/// poking out of a circle of 0.038. Each such face is read off a walk that made no region, along the chords of its
/// steps; a chord runs shorter than its arc, and twice the weld over the chords stands for once over the curves.
fn slivers(curves: &[TaggedCurve<u32>]) -> f64 {
    let weld = tol::SKETCH_WELD.mm;
    walked(curves, tol::SKETCH_WELD, Pieces::Joined)
        .walks
        .iter()
        .filter(|walk| walk.region.is_none())
        .filter_map(|walk| {
            let ends: Option<Vec<_>> = walk.steps.iter().map(|step| step.ends).collect();
            let ends = ends?;
            let length: f64 = ends.iter().map(|e| e.start.distance(e.end)).sum();
            let area = ends.iter().map(|e| e.start.x * e.end.y - e.end.x * e.start.y).sum::<f64>() / 2.0;
            (area.abs() <= 2.0 * weld * length).then_some(2.0 * weld * length)
        })
        .sum()
}

/// The outer areas of the regions, sorted.
fn outer_areas(found: &Regions<u32>) -> Vec<f64> {
    let mut all: Vec<f64> = found.list.iter().map(|r| r.outer.signed_area()).collect();
    all.sort_by(f64::total_cmp);
    all
}

proptest! {
    #![proptest_config(config(128))]

    #[test]
    fn every_region_of_a_scene_is_a_closed_finite_loop_and_the_regions_tile_their_outlines(curves in scene_at_any_scale()) {
        let found = regions(&curves, tol::SKETCH_WELD);
        prop_assert!(found.refused.is_empty(), "no walk refused: {:?}", found.refused);
        let most = box_area(&curves);
        let slack = 1e-6 * most.max(1.0);
        for region in &found.list {
            prop_assert_eq!(region.outer.closure(), Closure::Closed);
            let area = region.outer.signed_area();
            prop_assert!(area.is_finite() && area > 0.0, "counter-clockwise round some area: {area}");
            prop_assert!(area <= most + slack, "within the scene's box: {area} > {most}");
            for hole in &region.holes {
                prop_assert_eq!(hole.closure(), Closure::Closed);
                prop_assert!(hole.signed_area() > 0.0 && hole.signed_area() < area + slack, "a hole inside");
            }
        }
        let tiles: f64 = found.list.iter().map(|r| r.outer.signed_area()).sum();
        let outlines: f64 = found.outlines.iter().map(Contour::signed_area).sum();
        let off = (tiles - outlines).abs();
        let slivers = slivers(&curves);
        prop_assert!(off <= slack.max(1e-6 * outlines) + slivers, "regions {tiles} tile outlines {outlines}");
    }

    #[test]
    fn the_regions_of_a_scene_are_the_same_asked_twice_and_in_reverse_order(curves in scene()) {
        let once = regions(&curves, tol::SKETCH_WELD);
        prop_assert_eq!(&regions(&curves, tol::SKETCH_WELD), &once, "deterministic");
        let reversed: Vec<TaggedCurve<u32>> = curves.iter().rev().cloned().collect();
        let back = regions(&reversed, tol::SKETCH_WELD);
        let (a, b) = (outer_areas(&once), outer_areas(&back));
        prop_assert_eq!(a.len(), b.len(), "as many regions either order");
        let slack = 1e-6 * box_area(&curves).max(1.0);
        for (x, y) in a.iter().zip(&b) {
            prop_assert!((x - y).abs() <= slack, "{a:?} against {b:?}");
        }
    }

    #[test]
    fn every_whole_circle_bounds_a_region_whatever_the_sizes(curves in scene_with_a_wide_circle()) {
        let found = regions(&curves, tol::SKETCH_WELD);
        prop_assert!(found.left.is_empty(), "nothing is left out: {:?}", found.left);
        let bounding: Vec<u32> = found.list.iter().flat_map(|r| r.outer.edges().iter().map(|e| e.tag)).collect();
        for circle in curves.iter().filter(|c| matches!(c.curve, Curve::Round(Arc2 { sweep: Sweep::Whole, .. }))) {
            prop_assert!(bounding.contains(&circle.tag), "the circle {:?} bounds a region", circle.curve);
        }
    }

    #[test]
    fn every_hole_is_smaller_than_its_region_whatever_the_sizes(curves in scene_with_a_wide_circle()) {
        let found = regions(&curves, tol::SKETCH_WELD);
        for region in &found.list {
            let area = region.outer.signed_area();
            for hole in &region.holes {
                prop_assert!(hole.signed_area() < area, "a hole of {} in a region of {area}", hole.signed_area());
            }
        }
    }
}
