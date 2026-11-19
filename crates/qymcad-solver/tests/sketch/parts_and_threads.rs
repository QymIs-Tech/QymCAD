//! A sketch solved by parts gives each part the bits it gets solved alone; the same request gives the same bits twice
//! and on any number of threads; a clock that runs out after a counted number of asks cuts the solve the same way
//! every time and says how many parts it left.

use core::sync::atomic::{AtomicU32, Ordering};

use qymcad_math::Point2;
use qymcad_math::lm::{Clock, TimeLeft};
use qymcad_solver::sketch::{
    Budget, DistanceAxis, LineKeys, PointKey, SketchProblem, SketchResult, SolveRequest, SolveVerdict,
    SolverConstraint, solve,
};

use crate::fixtures::{PLACES, Sketch, answered, whole};

/// A piece of three points: a level side of 8 and an upright side of 5 from its end; two degrees of freedom left.
fn piece(s: &mut Sketch, corner: Point2) -> Vec<PointKey> {
    let Point2 { x, y } = corner;
    let (start, corner, top) =
        (s.free(Point2 { x, y }), s.free(Point2 { x: x + 7.0, y: y + 1.0 }), s.free(Point2 { x: x + 6.0, y: y + 6.0 }));
    let length = s.length(8.0);
    let rise = s.length(5.0);
    s.hold(SolverConstraint::Horizontal(LineKeys { from: start, to: corner }));
    s.hold(SolverConstraint::Distance {
        between: LineKeys { from: start, to: corner },
        along: DistanceAxis::Direct,
        value: length,
    });
    s.hold(SolverConstraint::Vertical(LineKeys { from: corner, to: top }));
    s.hold(SolverConstraint::Distance {
        between: LineKeys { from: corner, to: top },
        along: DistanceAxis::AlongY,
        value: rise,
    });
    vec![start, corner, top]
}

/// Two fixed corners every sketch of these tests holds, so a piece alone has the size of the whole.
fn corners(s: &mut Sketch) {
    s.fixed(Point2 { x: -100.0, y: -100.0 });
    s.fixed(Point2 { x: 100.0, y: 100.0 });
}

fn grid(count: usize) -> Sketch {
    let mut s = Sketch::new(PLACES[0]);
    corners(&mut s);
    for k in 0..count {
        let column = f64::from(u32::try_from(k % 20).unwrap());
        let row = f64::from(u32::try_from(k / 20).unwrap());
        piece(&mut s, Point2 { x: column * 9.0 - 90.0, y: row * 0.3 - 90.0 });
    }
    s
}

fn bits(problem: &SketchProblem, request: &SolveRequest<'_>) -> Vec<u64> {
    let solution = solve(problem, request);
    answered(&solution).points.iter().flat_map(|p| [p.x.to_bits(), p.y.to_bits()]).collect()
}

#[test]
fn each_part_comes_out_as_it_does_solved_alone() {
    let mut whole_sketch = Sketch::new(PLACES[0]);
    corners(&mut whole_sketch);
    let starts = [Point2 { x: -50.0, y: -20.0 }, Point2 { x: 10.0, y: 30.0 }, Point2 { x: 40.0, y: -60.0 }];
    let mut pieces = Vec::new();
    for start in starts {
        pieces.push(piece(&mut whole_sketch, start));
    }
    let solution = solve(&whole_sketch.problem, &whole(1));
    let SketchResult::Solved { geometry } = solution.result() else { panic!("not solved: {:?}", solution.verdict()) };
    for (k, start) in starts.iter().enumerate() {
        let mut alone = Sketch::new(PLACES[0]);
        corners(&mut alone);
        let keys = piece(&mut alone, *start);
        let answer = solve(&alone.problem, &whole(1));
        let SketchResult::Solved { geometry: own } = answer.result() else { panic!("piece {k} alone not solved") };
        for (n, key) in keys.iter().enumerate() {
            let in_whole = whole_sketch.problem.points.iter().position(|p| p.key == pieces[k][n]).unwrap();
            let in_alone = alone.problem.points.iter().position(|p| p.key == *key).unwrap();
            let (a, b) = (geometry.points[in_whole], own.points[in_alone]);
            assert_eq!(a.x.to_bits(), b.x.to_bits(), "piece {k}, point {n}, x");
            assert_eq!(a.y.to_bits(), b.y.to_bits(), "piece {k}, point {n}, y");
        }
    }
}

#[test]
fn the_same_request_gives_the_same_bits_twice_and_on_any_thread_count() {
    let sketch = grid(700);
    let one = bits(&sketch.problem, &whole(1));
    assert_eq!(one, bits(&sketch.problem, &whole(1)), "two solves on one thread differ");
    for threads in [2, 3, 8] {
        assert_eq!(one, bits(&sketch.problem, &whole(threads)), "{threads} threads differ from one");
    }
}

/// A clock that runs out after `asks` questions.
struct Counted {
    left: AtomicU32,
}

impl Clock for Counted {
    fn left(&self) -> TimeLeft {
        let before = self.left.fetch_sub(1, Ordering::SeqCst);
        if before == 0 || before > u32::MAX / 2 {
            self.left.store(0, Ordering::SeqCst);
            TimeLeft::Out
        } else {
            TimeLeft::Remains
        }
    }
}

fn under_clock(problem: &SketchProblem, asks: u32) -> qymcad_solver::sketch::SketchSolution {
    let clock = Counted { left: AtomicU32::new(asks) };
    let request = SolveRequest { budget: Budget { steps: Budget::WHOLE_STEPS, clock: &clock }, ..whole(1) };
    solve(problem, &request)
}

#[test]
fn a_clock_that_runs_out_cuts_the_solve_the_same_way_every_time() {
    let sketch = grid(10);
    let cut = under_clock(&sketch.problem, 30);
    let SolveVerdict::OutOfTime { parts_left } = cut.verdict() else { panic!("not cut: {:?}", cut.verdict()) };
    assert!(parts_left > 0 && parts_left <= 10, "{parts_left} parts left of 10");
    assert_eq!(cut, under_clock(&sketch.problem, 30), "the same clock cut the solve differently");
    let plenty = under_clock(&sketch.problem, 1_000_000);
    assert_eq!(plenty.verdict(), SolveVerdict::Solved, "a clock that never runs out in time cuts nothing");
}
