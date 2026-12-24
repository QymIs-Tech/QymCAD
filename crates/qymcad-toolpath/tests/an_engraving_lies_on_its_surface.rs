//! AN ENGRAVING LAID ON A SURFACE IS AS DEEP AS ASKED AND NO DEEPER, over generated parts, cutters and curves: every
//! place of every pass stands under the touch of the cutter by the depth of that pass along its axis; the centre keeps
//! to the curves seen from above; what stands off the part is left out and told; passes go down by the step at most.

use proptest::prelude::*;
use qymcad_curve2::{Arc2, Bulge, Closure, Contour, Curve, Sweep, TaggedEdge};
use qymcad_math::{Angle, Length, Point2, Point3};
use qymcad_toolpath::{
    Between, CutterShape, Dropped, EngravedDepth, Heights, HeightsSpec, Leave, MoveKind, ProjectJob, ProjectRefusal,
    StepDown, Surface,
};

#[expect(dead_code, reason = "each probe takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
#[expect(dead_code, reason = "each probe takes what it needs of the reliefs")]
#[path = "common/relief.rs"]
mod relief;

use kit::{ALONG, rises, tips};
use relief::{Relief, any_relief, ball, clear, tapered, vee};

const TOLERANCE: f64 = 0.01;

fn job<'a>(surface: &'a Surface, cutter: &CutterShape, chains: &'a [Contour<u32>]) -> ProjectJob<'a, u32> {
    ProjectJob {
        chains,
        over: Dropped::new(surface, cutter.swept(), Leave::NONE).expect("a cutter"),
        depth: EngravedDepth::new(Length::mm(0.5)).expect("a depth"),
        step_down: StepDown::new(Length::mm(0.2)).expect("a step"),
        between: Between::Lift,
        tolerance: Length::mm(TOLERANCE),
        heights: relief::heights(),
        feeds: kit::feeds(),
    }
}

fn circle(radius: f64) -> Contour<u32> {
    let curve = Curve::Round(Arc2 { centre: Point2::ORIGIN, radius, start: Angle::ZERO, sweep: Sweep::Whole });
    Contour::new(vec![TaggedEdge { curve, tag: 0 }]).expect("a circle")
}

fn line([from, to]: [Point2; 2]) -> Contour<u32> {
    let ends = [Bulge { at: from, bulge: 0.0 }, Bulge { at: to, bulge: 0.0 }];
    let laid = Contour::of_bulges(&ends, Closure::Open).expect("a line");
    let edges = laid.edges().iter().map(|edge| TaggedEdge { curve: edge.curve.clone(), tag: 0 });
    Contour::new(edges.collect()).expect("a line")
}

fn any_cutter() -> impl Strategy<Value = CutterShape> {
    prop_oneof![
        (0.5..3.0f64).prop_map(ball),
        (20.0..120.0f64).prop_map(vee),
        (0.5..2.0f64, 3.0..10.0f64).prop_map(|(ball, taper)| tapered(ball, Angle::degrees(taper))),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn no_place_is_cut_deeper_than_asked_and_the_last_pass_is_as_deep(
        relief in any_relief(6.0), cutter in any_cutter(), radius in 1.0..8.0f64, depth in 0.1..1.5f64,
        step in 0.1..1.0f64, between in prop_oneof![Just(Between::Lift), Just(Between::StayDown)],
    ) {
        let surface = relief.surface();
        let chains = [circle(radius)];
        let job = ProjectJob {
            depth: EngravedDepth::new(Length::mm(depth)).expect("a depth"),
            step_down: StepDown::new(Length::mm(step)).expect("a step"),
            between,
            ..job(&surface, &cutter, &chains)
        };
        let path = job.toolpath(&|| false).map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?;
        let raised = |tip: &Point3, by: f64| Point3 { z: tip.z + by, ..*tip };
        let places = tips(&path, &ALONG, 0.4);
        for tip in tips(&path, &[MoveKind::Rapid], 0.4) {
            prop_assert!(clear(&job.over, tip, TOLERANCE * 1.2), "a rapid runs into the part at {:?}", tip);
        }
        for tip in tips(&path, &[MoveKind::Plunge, MoveKind::Retract], 0.4) {
            prop_assert!(clear(&job.over, raised(&tip, depth), TOLERANCE * 1.2), "{:?} is too deep", tip);
        }
        for tip in &places {
            prop_assert!(clear(&job.over, raised(tip, depth), TOLERANCE * 1.2), "{:?} is too deep", tip);
            let off = (tip.flat().distance(Point2::ORIGIN) - radius).abs();
            prop_assert!(off <= TOLERANCE, "{:?} is {} off the curve", tip, off);
        }
        // the last pass: as many places as the whole path over its passes, none of them left higher than the depth
        let passes = (depth / step - 1e-9).ceil();
        let long = |tips: &[Point3]| tips.windows(2).map(|two| two[0].flat().distance(two[1].flat())).sum::<f64>();
        let round = std::f64::consts::TAU * radius;
        prop_assert!((long(&places) / round - passes).abs() < 0.05, "{} rounds of {}", long(&places) / round, passes);
        let last = places.iter().rev().take_while(|tip| {
            job.over.rest(tip.flat()).is_some_and(|rest| (rest.z - tip.z - depth).abs() < 0.05 * depth.max(0.4))
        });
        let last: Vec<Point3> = last.copied().collect();
        prop_assert!(long(&last) > 0.9 * round, "{} of {} at the depth", long(&last), round);
    }
}

#[test]
fn a_line_past_the_part_is_cut_over_it_alone_and_the_rest_is_told() {
    let surface = Relief::Lean { x: 0.2, y: 0.0 }.surface();
    let chains = [line([Point2 { x: -15.0, y: 1.0 }, Point2 { x: 14.0, y: 1.0 }])];
    let job = job(&surface, &ball(1.0), &chains);
    let path = job.toolpath(&|| false).expect("a path");
    let past = Relief::HALF + 0.5;
    assert!(tips(&path, &ALONG, 0.4).iter().all(|tip| tip.x.abs() <= past + 1e-6));
    let off = job.left_out().expect("a length").mm;
    assert!((off - (29.0 - 2.0 * past)).abs() <= 2.0 * TOLERANCE, "{off} mm left out");
    let beside = [line([Point2 { x: 20.0, y: 0.0 }, Point2 { x: 30.0, y: 0.0 }])];
    let none = ProjectJob { chains: &beside, ..job }.toolpath(&|| false);
    assert_eq!(none, Err(ProjectRefusal::OffPart));
    assert_eq!(ProjectJob { chains: &[], ..job }.toolpath(&|| false), Err(ProjectRefusal::NoChains));
    // the part stands 2 mm over the zero at its edge, the cutter feeds from 1
    let low = HeightsSpec { clearance: 60.0, retract: 1.0, top: 0.5, bottom: -100.0 };
    let low = ProjectJob { heights: Heights::new(low).expect("in order"), ..job }.toolpath(&|| false);
    assert!(matches!(low, Err(ProjectRefusal::PartOverRetract { .. })), "{low:?}");
}

#[test]
fn a_closed_curve_partly_off_the_part_is_one_groove_through_its_start() {
    let surface = Relief::Lean { x: 0.0, y: 0.0 }.surface();
    // its start stands at +X, on the part; its top and its bottom are off it
    let far =
        Curve::Round(Arc2 { centre: Point2 { x: 0.0, y: 6.0 }, radius: 6.0, start: Angle::ZERO, sweep: Sweep::Whole });
    let chains = [Contour::new(vec![TaggedEdge { curve: far, tag: 0 }]).expect("a circle")];
    let job =
        ProjectJob { step_down: StepDown::new(Length::mm(0.5)).expect("a step"), ..job(&surface, &ball(1.0), &chains) };
    assert_eq!(rises(&job.toolpath(&|| false).expect("a path")), 1, "one groove");
}

#[test]
fn staying_down_an_open_line_is_cut_there_and_back_with_no_lift() {
    let surface = Relief::Waves { high: 1.0, long: 10.0 }.surface();
    let chains = [line([Point2 { x: -8.0, y: 0.0 }, Point2 { x: 8.0, y: 0.0 }])];
    let lifted = job(&surface, &ball(1.0), &chains);
    assert_eq!(rises(&lifted.toolpath(&|| false).expect("a path")), 3, "a lift a pass");
    let stays = ProjectJob { between: Between::StayDown, ..lifted };
    assert_eq!(rises(&stays.toolpath(&|| false).expect("a path")), 1, "one at the end");
}

#[test]
fn a_depth_that_is_none_is_refused() {
    for depth in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(EngravedDepth::new(Length::mm(depth)).is_err(), "{depth}");
    }
}

#[test]
fn an_engraving_wanted_no_more_is_not_laid() {
    let surface = Relief::Lean { x: 0.0, y: 0.0 }.surface();
    let chains = [circle(3.0)];
    assert_eq!(job(&surface, &ball(1.0), &chains).toolpath(&|| true), Err(ProjectRefusal::Stopped));
}

#[test]
fn an_engraving_is_the_same_on_any_number_of_threads() {
    let chains = [circle(6.0), line([Point2 { x: -8.0, y: 1.0 }, Point2 { x: 8.0, y: 3.0 }])];
    kit::same_on_threads(&Relief::Waves { high: 2.0, long: 8.0 }.triangles(), kit::Tries::Alike, |surface, stopped| {
        job(surface, &ball(2.0), &chains).toolpath(stopped)
    });
}
