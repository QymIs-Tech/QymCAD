//! The weld grid against a brute-force weld over generated points (clusters closer than the cell, points about one
//! cell apart, points far apart): every point lands in the slot of the first point before it closer than the cell,
//! or in a new slot, exactly as a search over every point taken so far says.

use proptest::prelude::{Strategy, prop_assert_eq, proptest};
use qymcad_curve2::weld::Grid;
use qymcad_math::{Length, Point2, Vec2};

use crate::strategies::{angle, config, point};

/// A point given as a base point of the scene and a step from it, the step a share of the cell: well inside,
/// about one cell, or far.
#[derive(Clone, Debug)]
struct Near {
    base: usize,
    turn: f64,
    cells: f64,
}

fn near() -> impl Strategy<Value = Near> {
    (0_usize..6, angle(), proptest::prop_oneof![0.0..0.5_f64, 0.9..1.1_f64, 1.0..20.0_f64]).prop_map(|n| Near {
        base: n.0,
        turn: n.1,
        cells: n.2,
    })
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn every_point_welds_where_a_search_over_every_point_before_it_says(
        bases in proptest::collection::vec(point(), 6),
        steps in proptest::collection::vec(near(), 1..80),
        cell in proptest::prop_oneof![1e-4..1e-3_f64, 0.01..10.0_f64],
    ) {
        let mut grid = Grid::new(Length::mm(cell));
        let mut kept: Vec<Point2> = Vec::new();
        for step in &steps {
            let p = bases[step.base] + Vec2::at_heading(qymcad_math::Angle::radians(step.turn)) * (step.cells * cell);
            let want = kept.iter().position(|q| q.distance(p) < cell).unwrap_or(kept.len());
            if want == kept.len() {
                kept.push(p);
            }
            let slot = grid.weld(p).map(qymcad_curve2::weld::PointSlot::index);
            prop_assert_eq!(slot, Ok(want), "{:?}", p);
        }
        prop_assert_eq!(grid.points(), kept.as_slice());
    }
}
