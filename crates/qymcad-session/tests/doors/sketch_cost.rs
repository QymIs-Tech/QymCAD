//! A RECTANGLE DRAWN IN A BIG SKETCH COSTS ABOUT WHAT IT COSTS IN A SMALL ONE: the step of one more rectangle - the
//! edit, the solve of the sketch, the rebuild it asks for - in a sketch of 400 rectangles does no more than ten times
//! the work of the same step in a sketch of 4, a hundred times smaller, of every kind counted
//! ([`qymcad_math::work`]). The released program held a typed width on a sketch of 2500 rectangles to the cost of one
//! rectangle; work growing with the sketch would be a hundred times. The check reads the same on any machine.

use qymcad_math::work::WorkDone;
use qymcad_math::{Point2, Vec2};

use crate::bench::{Among, Bench, Rect, work_of};

/// How many times the work of the step in the big sketch may be the work of the step in the small.
const AT_MOST: u64 = 10;

/// How many rectangles are drawn after the sketch is laid; the work of the last is kept.
const TRIES: u32 = 3;

/// The work of the last of [`TRIES`] rectangles drawn into a sketch already holding `held` rectangles.
fn one_more(held: u32) -> WorkDone {
    let mut bench = Bench::new(&format!("sketch-cost-{held}"));
    let sketch = bench.sketch();
    let at = |k: u32| Point2 { x: 12.0 * f64::from(k % 40), y: 12.0 * f64::from(k / 40) };
    let half = Vec2 { x: 4.0, y: 3.0 };
    for k in 0..held {
        bench.rect(sketch, Rect { centre: at(k), half });
    }
    bench.settle();
    let mut last = WorkDone::default();
    for k in 0..TRIES {
        last = work_of(|| {
            bench.rect(sketch, Rect { centre: at(held + k), half });
            bench.settle();
        });
    }
    last
}

#[test]
fn a_rectangle_drawn_in_a_big_sketch_costs_about_what_it_costs_in_a_small_one() {
    let few = one_more(4);
    let many = one_more(400);
    let grown = Among { many, few }.grown(AT_MOST);
    assert!(grown.is_empty(), "a rectangle in a sketch of 400 against a sketch of 4: {}", grown.join("; "));
}
