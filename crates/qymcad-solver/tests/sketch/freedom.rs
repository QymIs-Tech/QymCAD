//! THE FREEDOM OF A SKETCH COUNTED BY RANK, the same at every size: a free radius is one freedom and a radius
//! dimension takes it; a free arc has five; a rectangle drawn from its centre with the centre fixed keeps its width and
//! height and every corner moves; a point is free exactly when some motion its constraints allow moves it; a
//! constraint between two fixed points is redundant; a closed square under level, upright and equal sides neither
//! flies apart nor turns.

use core::f64::consts::FRAC_PI_2;

use qymcad_math::{Angle, Point2};
use qymcad_solver::sketch::{
    Diagnosis, DiagnosisMemo, DistanceAxis, Freedom, LineKeys, PointKey, Role, SketchResult, SolverConstraint,
    diagnose, diagnose_standing, freedom_taken, solve,
};

use crate::fixtures::{PLACES, Place, Sketch, moved_to, whole};

/// The diagnosis of the sketch at its solution.
fn solved_diagnosis(s: &Sketch) -> Diagnosis {
    let solution = solve(&s.problem, &whole(1));
    diagnose(&s.problem, &solution, &mut DiagnosisMemo::default())
}

/// The placement `scale` times the size of the plain one.
fn scaled(scale: f64) -> Place {
    Place { name: "scaled", scale, shift: 0.0 }
}

/// The four corners of a rectangle as the rectangle tool lays them, every side held at its turn by a row of the
/// figure, bottom left first, counter-clockwise.
fn rectangle(s: &mut Sketch, corners: [Point2; 4]) -> [PointKey; 4] {
    let keys = corners.map(|corner| s.free(corner));
    let level = Angle::degrees(0.0);
    let upright = Angle::radians(FRAC_PI_2);
    let side = |k: usize, angle: Angle| SolverConstraint::Orientation {
        side: LineKeys { from: keys[k], to: keys[(k + 1) % 4] },
        angle,
    };
    s.with_role(side(0, level), Role::Intrinsic);
    s.with_role(side(1, upright), Role::Intrinsic);
    s.with_role(
        SolverConstraint::Orientation { side: LineKeys { from: keys[3], to: keys[2] }, angle: level },
        Role::Intrinsic,
    );
    s.with_role(
        SolverConstraint::Orientation { side: LineKeys { from: keys[0], to: keys[3] }, angle: upright },
        Role::Intrinsic,
    );
    keys
}

/// A 30 x 20 rectangle with one corner fixed and its width laid: one freedom left, the height.
fn dimensioned_rectangle(place: Place) -> Sketch {
    let mut s = Sketch::new(place);
    let anchor = s.fixed(Point2 { x: 0.0, y: 0.0 });
    let rest =
        [s.free(Point2 { x: 30.0, y: 0.0 }), s.free(Point2 { x: 30.0, y: 20.0 }), s.free(Point2 { x: 0.0, y: 20.0 })];
    let keys = [anchor, rest[0], rest[1], rest[2]];
    for k in 0..4 {
        let side = LineKeys { from: keys[k], to: keys[(k + 1) % 4] };
        let constraint = if k % 2 == 0 { SolverConstraint::Horizontal(side) } else { SolverConstraint::Vertical(side) };
        s.hold(constraint);
    }
    let value = s.length(30.0);
    s.hold(SolverConstraint::Distance {
        between: LineKeys { from: anchor, to: rest[0] },
        along: DistanceAxis::Direct,
        value,
    });
    s
}

/// Two lines held parallel and equal, the first fixed, and a circle of radius 7 touching the first: the rows of the
/// parallel and the equal scale with the square of a length, the tangency with a length.
fn parallelogram_with_a_tangency(place: Place) -> Sketch {
    let mut s = Sketch::new(place);
    let first = LineKeys { from: s.fixed(Point2 { x: 0.0, y: 0.0 }), to: s.fixed(Point2 { x: 30.0, y: 0.0 }) };
    let second = LineKeys { from: s.free(Point2 { x: 5.0, y: 15.0 }), to: s.free(Point2 { x: 36.0, y: 15.0 }) };
    let centre = s.free(Point2 { x: 15.0, y: 7.0 });
    s.radius(centre, 7.0);
    s.hold(SolverConstraint::Parallel { first, second });
    s.hold(SolverConstraint::EqualLength { first, second });
    s.hold(SolverConstraint::TangentLine { line: first, centre });
    s
}

#[test]
fn the_freedom_is_the_same_at_a_thousandth_and_a_thousand_times_the_size() {
    let mut failures = Vec::new();
    let rectangle_plain = solved_diagnosis(&dimensioned_rectangle(PLACES[0])).freedom;
    if rectangle_plain != (Freedom { free: 1, redundant: 0 }) {
        failures.push(format!("a dimensioned rectangle: {rectangle_plain:?}, wants one free and none redundant"));
    }
    let parallelogram_plain = solved_diagnosis(&parallelogram_with_a_tangency(PLACES[0])).freedom;
    if parallelogram_plain != (Freedom { free: 4, redundant: 0 }) {
        failures.push(format!("a parallelogram with a tangency: {parallelogram_plain:?}, wants four free"));
    }
    for scale in [1e-3, 1e3] {
        let rect = solved_diagnosis(&dimensioned_rectangle(scaled(scale))).freedom;
        if rect != rectangle_plain {
            failures.push(format!("the rectangle x{scale}: {rect:?}, plain {rectangle_plain:?}"));
        }
        let para = solved_diagnosis(&parallelogram_with_a_tangency(scaled(scale))).freedom;
        if para != parallelogram_plain {
            failures.push(format!("the parallelogram x{scale}: {para:?}, plain {parallelogram_plain:?}"));
        }
    }
    assert!(failures.is_empty(), "the freedom depends on the size:\n  {}", failures.join("\n  "));
}

#[test]
fn two_points_have_four_freedoms_none_when_fixed_and_a_tie_between_fixed_ones_is_redundant() {
    let mut loose = Sketch::new(PLACES[0]);
    loose.free(Point2 { x: 0.0, y: 0.0 });
    loose.free(Point2 { x: 10.0, y: 0.0 });
    assert_eq!(solved_diagnosis(&loose).freedom, Freedom { free: 4, redundant: 0 });

    let mut held = Sketch::new(PLACES[0]);
    let start = held.fixed(Point2 { x: 0.0, y: 0.0 });
    let end = held.fixed(Point2 { x: 10.0, y: 0.0 });
    assert_eq!(solved_diagnosis(&held).freedom, Freedom { free: 0, redundant: 0 });
    let level = held.hold(SolverConstraint::Horizontal(LineKeys { from: start, to: end }));
    let diagnosis = solved_diagnosis(&held);
    assert_eq!(diagnosis.freedom.free, 0, "still nothing free");
    assert!(diagnosis.freedom.redundant >= 1, "a level line between two fixed points is redundant: {diagnosis:?}");
    assert!(diagnosis.redundant.contains(&level), "the level line is named: {:?}", diagnosis.redundant);
}

#[test]
fn a_point_is_free_exactly_when_something_can_move_it() {
    let mut loose = Sketch::new(PLACES[0]);
    let start = loose.free(Point2 { x: 0.0, y: 0.0 });
    let end = loose.free(Point2 { x: 30.0, y: 0.0 });
    assert_eq!(solved_diagnosis(&loose).free_points, vec![start, end], "both ends of a free line are free");

    let mut anchored = Sketch::new(PLACES[0]);
    anchored.fixed(Point2 { x: 0.0, y: 0.0 });
    let end = anchored.free(Point2 { x: 30.0, y: 0.0 });
    assert_eq!(solved_diagnosis(&anchored).free_points, vec![end], "a line with one end fixed has the other free");
}

#[test]
fn a_free_radius_is_one_freedom_and_a_radius_dimension_takes_it() {
    let mut s = Sketch::new(PLACES[0]);
    let centre = s.fixed(Point2 { x: 5.0, y: 5.0 });
    s.radius(centre, 10.0);
    let diagnosis = solved_diagnosis(&s);
    assert_eq!(diagnosis.freedom.free, 1, "the radius is free");
    assert!(!diagnosis.free_points.contains(&centre), "a fixed centre is shown free: {:?}", diagnosis.free_points);
    let value = s.length(5.0);
    s.hold(SolverConstraint::Radius { centre, value });
    assert_eq!(solved_diagnosis(&s).freedom, Freedom { free: 0, redundant: 0 }, "a sized circle on a fixed centre");
}

/// A plain arc: its centre, its two ends and its radius, both ends held on its circle by the rows of the arc.
fn plain_arc(s: &mut Sketch) -> PointKey {
    let centre = s.free(Point2 { x: 0.0, y: 0.0 });
    let start = s.free(Point2 { x: 10.0, y: 0.0 });
    let end = s.free(Point2 { x: 0.0, y: 10.0 });
    s.radius(centre, 10.0);
    for point in [start, end] {
        s.with_role(SolverConstraint::PointOnCircle { point, centre }, Role::Intrinsic);
    }
    centre
}

#[test]
fn a_free_arc_has_five_freedoms_and_a_radius_dimension_takes_one() {
    let mut s = Sketch::new(PLACES[0]);
    let centre = plain_arc(&mut s);
    assert_eq!(solved_diagnosis(&s).freedom, Freedom { free: 5, redundant: 0 }, "a free arc");
    let value = s.length(15.0);
    let radius = s.hold(SolverConstraint::Radius { centre, value });
    let solution = solve(&s.problem, &whole(1));
    let SketchResult::Solved { geometry } = solution.result() else { panic!("{:?}", solution.verdict()) };
    assert!((geometry.radii[0].mm - 15.0).abs() < 1e-9, "the arc took radius {}", geometry.radii[0].mm);
    let diagnosis = diagnose(&s.problem, &solution, &mut DiagnosisMemo::default());
    assert_eq!(diagnosis.freedom, Freedom { free: 4, redundant: 0 }, "the radius took one freedom, nothing redundant");
    let solved = moved_to(&s.problem, &geometry.points, &geometry.radii);
    assert_eq!(freedom_taken(&solved, radius), 1, "a dimension takes exactly one freedom");
}

/// A 40 x 30 rectangle drawn from its centre, the centre fixed.
fn rectangle_about_a_fixed_centre(s: &mut Sketch) -> [PointKey; 4] {
    let corners = rectangle(
        s,
        [
            Point2 { x: -20.0, y: -15.0 },
            Point2 { x: 20.0, y: -15.0 },
            Point2 { x: 20.0, y: 15.0 },
            Point2 { x: -20.0, y: 15.0 },
        ],
    );
    let centre = s.fixed(Point2 { x: 0.0, y: 0.0 });
    s.with_role(
        SolverConstraint::Midpoint { point: centre, of: LineKeys { from: corners[0], to: corners[2] } },
        Role::Intrinsic,
    );
    corners
}

/// Reported behaviour: a rectangle drawn from its centre, its centre fixed, read "Degrees of freedom: 2" with one
/// corner drawn held and three free, though the width and the height move all four.
#[test]
fn a_rectangle_about_a_fixed_centre_has_four_free_corners_until_its_sizes_are_laid() {
    let mut s = Sketch::new(PLACES[0]);
    let corners = rectangle_about_a_fixed_centre(&mut s);
    let diagnosis = solved_diagnosis(&s);
    assert_eq!(diagnosis.freedom, Freedom { free: 2, redundant: 0 }, "the width and the height are left");
    assert_eq!(diagnosis.free_points, corners.to_vec(), "every corner moves with the width or the height");
    let width = s.length(40.0);
    s.hold(SolverConstraint::Distance {
        between: LineKeys { from: corners[0], to: corners[1] },
        along: DistanceAxis::Direct,
        value: width,
    });
    let height = s.length(30.0);
    s.hold(SolverConstraint::Distance {
        between: LineKeys { from: corners[1], to: corners[2] },
        along: DistanceAxis::Direct,
        value: height,
    });
    let sized = solved_diagnosis(&s);
    assert_eq!(sized.freedom, Freedom { free: 0, redundant: 0 }, "a rectangle sized about a fixed centre is defined");
    assert!(sized.free_points.is_empty(), "a defined rectangle shows a free corner: {:?}", sized.free_points);
}

/// The free points do not depend on the order the rows are eliminated in: the same rectangle with its rows reversed.
#[test]
fn the_free_points_do_not_depend_on_the_order_of_the_rows() {
    let mut s = Sketch::new(PLACES[0]);
    let corners = rectangle_about_a_fixed_centre(&mut s);
    let mut reversed = s.problem.clone();
    reversed.constraints.reverse();
    let standing = diagnose_standing(&reversed, &mut DiagnosisMemo::default());
    assert_eq!(standing.free_points, corners.to_vec(), "reversed rows: {:?}", standing.free_points);
    assert_eq!(standing.freedom.free, 2);
}

/// A closed square drawn a little crooked, its bottom held level, its left side upright and its sides equal: no corner
/// travels 2 mm, nothing turns away, and the first corner stays within 1 mm of the origin.
#[test]
fn a_closed_square_under_level_upright_and_equal_stays_where_it_was_drawn() {
    let mut s = Sketch::new(PLACES[0]);
    let drawn =
        [Point2 { x: 0.0, y: 0.0 }, Point2 { x: 10.0, y: 0.3 }, Point2 { x: 9.7, y: 10.0 }, Point2 { x: 0.2, y: 9.8 }];
    let corners = drawn.map(|corner| s.free(corner));
    s.hold(SolverConstraint::Horizontal(LineKeys { from: corners[0], to: corners[1] }));
    s.hold(SolverConstraint::Vertical(LineKeys { from: corners[0], to: corners[3] }));
    let bottom = LineKeys { from: corners[0], to: corners[1] };
    s.hold(SolverConstraint::EqualLength { first: bottom, second: LineKeys { from: corners[0], to: corners[3] } });
    let solution = solve(&s.problem, &whole(1));
    let (SketchResult::Solved { geometry } | SketchResult::Unsolved { best: geometry, .. }) = solution.result();
    let mut failures = Vec::new();
    for (k, start) in drawn.iter().enumerate() {
        let travel = geometry.points[k].distance(*start);
        if travel >= 2.0 {
            failures.push(format!("corner {k} travelled {travel:.2} from {start:?} to {:?}", geometry.points[k]));
        }
    }
    let first = geometry.points[0];
    if first.x.abs() >= 1.0 || first.y.abs() >= 1.0 {
        failures.push(format!("the first corner left the origin for {first:?}"));
    }
    assert!(failures.is_empty(), "the square flew apart:\n  {}", failures.join("\n  "));
}

/// A HORIZONTAL ON A LINE HELD VERTICAL TAKES NO FREEDOM: a line from (0, 0) to (0, 2) held vertical and 2 long, free
/// to move as a whole, a trial Horizontal on it conflicts with the sketch and takes no freedom of it. Read by a forward
/// step the rank left h / 2L = 2.5e-7 in the columns along X the length does not move, above the share a lone column
/// is read against, and counted the Horizontal as a freedom taken, as the released program did on `propeller.qcad`.
#[test]
fn a_horizontal_on_a_line_held_vertical_takes_no_freedom() {
    let mut s = Sketch::new(PLACES[0]);
    let from = s.free(Point2 { x: 0.0, y: 0.0 });
    let to = s.free(Point2 { x: 0.0, y: 2.0 });
    let line = LineKeys { from, to };
    s.hold(SolverConstraint::Vertical(line));
    let value = s.length(2.0);
    s.hold(SolverConstraint::Distance { between: line, along: DistanceAxis::Direct, value });
    let level = s.hold(SolverConstraint::Horizontal(line));
    assert_eq!(freedom_taken(&s.problem, level), 0, "a Horizontal on a line held vertical");
}

/// A sketch and the keys of the constraints laid a second time in it.
struct HeldTwice {
    sketch: Sketch,
    twice: Vec<qymcad_solver::sketch::ConstraintKey>,
}

/// A zigzag of `lines` lines, each joined to the next at a shared point and held level - one part - every other line
/// held level twice:
/// the keys of the second levels, redundant with the first.
fn zigzag_held_twice(lines: u32) -> HeldTwice {
    let place = PLACES[0];
    let mut s = Sketch::new(place);
    let mut points = vec![s.free(place.at(Point2 { x: 0.0, y: 0.0 }))];
    for k in 1..=lines {
        let x = f64::from(k) * 10.0;
        let y = if k % 2 == 0 { 0.0 } else { 5.0 };
        points.push(s.free(place.at(Point2 { x, y })));
    }
    let mut twice = Vec::new();
    for (k, pair) in points.windows(2).enumerate() {
        let line = LineKeys { from: pair[0], to: pair[1] };
        let _once = s.hold(SolverConstraint::Horizontal(line));
        if k % 2 == 0 {
            twice.push(s.hold(SolverConstraint::Horizontal(line)));
        }
    }
    HeldTwice { sketch: s, twice }
}

/// THE REDUNDANT CONSTRAINTS OF ONE PART ARE READ OFF ONE ELIMINATION: a zigzag of lines joined into one part, every
/// other line held level twice, says every level of a pair redundant and no other constraint, and the work of its
/// diagnosis grows with the part, not with the part times its redundant constraints: a grill of 521 rows, 237 of its
/// constraints redundant, is diagnosed in 7 ms.
#[test]
fn the_redundant_constraints_of_one_part_are_read_off_one_elimination() {
    use qymcad_math::work::WorkKind;
    let mut faults = Vec::new();
    let mut work = Vec::new();
    for lines in [40_u32, 400] {
        let HeldTwice { sketch, twice } = zigzag_held_twice(lines);
        let counted = qymcad_math::work::counted(|| diagnose_standing(&sketch.problem, &mut DiagnosisMemo::default()));
        let redundant = &counted.answer.redundant;
        if redundant.len() != 2 * twice.len() || twice.iter().any(|k| !redundant.contains(k)) {
            faults.push(format!("{lines} lines: {} redundant, {} levels laid twice", redundant.len(), twice.len()));
        }
        work.push(counted.work.of(WorkKind::EntryEliminated));
    }
    if let [few, many] = work[..]
        && many > 20 * few.max(1)
    {
        faults.push(format!("the diagnosis of 400 lines eliminated {many} entries against {few} of 40"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
