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

/// A PART WITH EVERY POINT FIXED IS READ, NOT SOLVED: a level line and a sloping one held level, all their points fixed,
/// beside one free line made level - the two are answered as they stand, held and not, and the free one alone is worked.
#[test]
fn a_part_with_nothing_to_move_is_read_where_it_stands() {
    use qymcad_math::work::WorkKind;
    use qymcad_solver::sketch::LineKeys;
    let mut faults = Vec::new();
    for place in PLACES {
        for slope in [0.0, 1.0] {
            let mut sketch = Sketch::new(place);
            let from = sketch.fixed(Point2 { x: 0.0, y: 0.0 });
            let to = sketch.fixed(Point2 { x: 10.0, y: slope });
            sketch.hold(SolverConstraint::Horizontal(LineKeys { from, to }));
            let from = sketch.free(Point2 { x: 0.0, y: 20.0 });
            let to = sketch.free(Point2 { x: 10.0, y: 21.0 });
            sketch.hold(SolverConstraint::Horizontal(LineKeys { from, to }));
            let counted = qymcad_math::work::counted(|| solve(&sketch.problem, &whole(1)));
            if counted.work.of(WorkKind::PartWorked) != 1 {
                faults.push(format!("{place:?}, a slope of {slope}: {:?}", counted.work));
            }
            let holds = matches!(counted.answer.result(), qymcad_solver::sketch::SketchResult::Solved { .. });
            if holds != (slope < 0.5) {
                faults.push(format!("{place:?}, a slope of {slope}: solved {holds}"));
            }
            let now = moved_to(&sketch.problem, &counted.answer);
            if now.points[1].at != sketch.problem.points[1].at || (now.points[2].at.y - now.points[3].at.y).abs() > 1e-9
            {
                faults.push(format!("{place:?}, a slope of {slope}: {:?}", now.points));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A key of a point or a row no other in `problem` has, past every one of them.
fn fresh(problem: &SketchProblem, past: u64) -> u64 {
    let points = problem.points.iter().map(|p| p.key.raw);
    let rows = problem.constraints.iter().map(|k| k.key.raw);
    points.chain(rows).max().unwrap_or(0) + past
}

/// THE SHAPE OF A PROBLEM CHANGED UNDER A KEPT SPLIT, each step told, answers as the solve door, bit for bit, at every
/// place: a point made at the end and a row tying it to a free point; that point taken out with its row; a circle
/// made (its centre and its radius after the last ones); every point fixed, so that the parts stand by their first
/// rows, then a row laid before all of them, which moves their places.
#[test]
fn a_kept_split_told_of_points_made_and_taken_out_answers_as_the_solve_door() {
    use qymcad_solver::sketch::{KeyedConstraint, LineKeys, PointKey, PointVar, RadiusVar, Role};
    let mut faults = Vec::new();
    for place in PLACES {
        let mut layout = KeptLayout::default();
        let start = every_case(place);
        let _first = layout.solve_touched(&start, None, &whole(1));
        let first_free = start.points.iter().find(|p| p.fixed == Fixedness::Free).expect("a free point");
        let made = PointKey { raw: fresh(&start, 1) };
        let row = ConstraintKey { raw: fresh(&start, 2) };
        let mut more = start.clone();
        let at = Point2 { x: first_free.at.x + 3.0 * place.scale, y: first_free.at.y + 0.5 * place.scale };
        more.points.push(PointVar { key: made, at, fixed: Fixedness::Free });
        let level = SolverConstraint::Horizontal(LineKeys { from: first_free.key, to: made });
        more.constraints.push(KeyedConstraint { key: row, constraint: level, role: Role::Driving });
        let touched = Touched { points: std::iter::once(made).collect(), rows: std::iter::once(row).collect() };
        let what = format!("{}: a point made and tied", place.name);
        alike_touched(Touching { layout: &mut layout, problem: &more, touched: &touched, what: &what }, &mut faults);
        let what = format!("{}: the point taken out with its row", place.name);
        alike_touched(Touching { layout: &mut layout, problem: &start, touched: &touched, what: &what }, &mut faults);
        let centre = PointKey { raw: fresh(&start, 3) };
        let mut circled = start.clone();
        let at = Point2 { x: first_free.at.x - 5.0 * place.scale, y: first_free.at.y };
        circled.points.push(PointVar { key: centre, at, fixed: Fixedness::Free });
        circled.radii.push(RadiusVar { centre, value: place.length(2.0) });
        let touched = Touched { points: std::iter::once(centre).collect(), ..Touched::default() };
        let what = format!("{}: a circle made", place.name);
        alike_touched(Touching { layout: &mut layout, problem: &circled, touched: &touched, what: &what }, &mut faults);
        let mut held = start.clone();
        held.radii.clear();
        for point in &mut held.points {
            point.fixed = Fixedness::Fixed;
        }
        let mut layout = KeptLayout::default();
        let _first = layout.solve_touched(&held, None, &whole(1));
        let mut before = held.clone();
        let laid = ConstraintKey { raw: fresh(&held, 4) };
        let between = LineKeys { from: held.points[0].key, to: held.points[1].key };
        let first = KeyedConstraint { key: laid, constraint: SolverConstraint::Vertical(between), role: Role::Driving };
        before.constraints.insert(0, first);
        let touched = rows_touched(&[laid]);
        let what = format!("{}: a row laid before parts of no free point", place.name);
        alike_touched(Touching { layout: &mut layout, problem: &before, touched: &touched, what: &what }, &mut faults);
        let what = format!("{}: that row taken out", place.name);
        alike_touched(Touching { layout: &mut layout, problem: &held, touched: &touched, what: &what }, &mut faults);
    }
    assert!(faults.is_empty(), "the kept split told of points made or taken out answered otherwise: {faults:#?}");
}

/// A RECTANGLE DRAWN AMONG 2 000 RECTANGLES POSES THE POINTS IT MADE: four corners made after every point of the
/// sketch, in the empty cell after the last rectangle (within the size of the sketch), and five rows tying them, told
/// to the layout, pose the rectangle alone - at most 16 points, not the 8 000 of the sketch - and answer what the
/// solve door answers, bit for bit.
#[test]
fn a_rectangle_drawn_among_many_rectangles_poses_the_points_it_made() {
    use qymcad_math::work::WorkKind;
    use qymcad_solver::sketch::{DistanceAxis, LineKeys};
    let mut sketch = crate::kinds_of_sketches::build(crate::kinds_of_sketches::Kind::Rectangles, 2_000);
    let mut layout = KeptLayout::default();
    let _first = layout.solve_touched(&sketch.problem, None, &whole(1));
    let corners = [
        sketch.free(Point2 { x: 400.0, y: 880.0 }),
        sketch.free(Point2 { x: 409.0, y: 880.5 }),
        sketch.free(Point2 { x: 409.5, y: 886.0 }),
        sketch.free(Point2 { x: 399.8, y: 886.5 }),
    ];
    let side = |from: usize, to: usize| LineKeys { from: corners[from], to: corners[to] };
    let value = sketch.length(10.0);
    let rows = [
        sketch.hold(SolverConstraint::Horizontal(side(0, 1))),
        sketch.hold(SolverConstraint::Vertical(side(1, 2))),
        sketch.hold(SolverConstraint::Horizontal(side(2, 3))),
        sketch.hold(SolverConstraint::Vertical(side(3, 0))),
        sketch.hold(SolverConstraint::Distance { between: side(0, 1), along: DistanceAxis::Direct, value }),
    ];
    let touched = Touched { points: corners.iter().copied().collect(), rows: rows.iter().copied().collect() };
    let counted = qymcad_math::work::counted(|| layout.solve_touched(&sketch.problem, Some(&touched), &whole(1)));
    let mut faults = Vec::new();
    let posed = counted.work.of(WorkKind::PointPosed);
    if posed > 16 {
        faults.push(format!("a rectangle drawn among 2 000 posed {posed} points"));
    }
    if format!("{:?}", counted.answer) != format!("{:?}", solve(&sketch.problem, &whole(1))) {
        faults.push("the rectangle drawn: answered otherwise than the solve door".to_owned());
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
