//! Generated sketches of independent pieces at every scale: a solve comes to finite numbers; a part said solved
//! holds every constraint within the residual the solver judges by, and a sketch started near its answer is solved;
//! a second solve from the answer moves nothing, and from the answer of any sketch, solved or not, next to nothing; the freedom left is the sum of the pieces' own, whatever the order
//! of the constraints; each piece comes out with the bits it gets solved alone, on any number of threads; a point
//! that is no number is refused and spoils no other piece.

use proptest::prelude::*;
use qymcad_math::tol;
use qymcad_solver::sketch::{
    DiagnosisMemo, PointKey, SketchProblem, SketchRefusal, SketchResult, SketchSolution, SolveVerdict, SolvedGeometry,
    diagnose, residuals, solve,
};

use crate::strategies::{Draft, alone, any_draft, build, config, near_draft, whole};

/// The geometry of a solution, whatever its verdict.
fn geometry(solution: &SketchSolution) -> &SolvedGeometry {
    match solution.result() {
        SketchResult::Solved { geometry } | SketchResult::Unsolved { best: geometry, .. } => geometry,
    }
}

/// The residual at or under which the solver holds a part, for a sketch whose largest coordinate is `span`.
fn holds_below(span: f64) -> f64 {
    tol::SKETCH_RESIDUAL.mm.min(1e-4 * span)
}

/// The bits of the points of `keys` in a solution of `problem`.
fn bits_of(problem: &SketchProblem, solution: &SketchSolution, keys: &[PointKey]) -> Vec<u64> {
    let points = &geometry(solution).points;
    keys.iter()
        .flat_map(|key| {
            let at = problem.points.iter().position(|p| p.key == *key).unwrap();
            [points[at].x.to_bits(), points[at].y.to_bits()]
        })
        .collect()
}

/// `problem` with its points and radii where `geometry` puts them.
fn moved_to(problem: &SketchProblem, geometry: &SolvedGeometry) -> SketchProblem {
    let mut out = problem.clone();
    for (point, at) in out.points.iter_mut().zip(&geometry.points) {
        point.at = *at;
    }
    for (radius, value) in out.radii.iter_mut().zip(&geometry.radii) {
        radius.value = *value;
    }
    out
}

/// The answer of a solve and the answer of the solve again from it.
struct Twice<'a> {
    first: &'a SolvedGeometry,
    again: &'a SolvedGeometry,
}

/// How far the farthest point of the first answer stands from where the second puts it, along either axis.
fn farthest_move(answers: &Twice<'_>) -> f64 {
    let pairs = answers.first.points.iter().zip(&answers.again.points);
    pairs.map(|(a, b)| (a.x - b.x).abs().max((a.y - b.y).abs())).fold(0.0, f64::max)
}

/// What holds of every answer: finite numbers, and a verdict "solved" only where every constraint holds.
fn sound(draft: &Draft) -> Result<(), TestCaseError> {
    let built = build(draft);
    let solution = solve(&built.problem, &whole(1));
    let found = geometry(&solution);
    prop_assert!(found.points.iter().all(|p| p.x.is_finite() && p.y.is_finite()), "{:?}", found.points);
    prop_assert!(found.radii.iter().all(|r| r.mm.is_finite() && r.mm > 0.0), "{:?}", found.radii);
    if solution.verdict() == SolveVerdict::Solved {
        for residual in residuals(&built.problem, &solution) {
            prop_assert!(residual.residual <= holds_below(built.span), "{:?} at span {}", residual, built.span);
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(config(128))]

    #[test]
    fn every_answer_is_finite_and_said_solved_only_where_every_constraint_holds(draft in any_draft()) {
        sound(&draft)?;
    }

    #[test]
    fn a_sketch_started_near_its_answer_is_solved_and_a_second_solve_moves_nothing(draft in near_draft()) {
        let built = build(&draft);
        let solution = solve(&built.problem, &whole(1));
        prop_assert_eq!(solution.verdict(), SolveVerdict::Solved, "{:?}", residuals(&built.problem, &solution));
        let first = geometry(&solution).clone();
        let again = solve(&moved_to(&built.problem, &first), &whole(1));
        prop_assert_eq!(again.verdict(), SolveVerdict::Solved);
        let moved = farthest_move(&Twice { first: &first, again: geometry(&again) });
        let span = built.span;
        prop_assert!(moved <= holds_below(span), "a second solve moved a point by {} at span {}", moved, span);
    }

    /// The answer of any sketch, collapsed or not, solved or not, solved again moves no point by more than a
    /// thousandth of the span: a sketch that drifts at every solve trembles on screen at every click.
    #[test]
    fn a_second_solve_of_any_answer_moves_next_to_nothing(draft in any_draft()) {
        let built = build(&draft);
        let first = geometry(&solve(&built.problem, &whole(1))).clone();
        let again = solve(&moved_to(&built.problem, &first), &whole(1));
        let moved = farthest_move(&Twice { first: &first, again: geometry(&again) });
        let span = built.span;
        prop_assert!(moved <= 1e-3 * span, "a second solve moved a point by {} at span {}", moved, span);
    }

    #[test]
    fn the_freedom_left_is_the_sum_of_the_pieces_whatever_the_order_of_the_constraints(
        draft in near_draft(),
        order in any::<u64>(),
    ) {
        let built = build(&draft);
        let solution = solve(&built.problem, &whole(1));
        prop_assume!(solution.verdict() == SolveVerdict::Solved);
        let found = diagnose(&built.problem, &solution, &mut DiagnosisMemo::default());
        prop_assert_eq!(found.freedom.free, draft.freedom(), "{:?}", found);
        prop_assert_eq!(found.freedom.redundant, 0);
        prop_assert!(found.redundant.is_empty() && found.conflicts.is_empty(), "{:?}", found);
        let mut shuffled = built.problem.clone();
        let count = shuffled.constraints.len();
        let turn = usize::try_from(order % u64::try_from(count).unwrap()).unwrap();
        shuffled.constraints.rotate_left(turn);
        shuffled.constraints.reverse();
        let other = diagnose(&shuffled, &solution, &mut DiagnosisMemo::default());
        prop_assert_eq!(other.freedom, found.freedom);
        prop_assert_eq!(other.free_points, found.free_points);
    }

    #[test]
    fn each_piece_comes_out_as_it_does_solved_alone_and_on_any_number_of_threads(draft in any_draft()) {
        let built = build(&draft);
        let one = solve(&built.problem, &whole(1));
        let several = solve(&built.problem, &whole(4));
        prop_assert_eq!(&one, &several);
        for (index, keys) in built.pieces.iter().enumerate() {
            let problem = alone(&draft, index, built.span);
            let own = solve(&problem, &whole(1));
            prop_assert_eq!(bits_of(&problem, &own, keys), bits_of(&built.problem, &one, keys), "piece {}", index);
        }
    }

    #[test]
    fn a_point_that_is_no_number_is_refused_and_spoils_no_other_piece(
        draft in any_draft(),
        spoiled in any::<prop::sample::Index>(),
        nan in prop_oneof![Just(f64::NAN), Just(f64::INFINITY), Just(f64::NEG_INFINITY)],
    ) {
        let built = build(&draft);
        let index = spoiled.index(built.pieces.len());
        let bad = built.pieces[index][0];
        let mut problem = built.problem.clone();
        let at = problem.points.iter().position(|p| p.key == bad).unwrap();
        problem.points[at].at.x = nan;
        let solution = solve(&problem, &whole(1));
        let refused = solution.refusals().contains(&SketchRefusal::PointNotFinite { point: bad });
        prop_assert!(refused, "{:?}", solution.refusals());
        let clean = solve(&built.problem, &whole(1));
        for (other, keys) in built.pieces.iter().enumerate().filter(|(other, _)| *other != index) {
            let spoiled = bits_of(&problem, &solution, keys);
            prop_assert_eq!(spoiled, bits_of(&built.problem, &clean, keys), "piece {}", other);
        }
        let found = geometry(&solution);
        let finite = found.points.iter().enumerate().all(|(k, p)| k == at || (p.x.is_finite() && p.y.is_finite()));
        prop_assert!(finite, "{:?}", found.points);
    }
}
