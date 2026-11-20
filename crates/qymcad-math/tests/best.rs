//! The best so far (`Best`): of values offered one by one with their measures, the one measured least or most, the
//! first of two alike staying, against the first extreme of the whole sequence read at once.

use proptest::prelude::*;
use qymcad_math::{Best, Wanted};

/// The index of the first measure at the extreme `wanted` of `measures`, read over the whole sequence at once.
fn first_extreme(measures: &[i32], wanted: Wanted) -> Option<usize> {
    let extreme = match wanted {
        Wanted::Least => measures.iter().min(),
        Wanted::Most => measures.iter().max(),
    }?;
    measures.iter().position(|m| m == extreme)
}

/// The best of `measures` offered one by one, each with its index, and how many values were made for it.
struct Offered {
    found: Option<usize>,
    measure: Option<i32>,
    made: usize,
}

fn offered(measures: &[i32], wanted: Wanted) -> Offered {
    let mut best = match wanted {
        Wanted::Least => Best::least(),
        Wanted::Most => Best::most(),
    };
    let mut made = 0;
    for (index, measure) in measures.iter().enumerate() {
        best.offer_with(*measure, || {
            made += 1;
            index
        });
    }
    let measure = best.measure().copied();
    Offered { found: best.found(), measure, made }
}

proptest! {
    #[test]
    fn the_best_kept_is_the_first_extreme_of_the_whole_and_each_value_is_made_only_when_it_wins(
        measures in prop::collection::vec(-5_i32..5, 0..40),
    ) {
        for wanted in [Wanted::Least, Wanted::Most] {
            let got = offered(&measures, wanted);
            let index = first_extreme(&measures, wanted);
            prop_assert_eq!(got.found, index, "{:?} of {:?}", wanted, measures);
            prop_assert_eq!(got.measure, index.map(|i| measures[i]));
            let wins = measures.iter().enumerate().filter(|(i, m)| {
                measures[..*i].iter().all(|before| match wanted {
                    Wanted::Least => *m < before,
                    Wanted::Most => *m > before,
                })
            });
            prop_assert_eq!(got.made, wins.count(), "a value is made only when it wins");
        }
    }

    #[test]
    fn a_value_offered_beside_its_measure_is_kept_as_one_offered_through_a_closure(
        measures in prop::collection::vec(-5_i32..5, 0..40),
    ) {
        let mut by_value = Best::least();
        let mut by_closure = Best::least();
        for (index, measure) in measures.iter().enumerate() {
            prop_assert_eq!(by_value.beats(measure), by_closure.beats(measure));
            by_value.offer(*measure, index);
            by_closure.offer_with(*measure, || index);
        }
        prop_assert_eq!(by_value.found(), by_closure.found());
    }
}

#[test]
fn a_measure_that_compares_with_nothing_displaces_no_value_and_offered_first_stays() {
    let mut later = Best::least();
    later.offer(2.0, "two");
    later.offer(f64::NAN, "nan");
    later.offer(1.0, "one");
    assert_eq!(later.found(), Some("one"), "NaN offered later is passed over");
    let mut first = Best::most();
    first.offer(f64::NAN, "nan");
    first.offer(9.0, "nine");
    assert_eq!(first.found(), Some("nan"), "NaN offered first stays: nothing compares past it");
    let none: Best<f64, &str> = Best::least();
    assert_eq!((none.measure(), none.found()), (None, None), "nothing offered, nothing kept");
}
