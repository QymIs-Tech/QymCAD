//! A SKETCH OF EVERY KIND SOLVED BY ITS PARTS (`kinds_of_sketches`), at one shape, three and about 300 unknowns: said
//! solved, every constraint held to 1e-6 mm, one part to a separate shape and one to the whole array, each part the
//! bits it gets solved alone, and the whole within 1e-6 mm of the same sketch tied into one part and solved at once; an array past the size a step is solved dense at lands where its dimensions put it, as
//! one under that size does; a drag moves the part of its point and leaves every other part where it stood, bit for
//! bit. Big sketches keep their work in proportion to them, counted where it is done ([`qymcad_math::work`]) so the
//! verdict is the same on any machine: hundreds and tens of thousands of separate shapes are solved and diagnosed each
//! alone, one array of 8 000 unknowns is diagnosed sparse, and many separate shapes are spread over the threads; a
//! frame of a drag among many shapes does the work it does among few, an array of 300 rectangles and 2 000 rectangles
//! apart are solved in proportion, the checks after an edit count the part it touched, a contradiction is solved
//! without a run made again, a sketch settled whole is solved to the end, and a big mixture is solved and dragged in
//! proportion. The failures are gathered and reported together.

use std::collections::BTreeSet;

use qymcad_math::Length;
use qymcad_math::Point2;
use qymcad_math::work::{Counted, Grown, WorkDone, WorkKind};
use qymcad_solver::sketch::{
    ConstraintKey, Diagnosis, DiagnosisMemo, DistanceAxis, Drag, KeyedConstraint, LineKeys, PartOutcome, PointKey,
    Role, SketchProblem, SketchSolution, SolveRequest, SolveVerdict, SolverConstraint, diagnose_standing, parts_with,
    residuals, solve,
};

use crate::fixtures::{answered, moved_to, whole};
use crate::focus::{bits, points_of};
use crate::kinds_of_sketches::{KINDS, Kind, STEP, WIDTH, build, size_of};

/// How near a constraint must hold, mm: the polish of a solved part reaches 1e-12.
const HOLDS: f64 = 1e-6;

/// The counts a kind is tried at: one shape, three, and about 300 unknowns.
fn counts(kind: Kind) -> [u32; 3] {
    [1, 3, size_of(kind)]
}

/// The number of parts a sketch of `n` shapes of `kind` falls into: one per shape, the array one in all.
fn parts_of(kind: Kind, n: u32) -> usize {
    match kind {
        Kind::Array => 1,
        Kind::Lines | Kind::Arcs | Kind::Rectangles | Kind::Circles | Kind::Hexagons | Kind::Tangents | Kind::Mixed => {
            usize::try_from(n).unwrap_or(usize::MAX)
        }
    }
}

/// What is wrong with the solve of `problem` by its parts, against the part of each row solved alone. A point farthest
/// out - four at the most - comes with the parts of others and stands there as it was given.
fn by_parts(problem: &SketchProblem, solution: &SketchSolution, request: &SolveRequest<'_>) -> Vec<String> {
    let mut wrong = Vec::new();
    let inside = points_of(solution);
    let loose: BTreeSet<PointKey> =
        parts_with(problem, &BTreeSet::new()).points.iter().map(|point| point.key).collect();
    let mut seen = BTreeSet::new();
    let mut parts = 0;
    for row in &problem.constraints {
        if seen.contains(&row.key) {
            continue;
        }
        let part = parts_with(problem, &[row.key].into());
        seen.extend(part.constraints.iter().map(|row| row.key));
        parts += 1;
        let alone = points_of(&solve(&part, request));
        for (point, stands) in part.points.iter().zip(&alone) {
            let place = problem.points.iter().position(|p| p.key == point.key).expect("a point of the sketch");
            let farthest = loose.contains(&point.key) && bits(&[*stands]) == bits(&[point.at]);
            if bits(&[*stands]) != bits(&[inside[place]]) && !farthest {
                wrong.push(format!("the part of {:?} solved alone lands {:?} elsewhere", row.key, point.key));
            }
        }
    }
    if parts != solution.parts().len() {
        wrong.push(format!("the rows fall into {parts} parts, the solve into {}", solution.parts().len()));
    }
    wrong
}

/// How near the solve by parts and the solve of the whole must agree, mm.
const AGREE: f64 = 1e-6;

/// What is wrong with the solve of `problem` by its parts, against the same sketch solved as one part: its parts tied
/// into one by reference distances from the first point of the first part to the first point of every other - a
/// reference holds nothing, so the rows are the same and only the split is gone.
fn against_the_whole(problem: &SketchProblem, solution: &SketchSolution, request: &SolveRequest<'_>) -> Vec<String> {
    let parts = solution.parts();
    let Some(first) = parts.first().map(|p| p.id.first) else { return vec!["no part".to_owned()] };
    let mut joined = problem.clone();
    let top = joined.constraints.iter().map(|c| c.key.raw).max().unwrap_or(0);
    let ties: Vec<KeyedConstraint> = parts
        .iter()
        .skip(1)
        .scan(top, |key, part| {
            *key += 1;
            Some(KeyedConstraint {
                key: ConstraintKey { raw: *key },
                constraint: SolverConstraint::Distance {
                    between: LineKeys { from: first, to: part.id.first },
                    along: DistanceAxis::Direct,
                    value: Length::mm(1.0),
                },
                role: Role::Reference,
            })
        })
        .collect();
    joined.constraints.extend(ties);
    let whole = solve(&joined, request);
    let mut wrong = Vec::new();
    if whole.parts().len() != 1 {
        wrong.push(format!("tied into one, the sketch falls into {} parts", whole.parts().len()));
    }
    let [by_parts, at_once] = [answered(solution), answered(&whole)];
    let points = (0..by_parts.points.len()).map(|i| match [by_parts.points.get(i), at_once.points.get(i)] {
        [Some(a), Some(b)] => a.distance(*b),
        [None, _] | [_, None] => f64::INFINITY,
    });
    let radii = (0..by_parts.radii.len()).map(|i| match [by_parts.radii.get(i), at_once.radii.get(i)] {
        [Some(a), Some(b)] => (a.mm - b.mm).abs(),
        [None, _] | [_, None] => f64::INFINITY,
    });
    let apart = points.chain(radii).fold(0.0, f64::max);
    if apart > AGREE {
        wrong.push(format!("solved as one part it lands {apart:.2e} mm from the solve by parts"));
    }
    wrong
}

#[test]
fn a_sketch_of_every_kind_is_solved_by_its_parts_each_as_it_is_alone() {
    let mut failures = Vec::new();
    for kind in KINDS {
        for n in counts(kind) {
            let problem = build(kind, n).problem;
            let request = whole(1);
            let solution = solve(&problem, &request);
            let label = format!("{kind:?} x{n}");
            if solution.verdict() != SolveVerdict::Solved {
                failures.push(format!("{label}: {:?}", solution.verdict()));
                continue;
            }
            let worst = residuals(&problem, &solution).iter().map(|r| r.residual).fold(0.0, f64::max);
            if worst > HOLDS {
                failures.push(format!("{label}: a constraint is {worst:.2e} off"));
            }
            if solution.parts().len() != parts_of(kind, n) {
                failures.push(format!("{label}: {} parts, not {}", solution.parts().len(), parts_of(kind, n)));
            }
            failures.extend(by_parts(&problem, &solution, &request).into_iter().map(|w| format!("{label}: {w}")));
            failures
                .extend(against_the_whole(&problem, &solution, &request).into_iter().map(|w| format!("{label}: {w}")));
        }
    }
    assert!(failures.is_empty(), "the parts disagree:\n{}", failures.join("\n"));
}

/// What is wrong with an array solved to `points`: each rectangle square, its width the one dimensioned, its first
/// corner a step along the row from the one before it.
fn array_wrong(points: &[Point2]) -> Option<String> {
    let mut before: Option<Point2> = None;
    for (k, rectangle) in points.chunks(4).enumerate() {
        let [a, b, c, d] = rectangle else { return Some(format!("rectangle {k} has {} corners", rectangle.len())) };
        let off =
            [(b.x - a.x - WIDTH).abs(), (b.y - a.y).abs(), (c.y - d.y).abs(), (c.x - b.x).abs(), (d.x - a.x).abs()]
                .into_iter()
                .fold(0.0, f64::max);
        if off > HOLDS {
            return Some(format!("rectangle {k} stands {off:.2e} off square at width {WIDTH}"));
        }
        if let Some(p) = before
            && (a.x - p.x - STEP).abs() > HOLDS
        {
            return Some(format!("rectangle {k} stands {} along the row from the one before, not {STEP}", a.x - p.x));
        }
        before = Some(*a);
    }
    None
}

/// AN ARRAY PAST THE SIZE A STEP IS SOLVED DENSE AT LANDS WHERE ITS DIMENSIONS PUT IT: 10 rectangles (80 unknowns,
/// solved dense) and about 300 unknowns and 1 000 rectangles (8 000, solved sparse) - one part each, every rectangle
/// square, 11 wide, 21 along the row from the one before.
#[test]
fn an_array_solved_sparse_lands_where_its_dimensions_put_it_as_one_solved_dense_does() {
    let mut failures = Vec::new();
    for n in [10, size_of(Kind::Array), 1_000] {
        let problem = build(Kind::Array, n).problem;
        let solution = solve(&problem, &whole(1));
        if solution.verdict() != SolveVerdict::Solved {
            failures.push(format!("{n} rectangles: {:?}", solution.verdict()));
            continue;
        }
        if let Some(why) = array_wrong(&points_of(&solution)) {
            failures.push(format!("{n} rectangles: {why}"));
        }
    }
    assert!(failures.is_empty(), "an array:\n{}", failures.join("\n"));
}

/// A DRAG MOVES ITS OWN PART AND LEAVES EVERY OTHER WHERE IT STOOD: every kind solved, then its first point led 1 mm
/// up and right - the point moves, every point of another part keeps its bits and every other part is untouched.
#[test]
fn a_drag_moves_its_own_part_and_leaves_every_other_where_it_stood() {
    let mut failures = Vec::new();
    for kind in KINDS {
        for n in counts(kind) {
            let built = build(kind, n).problem;
            let first = solve(&built, &whole(1));
            let solved = answered(&first);
            let problem = moved_to(&built, &solved.points, &solved.radii);
            let led = problem.points[0];
            let to = Point2 { x: led.at.x + 1.0, y: led.at.y + 1.0 };
            let request = SolveRequest { drag: Some(Drag { point: led.key, to }), ..whole(1) };
            let dragged = solve(&problem, &request);
            let after = points_of(&dragged);
            let label = format!("{kind:?} x{n}");
            // the points of the first shape are laid first; an array is one part whole
            let own = match kind {
                Kind::Array => problem.points.len(),
                Kind::Lines
                | Kind::Arcs
                | Kind::Rectangles
                | Kind::Circles
                | Kind::Hexagons
                | Kind::Tangents
                | Kind::Mixed => build(kind, 1).problem.points.len(),
            };
            if after[0].distance(led.at) < 1e-9 {
                failures.push(format!("{label}: the dragged point stayed"));
            }
            for (i, (now, was)) in after.iter().zip(&problem.points).enumerate() {
                if i >= own && bits(&[*now]) != bits(&[was.at]) {
                    failures.push(format!("{label}: point {i} of another part moved to {now:?} from {:?}", was.at));
                }
            }
            let touched = dragged.parts().iter().filter(|p| p.outcome != PartOutcome::Untouched).count();
            if touched != 1 {
                failures.push(format!("{label}: {touched} parts solved by a drag of one point"));
            }
        }
    }
    assert!(failures.is_empty(), "a drag:\n{}", failures.join("\n"));
}

/// The kinds of work that grew past their bound, said: `None` where none did.
fn said(grown: &[Grown]) -> Option<String> {
    let words: Vec<String> = grown.iter().map(|g| format!("{:?} {} against {}", g.work, g.larger, g.smaller)).collect();
    (!words.is_empty()).then(|| words.join("; "))
}

/// The solve of `problem` under `request`, with the work it did.
fn solved(problem: &SketchProblem, request: &SolveRequest<'_>) -> Counted<SketchSolution> {
    qymcad_math::work::counted(|| solve(problem, request))
}

/// The solve of `n` shapes of `kind` on one thread, with the work it did.
fn solved_counted(kind: Kind, n: u32) -> Counted<SketchSolution> {
    solved(&build(kind, n).problem, &whole(1))
}

/// The diagnosis of `problem` by a memo that remembers nothing, with the work it did.
fn diagnosed(problem: &SketchProblem) -> Counted<Diagnosis> {
    qymcad_math::work::counted(|| diagnose_standing(problem, &mut DiagnosisMemo::default()))
}

/// How many times more shapes the big sketch of a probe holds than its small one.
const TENFOLD: u32 = 10;

/// What is wrong with `n` separate shapes of `kind` solved: not each its own part, not solved, or work past three
/// times the work of a tenth of them times ten.
fn separate_wrong(kind: Kind, n: u32) -> Option<String> {
    let many = solved_counted(kind, n);
    let parts = many.answer.parts();
    if parts.len() != parts_of(kind, n) || parts.iter().any(|p| p.outcome != PartOutcome::Solved) {
        return Some(format!("{kind:?} x{n}: {} parts, {} not solved", parts.len(), many.answer.unsolved_parts()));
    }
    let few = solved_counted(kind, n / TENFOLD);
    said(&many.work.grown_past(few.work, 3 * u64::from(TENFOLD))).map(|g| format!("{kind:?} x{n}: {g}"))
}

/// SEPARATE SHAPES ARE SOLVED EACH ALONE: 300 lines and 300 arcs, each with a level not yet met, each its own part,
/// all solved for no more than three times ten times the work of 30. Reported behaviour: 300 arcs took 6.8 s to solve,
/// 600 arcs 27 s.
#[test]
fn separate_shapes_are_solved_each_alone() {
    let failures: Vec<String> =
        [Kind::Lines, Kind::Arcs].into_iter().filter_map(|kind| separate_wrong(kind, 300)).collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// SEPARATE CIRCLES AND TANGENTS ARE SOLVED EACH ALONE: 10 000 circles and 10 000 circles with a tangent line, each its
/// own part, for no more than three times ten times the work of 1 000. Measured in a release build of the released
/// program: 70 000 tangent lines and circles 43 s while the solved radii went back as every radius against every curve.
#[test]
fn separate_circles_and_tangents_are_solved_each_alone() {
    let failures: Vec<String> =
        [Kind::Circles, Kind::Tangents].into_iter().filter_map(|kind| separate_wrong(kind, 10_000)).collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// `lines` lines each held level twice.
fn held_twice(lines: u32) -> SketchProblem {
    let mut sketch = build(Kind::Lines, lines);
    let again: Vec<SolverConstraint> = sketch.problem.constraints.iter().map(|c| c.constraint.clone()).collect();
    for constraint in again {
        let _key = sketch.hold(constraint);
    }
    sketch.problem
}

/// THE DIAGNOSTICS OF SEPARATE SHAPES ARE COUNTED EACH ALONE: 10 000 lines each held level twice - three degrees of
/// freedom a line, every level of a line both redundant, every line free - counted for no more than three times a
/// hundred times the work of 100. Measured before the count by parts: the degrees of freedom of 10 000 lines 49 s, the
/// redundant 49 s.
#[test]
fn the_diagnostics_of_separate_shapes_are_counted_each_alone() {
    let lines = 10_000;
    let problem = held_twice(lines);
    let Counted { answer: diagnosis, work: many } = diagnosed(&problem);
    assert_eq!(diagnosis.freedom.free, 3 * lines, "the freedom of {lines} lines held level");
    assert_eq!(diagnosis.redundant.len(), 2 * 10_000, "each level of a line laid twice is redundant");
    assert_eq!(diagnosis.free_points.len(), problem.points.len(), "every point of a free line moves");
    assert!(diagnosis.conflicts.is_empty(), "the levels laid twice contradict nothing: {:?}", diagnosis.conflicts);
    let small = held_twice(100);
    let few = diagnosed(&small).work;
    let grown = said(&many.grown_past(few, 300));
    assert!(grown.is_none(), "the diagnostics of {lines} lines against 100: {grown:?}");
}

/// THE DIAGNOSTICS OF ONE BIG PART ARE COUNTED SPARSE: 1 000 rectangles tied into one array of 8 000 unknowns - each
/// rectangle keeps its height and its place up and down free, the first its place along the row too: 2 001 degrees of
/// freedom, nothing redundant, no conflict, its points free - for no more than three times ten times the work of an
/// array of 100, where a dense count would do a thousand times. Measured with the dense count: 16 s for the degrees of
/// freedom.
#[test]
fn the_diagnostics_of_one_big_part_are_counted_sparse() {
    let problem = build(Kind::Array, 1_000).problem;
    let Counted { answer: diagnosis, work: many } = diagnosed(&problem);
    assert_eq!(diagnosis.freedom.free, 2 * 1_000 + 1, "the degrees of freedom of the array");
    assert_eq!(diagnosis.freedom.redundant, 0, "nothing of the array is redundant");
    assert!(diagnosis.conflicts.is_empty(), "an array that can be solved has no conflicts: {:?}", diagnosis.conflicts);
    assert!(!diagnosis.free_points.is_empty(), "an array that is free to move has free points");
    let small = build(Kind::Array, 100).problem;
    let few = diagnosed(&small).work;
    let grown = said(&many.grown_past(few, 30));
    assert!(grown.is_none(), "the diagnostics of an array of 1 000 rectangles against 100: {grown:?}");
}

/// The bits of the answer of `problem` solved on `threads`, and the work counted.
struct Spread {
    work: WorkDone,
    answer: Vec<u64>,
}

fn spread_on(problem: &SketchProblem, threads: usize) -> Spread {
    let Counted { answer, work } = solved(problem, &whole(threads));
    Spread { work, answer: bits(&points_of(&answer)) }
}

/// MANY SEPARATE SHAPES ARE SOLVED ON THE THREADS: 30 000 circles with a tangent line solved on eight threads are
/// spread over more than one, with the same bits and the same steps as on one, every step counted on the thread that
/// asked. Measured idle in a test build of the released program: 3.3 s on one thread, 1.2 s on 19.
#[test]
fn many_separate_shapes_are_spread_over_the_threads() {
    let problem = build(Kind::Tangents, 30_000).problem;
    let one = spread_on(&problem, 1);
    let many = spread_on(&problem, 8);
    assert!(one.answer == many.answer, "the answer on eight threads differs from the one on one");
    assert!(many.work.of(WorkKind::LaneSpread) > 1, "30 000 tangents on 8 threads: {:?}", many.work);
    for kind in [WorkKind::StepTried, WorkKind::EntryLaid, WorkKind::PartWorked] {
        assert_eq!(many.work.of(kind), one.work.of(kind), "{kind:?} on eight threads and on one");
    }
}

/// `problem` with its points where its whole solve puts them.
fn settled(problem: &SketchProblem) -> SketchProblem {
    let solution = solve(problem, &whole(1));
    let geometry = answered(&solution);
    moved_to(problem, &geometry.points, &geometry.radii)
}

/// The solve of a frame of a drag of the first point of `problem` 1 mm up and right.
fn drag_frame(problem: &SketchProblem) -> SolveRequest<'static> {
    let led = problem.points[0];
    SolveRequest {
        drag: Some(Drag { point: led.key, to: Point2 { x: led.at.x + 1.0, y: led.at.y + 1.0 } }),
        ..whole(1)
    }
}

/// A FRAME OF A DRAG SOLVES ITS OWN SHAPE ALONE: a line among 10 000 separate lines led 1 mm does no more than ten
/// times the work of the same frame among 100, a hundred times fewer; a solve of the whole sketch per frame would do a
/// hundred times. The released frame took 16 ms on 10 000 lines.
#[test]
fn a_frame_of_a_drag_among_many_shapes_solves_its_own_shape_alone() {
    let big = settled(&build(Kind::Lines, 10_000).problem);
    let small = settled(&build(Kind::Lines, 100).problem);
    let many = solved(&big, &drag_frame(&big)).work;
    let few = solved(&small, &drag_frame(&small)).work;
    let grown = said(&many.grown_past(few, 10));
    assert!(grown.is_none(), "a frame among 10 000 lines against 100: {grown:?}");
}

/// AN ARRAY OF RECTANGLES IS SOLVED AS ONE SPARSE PART: 300 rectangles tied by equal widths and spacing dimensions,
/// one part of 2 400 unknowns whose dense step is 1.4e10 operations, are solved for no more than three times ten times
/// the work of an array of 30, nothing factorised dense.
#[test]
fn an_array_of_300_rectangles_is_solved_as_one_sparse_part_in_proportion() {
    let many = solved_counted(Kind::Array, 300);
    assert_eq!(many.answer.verdict(), SolveVerdict::Solved, "the array of 300 rectangles is not solved");
    let few = solved_counted(Kind::Array, 30);
    let grown = said(&many.work.grown_past(few.work, 30));
    assert!(grown.is_none(), "an array of 300 rectangles against 30: {grown:?}");
    assert_eq!(many.work.of(WorkKind::DenseEntry), 0, "the array of 300 rectangles was factorised dense");
}

/// SEPARATE RECTANGLES ARE SOLVED WITHOUT A PASS OF ALL PAIRS: 2 000 rectangles do no more than three times a hundred
/// times the work of 20 of them, as work in proportion to the sketch does; every rectangle asking every constraint of
/// the sketch whether it named its centre cost 2.4e7 asks a solve, 0.39 s against 55 ms.
#[test]
fn separate_rectangles_are_solved_without_a_pass_of_all_pairs() {
    let many = solved_counted(Kind::Rectangles, 2_000);
    let few = solved_counted(Kind::Rectangles, 20);
    let grown = said(&many.work.grown_past(few.work, 300));
    assert!(grown.is_none(), "2 000 rectangles against 20: {grown:?}");
}

/// THE CHECKS AFTER AN EDIT COUNT THE PART IT TOUCHED: 17 500 rectangles diagnosed once, then a corner moved and the
/// diagnosis made again with what it remembers, on three corners; the elimination it does is under a tenth of the same
/// diagnosis by a memo that remembers nothing, made beside it. Measured in a release build of the released program:
/// 92 ms against 225 ms, 0.41.
#[test]
fn the_checks_after_an_edit_count_the_part_it_touched() {
    let mut problem = build(Kind::Rectangles, 17_500).problem;
    let mut memo = DiagnosisMemo::default();
    let _first = diagnose_standing(&problem, &mut memo);
    let mut failures = Vec::new();
    for corner in [0, 4_000, 40_000] {
        if let Some(point) = problem.points.get_mut(corner) {
            point.at.x += 0.5;
        }
        let again = qymcad_math::work::counted(|| {
            let _again = diagnose_standing(&problem, &mut memo);
        })
        .work;
        let afresh = diagnosed(&problem).work;
        let kept = again.of(WorkKind::EntryEliminated);
        let all = afresh.of(WorkKind::EntryEliminated);
        if kept.saturating_mul(10) > all {
            failures.push(format!("corner {corner}: {kept} entries eliminated again against {all} afresh"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A CONTRADICTION IN A BIG PART IS SOLVED WITHOUT A RUN FOR NOTHING: an array of 1 000 rectangles with its first width
/// laid again 5 mm longer cannot be met and keeps a compromise in one run; the same with an angle of 90 deg between two
/// sides of its first rectangle makes at most one run more, the run without the hold of the arms its angle has. A part
/// with no angle dimension has no arms to hold: a second run there was the first one again step for step, its answer
/// thrown away, 0.42 s of a solve of 0.52 s in a release build.
#[test]
fn a_contradiction_in_a_big_part_is_solved_without_a_run_for_nothing() {
    let mut sketch = build(Kind::Array, 1_000);
    let first = sketch.problem.points[0].key;
    let second = sketch.problem.points[1].key;
    let third = sketch.problem.points[2].key;
    let value = sketch.length(WIDTH + 5.0);
    let _longer = sketch.hold(SolverConstraint::Distance {
        between: LineKeys { from: first, to: second },
        along: DistanceAxis::Direct,
        value,
    });
    let contradicted = sketch.problem.clone();
    let _square = sketch.hold(SolverConstraint::AngleLines {
        first: LineKeys { from: first, to: second },
        second: LineKeys { from: second, to: third },
        value: qymcad_math::Angle::degrees(90.0),
    });
    let with_an_angle = sketch.problem;
    let verdict = solve(&contradicted, &whole(1)).verdict();
    assert_ne!(verdict, SolveVerdict::Solved, "GUARD: the width laid again 5 mm longer cannot be met");
    let without = solved(&contradicted, &whole(1)).work;
    let with = solved(&with_an_angle, &whole(1)).work;
    assert_eq!(without.of(WorkKind::RunMade), 1, "a contradicted part with no angle dimension was run again");
    assert!(
        with.of(WorkKind::RunMade) <= 2,
        "with an angle the contradiction made {} runs, past one without the hold of its arms",
        with.of(WorkKind::RunMade)
    );
}

/// A SKETCH SETTLED WHOLE IS SOLVED TO THE END: 100 000 circles with a tangent line each, solved with no clock, leave no
/// part unsolved. The released solve of an edit stopped on a clock of 10 s and an opened document kept the parts it
/// left; a solve with no clock, as every edit and every opening settles, solves them all.
#[test]
fn a_sketch_settled_whole_is_solved_to_the_end() {
    let problem = build(Kind::Tangents, 100_000).problem;
    let solution = solve(&problem, &whole(1));
    assert_eq!(solution.unsolved_parts(), 0, "a sketch of 100 000 circles solved with no clock left parts unsolved");
}

/// The work of ten frames of a drag of the eleventh point of `problem` settled, 1 mm further each.
fn ten_frames(problem: &SketchProblem) -> WorkDone {
    let solved = settled(problem);
    let led = solved.points[10];
    qymcad_math::work::counted(|| {
        for k in 1..=10_u32 {
            let to = Point2 { x: led.at.x + f64::from(k), y: led.at.y };
            let _frame = solve(&solved, &SolveRequest { drag: Some(Drag { point: led.key, to }), ..whole(1) });
        }
    })
    .work
}

/// The work of the count of the freedom of `n` rectangles.
fn freedom_work(n: u32) -> WorkDone {
    diagnosed(&build(Kind::Rectangles, n).problem).work
}

/// A BIG SKETCH IS SOLVED AND DRAGGED IN PROPORTION: a mixture of 3 000 shapes is solved for no more than three times
/// ten times the work of 300, ten frames of a drag of its eleventh point do no more than ten times the work of the same
/// among 300, and the freedom and the free points of 36 rectangles are counted for no more than three times nine times
/// the work of 4.
#[test]
fn a_big_sketch_is_solved_and_dragged_in_proportion_and_a_small_one_counted_lightly() {
    let many = solved_counted(Kind::Mixed, 3_000);
    assert_eq!(many.answer.verdict(), SolveVerdict::Solved, "a mixture of 3 000 shapes is not solved");
    let few = solved_counted(Kind::Mixed, 300);
    let mut failures: Vec<String> = Vec::new();
    failures.extend(said(&many.work.grown_past(few.work, 30)).map(|g| format!("the solve of 3 000 against 300: {g}")));
    let frames = ten_frames(&build(Kind::Mixed, 3_000).problem);
    let frames_few = ten_frames(&build(Kind::Mixed, 300).problem);
    failures
        .extend(said(&frames.grown_past(frames_few, 10)).map(|g| format!("ten frames among 3 000 against 300: {g}")));
    failures.extend(
        said(&freedom_work(36).grown_past(freedom_work(4), 27)).map(|g| format!("the freedom of 36 against 4: {g}")),
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
