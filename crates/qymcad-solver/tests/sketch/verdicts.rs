//! What the solve tells besides the geometry: a constraint it cannot read is refused by name while the rest is
//! solved; a drag moves its point along what is free and nothing else; a remembered diagnosis is the one made afresh;
//! every verdict and refusal has words.

use qymcad_math::{Length, Point2};
use qymcad_phrase::{MessageKey, Said};
use qymcad_solver::sketch::{
    ConstraintKey, DiagnosisMemo, DistanceAxis, Drag, LineKeys, PartFailure, PartId, PointKey, ReadValue, Role,
    SketchRefusal, SketchResult, SolveRequest, SolveVerdict, SolverConstraint, diagnose, solve,
};

use crate::fixtures::{PLACES, Sketch, answered, moved_to, whole};

#[test]
fn a_constraint_on_a_missing_point_is_refused_and_the_rest_solved() {
    let mut s = Sketch::new(PLACES[0]);
    let (a, b) = (s.fixed(Point2 { x: 0.0, y: 0.0 }), s.free(Point2 { x: 10.0, y: 1.0 }));
    s.hold(SolverConstraint::Horizontal(LineKeys { from: a, to: b }));
    let ghost = PointKey { raw: 999 };
    let broken = s.hold(SolverConstraint::Vertical(LineKeys { from: a, to: ghost }));
    let solution = solve(&s.problem, &whole(1));
    assert_eq!(solution.verdict(), SolveVerdict::Solved);
    assert_eq!(solution.refusals(), &[SketchRefusal::UnknownPoint { constraint: broken, point: ghost }]);
}

#[test]
fn a_reference_dimension_holds_nothing_and_reads_its_value() {
    let mut s = Sketch::new(PLACES[0]);
    let (a, b) = (s.fixed(Point2 { x: 0.0, y: 0.0 }), s.free(Point2 { x: 10.0, y: 1.0 }));
    s.hold(SolverConstraint::Horizontal(LineKeys { from: a, to: b }));
    let between = LineKeys { from: a, to: b };
    let value = Length::mm(99.0);
    let reference =
        s.with_role(SolverConstraint::Distance { between, along: DistanceAxis::Direct, value }, Role::Reference);
    let solution = solve(&s.problem, &whole(1));
    let SketchResult::Solved { geometry } = solution.result() else { panic!("{:?}", solution.verdict()) };
    let length = geometry.points[0].distance(geometry.points[1]);
    assert!((length - 10.0).abs() < 1e-3, "the reference moved the point: {length}");
    let read = geometry.readings.iter().find(|r| r.key == reference).map(|r| r.value);
    let Some(ReadValue::Length(read)) = read else { panic!("no reading: {read:?}") };
    assert!((read.mm - length).abs() < 1e-9, "reads {} where the points stand {length}", read.mm);
}

#[test]
fn a_drag_moves_its_point_along_what_is_free_only() {
    let mut s = Sketch::new(PLACES[0]);
    let (a, b) = (s.fixed(Point2 { x: 0.0, y: 0.0 }), s.free(Point2 { x: 10.0, y: 0.0 }));
    s.hold(SolverConstraint::Horizontal(LineKeys { from: a, to: b }));
    let request = SolveRequest { drag: Some(Drag { point: b, to: Point2 { x: 20.0, y: 5.0 } }), ..whole(1) };
    let solution = solve(&s.problem, &request);
    let moved = answered(&solution).points[1];
    assert!(moved.x > 15.0, "the free x follows the pointer: {}", moved.x);
    // a held direction gives way by w^2 / (1 + w^2) of the pull, w = 0.05: 0.0125 of 5 mm
    assert!(moved.y.abs() < 0.02, "the held y stays: {}", moved.y);
}

#[test]
fn a_remembered_diagnosis_is_the_one_made_afresh() {
    let mut s = Sketch::new(PLACES[0]);
    let (a, b) = (s.fixed(Point2 { x: 0.0, y: 0.0 }), s.free(Point2 { x: 10.0, y: 1.0 }));
    s.hold(SolverConstraint::Horizontal(LineKeys { from: a, to: b }));
    let value = Length::mm(12.0);
    s.hold(SolverConstraint::Distance { between: LineKeys { from: a, to: b }, along: DistanceAxis::Direct, value });
    let solution = solve(&s.problem, &whole(1));
    let mut memo = DiagnosisMemo::default();
    let first = diagnose(&s.problem, &solution, &mut memo);
    let again = diagnose(&s.problem, &solution, &mut memo);
    assert_eq!(first, again);
    assert_eq!(first.freedom.free, 0);
    // the same keys with the dimension gone: a memo keyed by keys alone would answer 0
    let mut fewer = s.problem.clone();
    fewer.constraints.pop();
    let SketchResult::Solved { geometry } = solution.result() else { panic!() };
    let fewer = moved_to(&fewer, &geometry.points, &geometry.radii);
    let loose = solve(&fewer, &whole(1));
    assert_eq!(diagnose(&fewer, &loose, &mut memo), diagnose(&fewer, &loose, &mut DiagnosisMemo::default()));
    assert_eq!(diagnose(&fewer, &loose, &mut memo).freedom.free, 1);
}

#[test]
fn every_verdict_and_refusal_has_words_of_the_sketch() {
    let part = PartId { first: PointKey { raw: 1 } };
    let constraint = ConstraintKey { raw: 2 };
    let point = PointKey { raw: 3 };
    let verdicts = [
        SolveVerdict::Solved,
        SolveVerdict::NotSolved { residual: 0.5 },
        SolveVerdict::OutOfTime { parts_left: 2 },
        SolveVerdict::PartFailed { part, failure: PartFailure::NotFinite },
        SolveVerdict::PartFailed { part, failure: PartFailure::RadiusNotPositive },
        SolveVerdict::PartFailed { part, failure: PartFailure::Unwound },
    ];
    let refusals = [
        SketchRefusal::UnknownPoint { constraint, point },
        SketchRefusal::NoRadius { constraint, centre: point },
        SketchRefusal::UnreadableSpline { constraint },
        SketchRefusal::DuplicatePoint { point },
        SketchRefusal::DuplicateRadius { centre: point },
        SketchRefusal::RadiusWithoutPoint { centre: point },
        SketchRefusal::PointNotFinite { point },
    ];
    let mut keys: Vec<&str> = Vec::new();
    for said in verdicts.iter().map(|v| -> &dyn Said { v }).chain(refusals.iter().map(|r| -> &dyn Said { r })) {
        let MessageKey::Builtin(key) = said.phrase().key else { panic!("a plugin key") };
        assert!(key.as_str().starts_with("sketch-"), "{}", key.as_str());
        keys.push(key.as_str());
    }
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), 13, "every variant its own words: {keys:?}");
}

#[test]
fn the_unsolved_parts_are_counted_by_part_and_a_solved_sketch_has_none() {
    let mut s = Sketch::new(PLACES[0]);
    // three parts no constraint ties together: one held, two each pulled to two lengths at once
    let (held, free) = (s.fixed(Point2 { x: 0.0, y: 0.0 }), s.free(Point2 { x: 10.0, y: 1.0 }));
    s.hold(SolverConstraint::Horizontal(LineKeys { from: held, to: free }));
    let solved = solve(&s.problem, &whole(1));
    assert_eq!(solved.unsolved_parts(), 0, "{:?}", solved.verdict());
    for x in [100.0, 200.0] {
        let between = LineKeys { from: s.fixed(Point2 { x, y: 0.0 }), to: s.free(Point2 { x: x + 10.0, y: 0.0 }) };
        for mm in [10.0, 20.0] {
            s.hold(SolverConstraint::Distance { between, along: DistanceAxis::Direct, value: Length::mm(mm) });
        }
    }
    let argued = solve(&s.problem, &whole(1));
    assert_eq!(argued.unsolved_parts(), 2, "{:?}", argued.parts());
}

/// What a solve of the two-part sketch of [`a_drag_is_judged_by_the_part_it_moves_and_a_whole_solve_by_every_part`]
/// is asked: a whole solve, or a drag of a point of one part.
#[derive(Clone, Copy, Debug)]
enum Asked {
    /// Every part solved.
    Whole,
    /// The free end of the line pulled to two lengths at once dragged.
    DragArgued,
    /// The free end of the level line dragged.
    DragLevel,
}

/// A DRAG IS JUDGED BY THE PART IT MOVES AND A WHOLE SOLVE BY EVERY PART, at every place of [`PLACES`]: a sketch of two
/// parts no constraint ties together, a line pulled to 10 and 20 mm at once and a level line. Solved whole, or with the
/// argued line's end dragged, it is not solved; with the level line's end dragged it is solved - the argued part is
/// left untouched by that drag, and a frame of a drag reads only the part under the pointer.
#[test]
fn a_drag_is_judged_by_the_part_it_moves_and_a_whole_solve_by_every_part() {
    let mut wrong = Vec::new();
    for place in PLACES {
        let mut s = Sketch::new(place);
        let argued = LineKeys { from: s.fixed(Point2 { x: 0.0, y: 0.0 }), to: s.free(Point2 { x: 10.0, y: 0.0 }) };
        for mm in [10.0, 20.0] {
            let value = s.length(mm);
            s.hold(SolverConstraint::Distance { between: argued, along: DistanceAxis::Direct, value });
        }
        let level = LineKeys { from: s.fixed(Point2 { x: 100.0, y: 0.0 }), to: s.free(Point2 { x: 110.0, y: 0.0 }) };
        s.hold(SolverConstraint::Horizontal(level));
        let step = s.length(1.0).mm;
        let at = |key: PointKey| s.problem.points.iter().find(|p| p.key == key).map(|p| p.at);
        for asked in [Asked::Whole, Asked::DragArgued, Asked::DragLevel] {
            let drag = match asked {
                Asked::Whole => None,
                Asked::DragArgued => {
                    at(argued.to).map(|p| Drag { point: argued.to, to: Point2 { y: p.y + step, ..p } })
                }
                Asked::DragLevel => at(level.to).map(|p| Drag { point: level.to, to: Point2 { x: p.x + step, ..p } }),
            };
            let solution = solve(&s.problem, &SolveRequest { drag, ..whole(1) });
            let solved = solution.verdict() == SolveVerdict::Solved;
            let wanted = match asked {
                Asked::Whole | Asked::DragArgued => false,
                Asked::DragLevel => true,
            };
            if solved != wanted {
                wrong.push(format!("{place:?} {asked:?}: {:?}", solution.verdict()));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
