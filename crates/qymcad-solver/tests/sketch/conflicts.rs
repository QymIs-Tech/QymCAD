//! A CONFLICT, A REDUNDANCY AND A RESIDUAL ARE THREE ANSWERS. Two dimensions that contradict are a conflict naming
//! both and nothing else; a dimension the sketch already holds is redundant and takes no freedom; a single dimension
//! not met yet is a residual a solve removes, never a conflict; a reference dimension never conflicts; the rows of the
//! curves themselves belong to the system the conflict is looked for in; each answer is the same at a hundredth and a
//! thousand times the size; a slot and a rounded corner, whose tangencies a rank used to take for redundant, show
//! nothing.

use qymcad_curve2::Winding;
use qymcad_math::{Angle, Length, Point2};
use qymcad_solver::sketch::{
    ArcKeys, ConstraintKey, Diagnosis, DiagnosisMemo, DistanceAxis, LineKeys, PointKey, Rim, RimSide, Role,
    SketchProblem, SketchResult, SolveVerdict, SolverConstraint, conflicts_standing, diagnose, freedom_taken,
    residuals, residuals_standing, solve,
};

use crate::fixtures::{PLACES, Place, Sketch, moved_to, whole};

fn direct(between: LineKeys, value: Length) -> SolverConstraint {
    SolverConstraint::Distance { between, along: DistanceAxis::Direct, value }
}

fn solved_diagnosis(problem: &SketchProblem) -> Diagnosis {
    diagnose(problem, &solve(problem, &whole(1)), &mut DiagnosisMemo::default())
}

/// Every constraint any conflict of the diagnosis names.
fn in_conflict(diagnosis: &Diagnosis) -> Vec<ConstraintKey> {
    let mut keys: Vec<ConstraintKey> = diagnosis.conflicts.iter().flat_map(|c| c.constraints.clone()).collect();
    keys.sort_unstable();
    keys.dedup();
    keys
}

/// A line from a fixed start, drawn 30 long and held level: what every case of the dimensions is laid on.
struct Level {
    sketch: Sketch,
    between: LineKeys,
    holding: ConstraintKey,
}

fn level_line() -> Level {
    let mut sketch = Sketch::new(PLACES[0]);
    let between =
        LineKeys { from: sketch.fixed(Point2 { x: 0.0, y: 0.0 }), to: sketch.free(Point2 { x: 30.0, y: 0.0 }) };
    let level = sketch.hold(SolverConstraint::Horizontal(between));
    Level { sketch, between, holding: level }
}

#[test]
fn two_contradicting_dimensions_are_both_named_and_the_level_is_not() {
    let Level { mut sketch, between, holding: level } = level_line();
    let thirty = sketch.hold(direct(between, Length::mm(30.0)));
    let fifty = sketch.hold(direct(between, Length::mm(50.0)));
    let solution = solve(&sketch.problem, &whole(1));
    let diagnosis = diagnose(&sketch.problem, &solution, &mut DiagnosisMemo::default());
    let named = in_conflict(&diagnosis);
    assert!(named.contains(&thirty) && named.contains(&fifty), "both dimensions are named: {named:?}");
    assert!(!named.contains(&level), "the level line does not contradict them: {named:?}");
    let all = residuals(&sketch.problem, &solution);
    let residual_of = |key: ConstraintKey| all.iter().find(|r| r.key == key).map(|r| r.residual);
    assert!(residual_of(level).is_some_and(|r| r < 1e-6), "the level line holds: {:?}", residual_of(level));
    let worst = residual_of(thirty).unwrap_or(0.0).max(residual_of(fifty).unwrap_or(0.0));
    assert!(worst > 1e-3, "one of the two dimensions is left unmet: {worst:.3e}");
}

#[test]
fn a_consistent_sketch_and_a_reference_dimension_flag_nothing() {
    let Level { mut sketch, between, .. } = level_line();
    sketch.hold(direct(between, Length::mm(42.0)));
    let solution = solve(&sketch.problem, &whole(1));
    let diagnosis = diagnose(&sketch.problem, &solution, &mut DiagnosisMemo::default());
    assert!(diagnosis.conflicts.is_empty(), "a consistent sketch conflicts: {:?}", diagnosis.conflicts);
    let worst = residuals(&sketch.problem, &solution).iter().map(|r| r.residual).fold(0.0, f64::max);
    assert!(worst < 1e-7, "every constraint holds: {worst:.3e}");
    sketch.with_role(direct(between, Length::mm(999.0)), Role::Reference);
    let with_reference = solved_diagnosis(&sketch.problem);
    assert!(with_reference.conflicts.is_empty(), "a reference dimension conflicts: {:?}", with_reference.conflicts);
    assert!(with_reference.redundant.is_empty(), "a reference dimension is redundant: {:?}", with_reference.redundant);
}

/// A level line, upright line and a length on one segment: the conflict holds a geometric constraint, not only the
/// dimension, and taking out any member of it leaves a sketch with no conflict.
#[test]
fn geometric_constraints_conflict_too_and_any_member_taken_out_ends_it() {
    let make = || {
        let mut s = Sketch::new(PLACES[0]);
        let between = LineKeys { from: s.fixed(Point2 { x: 0.0, y: 0.0 }), to: s.free(Point2 { x: 30.0, y: 0.0 }) };
        let length = s.hold(direct(between, Length::mm(30.0)));
        s.hold(SolverConstraint::Horizontal(between));
        s.hold(SolverConstraint::Vertical(between));
        BuiltConflict { problem: s.problem, length }
    };
    let built = make();
    let named = in_conflict(&solved_diagnosis(&built.problem));
    assert!(!named.is_empty(), "a conflict is found");
    assert!(named.iter().any(|k| *k != built.length), "the set holds a geometric constraint: {named:?}");
    for member in &named {
        let mut fewer = make().problem;
        fewer.constraints.retain(|c| c.key != *member);
        let left = solved_diagnosis(&fewer);
        assert!(left.conflicts.is_empty(), "without {member:?} the conflict stays: {:?}", left.conflicts);
    }
}

/// A problem and the key of its dimension.
struct BuiltConflict {
    problem: SketchProblem,
    length: ConstraintKey,
}

/// The radius of an arc laid twice, 10 and 25, as distances from its centre to its start: both are named, and no row
/// the arc holds itself by is.
#[test]
fn the_rows_of_an_arc_are_part_of_the_system_a_conflict_is_looked_for_in() {
    let mut s = Sketch::new(PLACES[0]);
    let centre = s.fixed(Point2 { x: 0.0, y: 0.0 });
    let start = s.free(Point2 { x: 10.0, y: 0.0 });
    let end = s.free(Point2 { x: 0.0, y: 10.0 });
    s.radius(centre, 10.0);
    let mut own = Vec::new();
    for point in [start, end] {
        own.push(s.with_role(SolverConstraint::PointOnCircle { point, centre }, Role::Intrinsic));
    }
    let ten = s.hold(direct(LineKeys { from: centre, to: start }, Length::mm(10.0)));
    let twenty_five = s.hold(direct(LineKeys { from: centre, to: start }, Length::mm(25.0)));
    let named = in_conflict(&solved_diagnosis(&s.problem));
    assert!(named.contains(&ten) && named.contains(&twenty_five), "both radii are named: {named:?}");
    assert!(own.iter().all(|k| !named.contains(k)), "a row of the arc leaks into the conflict: {named:?}");
}

/// The dimension of 50 made a reference: the conflict ends and the line follows the dimension of 30 exactly, not a
/// compromise of the two.
#[test]
fn a_conflicting_dimension_made_a_reference_ends_the_conflict() {
    let Level { mut sketch, between, .. } = level_line();
    sketch.hold(direct(between, Length::mm(30.0)));
    sketch.with_role(direct(between, Length::mm(50.0)), Role::Reference);
    let solution = solve(&sketch.problem, &whole(1));
    let diagnosis = diagnose(&sketch.problem, &solution, &mut DiagnosisMemo::default());
    assert!(diagnosis.conflicts.is_empty(), "the reference still conflicts: {:?}", diagnosis.conflicts);
    let SketchResult::Solved { geometry } = solution.result() else { panic!("{:?}", solution.verdict()) };
    let length = geometry.points[0].distance(geometry.points[1]);
    assert!((length - 30.0).abs() < 1e-6, "the line is {length}, the driving dimension 30");
}

fn scaled(scale: f64) -> Place {
    Place { name: "scaled", scale, shift: 0.0 }
}

/// A free line drawn 10 long at some size, with a dimension on it.
struct Dimensioned {
    sketch: Sketch,
    between: LineKeys,
}

/// The scale a line is drawn at and the length its dimension asks, mm before the scale.
#[derive(Clone, Copy)]
struct Asked {
    scale: f64,
    mm: f64,
}

/// A free line drawn 10 long at `scale`, with a dimension of `mm` (scaled) on it.
fn dimensioned(asked: Asked) -> Dimensioned {
    let Asked { scale, mm } = asked;
    let mut sketch = Sketch::new(scaled(scale));
    let between =
        LineKeys { from: sketch.free(Point2 { x: 0.0, y: 0.0 }), to: sketch.free(Point2 { x: 10.0, y: 0.0 }) };
    let value = sketch.length(mm);
    sketch.hold(direct(between, value));
    Dimensioned { sketch, between }
}

#[test]
fn conflicts_and_residuals_are_told_apart_at_any_size() {
    let mut failures = Vec::new();
    for scale in [1e-3, 1.0, 1e3] {
        let Dimensioned { sketch: mut argued, between } = dimensioned(Asked { scale, mm: 10.0 });
        let twelve = argued.length(12.0);
        argued.hold(direct(between, twelve));
        let named = in_conflict(&solved_diagnosis(&argued.problem));
        if named.len() < 2 {
            failures.push(format!("x{scale}: 10 and 12 conflict, named {named:?}"));
        }
        let unmet = dimensioned(Asked { scale, mm: 12.0 }).sketch;
        let standing = conflicts_standing(&unmet.problem, &mut DiagnosisMemo::default());
        if !standing.conflicts.is_empty() {
            failures.push(format!("x{scale}: a single unmet dimension conflicts: {:?}", standing.conflicts));
        }
        let before = residuals_standing(&unmet.problem).iter().map(|r| r.residual).fold(0.0, f64::max);
        if before <= 0.5 * scale {
            failures.push(format!("x{scale}: the unmet dimension reads a residual of {before:.3e} before the solve"));
        }
        let solution = solve(&unmet.problem, &whole(1));
        let after = residuals(&unmet.problem, &solution).iter().map(|r| r.residual).fold(0.0, f64::max);
        if after >= 1e-6 * scale.max(1.0) {
            failures.push(format!("x{scale}: the solve leaves a residual of {after:.3e}"));
        }
        let met = dimensioned(Asked { scale, mm: 10.0 }).sketch;
        let met_diagnosis = solved_diagnosis(&met.problem);
        if !met_diagnosis.conflicts.is_empty() || !met_diagnosis.redundant.is_empty() {
            failures.push(format!("x{scale}: a met dimension is flagged: {met_diagnosis:?}"));
        }
    }
    assert!(failures.is_empty(), "the three answers mixed:\n  {}", failures.join("\n  "));
}

/// An upright from a fixed point, 10 long, and its free end asked to stand on another fixed point 5 to the right: no
/// placement holds all three, and the solve names the conflict; changed to a consistent 15 the end goes up along the
/// upright with no residual.
#[test]
fn an_upright_pulled_aside_is_a_conflict_and_a_new_length_along_it_is_not() {
    let mut s = Sketch::new(PLACES[0]);
    let foot = s.fixed(Point2 { x: 0.0, y: 0.0 });
    let top = s.free(Point2 { x: 0.0, y: 10.0 });
    let aside = s.fixed(Point2 { x: 5.0, y: 10.0 });
    s.hold(SolverConstraint::Vertical(LineKeys { from: foot, to: top }));
    s.hold(direct(LineKeys { from: foot, to: top }, Length::mm(10.0)));
    s.hold(direct(LineKeys { from: top, to: aside }, Length::mm(0.0)));
    let argued = solve(&s.problem, &whole(1));
    assert!(!matches!(argued.verdict(), SolveVerdict::Solved), "{:?}", argued.verdict());
    let diagnosis = diagnose(&s.problem, &argued, &mut DiagnosisMemo::default());
    assert!(!diagnosis.conflicts.is_empty(), "the conflict is named");

    let mut longer = Sketch::new(PLACES[0]);
    let foot = longer.fixed(Point2 { x: 0.0, y: 0.0 });
    let top = longer.free(Point2 { x: 0.0, y: 10.0 });
    longer.hold(SolverConstraint::Vertical(LineKeys { from: foot, to: top }));
    longer.hold(direct(LineKeys { from: foot, to: top }, Length::mm(15.0)));
    let solution = solve(&longer.problem, &whole(1));
    let SketchResult::Solved { geometry } = solution.result() else { panic!("{:?}", solution.verdict()) };
    let end = geometry.points[1];
    assert!(end.x.abs() < 1e-6 && (end.y - 15.0).abs() < 1e-6, "the end went up along the upright: {end:?}");
}

/// A dimension between two fixed points, a second equal dimension on a free line, a repeated level line, an arc length
/// on an arc held at every point, a second radius tied by equal radii: each is redundant and takes no freedom; an
/// agreeing repeated dimension is no conflict.
#[test]
fn a_constraint_the_sketch_already_holds_is_redundant_and_takes_nothing() {
    let mut failures = Vec::new();
    for redundant in redundant_cases() {
        let solution = solve(&redundant.problem, &whole(1));
        let diagnosis = diagnose(&redundant.problem, &solution, &mut DiagnosisMemo::default());
        if !diagnosis.redundant.contains(&redundant.key) {
            failures.push(format!("{}: not named redundant: {:?}", redundant.name, diagnosis.redundant));
        }
        if !diagnosis.conflicts.is_empty() {
            failures.push(format!("{}: conflicts {:?}", redundant.name, diagnosis.conflicts));
        }
        let (SketchResult::Solved { geometry } | SketchResult::Unsolved { best: geometry, .. }) = solution.result();
        let solved = moved_to(&redundant.problem, &geometry.points, &geometry.radii);
        let took = freedom_taken(&solved, redundant.key);
        if took != 0 {
            failures.push(format!("{}: takes {took} freedoms", redundant.name));
        }
    }
    assert!(failures.is_empty(), "redundant constraints:\n  {}", failures.join("\n  "));
}

/// A sketch and the constraint in it that the rest already holds.
struct Redundant {
    name: &'static str,
    problem: SketchProblem,
    key: ConstraintKey,
}

fn redundant_cases() -> Vec<Redundant> {
    let mut cases = Vec::new();

    let mut fixed = Sketch::new(PLACES[0]);
    let between =
        LineKeys { from: fixed.fixed(Point2 { x: 0.0, y: 0.0 }), to: fixed.fixed(Point2 { x: 10.0, y: 0.0 }) };
    let key = fixed.hold(direct(between, Length::mm(10.0)));
    cases.push(Redundant { name: "a dimension between two fixed points", problem: fixed.problem, key });

    let Level { mut sketch, between, .. } = level_line();
    sketch.hold(direct(between, Length::mm(30.0)));
    let key = sketch.hold(direct(between, Length::mm(30.0)));
    cases.push(Redundant { name: "an agreeing second dimension", problem: sketch.problem, key });

    let mut repeated = Sketch::new(PLACES[0]);
    let between =
        LineKeys { from: repeated.free(Point2 { x: 0.0, y: 0.0 }), to: repeated.free(Point2 { x: 10.0, y: 0.0 }) };
    repeated.hold(SolverConstraint::Horizontal(between));
    let key = repeated.hold(SolverConstraint::Horizontal(between));
    cases.push(Redundant { name: "a repeated level line", problem: repeated.problem, key });

    let mut held_arc = Sketch::new(PLACES[0]);
    let arc = ArcKeys {
        centre: held_arc.fixed(Point2 { x: 0.0, y: 0.0 }),
        start: held_arc.fixed(Point2 { x: 10.0, y: 0.0 }),
        end: held_arc.fixed(Point2 { x: 0.0, y: 10.0 }),
        winding: Winding::CounterClockwise,
    };
    held_arc.radius(arc.centre, 10.0);
    for point in [arc.start, arc.end] {
        held_arc.with_role(SolverConstraint::PointOnCircle { point, centre: arc.centre }, Role::Intrinsic);
    }
    let length = Length::mm(10.0 * core::f64::consts::FRAC_PI_2);
    let key = held_arc.hold(SolverConstraint::ArcLength { arc, value: length });
    cases.push(Redundant { name: "an arc length on an arc held at every point", problem: held_arc.problem, key });

    let mut equal = Sketch::new(PLACES[0]);
    let first = equal.fixed(Point2 { x: 0.0, y: 0.0 });
    let second = equal.fixed(Point2 { x: 40.0, y: 0.0 });
    equal.radius(first, 10.0);
    equal.radius(second, 10.0);
    equal.hold(SolverConstraint::EqualRadius { first, second });
    equal.hold(SolverConstraint::Radius { centre: first, value: Length::mm(10.0) });
    let key = equal.hold(SolverConstraint::Radius { centre: second, value: Length::mm(10.0) });
    cases.push(Redundant { name: "a second radius tied by equal radii", problem: equal.problem, key });
    cases
}

/// Two circles of radius 10 on fixed centres 40 apart, sized, and a rim gap of 999 between them: the gap is named in
/// the conflict.
#[test]
fn an_edge_distance_the_geometry_cannot_meet_is_named() {
    let mut s = Sketch::new(PLACES[0]);
    let first = s.fixed(Point2 { x: 0.0, y: 0.0 });
    let second = s.fixed(Point2 { x: 40.0, y: 0.0 });
    for centre in [first, second] {
        s.radius(centre, 10.0);
        s.hold(SolverConstraint::Radius { centre, value: Length::mm(10.0) });
    }
    let gap = s.hold(SolverConstraint::EdgeDistance {
        first: Rim { centre: first, side: RimSide::Near },
        second: Rim { centre: second, side: RimSide::Near },
        value: Length::mm(999.0),
    });
    let named = in_conflict(&solved_diagnosis(&s.problem));
    assert!(named.contains(&gap), "the impossible rim gap is not named: {named:?}");
}

/// A 50 x 30 rectangle sized by its sides, with a diagonal of 10 laid on it: the geometry cannot take it, and the solve
/// is not taken as solved, as the released program refused such a value in words (`sketch_dimensions.rs`, a value the
/// geometry cannot take either holds or is refused). Two lines at 45 deg by a dimension, then made parallel: not
/// solved either, as the released sketch took such a parallel back
/// (`a_constraint_the_sketch_cannot_meet_is_taken_back.rs`).
#[test]
fn a_diagonal_against_a_side_and_an_angle_against_a_parallel_are_not_solved() {
    let mut rect = Sketch::new(PLACES[0]);
    let corners = [
        rect.fixed(Point2 { x: 0.0, y: 0.0 }),
        rect.free(Point2 { x: 50.0, y: 0.0 }),
        rect.free(Point2 { x: 50.0, y: 30.0 }),
        rect.free(Point2 { x: 0.0, y: 30.0 }),
    ];
    for k in 0..4 {
        let side = LineKeys { from: corners[k], to: corners[(k + 1) % 4] };
        rect.hold(if k % 2 == 0 { SolverConstraint::Horizontal(side) } else { SolverConstraint::Vertical(side) });
    }
    rect.hold(direct(LineKeys { from: corners[0], to: corners[1] }, Length::mm(50.0)));
    let _diagonal = rect.hold(direct(LineKeys { from: corners[0], to: corners[2] }, Length::mm(10.0)));
    let solved = solve(&rect.problem, &whole(1));
    let refused = matches!(solved.result(), SketchResult::Unsolved { .. });
    assert!(refused, "a diagonal of 10 across a side of 50 is taken as solved: {:?}", solved.result());

    let mut pair = Sketch::new(PLACES[0]);
    let first = LineKeys { from: pair.fixed(Point2 { x: 0.0, y: 0.0 }), to: pair.fixed(Point2 { x: 20.0, y: 0.0 }) };
    let second = LineKeys { from: pair.free(Point2 { x: 0.0, y: 10.0 }), to: pair.free(Point2 { x: 14.0, y: 24.0 }) };
    let _angle = pair.hold(SolverConstraint::AngleLines { first, second, value: Angle::degrees(45.0) });
    let _parallel = pair.hold(SolverConstraint::Parallel { first, second });
    let solved = solve(&pair.problem, &whole(1));
    let refused = matches!(solved.result(), SketchResult::Unsolved { .. });
    assert!(refused, "45 deg and parallel are taken as solved: {:?}", solved.result());
}

/// A line touching a circle at an end the two share.
struct Touched {
    touching: LineKeys,
    centre: PointKey,
    end: PointKey,
}

/// The tangency a person lays, and the row the translator holds the shared end by: the radius to it square to the
/// line.
fn touch_at_an_end(s: &mut Sketch, touched: &Touched) {
    s.hold(SolverConstraint::TangentLine { line: touched.touching, centre: touched.centre });
    let square = SolverConstraint::Perpendicular {
        first: LineKeys { from: touched.centre, to: touched.end },
        second: touched.touching,
    };
    s.with_role(square, Role::Intrinsic);
}

/// A slot drawn by hand: two arcs of radius 10 about centres 40 apart and two lines touching both, the ends of the
/// arcs being the ends of the lines (each held by its radius square to the line, as the translator lays an end a line
/// touches at), and a rounded corner of radius 5 between a level and an upright line. Six and five freedoms, nothing
/// redundant: the tangencies are no redundancy. A level line held twice is still named.
#[test]
fn a_slot_and_a_rounded_corner_show_no_redundancy_and_a_real_one_is_named() {
    let mut slot = Sketch::new(PLACES[0]);
    let left = slot.free(Point2 { x: 0.0, y: 0.0 });
    let right = slot.free(Point2 { x: 40.0, y: 0.0 });
    let ends = [
        Point2 { x: 0.0, y: 10.0 },
        Point2 { x: 40.0, y: 10.0 },
        Point2 { x: 40.0, y: -10.0 },
        Point2 { x: 0.0, y: -10.0 },
    ]
    .map(|at| slot.free(at));
    for centre in [left, right] {
        slot.radius(centre, 10.0);
    }
    let top = LineKeys { from: ends[0], to: ends[1] };
    let bottom = LineKeys { from: ends[2], to: ends[3] };
    let touches = [
        Touched { touching: top, centre: left, end: ends[0] },
        Touched { touching: top, centre: right, end: ends[1] },
        Touched { touching: bottom, centre: right, end: ends[2] },
        Touched { touching: bottom, centre: left, end: ends[3] },
    ];
    for touched in &touches {
        touch_at_an_end(&mut slot, touched);
    }
    let diagnosis = solved_diagnosis(&slot.problem);
    assert!(diagnosis.redundant.is_empty(), "a slot shows redundant constraints: {:?}", diagnosis.redundant);
    assert_eq!(diagnosis.freedom.free, 6, "two centres and two radii");

    let mut corner = Sketch::new(PLACES[0]);
    let level = LineKeys { from: corner.free(Point2 { x: 20.0, y: 0.0 }), to: corner.free(Point2 { x: 5.0, y: 0.0 }) };
    let upright =
        LineKeys { from: corner.free(Point2 { x: 0.0, y: 5.0 }), to: corner.free(Point2 { x: 0.0, y: 20.0 }) };
    let centre = corner.free(Point2 { x: 5.0, y: 5.0 });
    corner.radius(centre, 5.0);
    corner.hold(SolverConstraint::Horizontal(level));
    corner.hold(SolverConstraint::Vertical(upright));
    touch_at_an_end(&mut corner, &Touched { touching: level, centre, end: level.to });
    touch_at_an_end(&mut corner, &Touched { touching: upright, centre, end: upright.from });
    let rounded = solved_diagnosis(&corner.problem);
    assert!(rounded.redundant.is_empty(), "a rounded corner shows redundant constraints: {:?}", rounded.redundant);
    assert_eq!(rounded.freedom.free, 5, "the corner, the radius and two lengths");
    let again = corner.hold(SolverConstraint::Horizontal(level));
    let real = solved_diagnosis(&corner.problem);
    assert!(real.redundant.contains(&again), "a level line held twice is not named: {:?}", real.redundant);
}
