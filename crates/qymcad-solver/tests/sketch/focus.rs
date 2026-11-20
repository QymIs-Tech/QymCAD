//! One part of a sketch alone: the part that holds a point, by places in the problem; the part given alone solved to
//! the same bits as inside the whole sketch, by the size of the whole; the freedom one constraint takes; and the
//! diagnostics and residuals of a sketch where it stands.

use qymcad_math::Point2;
use qymcad_math::lm::{Clock, TimeLeft};
use qymcad_math::work::WorkDone;
use qymcad_solver::sketch::{
    Budget, ConstraintKey, DiagnosisMemo, DistanceAxis, Drag, LineKeys, PartPlaces, PointKey, Role, SketchProblem,
    SketchSize, SketchSolution, SolveRequest, SolverConstraint, checks_standing, conflicts_standing, diagnose,
    diagnose_standing, freedom_taken, part_holding, residuals, residuals_standing, solve, solve_part,
};

use crate::fixtures::{PLACES, Sketch, answered, whole};
use crate::pool::budget;

/// A clock out before the first part: the solution is the sketch as given.
struct Spent;

impl Clock for Spent {
    fn left(&self) -> TimeLeft {
        TimeLeft::Out
    }
}

static SPENT: Spent = Spent;

/// A solve that begins no part: the sketch as it stands, with its verdict.
fn standing(problem: &SketchProblem) -> SketchSolution {
    let request = SolveRequest {
        drag: None,
        budget: Budget { steps: Budget::WHOLE_STEPS, clock: &SPENT },
        sizes: qymcad_solver::sketch::SizeHold::Held,
        threads: budget(1),
    };
    solve(problem, &request)
}

/// A corner of three points, a level side of 8 and an upright side of 5, drawn a little off at `at`.
fn corner(s: &mut Sketch, at: Point2) -> [PointKey; 3] {
    let start = s.free(at);
    let knee = s.free(Point2 { x: at.x + 7.3, y: at.y + 0.4 });
    let top = s.free(Point2 { x: at.x + 7.1, y: at.y + 6.2 });
    let side = s.length(8.0);
    let rise = s.length(5.0);
    s.hold(SolverConstraint::Horizontal(LineKeys { from: start, to: knee }));
    s.hold(SolverConstraint::Distance {
        between: LineKeys { from: start, to: knee },
        along: DistanceAxis::Direct,
        value: side,
    });
    s.hold(SolverConstraint::Vertical(LineKeys { from: knee, to: top }));
    s.hold(SolverConstraint::Distance {
        between: LineKeys { from: knee, to: top },
        along: DistanceAxis::AlongY,
        value: rise,
    });
    [start, knee, top]
}

/// Two corners and a lone point, in a sketch spread over 2 x 10^4 by two fixed points no constraint holds.
fn spread() -> Sketch {
    let mut s = Sketch::new(PLACES[0]);
    s.fixed(Point2 { x: -1.0e4, y: -1.0e4 });
    corner(&mut s, Point2 { x: 0.1, y: 0.2 });
    s.free(Point2 { x: 40.0, y: 40.0 });
    corner(&mut s, Point2 { x: 300.0, y: -20.0 });
    s.fixed(Point2 { x: 1.0e4, y: 1.0e4 });
    s
}

/// The problem of the places given, taken out of `whole`.
pub(crate) fn taken(whole: &SketchProblem, places: &PartPlaces) -> SketchProblem {
    SketchProblem {
        points: places.points.iter().map(|i| whole.points[*i]).collect(),
        radii: places.radii.iter().map(|j| whole.radii[*j]).collect(),
        constraints: places.constraints.iter().map(|k| whole.constraints[*k].clone()).collect(),
    }
}

pub(crate) fn points_of(solution: &SketchSolution) -> Vec<Point2> {
    answered(solution).points.clone()
}

pub(crate) fn bits(points: &[Point2]) -> Vec<u64> {
    points.iter().flat_map(|p| [p.x.to_bits(), p.y.to_bits()]).collect()
}

#[test]
fn the_part_holding_a_point_is_found_by_its_places() {
    let s = spread();
    let problem = &s.problem;
    let key = |place: usize| problem.points[place].key;
    let first = part_holding(problem, key(2));
    assert_eq!(
        first,
        Some(PartPlaces { points: vec![1, 2, 3], radii: Vec::new(), constraints: vec![0, 1, 2, 3] }),
        "the first corner"
    );
    let second = part_holding(problem, key(5));
    assert_eq!(
        second,
        Some(PartPlaces { points: vec![5, 6, 7], radii: Vec::new(), constraints: vec![4, 5, 6, 7] }),
        "the second corner"
    );
    let lone = PartPlaces { points: vec![4], ..PartPlaces::default() };
    assert_eq!(part_holding(problem, key(4)), Some(lone), "a free point of no constraint is a part of its own");
    let pinned = PartPlaces { points: vec![0], ..PartPlaces::default() };
    assert_eq!(part_holding(problem, key(0)), Some(pinned), "a fixed point of no constraint is a part of its own");
    assert_eq!(part_holding(problem, PointKey { raw: 999 }), None, "a point the problem does not hold");
}

/// THE PART GIVEN ALONE COMES OUT AS INSIDE THE WHOLE SKETCH, bit for bit, by the size of the whole - with a drag of a
/// point of it and without, on one thread and on four.
#[test]
fn a_part_given_alone_solves_to_the_bits_of_the_whole() {
    let mut failures = Vec::new();
    let s = spread();
    let problem = &s.problem;
    let size = SketchSize::of(problem.points.iter().map(|p| p.at));
    for threads in [1, 4] {
        for seed in [1, 5] {
            for drag in [None, Some(Drag { point: problem.points[seed + 1].key, to: Point2 { x: 9.0, y: 2.0 } })] {
                let request = SolveRequest { drag, ..whole(threads) };
                let inside = points_of(&solve(problem, &request));
                let places = part_holding(problem, problem.points[seed].key).expect("the part");
                let alone = points_of(&solve_part(&taken(problem, &places), &request, size));
                let want: Vec<Point2> = places.points.iter().map(|i| inside[*i]).collect();
                if bits(&alone) != bits(&want) {
                    failures
                        .push(format!("{threads} threads, part of {seed}, drag {drag:?}: {alone:?} against {want:?}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// THE FREEDOM ONE CONSTRAINT TAKES: of its part without it less with it, where the sketch stands.
#[test]
fn the_freedom_a_constraint_takes_is_counted_where_it_stands() {
    let mut s = Sketch::new(PLACES[0]);
    let a = s.free(Point2 { x: 0.0, y: 0.0 });
    let b = s.free(Point2 { x: 10.0, y: 0.5 });
    let line = LineKeys { from: a, to: b };
    let level = s.hold(SolverConstraint::Horizontal(line));
    let again = s.hold(SolverConstraint::Horizontal(line));
    let length =
        s.hold(SolverConstraint::Distance { between: line, along: DistanceAxis::Direct, value: s.length(10.0) });
    let measured = s.with_role(
        SolverConstraint::Distance { between: line, along: DistanceAxis::AlongX, value: s.length(10.0) },
        Role::Reference,
    );
    let problem = &s.problem;
    let taken = |key: ConstraintKey| freedom_taken(problem, key);
    assert_eq!(taken(level), 0, "a level side its twin holds already takes nothing");
    assert_eq!(taken(again), 0, "the twin takes nothing either");
    assert_eq!(taken(length), 1, "a length takes one freedom");
    assert_eq!(taken(measured), 0, "a reference takes nothing");
    assert_eq!(taken(ConstraintKey { raw: 999 }), 0, "a key the problem does not hold");
    // the same as the freedom of the diagnosis with the constraint and without it
    let free = |p: &SketchProblem| diagnose_standing(p, &mut DiagnosisMemo::default()).freedom.free;
    let mut without = problem.clone();
    without.constraints.retain(|k| k.key != length);
    assert_eq!(free(&without) - free(problem), taken(length), "the count is not the diagnosis's");
}

/// THE DIAGNOSTICS AND THE RESIDUALS WHERE A SKETCH STANDS are those at a solution that left it standing.
#[test]
fn the_diagnosis_where_a_sketch_stands_is_that_of_a_solution_left_standing() {
    let s = spread();
    let problem = &s.problem;
    let at = standing(problem);
    assert_eq!(
        diagnose_standing(problem, &mut DiagnosisMemo::default()),
        diagnose(problem, &at, &mut DiagnosisMemo::default()),
        "the diagnosis"
    );
    assert_eq!(residuals_standing(problem), residuals(problem, &at), "the residuals");
}

/// THE CHECKS AND THE CONFLICTS ASKED APART are the two halves of the whole diagnosis, through one memo asked in turn:
/// a line held to 10 and to 12 (a conflict) and level twice (a redundancy), beside a free point.
#[test]
fn the_checks_and_the_conflicts_asked_apart_are_the_halves_of_the_diagnosis() {
    let mut s = Sketch::new(PLACES[0]);
    let a = s.free(Point2 { x: 0.0, y: 0.0 });
    let b = s.free(Point2 { x: 10.0, y: 0.5 });
    s.free(Point2 { x: 30.0, y: 3.0 });
    let line = LineKeys { from: a, to: b };
    s.hold(SolverConstraint::Horizontal(line));
    s.hold(SolverConstraint::Horizontal(line));
    s.hold(SolverConstraint::Distance { between: line, along: DistanceAxis::Direct, value: s.length(10.0) });
    s.hold(SolverConstraint::Distance { between: line, along: DistanceAxis::Direct, value: s.length(12.0) });
    let problem = &s.problem;
    let whole = diagnose_standing(problem, &mut DiagnosisMemo::default());
    assert!(!whole.conflicts.is_empty() && !whole.redundant.is_empty(), "the case holds both: {whole:?}");
    let mut memo = DiagnosisMemo::default();
    let checks = checks_standing(problem, &mut memo);
    assert_eq!(
        (checks.freedom, &checks.free_points, &checks.redundant),
        (whole.freedom, &whole.free_points, &whole.redundant),
        "the checks"
    );
    assert!(checks.conflicts.is_empty(), "the checks leave the conflicts out");
    let conflicts = conflicts_standing(problem, &mut memo);
    assert_eq!(conflicts.conflicts, whole.conflicts, "the conflicts");
    assert!(conflicts.redundant.is_empty() && conflicts.free_points.is_empty(), "the conflicts alone");
    assert_eq!(diagnose_standing(problem, &mut memo), whole, "the memo holding both halves answers the whole");
}

/// A ladder of `rungs` rungs, each held by its ends on two rails, the first foot laid on its rail twice: the problem
/// and the two constraints of that foot.
struct Ladder {
    problem: SketchProblem,
    on: ConstraintKey,
    twice: ConstraintKey,
}

fn ladder(rungs: u32) -> Ladder {
    let mut s = Sketch::new(PLACES[0]);
    let width = 10.0 * f64::from(rungs);
    let low = LineKeys { from: s.free(Point2 { x: -5.0, y: 0.0 }), to: s.free(Point2 { x: width, y: 0.0 }) };
    let high = LineKeys { from: s.free(Point2 { x: -5.0, y: 50.0 }), to: s.free(Point2 { x: width, y: 50.0 }) };
    let mut first = None;
    for i in 0..rungs {
        let x = 10.0 * f64::from(i);
        let foot = s.free(Point2 { x, y: 0.0 });
        let head = s.free(Point2 { x, y: 50.0 });
        let on = s.hold(SolverConstraint::PointOnLine { point: foot, line: low });
        first.get_or_insert(Foot { point: foot, on });
        s.hold(SolverConstraint::PointOnLine { point: head, line: high });
    }
    let Foot { point, on } = first.expect("a rung");
    let twice = s.hold(SolverConstraint::PointOnLine { point, line: low });
    Ladder { problem: s.problem, on, twice }
}

/// The first foot of a ladder and its constraint on the rail.
struct Foot {
    point: PointKey,
    on: ConstraintKey,
}

/// The work of the checks of `problem`.
fn checks_work(problem: &SketchProblem) -> WorkDone {
    qymcad_math::work::counted(|| {
        let _checks = checks_standing(problem, &mut DiagnosisMemo::default());
    })
    .work
}

/// THE REDUNDANT OF A LADDER OF 500 RUNGS ARE COUNTED IN PROPORTION: each rung held by its ends on two rails, one foot
/// laid on its rail twice, the one redundancy found, for no more than three times ten times the work of a ladder of 50
/// rungs. Reported behaviour: a sketch of 973 lines tied by 1 062 points on lines counted its redundant constraints for
/// seconds on every change. Measured in the test build at opt-level 3: 2.6 s with the conflicts reduced alongside and
/// every held constraint counted without it, 0.09-0.11 s for the checks alone.
#[test]
fn the_redundant_of_a_ladder_of_500_rungs_are_counted_in_proportion() {
    let big = ladder(500);
    let checks = checks_standing(&big.problem, &mut DiagnosisMemo::default());
    assert_eq!(checks.redundant, vec![big.on, big.twice], "the foot laid twice on its rail is the one redundancy");
    let grown = checks_work(&big.problem).grown_past(checks_work(&ladder(50).problem), 30);
    assert!(grown.is_empty(), "the checks of a ladder of 500 rungs against 50: {grown:?}");
}
