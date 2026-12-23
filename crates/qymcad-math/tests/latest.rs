//! The last values kept: against a plain list written out at every step.

use proptest::prelude::*;
use qymcad_math::Latest;

/// A step on the memory: a value kept, one taken out, or everything let go.
#[derive(Clone, Copy, Debug)]
enum Step {
    Keep(u8),
    Take(u8),
    Clear,
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![8 => (0..6_u8).prop_map(Step::Keep), 4 => (0..6_u8).prop_map(Step::Take), 1 => Just(Step::Clear)]
}

proptest! {
    /// After every step the memory holds the last three values kept and not taken since, the latest first.
    #[test]
    fn the_latest_hold_the_last_values_kept_the_latest_first(steps in prop::collection::vec(step(), 0..60)) {
        let mut latest: Latest<u8, 3> = Latest::default();
        let mut plain: Vec<u8> = Vec::new();
        for step in steps {
            match step {
                Step::Keep(value) => {
                    latest.keep(value);
                    plain.insert(0, value);
                    plain.truncate(3);
                }
                Step::Take(value) => {
                    let at = plain.iter().position(|held| *held == value);
                    prop_assert_eq!(latest.take(|held| *held == value), at.map(|at| plain.remove(at)));
                }
                Step::Clear => {
                    latest.clear();
                    plain.clear();
                }
            }
            prop_assert_eq!(latest.iter().copied().collect::<Vec<u8>>(), plain.clone());
            prop_assert_eq!(latest.count(), plain.len());
        }
    }
}
