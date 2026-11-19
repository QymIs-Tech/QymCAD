//! The split of a problem kept from solve to solve ([`KeptLayout`]) answers what the solve door answers, bit for bit:
//! every constraint kind drawn into one sketch (one part each), solved again frame after frame with its points moved
//! elsewhere, then with its shape changed under the kept split - a point fixed, a constraint gone, a point more, a point
//! at no number, the pointer leading a point - and back.
//!
//! The answers of the parts a kept split remembers are the answers the solve door works out, bit for bit: frames of a
//! drag as a gesture solves them (the solve with the pointer, the settle of what it left, the next frame from that), and
//! between them each thing a remembered answer reads changed alone - the value of a constraint, the hold of sizes, the
//! steps, a clock that is out, the pointer standing still.

use qymcad_math::Point2;
use qymcad_math::lm::{Clock, TimeLeft};
use qymcad_solver::sketch::{
    Budget, ConstraintKey, Drag, Fixedness, KeptLayout, SizeHold, SketchProblem, SketchSolution, SolveRequest,
    SolverConstraint, Touched, solve,
};

use crate::fixtures::{PLACES, Sketch, answered, whole};
use crate::row_kind_matrix::all_cases;

/// Every case of the matrix drawn into one sketch at `place`.
fn every_case(place: crate::fixtures::Place) -> SketchProblem {
    let mut sketch = Sketch::new(place);
    for case in all_cases() {
        (case.build)(&mut sketch);
    }
    sketch.problem
}

/// `problem` with every free point moved by `k` steps of a frame: what the next frame of a drag solves.
fn frame(problem: &SketchProblem, k: u32, scale: f64) -> SketchProblem {
    let mut out = problem.clone();
    let step = f64::from(k) * scale;
    for point in out.points.iter_mut().filter(|p| p.fixed == Fixedness::Free) {
        point.at = Point2 { x: point.at.x + 0.3 * step, y: point.at.y - 0.2 * step };
    }
    out
}

/// The kept solve and the solve door on `problem`; a difference is put in `faults`. The two are compared as written
/// out, so a point at no number left where it stood reads alike in both.
fn alike(
    kept: &mut KeptLayout,
    problem: &SketchProblem,
    request: &SolveRequest<'_>,
    what: &str,
    faults: &mut Vec<String>,
) {
    if format!("{:?}", kept.solve(problem, request)) != format!("{:?}", solve(problem, request)) {
        faults.push(what.to_owned());
    }
}

#[test]
fn a_kept_split_answers_as_the_solve_door_frame_after_frame_and_when_the_shape_changes() {
    let mut faults = Vec::new();
    for place in PLACES {
        let start = every_case(place);
        let request = whole(1);
        let mut kept = KeptLayout::default();
        for k in 0..6 {
            alike(
                &mut kept,
                &frame(&start, k, place.scale),
                &request,
                &format!("{}: frame {k}", place.name),
                &mut faults,
            );
        }
        let mut fixed = frame(&start, 6, place.scale);
        if let Some(point) = fixed.points.iter_mut().find(|p| p.fixed == Fixedness::Free) {
            point.fixed = Fixedness::Fixed;
        }
        alike(&mut kept, &fixed, &request, &format!("{}: a point fixed", place.name), &mut faults);
        let mut fewer = frame(&start, 7, place.scale);
        fewer.constraints.remove(fewer.constraints.len() / 2);
        alike(&mut kept, &fewer, &request, &format!("{}: a constraint gone", place.name), &mut faults);
        let mut more = frame(&start, 8, place.scale);
        let mut extra = *more.points.first().expect("a point");
        extra.key.raw = 1_000_000;
        more.points.push(extra);
        alike(&mut kept, &more, &request, &format!("{}: a point more", place.name), &mut faults);
        let mut lost = frame(&start, 9, place.scale);
        if let Some(point) = lost.points.last_mut() {
            point.at.x = f64::NAN;
        }
        alike(&mut kept, &lost, &request, &format!("{}: a point at no number", place.name), &mut faults);
        let led = frame(&start, 10, place.scale);
        let point = led.points.iter().find(|p| p.fixed == Fixedness::Free).expect("a free point");
        let to = Point2 { x: point.at.x + place.scale, y: point.at.y };
        let dragging = SolveRequest { drag: Some(Drag { point: point.key, to }), ..request };
        alike(&mut kept, &led, &dragging, &format!("{}: the pointer leads a point", place.name), &mut faults);
        alike(&mut kept, &frame(&start, 11, place.scale), &request, &format!("{}: back", place.name), &mut faults);
        alike(
            &mut kept,
            &frame(&start, 12, place.scale),
            &request,
            &format!("{}: back, again", place.name),
            &mut faults,
        );
    }
    assert!(faults.is_empty(), "the kept split answered otherwise: {faults:#?}");
}

/// One thing a remembered answer reads, changed alone: the problem and the request after the change.
struct Change<'c> {
    what: &'static str,
    problem: SketchProblem,
    asked: SolveRequest<'c>,
}

/// A clock whose time is out.
struct Out;

impl Clock for Out {
    fn left(&self) -> TimeLeft {
        TimeLeft::Out
    }
}

static OUT: Out = Out;

/// `problem` with its points and radii where `solution` put them: what the next solve of a gesture starts from.
fn moved_to(problem: &SketchProblem, solution: &SketchSolution) -> SketchProblem {
    let geometry = answered(solution);
    crate::fixtures::moved_to(problem, &geometry.points, &geometry.radii)
}

/// `problem` with the value of its first distance dimension longer by `more`: the shape the same, a number otherwise.
fn longer(problem: &SketchProblem, more: f64) -> SketchProblem {
    let mut out = problem.clone();
    let distance = out.constraints.iter_mut().find_map(|keyed| {
        if let SolverConstraint::Distance { value, .. } = &mut keyed.constraint { Some(value) } else { None }
    });
    if let Some(value) = distance {
        value.mm += more;
    }
    out
}

#[test]
fn the_remembered_answers_of_the_parts_are_the_answers_of_the_solve_door_through_a_drag() {
    let mut faults = Vec::new();
    for place in PLACES {
        let request = whole(1);
        let mut start = every_case(place);
        start = moved_to(&start, &solve(&start, &request));
        // the point dragged: a free point a constraint names, so its part solves and the others are left
        let named = start.constraints.iter().find_map(|keyed| {
            if let SolverConstraint::Distance { between, .. } = &keyed.constraint { Some(between.to) } else { None }
        });
        let point = start
            .points
            .iter()
            .find(|p| p.fixed == Fixedness::Free && Some(p.key) == named)
            .expect("a free point a distance names");
        let key = point.key;
        let from = point.at;
        let mut drag_layout = KeptLayout::default();
        let mut settle_layout = KeptLayout::default();
        let mut shown = start.clone();
        for k in 0..8u32 {
            // the pointer stands still on the fifth frame
            let step = f64::from(k.min(4)) * 0.05 * place.scale;
            let to = Point2 { x: from.x + step, y: from.y + step };
            let dragging = SolveRequest { drag: Some(Drag { point: key, to }), ..request };
            let what = format!("{}: frame {k}", place.name);
            alike(&mut drag_layout, &shown, &dragging, &format!("{what}, the drag"), &mut faults);
            let dragged = moved_to(&shown, &solve(&shown, &dragging));
            alike(&mut settle_layout, &dragged, &request, &format!("{what}, the settle"), &mut faults);
            shown = moved_to(&dragged, &solve(&dragged, &request));
        }
        let changes = [
            Change { what: "a value longer", problem: longer(&shown, place.scale), asked: request },
            Change { what: "the value back", problem: shown.clone(), asked: request },
            Change {
                what: "the clock out",
                problem: shown.clone(),
                asked: SolveRequest { budget: Budget { clock: &OUT, ..request.budget }, ..request },
            },
            Change {
                what: "sizes free",
                problem: shown.clone(),
                asked: SolveRequest { sizes: SizeHold::Free, ..request },
            },
            Change {
                what: "the steps of a frame",
                problem: shown.clone(),
                asked: SolveRequest { budget: Budget { steps: Budget::FRAME_STEPS, ..request.budget }, ..request },
            },
        ];
        for Change { what, problem, asked } in changes {
            alike(&mut settle_layout, &problem, &asked, &format!("{}: {what}", place.name), &mut faults);
            alike(&mut settle_layout, &problem, &asked, &format!("{}: {what}, again", place.name), &mut faults);
        }
    }
    assert!(faults.is_empty(), "the remembered answers differ from the solve door: {faults:#?}");
}

/// A CONSTRAINT LAID UNDER A KEPT SPLIT WORKS THE PART IT TIES ALONE: 2 000 separate rectangles solved through a kept
/// layout, then a level laid between two corners of the first - a problem of another shape - solved again through the
/// same layout: no more than two parts are worked, every other answered from what the layout remembers, and the answer
/// is the answer the solve door works out from nothing, bit for bit: the answers are kept by the part, not by its
/// place in the split, and outlive the split.
#[test]
fn a_constraint_laid_under_a_kept_split_works_the_part_it_ties_alone() {
    use qymcad_math::work::WorkKind;
    use qymcad_solver::sketch::LineKeys;
    let mut sketch = crate::kinds_of_sketches::build(crate::kinds_of_sketches::Kind::Rectangles, 2_000);
    let mut layout = KeptLayout::default();
    let _first = layout.solve(&sketch.problem, &whole(1));
    let from = sketch.problem.points[0].key;
    let to = sketch.problem.points[2].key;
    let _level = sketch.hold(SolverConstraint::Horizontal(LineKeys { from, to }));
    let counted = qymcad_math::work::counted(|| layout.solve(&sketch.problem, &whole(1)));
    let afresh = solve(&sketch.problem, &whole(1));
    let worked = counted.work.of(WorkKind::PartWorked);
    assert!(worked <= 2, "a level laid among 2 000 rectangles worked {worked} parts");
    assert_eq!(
        crate::focus::bits(&crate::focus::points_of(&counted.answer)),
        crate::focus::bits(&crate::focus::points_of(&afresh)),
        "the kept layout answered otherwise than the solve door"
    );
    assert_eq!(counted.answer.verdict(), afresh.verdict(), "the verdicts differ");
}

/// The kept solve told what touched `problem` and the solve door on it, written out alike; a difference is put in
/// `faults`.
fn alike_touched(asked: Touching<'_>, faults: &mut Vec<String>) {
    let Touching { layout, problem, touched, what } = asked;
    let told = format!("{:?}", layout.solve_touched(problem, Some(touched), &whole(1)));
    if told != format!("{:?}", solve(problem, &whole(1))) {
        faults.push(what.to_owned());
    }
}

/// A problem a kept layout is told was touched, and by what.
struct Touching<'t> {
    layout: &'t mut KeptLayout,
    problem: &'t SketchProblem,
    touched: &'t Touched,
    what: &'t str,
}

/// The touch of the rows of `keys` alone.
fn rows_touched(keys: &[ConstraintKey]) -> Touched {
    Touched { rows: keys.iter().copied().collect(), ..Touched::default() }
}

#[test]
fn a_kept_split_told_what_a_step_touched_answers_as_the_solve_door() {
    let mut faults = Vec::new();
    for place in PLACES {
        let request = whole(1);
        let mut layout = KeptLayout::default();
        let start = every_case(place);
        let _first = layout.solve_touched(&start, None, &request);
        let distance = start
            .constraints
            .iter()
            .find(|k| matches!(k.constraint, SolverConstraint::Distance { .. }))
            .map(|k| k.key)
            .expect("a distance");
        let longer = longer(&start, place.scale);
        let touched = rows_touched(&[distance]);
        let what = format!("{}: a value longer", place.name);
        alike_touched(Touching { layout: &mut layout, problem: &longer, touched: &touched, what: &what }, &mut faults);
        let mut fewer = longer.clone();
        let gone = fewer.constraints.remove(fewer.constraints.len() / 2).key;
        let touched = rows_touched(&[gone]);
        let what = format!("{}: a constraint gone", place.name);
        alike_touched(Touching { layout: &mut layout, problem: &fewer, touched: &touched, what: &what }, &mut faults);
        let mut moved = fewer.clone();
        let free = moved.points.iter_mut().find(|p| p.fixed == Fixedness::Free).expect("a free point");
        free.at = Point2 { x: free.at.x + 0.01 * place.scale, y: free.at.y };
        let touched = Touched { points: std::iter::once(free.key).collect(), ..Touched::default() };
        let what = format!("{}: a point moved", place.name);
        alike_touched(Touching { layout: &mut layout, problem: &moved, touched: &touched, what: &what }, &mut faults);
        let back = longer.clone();
        let touched = Touched { points: touched.points, rows: std::iter::once(gone).collect() };
        let what = format!("{}: the constraint back", place.name);
        alike_touched(Touching { layout: &mut layout, problem: &back, touched: &touched, what: &what }, &mut faults);
    }
    assert!(faults.is_empty(), "the kept split told what touched answered otherwise: {faults:#?}");
}

/// A CONSTRAINT LAID AMONG 2 000 RECTANGLES POSES THE PART IT TIES: the layout told the row laid poses the points of
/// the rectangle it ties alone, not the 8 000 of the sketch, and answers what the solve door answers, bit for bit; the
/// row taken out again, the same.
#[test]
fn a_constraint_laid_among_many_rectangles_poses_the_part_it_ties() {
    use qymcad_math::work::WorkKind;
    use qymcad_solver::sketch::LineKeys;
    let mut sketch = crate::kinds_of_sketches::build(crate::kinds_of_sketches::Kind::Rectangles, 2_000);
    let before = sketch.problem.clone();
    let mut layout = KeptLayout::default();
    let _first = layout.solve_touched(&sketch.problem, None, &whole(1));
    let from = sketch.problem.points[0].key;
    let to = sketch.problem.points[2].key;
    let level = sketch.hold(SolverConstraint::Horizontal(LineKeys { from, to }));
    let touched = rows_touched(&[level]);
    let counted = qymcad_math::work::counted(|| layout.solve_touched(&sketch.problem, Some(&touched), &whole(1)));
    let mut faults = Vec::new();
    let posed = counted.work.of(WorkKind::PointPosed);
    if posed > 16 {
        faults.push(format!("a level laid among 2 000 rectangles posed {posed} points"));
    }
    if format!("{:?}", counted.answer) != format!("{:?}", solve(&sketch.problem, &whole(1))) {
        faults.push("the level laid: answered otherwise than the solve door".to_owned());
    }
    let counted = qymcad_math::work::counted(|| layout.solve_touched(&before, Some(&touched), &whole(1)));
    let posed = counted.work.of(WorkKind::PointPosed);
    if posed > 16 {
        faults.push(format!("the level taken out posed {posed} points"));
    }
    if format!("{:?}", counted.answer) != format!("{:?}", solve(&before, &whole(1))) {
        faults.push("the level taken out: answered otherwise than the solve door".to_owned());
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
