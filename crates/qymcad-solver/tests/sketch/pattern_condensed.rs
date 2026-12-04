//! A PATTERN IS SOLVED THROUGH ITS SOURCE: a square held by its sides and its two sizes, patterned 20 x 20 at a pitch
//! of 30 by image rows, is solved and diagnosed with no more than three times the work of the same square patterned
//! 2 x 2, of every kind a solve and a rank do by the unknowns (entries laid, steps tried, entries eliminated, dense
//! entries); every copy lands where the map of its instance takes its source, and the square is held whole. Reported
//! behaviour: a sketch of a 20 x 20 grid of squares and a frame tied to its copies thought for long on every edit and
//! refused dimensions - all of it one part of 4 000 unknowns, solved and diagnosed whole on every step.

use qymcad_curve2::Map2;
use qymcad_math::work::{Counted, WorkDone, WorkKind, counted};
use qymcad_math::{Length, Point2, Vec2};
use qymcad_solver::sketch::{
    ConstraintKey, DiagnosisMemo, DistanceAxis, Fixedness, KeyedConstraint, LineKeys, PointKey, PointVar, Role,
    SketchProblem, SolveVerdict, SolverConstraint, diagnose, solve,
};

use crate::fixtures::whole;
use crate::focus::points_of;

/// The side the sizes hold, mm.
const SIDE: f64 = 20.0;
/// How far apart the copies stand, mm.
const PITCH: f64 = 30.0;
/// How far the square is drawn off its sizes, mm: the solve has something to do.
const OFF: f64 = 0.5;
/// How near a copy must land to the image of its source, mm.
const LANDS: f64 = 1e-9;
/// How many times the work of the big grid may be the work of the small.
const AT_MOST: u64 = 3;
/// The kinds of work a solve and a rank do by the unknowns.
const BY_UNKNOWNS: [WorkKind; 4] =
    [WorkKind::EntryLaid, WorkKind::StepTried, WorkKind::EntryEliminated, WorkKind::DenseEntry];

/// The key of a point.
fn point(raw: u64) -> PointKey {
    PointKey { raw }
}

/// A row of the person.
fn driving(raw: u64, constraint: SolverConstraint) -> KeyedConstraint {
    KeyedConstraint { key: ConstraintKey { raw }, constraint, role: Role::Driving }
}

/// The square of the source drawn off its sizes, its first corner fixed, patterned `n` x `n`.
fn grid(n: u32) -> SketchProblem {
    let corners = [
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: SIDE + OFF, y: 0.0 },
        Point2 { x: SIDE + OFF, y: SIDE - OFF },
        Point2 { x: 0.0, y: SIDE - OFF },
    ];
    let mut problem = SketchProblem { points: Vec::new(), radii: Vec::new(), constraints: Vec::new() };
    for (k, at) in (1_u64..).zip(corners) {
        let fixed = if k == 1 { Fixedness::Fixed } else { Fixedness::Free };
        problem.points.push(PointVar { key: point(k), at, fixed });
    }
    let side = |from: u64, to: u64| LineKeys { from: point(from), to: point(to) };
    problem.constraints.push(driving(1, SolverConstraint::Horizontal(side(1, 2))));
    problem.constraints.push(driving(2, SolverConstraint::Vertical(side(2, 3))));
    problem.constraints.push(driving(3, SolverConstraint::Horizontal(side(3, 4))));
    problem.constraints.push(driving(4, SolverConstraint::Vertical(side(4, 1))));
    let sized = |between| SolverConstraint::Distance { between, along: DistanceAxis::Direct, value: Length::mm(SIDE) };
    problem.constraints.push(driving(5, sized(side(1, 2))));
    problem.constraints.push(driving(6, sized(side(2, 3))));
    let mut next = 100_u64;
    for i in 0..n {
        for j in 0..n {
            if i == 0 && j == 0 {
                continue;
            }
            let map = Map2::shift(Vec2 { x: PITCH * f64::from(i), y: PITCH * f64::from(j) });
            for (k, at) in (1_u64..).zip(corners) {
                problem.points.push(PointVar { key: point(next), at: map.point(at), fixed: Fixedness::Free });
                problem.constraints.push(KeyedConstraint {
                    key: ConstraintKey { raw: 1_000_000 + next },
                    constraint: SolverConstraint::Image { source: point(k), image: point(next), map },
                    role: Role::Intrinsic,
                });
                next += 1;
            }
        }
    }
    problem
}

/// The grid of `n` solved and diagnosed: the work done, and what is wrong with where it landed.
struct Done {
    work: WorkDone,
    wrong: Vec<String>,
}

/// The grid of `n` solved and diagnosed.
fn done(n: u32) -> Done {
    let problem = grid(n);
    let Counted { answer: wrong, work } = counted(|| {
        let solution = solve(&problem, &whole(1));
        let diagnosis = diagnose(&problem, &solution, &mut DiagnosisMemo::default());
        if solution.verdict() != SolveVerdict::Solved {
            return vec![format!("the grid of {n} is not solved: {:?}", solution.verdict())];
        }
        let points = points_of(&solution);
        let at = |key: PointKey| problem.points.iter().position(|p| p.key == key).and_then(|i| points.get(i).copied());
        let mut wrong = Vec::new();
        for row in &problem.constraints {
            if let SolverConstraint::Image { source, image, map } = row.constraint
                && let (Some(from), Some(to)) = (at(source), at(image))
                && map.point(from).distance(to) > LANDS
            {
                wrong.push(format!("the copy {image:?} stands {} off its image", map.point(from).distance(to)));
            }
        }
        if diagnosis.freedom.free != 0 {
            wrong.push(format!("the grid of {n} diagnosed {:?}", diagnosis.freedom));
        }
        wrong
    });
    Done { work, wrong }
}

#[test]
fn a_pattern_is_solved_through_its_source() {
    let many = done(20);
    let few = done(2);
    let mut faults: Vec<String> = many.wrong.into_iter().chain(few.wrong).collect();
    for kind in BY_UNKNOWNS {
        let big = many.work.of(kind);
        let small = few.work.of(kind);
        if big > small.max(1).saturating_mul(AT_MOST) {
            faults.push(format!("{kind:?}: {big} for 20 x 20 against {small} for 2 x 2"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
