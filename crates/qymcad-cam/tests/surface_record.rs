//! THE RECORD OF A CUT OVER A SURFACE: a fresh one of every way is taken with its cutter, one over no part or over one
//! part twice is refused, a value out of its range is refused by every way, and a record kept reads back the same over
//! the whole range of its values.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{of_every_way, set_up};
use proptest::prelude::*;
use qymcad_cam::{
    CamRefusal, CamTool, MOST_PENCIL_PASSES, OperationKind, SlopeSpan, SurfaceFault, SurfaceRecord, SurfaceStep,
    SurfaceWay, WaterlineWay,
};
use qymcad_math::{Angle, Length};
use qymcad_toolpath::{BullNoseSize, CutterShape, InputRefusal, RoundTipSize, TaperedBallSize};

/// Every number of a record put at once, mm.
#[derive(Clone, Copy, Debug)]
struct Numbers {
    /// How near the passes lie.
    step: f64,
    /// The tolerance.
    tolerance: f64,
    /// What is left.
    leave: f64,
}

/// `record` with `numbers`, its passes laid by the step `by`.
fn with(record: &SurfaceRecord, numbers: Numbers, by: fn(Length) -> SurfaceStep) -> SurfaceRecord {
    let step = Length::mm(numbers.step);
    let mut record = record.clone();
    record.tolerance = Length::mm(numbers.tolerance);
    record.leave = Length::mm(numbers.leave);
    match &mut record.way {
        SurfaceWay::Rough(way) => (way.step_down, way.stepover) = (step, step),
        SurfaceWay::Waterline(way) => way.step = by(step),
        SurfaceWay::Parallel(way) => way.step = by(step),
        SurfaceWay::Project(way) => (way.depth, way.step_down) = (step, step),
        SurfaceWay::Pencil(way) => way.stepover = step,
    }
    record
}

/// Either maker of a step.
fn laid_by() -> impl Strategy<Value = fn(Length) -> SurfaceStep> {
    let makers: Vec<fn(Length) -> SurfaceStep> = vec![SurfaceStep::Fixed, SurfaceStep::Ridge];
    prop::sample::select(makers)
}

#[test]
fn a_fresh_cut_of_every_way_is_taken_with_its_cutter() {
    for one in of_every_way(set_up(1).parts[0]) {
        assert_eq!(one.record.values_refused(&one.tool), None, "{one:?}");
        assert_eq!(one.record.shape_refused(), None, "{one:?}");
    }
}

#[test]
fn a_fresh_pencil_of_a_tapered_ball_steps_by_its_ball_and_not_by_its_shank() {
    let mut tool = CamTool::fresh_ball();
    tool.record.shape = CutterShape::TaperedBall(TaperedBallSize {
        ball: Length::mm(1.0),
        diameter: Length::mm(6.0),
        taper: Angle::degrees(5.0),
        flutes: 2,
        flute_length: Length::mm(20.0),
    });
    let record = SurfaceRecord::of(vec![set_up(1).parts[0]], SurfaceWay::pencil(&tool));
    assert_eq!(record.values_refused(&tool), None);
    assert_eq!(record.way.stepover(), Some(Length::mm(0.1)));
}

#[test]
fn rows_laid_by_a_ridge_step_as_far_as_the_flat_and_the_corner_of_their_cutter_leave_it() {
    let mut tool = CamTool::fresh_ball();
    let tip = RoundTipSize { diameter: Length::mm(10.0), flutes: 2, flute_length: Length::mm(20.0) };
    tool.record.shape = CutterShape::BullNose(BullNoseSize { size: tip, corner: Length::mm(1.0) });
    let step_over = |way| SurfaceRecord::of(vec![set_up(1).parts[0]], way).step_over(&tool.record.shape).mm;
    // the flat of 8 mm and the chord of the corner 0.01 mm high
    let asked = 8.0 + 2.0 * (2.0_f64 * 0.01 - 0.01 * 0.01).sqrt();
    assert!((step_over(SurfaceWay::parallel()) - asked).abs() < 1e-9, "{}", step_over(SurfaceWay::parallel()));
    // a ridge down a wall says nothing of what stands beside the cutter
    let SurfaceWay::Waterline(way) = SurfaceWay::waterline(&tool) else { panic!("a waterline") };
    let ridge = SurfaceWay::Waterline(WaterlineWay { step: SurfaceStep::RIDGE, ..way });
    assert_eq!([step_over(ridge), step_over(SurfaceWay::Waterline(way))], [10.0, 10.0]);
}

#[test]
fn a_cut_deeper_than_the_flutes_is_refused_by_every_way_that_says_its_depth() {
    let part = set_up(1).parts[0];
    for one in of_every_way(part) {
        // a drawing is cut with a cone as well, all of it flutes
        let tool = if one.record.way.curves().is_some() { CamTool::fresh_ball() } else { one.tool };
        let deep = Numbers { step: 100.0, tolerance: 0.01, leave: 0.0 };
        let refused = with(&one.record, deep, SurfaceStep::Fixed).values_refused(&tool);
        let flutes = matches!(refused, Some(InputRefusal::DeeperThanFlutes { .. }));
        let says = !matches!(one.record.way, SurfaceWay::Parallel(_) | SurfaceWay::Pencil(_));
        assert_eq!(flutes, says, "{refused:?} of {:?}", one.record.way);
    }
}

#[test]
fn a_cut_over_no_part_or_over_one_part_twice_is_refused() {
    let part = set_up(1).parts[0];
    for one in of_every_way(part) {
        for parts in [vec![], vec![part, part]] {
            let record = SurfaceRecord { parts, ..one.record.clone() };
            assert_eq!(record.shape_refused(), Some(CamRefusal::Surface { fault: SurfaceFault::NoPart }), "{record:?}");
        }
    }
}

#[test]
fn slopes_the_wrong_way_round_and_too_many_passes_beside_a_corner_are_refused() {
    let turned = SlopeSpan { least: SlopeSpan::ALL.most, most: SlopeSpan::ALL.least };
    let past = SlopeSpan { least: Angle::ZERO, most: Angle::degrees(91.0) };
    for one in of_every_way(set_up(1).parts[0]) {
        for slopes in [turned, past] {
            let mut record = one.record.clone();
            match &mut record.way {
                SurfaceWay::Waterline(way) => way.slopes = slopes,
                SurfaceWay::Parallel(way) => way.slopes = slopes,
                SurfaceWay::Pencil(way) => way.passes = MOST_PENCIL_PASSES + 1,
                SurfaceWay::Rough(_) | SurfaceWay::Project(_) => continue,
            }
            assert!(record.values_refused(&one.tool).is_some(), "{record:?}");
        }
    }
}

proptest! {
    #[test]
    fn a_cut_kept_reads_back_the_same(
        step in 1e-3..50.0_f64,
        tolerance in 1e-3..1.0_f64,
        leave in 0.0..5.0_f64,
        by in laid_by(),
    ) {
        for one in of_every_way(set_up(1).parts[0]) {
            let kind = OperationKind::Surface(with(&one.record, Numbers { step, tolerance, leave }, by));
            let text = ron::to_string(&kind).expect("written");
            prop_assert_eq!(&ron::from_str::<OperationKind>(&text).expect("read"), &kind);
        }
    }

    #[test]
    fn a_number_out_of_its_range_is_refused_by_every_way(
        bad in prop_oneof![Just(f64::NAN), Just(f64::INFINITY), -50.0..-1e-6_f64],
        by in laid_by(),
    ) {
        let good = Numbers { step: 0.1, tolerance: 0.01, leave: 0.0 };
        for one in of_every_way(set_up(1).parts[0]) {
            prop_assert_eq!(with(&one.record, good, by).values_refused(&one.tool), None);
            let each = [
                Numbers { step: bad, ..good },
                Numbers { tolerance: bad, ..good },
                Numbers { leave: bad, ..good },
            ];
            for numbers in each {
                let record = with(&one.record, numbers, by);
                prop_assert!(record.values_refused(&one.tool).is_some(), "{:?}", record);
            }
        }
    }
}
