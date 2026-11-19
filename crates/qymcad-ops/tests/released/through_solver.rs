//! EVERY EDIT THAT MOVES THE GEOMETRY OF A SKETCH ENDS AT THE SOLVER: a horizontal line turned 30 deg about its end
//! stays horizontal, as its tie holds it; a line moved from a point another line ends on takes the point along, the
//! other line following it. A point held
//! at the middle of a line, a circle's centre held upright with it, follows the line's length from 40 to 60 and takes
//! the centre along.
//!
//! Reported behaviour: a circle moved far away kept its coincidence with the origin, shown as held, and came back on
//! reopening - the edit shifted the coordinates and never asked the solver.

use qymcad_doc::{ConstraintKind, Id, SketchRec, ValueInput};
use qymcad_math::{Point2, Vec2};
use qymcad_ops::{HeldTie, ItemTransform, LineBy, Shape, Spot};

use crate::bench::{Bench, curves};
use crate::kit::{Leg, SAME, ends, lines, transformed};
use crate::ties::constrain;

/// Where a point of the sketch stands now.
fn at(bench: &Bench, sketch: Id<SketchRec>, point: Id<qymcad_doc::SketchPointRec>) -> Point2 {
    bench.sketch_held(sketch).point_at(point).expect("the point is there")
}

#[test]
fn a_horizontal_line_turned_stays_horizontal() {
    let mut bench = Bench::new("ported-solver-turned");
    let sketch = bench.sketch();
    let line =
        lines(&mut bench, sketch, &[Leg { from: Point2 { x: 10.0, y: 0.0 }, to: Point2 { x: 30.0, y: 0.0 } }])[0];
    let ends = ends(&bench.sketch_held(sketch), line);
    let level = ConstraintKind::Horizontal { first: ends.start, second: ends.end };
    bench.run(&constrain(sketch, level, HeldTie::Refused));
    let turn = ItemTransform::Rotate { about: Point2 { x: 10.0, y: 0.0 }, by: ValueInput::Literal(30.0) };
    bench.run(&transformed(sketch, vec![line], turn));
    let first = at(&bench, sketch, ends.start);
    let second = at(&bench, sketch, ends.end);
    assert!(
        (first.y - second.y).abs() < SAME,
        "the line held horizontal stands from {first:?} to {second:?} after a turn of 30 deg"
    );
}

/// A LINE MOVED FROM A POINT IT SHARES WITH A LINE LEFT BEHIND TAKES THE POINT ALONG: two lines from (10, 0) made to
/// meet there (the coincidence makes their ends one point, as two lines drawn from one point share it), the first
/// moved by (5, 3) alone - its end stands at (15, 3), and the line left behind, its end the same point, runs from there
/// to its other end, which stays at (10, 20).
#[test]
fn a_line_moved_from_a_point_it_shares_takes_the_point_along() {
    let mut bench = Bench::new("ported-solver-moved");
    let sketch = bench.sketch();
    let draw = |bench: &mut Bench, leg: Leg| {
        curves(&bench.draw(sketch, Shape::Line(LineBy { from: Spot::At(leg.from), to: Spot::At(leg.to) })))[0]
    };
    let moved = draw(&mut bench, Leg { from: Point2 { x: 10.0, y: 0.0 }, to: Point2 { x: 30.0, y: 0.0 } });
    let still = draw(&mut bench, Leg { from: Point2 { x: 10.0, y: 0.0 }, to: Point2 { x: 10.0, y: 20.0 } });
    let held = bench.sketch_held(sketch);
    let moved_end = ends(&held, moved).start;
    let still_end = ends(&held, still).start;
    assert_ne!(moved_end, still_end, "GUARD: the two lines end on points of their own");
    let tie = ConstraintKind::Coincident { first: moved_end, second: still_end };
    bench.run(&constrain(sketch, tie, HeldTie::Refused));
    bench.run(&transformed(sketch, vec![moved], ItemTransform::Move { by: Vec2 { x: 5.0, y: 3.0 } }));
    let s = bench.sketch_held(sketch);
    let mut faults = Vec::new();
    let went = ends(&s, moved).start;
    if ends(&s, still).start != went {
        faults.push("the line left behind no longer ends at the point the moved line starts at".to_owned());
    }
    let at = |point| at(&bench, sketch, point);
    if at(went).distance(Point2 { x: 15.0, y: 3.0 }) > SAME {
        faults.push(format!("the end moved stands at {:?}, not (15, 3)", at(went)));
    }
    let far = ends(&s, still).end;
    if at(far).distance(Point2 { x: 10.0, y: 20.0 }) > SAME {
        faults.push(format!("the far end of the line left behind stands at {:?}, not (10, 20)", at(far)));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_length_changed_moves_the_middle_of_a_line_and_what_is_tied_there() {
    use qymcad_doc::{DimensionValue, DistanceAxis, EntityKind, LinePoints, ValueKey};
    use qymcad_ops::{CircleBy, HeldSize};

    use crate::bench::points;
    use crate::ties::dimension;

    let mut bench = Bench::new("ported-solver-middle");
    let sketch = bench.sketch();
    let line = lines(&mut bench, sketch, &[Leg { from: Point2::ORIGIN, to: Point2 { x: 40.0, y: 0.0 } }])[0];
    let round = curves(&bench.draw(
        sketch,
        Shape::Circle(CircleBy::Centre {
            centre: Spot::At(Point2 { x: 25.0, y: 30.0 }),
            rim: Point2 { x: 30.0, y: 30.0 },
        }),
    ))[0];
    let middle = points(&bench.draw(sketch, Shape::Point(Spot::At(Point2 { x: 20.0, y: 0.0 }))))[0];
    let held = bench.sketch_held(sketch);
    let run = ends(&held, line);
    let Some(EntityKind::Circle { centre, .. }) = held.entities.get(round).map(|e| e.kind.clone()) else {
        panic!("a circle")
    };
    bench.run(&constrain(
        sketch,
        ConstraintKind::Midpoint { point: middle, of: LinePoints { start: run.start, end: run.end } },
        HeldTie::Refused,
    ));
    bench.run(&constrain(sketch, ConstraintKind::Vertical { first: middle, second: centre }, HeldTie::Refused));
    let made = bench.run(&dimension(
        sketch,
        ConstraintKind::Distance { first: run.start, second: run.end, axis: DistanceAxis::Aligned },
        40.0,
        HeldSize::Refused,
    ));
    let length = made
        .iter()
        .find_map(|id| if let qymcad_doc::AnyId::Constraint(c) = id { Some(*c) } else { None })
        .expect("the length");
    let _longer =
        bench.set(ValueKey::Dimension(DimensionValue { sketch, constraint: length }), ValueInput::Literal(60.0));
    bench.settle();
    let from = at(&bench, sketch, run.start);
    let to = at(&bench, sketch, run.end);
    let mid = at(&bench, sketch, middle);
    let held_up = at(&bench, sketch, centre);
    assert!(from.distance(to) > 59.999, "the length did not change: {from:?} - {to:?}");
    assert!(
        mid.distance(from.lerp(to, 0.5)) < SAME && (mid.x - held_up.x).abs() < SAME,
        "the middle {mid:?} of {from:?} - {to:?}, the centre {held_up:?}"
    );
}
