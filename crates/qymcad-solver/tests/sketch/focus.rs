//! Parts of a sketch by themselves, solved to the same bits as inside the whole sketch; the freedom one constraint
//! takes; and the diagnostics and residuals of a sketch where it stands.

use qymcad_math::Point2;
use qymcad_math::lm::{Clock, TimeLeft};
use qymcad_math::work::WorkDone;
use qymcad_solver::sketch::{
    Budget, ConstraintKey, DiagnosisMemo, DistanceAxis, Drag, Fixedness, LineKeys, PointKey, Role, SketchProblem,
    SketchSolution, SolveRequest, SolverConstraint, checks_standing, conflicts_standing, diagnose, diagnose_standing,
    freedom_taken, parts_with, residuals, residuals_standing, solve,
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

pub(crate) fn points_of(solution: &SketchSolution) -> Vec<Point2> {
    answered(solution).points.clone()
}

pub(crate) fn bits(points: &[Point2]) -> Vec<u64> {
    points.iter().flat_map(|p| [p.x.to_bits(), p.y.to_bits()]).collect()
}

/// THE PARTS OF GIVEN ROWS TAKEN OUT SOLVE AS INSIDE THE WHOLE SKETCH, bit for bit, though solved by themselves as a
/// sketch of their own - with a drag of a point of them and without, on one thread and on four: the farthest points of
/// the sketch come with them, and nothing else does.
#[test]
fn the_parts_of_given_rows_taken_out_solve_to_the_bits_of_the_whole() {
    let s = spread();
    let problem = &s.problem;
    let mut failures = Vec::new();
    for asked in [vec![0], vec![5], vec![1, 6], vec![]] {
        let keys = asked.iter().map(|row: &usize| problem.constraints[*row].key).collect();
        let part = parts_with(problem, &keys);
        // the two fixed points the sketch is spread by, and three points and four rows a corner asked
        if part.points.len() != 2 + 3 * asked.len() || part.constraints.len() != 4 * asked.len() {
            failures.push(format!("{asked:?}: {} points, {} rows", part.points.len(), part.constraints.len()));
        }
        let led = part.points.iter().find(|p| p.fixed == Fixedness::Free);
        let drag = led.map(|p| Drag { point: p.key, to: Point2 { x: 9.0, y: 2.0 } });
        for drag in [None, drag] {
            for threads in [1, 4] {
                let request = SolveRequest { drag, ..whole(threads) };
                let inside = points_of(&solve(problem, &request));
                let alone = points_of(&solve(&part, &request));
                let place =
                    |key: PointKey| problem.points.iter().position(|p| p.key == key).expect("a point of the sketch");
                let want: Vec<Point2> = part.points.iter().map(|p| inside[place(p.key)]).collect();
                if bits(&alone) != bits(&want) {
                    failures.push(format!("{asked:?}, drag {drag:?}, {threads} threads: {alone:?} against {want:?}"));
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
