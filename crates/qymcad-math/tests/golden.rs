//! The least of a function by golden sections: found wherever it stands in the bracket, at an end of it too, with what
//! was read beside it.

use proptest::prelude::{prop_assert, proptest};
use qymcad_math::{Bracket, Tried, golden_least};

proptest! {
    #[test]
    fn the_least_of_a_function_that_falls_and_then_rises_is_found(
        low in -50.0..50.0_f64,
        wide in 0.1..40.0_f64,
        share in -0.5..1.5_f64,
        slope in 0.5..3.0_f64,
    ) {
        let bracket = Bracket { low, high: low + wide };
        let least = low + share * wide;
        // steeper on one side than on the other, with a corner at its least
        let read = |t: f64| Tried { t, value: if t < least { slope * (least - t) } else { t - least }, with: t * 2.0 };
        let found = golden_least(bracket, 60, read);
        let wanted = least.clamp(bracket.low, bracket.high);
        prop_assert!((found.t - wanted).abs() < 1e-9 * (1.0 + wide), "{} for {wanted}", found.t);
        prop_assert!((found.with - found.t * 2.0).abs() < 1e-12, "read beside another place");
    }
}
