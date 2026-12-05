//! The checked float -> integer casts, by tables of edges: what has a cell or a count gets it, what has none is
//! refused.

use proptest::prelude::{ProptestConfig, prop_assert, proptest};
use qymcad_value::{CellSide, CountRange, Stride, count_of, grid_cell, steps_of};

/// A coordinate, a cell size, and the cell index.
struct Row {
    coordinate: f64,
    cell: f64,
    want: Option<i64>,
}

const ROWS: &[Row] = &[
    Row { coordinate: 0.0, cell: 1.0, want: Some(0) },
    Row { coordinate: -0.0, cell: 1.0, want: Some(0) },
    Row { coordinate: 0.5, cell: 1.0, want: Some(0) },
    Row { coordinate: -0.5, cell: 1.0, want: Some(-1) },
    Row { coordinate: -1.0, cell: 1.0, want: Some(-1) },
    Row { coordinate: 2.5, cell: 0.5, want: Some(5) },
    Row { coordinate: 12.3, cell: 10.0, want: Some(1) },
    // the largest coordinate the program holds, on a grid of 1/1024 mm (a cell size a float holds exactly)
    Row { coordinate: 1e7, cell: 0.000_976_562_5, want: Some(10_240_000_000) },
    Row { coordinate: -1e7, cell: 0.000_976_562_5, want: Some(-10_240_000_000) },
    // past the largest coordinate
    Row { coordinate: 1.000_001e7, cell: 1.0, want: None },
    Row { coordinate: 1e15, cell: 1.0, want: None },
    Row { coordinate: 1e300, cell: 1.0, want: None },
    Row { coordinate: -1e300, cell: 1.0, want: None },
    // no number
    Row { coordinate: f64::NAN, cell: 1.0, want: None },
    Row { coordinate: f64::INFINITY, cell: 1.0, want: None },
    Row { coordinate: f64::NEG_INFINITY, cell: 1.0, want: None },
    // no cell size
    Row { coordinate: 1.0, cell: 0.0, want: None },
    Row { coordinate: 1.0, cell: -1.0, want: None },
    Row { coordinate: 1.0, cell: f64::NAN, want: None },
    Row { coordinate: 1.0, cell: f64::INFINITY, want: None },
    // an index past 2^53, where floats stop counting one by one
    Row { coordinate: 1e7, cell: 1e-12, want: None },
    Row { coordinate: 1.0, cell: f64::MIN_POSITIVE, want: None },
];

#[test]
fn every_row_of_the_cell_table_gives_its_index_or_none() {
    for row in ROWS {
        let index = CellSide::new(row.cell).and_then(|side| grid_cell(row.coordinate, side));
        assert_eq!(index, row.want, "{} / {}", row.coordinate, row.cell);
    }
}

/// A pattern count: from 2 to the instance limit.
const COPIES: CountRange = CountRange { min: 2, max: 10_000 };

/// Polygon sides: from 3 to 1000.
const SIDES: CountRange = CountRange { min: 3, max: 1000 };

/// A value typed for a count, the range, and the count.
struct Count {
    value: f64,
    range: CountRange,
    want: Option<u32>,
}

const COUNTS: &[Count] = &[
    Count { value: 2.0, range: COPIES, want: Some(2) },
    Count { value: 0.1 * 30.0, range: COPIES, want: Some(3) },
    Count { value: 2.4, range: COPIES, want: Some(2) },
    Count { value: 2.5, range: COPIES, want: Some(3) },
    Count { value: 1.5, range: COPIES, want: Some(2) },
    Count { value: 1.49, range: COPIES, want: None },
    Count { value: 10_000.4, range: COPIES, want: Some(10_000) },
    Count { value: 10_000.5, range: COPIES, want: None },
    Count { value: 4e9, range: COPIES, want: None },
    Count { value: -3.0, range: COPIES, want: None },
    Count { value: f64::NAN, range: COPIES, want: None },
    Count { value: f64::INFINITY, range: COPIES, want: None },
    Count { value: f64::NEG_INFINITY, range: COPIES, want: None },
    Count { value: 3.0, range: SIDES, want: Some(3) },
    Count { value: 2.0, range: SIDES, want: None },
    Count { value: 1000.0, range: SIDES, want: Some(1000) },
    Count { value: 1e300, range: CountRange { min: 0, max: u32::MAX }, want: None },
    Count { value: 4_294_967_295.0, range: CountRange { min: 0, max: u32::MAX }, want: Some(u32::MAX) },
    Count { value: -0.4, range: CountRange { min: 0, max: 5 }, want: Some(0) },
];

#[test]
fn every_row_of_the_count_table_gives_its_count_or_none() {
    for row in COUNTS {
        assert_eq!(count_of(row.value, row.range), row.want, "{} in {:?}", row.value, row.range);
    }
}

#[test]
fn the_steps_of_a_span_are_refused_for_a_step_not_above_zero_or_too_many() {
    let range = CountRange { min: 1, max: 100 };
    for step in [0.0, -1.0, f64::NAN] {
        assert_eq!(steps_of(Stride { span: 6.0, step }, range), None, "step {step}");
    }
    assert_eq!(steps_of(Stride { span: f64::INFINITY, step: 1.0 }, range), None, "a span not finite");
    assert_eq!(steps_of(Stride { span: 101.0, step: 1.0 }, range), None, "more steps than the range takes");
    assert_eq!(steps_of(Stride { span: 6.0, step: 2.0 }, range), Some(3), "a whole number of steps is that number");
    assert_eq!(steps_of(Stride { span: 0.0, step: 2.0 }, range), Some(1), "at least one step");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn the_steps_of_a_span_are_the_fewest_that_cover_it(span in 0.001_f64..1000.0, step in 0.01_f64..100.0) {
        let count = steps_of(Stride { span, step }, CountRange { min: 1, max: 1_000_000 });
        prop_assert!(count.is_some());
        let steps = count.unwrap_or(0);
        let width = f64::from(steps);
        prop_assert!(width * step >= span * (1.0 - 1e-9), "{steps} steps of {step} cover {span}");
        prop_assert!(steps == 1 || (width - 1.0) * step < span, "one step fewer would not");
    }
}
