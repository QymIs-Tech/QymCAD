//! A SIZE OF A CUT CORNER CHANGED MOVES THE CUT ALONE: every way a corner is rounded or bevelled, in a rectangle with its
//! ties and in four lines with none, each of its dimensions made larger and smaller - every point but those of the cut
//! stands where it stood, and the dimension measures what was typed. Reported behaviour: the chord of a rounding
//! changed, and the points beside it were dragged along.

use std::collections::BTreeSet;

use qymcad_doc::{
    ConstraintKind, ConstraintRec, DimensionValue, DistanceAxis, EntityKind, Id, RoundSize, SketchPointRec, SketchRec,
    Turning, ValueInput, ValueKey,
};
use qymcad_math::{Point2, Vec2};
use qymcad_ops::{ArcBy, CornerSet, CornerTool, HeldSize, Shape, Spot};
use qymcad_session::OpOutcome;

use crate::bench::{Bench, Rect};
use crate::kit::{Leg, constraint_made, corner_cut, lines, lit, point_at};
use crate::ties::dimension;

/// The square of 10 at the origin a corner of is cut.
#[derive(Clone, Copy, Debug)]
enum Square {
    /// Drawn by the rectangle, its sides held level and upright.
    Tied,
    /// Four lines sharing their ends, with no ties.
    Loose,
}

/// The corner cut.
const CORNER: Point2 = Point2 { x: 10.0, y: 0.0 };

/// How far a point beside the cut may stand from where it stood, mm.
const STILL: f64 = 1e-6;

/// Draws `square` and cuts its corner at (10, 0) with `tool`.
fn cut_square(bench: &mut Bench, square: Square, tool: CornerTool) -> Id<SketchRec> {
    let sketch = bench.sketch();
    match square {
        Square::Tied => {
            bench.rect(sketch, Rect { centre: Point2 { x: 5.0, y: 5.0 }, half: Vec2 { x: 5.0, y: 5.0 } });
        }
        Square::Loose => {
            let corners = [Point2::ORIGIN, CORNER, Point2 { x: 10.0, y: 10.0 }, Point2 { x: 0.0, y: 10.0 }];
            let sides: Vec<Leg> = (0..4).map(|side| Leg { from: corners[side], to: corners[(side + 1) % 4] }).collect();
            let _sides = lines(bench, sketch, &sides);
        }
    }
    let corner = point_at(&bench.sketch_held(sketch), CORNER).expect("the corner at (10, 0)");
    bench.run(&corner_cut(sketch, CornerSet::Vertex(corner), tool));
    sketch
}

/// The points of the cut: those of the one curve that is no side of the square, the ends of a cut among them.
fn points_of_the_cut(sketch: &SketchRec) -> BTreeSet<Id<SketchPointRec>> {
    let off_the_square = |p: Point2| [p.x, p.y].iter().all(|at| at.abs() > STILL && (at - 10.0).abs() > STILL);
    let place = |id| sketch.points.get(id).map(|point| point.at);
    sketch
        .entities
        .iter()
        .filter(|entity| match &entity.kind {
            // the bevel is the line whose middle stands off every side
            EntityKind::Line(line) => {
                let ends = place(line.start).zip(place(line.end));
                ends.is_some_and(|(start, end)| off_the_square(start + (end - start) * 0.5))
            }
            EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => {
                true
            }
        })
        .flat_map(|entity| entity.kind.points())
        .collect()
}

/// The dimensions of `sketch` with the numbers they stand at.
fn dimensions(bench: &Bench, sketch: Id<SketchRec>) -> Vec<Sized> {
    let held = bench.sketch_held(sketch);
    let read = bench.session.read();
    let number = |constraint| {
        let key = ValueKey::Dimension(DimensionValue { sketch, constraint });
        read.head().evaluation.number(&key).ok().map(|value| Sized { constraint, value })
    };
    held.constraints.iter().filter(|c| c.dimension.is_some()).filter_map(|c| number(c.id)).collect()
}

/// A dimension and its number.
#[derive(Clone, Copy, Debug)]
struct Sized {
    constraint: Id<ConstraintRec>,
    value: f64,
}

#[test]
fn a_size_of_a_cut_corner_changed_moves_the_points_of_the_cut_alone() {
    let tools = [
        CornerTool::Fillet { radius: lit(2.0) },
        CornerTool::FilletChord { chord: lit(3.0) },
        CornerTool::FilletArc { length: lit(3.0) },
        CornerTool::FilletTwo { first: lit(3.0), second: lit(2.0) },
        CornerTool::ChamferEqual { cut: lit(3.0) },
        CornerTool::Chamfer { first: lit(3.0), second: lit(2.0) },
        CornerTool::ChamferAngle { leg: lit(3.0), angle: lit(40.0) },
    ];
    let mut faults = Vec::new();
    for square in [Square::Tied, Square::Loose] {
        for (way, tool) in tools.iter().enumerate() {
            let mut bench = Bench::new(&format!("corner-sized-alone-{square:?}-{way}"));
            let sketch = cut_square(&mut bench, square, tool.clone());
            let sizes = dimensions(&bench, sketch);
            if sizes.is_empty() {
                faults.push(format!("GUARD {square:?} {tool:?}: the cut holds no dimension"));
            }
            for size in sizes {
                for factor in [1.5, 0.7] {
                    let says = format!("{square:?} {tool:?}: {} x {factor}", size.value);
                    let before = bench.sketch_held(sketch);
                    let cut = points_of_the_cut(&before);
                    let key = ValueKey::Dimension(DimensionValue { sketch, constraint: size.constraint });
                    let outcome = bench.set(key, ValueInput::Literal(size.value * factor));
                    if !matches!(outcome, OpOutcome::Done { .. }) {
                        faults.push(format!("{says}: {outcome:?}"));
                        continue;
                    }
                    let after = bench.sketch_held(sketch);
                    let moved = before
                        .points
                        .iter()
                        .filter(|point| !cut.contains(&point.id))
                        .filter_map(|point| Some(after.points.get(point.id)?.at.distance(point.at)))
                        .fold(0.0, f64::max);
                    if moved > STILL {
                        faults.push(format!("{says}: a point beside the cut moved {moved:.4}"));
                    }
                }
            }
        }
    }
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

/// A SIZE TOO LARGE FOR THE SIDES OF ITS CORNER IS REFUSED AND CHANGES NOTHING, as the cut of that size is: a corner of
/// the square of 10 rounded or bevelled small, its size typed again so that the cut would run past the far end of a
/// side.
#[test]
fn a_size_too_large_for_the_sides_of_its_corner_is_refused_and_moves_nothing() {
    let cases = [
        Large { tool: CornerTool::Fillet { radius: lit(2.0) }, size: 12.0 },
        Large { tool: CornerTool::FilletChord { chord: lit(3.0) }, size: 20.0 },
        Large { tool: CornerTool::FilletArc { length: lit(3.0) }, size: 20.0 },
        Large { tool: CornerTool::FilletTwo { first: lit(3.0), second: lit(2.0) }, size: 14.0 },
        Large { tool: CornerTool::ChamferEqual { cut: lit(3.0) }, size: 16.0 },
        Large { tool: CornerTool::Chamfer { first: lit(3.0), second: lit(2.0) }, size: 14.0 },
        Large { tool: CornerTool::ChamferAngle { leg: lit(3.0), angle: lit(40.0) }, size: 14.0 },
    ];
    let mut faults = Vec::new();
    for square in [Square::Tied, Square::Loose] {
        for (way, Large { tool, size }) in cases.iter().enumerate() {
            let mut bench = Bench::new(&format!("corner-too-large-{square:?}-{way}"));
            let sketch = cut_square(&mut bench, square, tool.clone());
            let Some(first) = dimensions(&bench, sketch).first().copied() else {
                faults.push(format!("GUARD {square:?} {tool:?}: the cut holds no dimension"));
                continue;
            };
            let before = bench.sketch_held(sketch);
            let key = ValueKey::Dimension(DimensionValue { sketch, constraint: first.constraint });
            let outcome = bench.set(key, ValueInput::Literal(*size));
            if !matches!(outcome, OpOutcome::Refused(_)) {
                faults.push(format!("{square:?} {tool:?} -> {size}: {outcome:?}"));
            }
            if bench.sketch_held(sketch) != before {
                let held = bench.sketch_held(sketch);
                let places: Vec<Point2> = held.points.iter().map(|point| point.at).collect();
                faults.push(format!("{square:?} {tool:?} -> {size}: the sketch changed: {places:?}"));
            }
        }
    }
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

/// A corner cut by `tool`, and a size of it its sides have no room for.
struct Large {
    tool: CornerTool,
    size: f64,
}

/// A drawing with a dimension that sizes no cut, or whose side grows with it, and the value it takes.
struct Taken {
    name: &'static str,
    arc: Option<Shape>,
    /// The lines, joined where their ends meet one another and the arc.
    legs: Vec<Leg>,
    /// What each dimension measures; every one is laid at the number it measures.
    dimensions: Vec<Measured>,
    /// The number the first dimension is typed anew.
    to: f64,
}

/// What a dimension of a drawing measures.
#[derive(Clone, Copy)]
enum Measured {
    /// The distance between two places of the drawing.
    Between(Leg),
    /// The radius of its one arc.
    Radius,
}

impl Measured {
    /// The dimension of `held` and the number it measures.
    fn of(self, held: &SketchRec) -> Laid {
        match self {
            Measured::Between(leg) => {
                let named = |at| if at == Point2::ORIGIN { Some(held.frame.origin) } else { point_at(held, at) };
                let [first, second] = [leg.from, leg.to].map(|at| named(at).expect("a point of the drawing"));
                let kind = ConstraintKind::Distance { first, second, axis: DistanceAxis::Aligned };
                Laid { kind, value: leg.from.distance(leg.to) }
            }
            Measured::Radius => {
                let arc = held.entities.iter().find_map(|curve| match &curve.kind {
                    EntityKind::Arc(arc) => Some(*arc),
                    EntityKind::Line(_)
                    | EntityKind::Circle { .. }
                    | EntityKind::Ellipse { .. }
                    | EntityKind::Spline { .. } => None,
                });
                let arc = arc.expect("the arc");
                let place = |id| held.point_at(id).expect("a point of the arc");
                let kind = ConstraintKind::Diameter { centre: arc.centre, size: RoundSize::Radius };
                Laid { kind, value: place(arc.centre).distance(place(arc.start)) }
            }
        }
    }
}

/// A dimension to lay and its number.
struct Laid {
    kind: ConstraintKind,
    value: f64,
}

/// A DIMENSION THAT SIZES NO CUT IS TAKEN WHATEVER THE LINES BESIDE IT ARE: a line both ends of which are dimensioned
/// from the origin, its neighbour shorter than the number typed; the radius of an arc no line touches along; the leg
/// of a bevel whose side has the rest of it dimensioned, and grows with the leg.
#[test]
fn a_dimension_that_sizes_no_cut_or_whose_side_grows_is_taken() {
    let near = Point2 { x: 10.0, y: 0.0 };
    let up = Point2 { x: 10.0, y: 20.0 };
    let leg = |from, to| Leg { from, to };
    let two = || vec![leg(near, up), leg(near, Point2 { x: 5.0, y: 0.0 })];
    let quarter = Shape::Arc(ArcBy::Centre {
        centre: Spot::At(Point2::ORIGIN),
        start: Spot::At(Point2 { x: 5.0, y: 0.0 }),
        end: Point2 { x: 0.0, y: 5.0 },
        turning: Turning::CounterClockwise,
    });
    let to_near = Measured::Between(leg(Point2::ORIGIN, near));
    let to_up = Measured::Between(leg(Point2::ORIGIN, up));
    let cases = [
        Taken { name: "near", arc: None, legs: two(), dimensions: vec![to_near, to_up], to: 12.0 },
        Taken { name: "far", arc: None, legs: two(), dimensions: vec![to_up, to_near], to: 25.0 },
        Taken {
            name: "arc",
            arc: Some(quarter),
            legs: vec![leg(Point2 { x: 5.0, y: 0.0 }, Point2 { x: 8.0, y: 0.0 })],
            dimensions: vec![Measured::Radius],
            to: 10.0,
        },
    ];
    let mut faults = Vec::new();
    for case in cases {
        let mut bench = Bench::new(&format!("corner-no-cut-{}", case.name));
        let sketch = bench.sketch();
        if let Some(arc) = case.arc {
            let _arc = bench.draw(sketch, arc);
        }
        let _legs = lines(&mut bench, sketch, &case.legs);
        let typed = dimensioned(&mut bench, sketch, &case.dimensions).remove(0);
        let outcome = bench.set(typed, lit(case.to));
        if !matches!(outcome, OpOutcome::Done { .. }) {
            faults.push(format!("{}: {outcome:?}", case.name));
        }
    }
    for typed in [3.0, 2.0] {
        faults.extend(leg_that_grows(typed));
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The leg of `typed` of a bevel of 3 and 2 in the loose square, the rest of its side dimensioned, typed 12: what is
/// wrong when it is not taken.
fn leg_that_grows(typed: f64) -> Option<String> {
    let mut bench = Bench::new(&format!("corner-leg-grows-{typed}"));
    let sketch = cut_square(&mut bench, Square::Loose, CornerTool::Chamfer { first: lit(3.0), second: lit(2.0) });
    let leg = dimensions(&bench, sketch).into_iter().find(|size| (size.value - typed).abs() < STILL)?.constraint;
    let held = bench.sketch_held(sketch);
    let below = Leg { from: Point2 { x: 10.0 - typed, y: 0.0 }, to: Point2::ORIGIN };
    let beside = Leg { from: Point2 { x: 10.0, y: typed }, to: Point2 { x: 10.0, y: 10.0 } };
    let rest = if point_at(&held, below.from).is_some() { below } else { beside };
    let _rest = dimensioned(&mut bench, sketch, &[Measured::Between(rest)]);
    let outcome = bench.set(ValueKey::Dimension(DimensionValue { sketch, constraint: leg }), lit(12.0));
    let taken = matches!(outcome, OpOutcome::Done { .. });
    (!taken).then(|| format!("the leg of {typed} with the rest of its side: {outcome:?}"))
}

/// Lays `dimensions` in `sketch`, each at the number it measures; answers the values they are typed by.
fn dimensioned(bench: &mut Bench, sketch: Id<SketchRec>, dimensions: &[Measured]) -> Vec<ValueKey> {
    let lay = |measured: &Measured| {
        let laid = measured.of(&bench.sketch_held(sketch));
        let made = bench.run(&dimension(sketch, laid.kind, laid.value, HeldSize::Refused));
        let constraint = constraint_made(&made);
        ValueKey::Dimension(DimensionValue { sketch, constraint })
    };
    dimensions.iter().map(lay).collect()
}
