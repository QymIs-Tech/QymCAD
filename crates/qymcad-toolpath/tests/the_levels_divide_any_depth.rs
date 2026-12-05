//! The levels of the passes over the whole range of depths and steps: as many as the steps that reach the bottom,
//! each a full step below the one before, the last exactly at the bottom, none below it.

use proptest::prelude::{ProptestConfig, prop_assert, prop_assert_eq, proptest};
use qymcad_math::{Length, tol};
use qymcad_toolpath::{Heights, HeightsSpec, StepDown};

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn the_levels_step_down_to_the_bottom_and_stop_there(
        top in -50.0_f64..50.0,
        depth in 0.01_f64..60.0,
        step in 0.05_f64..20.0,
    ) {
        let bottom = top - depth;
        let heights = Heights::new(HeightsSpec { clearance: top + 20.0, retract: top + 5.0, top, bottom })
            .expect("heights in order");
        let levels = heights.levels(StepDown::new(Length::mm(step)).expect("a step")).expect("few passes");
        let fewer = f64::from(u32::try_from(levels.len()).expect("few")) - 1.0;
        prop_assert!(fewer * step < depth, "one pass fewer leaves the bottom unreached: the count is the least");
        prop_assert_eq!(levels.last().copied(), Some(bottom));
        let mut above = top;
        for &z in &levels {
            prop_assert!(z < above, "every level stands below the one before");
            prop_assert!(above - z <= step + tol::SAME_POINT.mm, "no pass cuts more than a step");
            prop_assert!(z >= bottom, "no level below the bottom");
            above = z;
        }
    }
}
