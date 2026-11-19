//! WHAT A CORNER CUT KEEPS: a level line ending on a line, an arc or a spline keeps its level once rounded, a symmetric
//! chamfer holds its two legs equal and a chamfer of a leg and an angle keeps its angle as a dimension; the point of a
//! T stays while its third line still comes to it, and nothing is left that draws nothing; a rounding of a square
//! corner touches both sides at its radius, after its radius goes from 2 to 4 within the square and after a side is
//! sized to 20; a rounding of a line and an arc touches both.

use qymcad_curve2::Segment2;
use qymcad_doc::{
    ArcPoints, ConstraintKind, DimensionValue, DistanceAxis, EntityKind, EntityRec, Id, LinePoints, SketchPointRec,
    SketchRec, SplineEnds, Turning, ValueInput, ValueKey,
};
use qymcad_math::{Point2, Vec2};
use qymcad_ops::{ArcBy, CornerSet, CornerTool, HeldSize, HeldTie, Shape, SplineBy, Spot};

use crate::bench::{Bench, Rect, at, curves};
use crate::kit::{Leg, SAME, corner_cut, ends, lines, lit, point_at};
use crate::ties::{constrain, dimension};

/// The side a level line from (0, 0) to (20, 0) ends on, at (20, 0).
#[derive(Clone, Copy, Debug)]
enum Other {
    Line,
    Arc,
    Spline,
}

/// A level line ending on `other` at (20, 0): the bench, the sketch, the line and the corner point.
struct Drawing {
    bench: Bench,
    sketch: Id<SketchRec>,
    line: Id<EntityRec>,
    corner: Id<SketchPointRec>,
}

fn corner_of(other: Other, how: &str) -> Drawing {
    let mut bench = Bench::new(&format!("ported-corner-shape-{other:?}-{how}"));
    let sketch = bench.sketch();
    let line = lines(&mut bench, sketch, &[Leg { from: Point2::ORIGIN, to: Point2 { x: 20.0, y: 0.0 } }])[0];
    let corner = ends(&bench.sketch_held(sketch), line).end;
    let side = match other {
        Other::Line => {
            Shape::Line(qymcad_ops::LineBy { from: Spot::On(corner), to: Spot::At(Point2 { x: 20.0, y: 20.0 }) })
        }
        Other::Arc => Shape::Arc(ArcBy::Centre {
            centre: Spot::At(Point2 { x: 30.0, y: 0.0 }),
            start: Spot::On(corner),
            end: Point2 { x: 30.0, y: 10.0 },
            turning: Turning::Clockwise,
        }),
        Other::Spline => Shape::Spline(SplineBy {
            nodes: vec![Spot::On(corner), Spot::At(Point2 { x: 24.0, y: 10.0 }), Spot::At(Point2 { x: 22.0, y: 20.0 })],
            ends: SplineEnds::Open,
        }),
    };
    bench.draw(sketch, side);
    let l = ends(&bench.sketch_held(sketch), line);
    bench.run(&constrain(sketch, ConstraintKind::Horizontal { first: l.start, second: l.end }, HeldTie::Refused));
    Drawing { bench, sketch, line, corner }
}

/// Whether the two lines of `pair` run between the same points, either way.
fn same_run(pair: [LinePoints; 2]) -> bool {
    let [one, other] = pair;
    [one.start, one.end] == [other.start, other.end] || [one.start, one.end] == [other.end, other.start]
}

#[test]
fn a_corner_of_a_line_and_any_curve_keeps_what_a_corner_of_two_lines_keeps() {
    let mut faults = Vec::new();
    for other in [Other::Line, Other::Arc, Other::Spline] {
        let Drawing { mut bench, sketch, line, corner } = corner_of(other, "fillet");
        bench.run(&corner_cut(sketch, CornerSet::Vertex(corner), CornerTool::Fillet { radius: lit(2.0) }));
        let s = bench.sketch_held(sketch);
        let now = ends(&s, line);
        let level = s.constraints.iter().any(|c| {
            let ConstraintKind::Horizontal { first, second } = c.kind else { return false };
            same_run([now, LinePoints { start: first, end: second }])
        });
        if !level {
            faults.push(format!("{other:?}: the rounding left the level of the line on the corner it took off"));
        }
        let Drawing { mut bench, sketch, corner, .. } = corner_of(other, "equal");
        bench.run(&corner_cut(sketch, CornerSet::Vertex(corner), CornerTool::ChamferEqual { cut: lit(3.0) }));
        let s = bench.sketch_held(sketch);
        let equal_legs = s.constraints.iter().any(|c| {
            let ConstraintKind::Equal { first, second } = c.kind else { return false };
            [first.start, first.end].contains(&corner) && [second.start, second.end].contains(&corner)
        });
        if !equal_legs {
            faults.push(format!("{other:?}: the symmetric chamfer does not hold its legs from the sharp equal"));
        }
        let Drawing { mut bench, sketch, corner, .. } = corner_of(other, "angle");
        bench.run(&corner_cut(
            sketch,
            CornerSet::Vertex(corner),
            CornerTool::ChamferAngle { leg: lit(3.0), angle: lit(40.0) },
        ));
        let s = bench.sketch_held(sketch);
        let read = bench.session.read();
        let angle = s.constraints.iter().any(|c| {
            matches!(c.kind, ConstraintKind::AngleLines { .. })
                && read
                    .head()
                    .evaluation
                    .number(&ValueKey::Dimension(DimensionValue { sketch, constraint: c.id }))
                    .is_ok_and(|deg| (deg - 40.0).abs() < 1e-9)
        });
        if !angle {
            faults.push(format!("{other:?}: the chamfer of a leg and an angle keeps no angle of 40"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn the_point_of_a_t_stays_while_its_third_line_still_comes_to_it() {
    let mut bench = Bench::new("ported-corner-shape-t");
    let sketch = bench.sketch();
    let tee = Point2 { x: 20.0, y: 0.0 };
    let drawn = lines(
        &mut bench,
        sketch,
        &[
            Leg { from: Point2::ORIGIN, to: tee },
            Leg { from: tee, to: Point2 { x: 20.0, y: 20.0 } },
            Leg { from: tee, to: Point2 { x: 40.0, y: 0.0 } },
        ],
    );
    let corner = point_at(&bench.sketch_held(sketch), tee).expect("the point of the T");
    let pair = CornerSet::Pair { first: drawn[1], second: drawn[0], near: tee };
    bench.run(&corner_cut(sketch, pair, CornerTool::Chamfer { first: lit(5.0), second: lit(5.0) }));
    let s = bench.sketch_held(sketch);
    let mut faults = Vec::new();
    if s.points.get(corner).is_none() {
        faults.push("the point of the T went although the third line still comes to it".to_owned());
    }
    let used: Vec<Id<SketchPointRec>> = s.entities.iter().flat_map(|e| e.kind.points()).collect();
    let loose: Vec<Point2> =
        s.points.iter().filter(|p| !s.frame.holds(p.id) && !used.contains(&p.id)).map(|p| p.at).collect();
    if !loose.is_empty() {
        faults.push(format!("points drawing nothing are left at {loose:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The rounding arc of `sketch` whose centre stands off `not_about`, and its centre.
fn rounding(sketch: &SketchRec, not_about: Option<Point2>) -> Option<ArcPoints> {
    sketch.entities.iter().find_map(|e| {
        let EntityKind::Arc(arc) = e.kind else { return None };
        let centre = sketch.points.get(arc.centre)?.at;
        not_about.is_none_or(|far| centre.distance(far) > 1.0).then_some(arc)
    })
}

/// The faults of the rounding of `sketch` touching its two lines at `radius`.
fn touching(bench: &Bench, sketch: Id<SketchRec>, radius: f64) -> Vec<String> {
    let s = bench.sketch_held(sketch);
    let Some(arc) = rounding(&s, None) else { return vec!["no rounding".to_owned()] };
    let centre = at(bench, sketch, arc.centre);
    let held = at(bench, sketch, arc.start).distance(centre);
    let mut faults = Vec::new();
    if (held - radius).abs() > SAME {
        faults.push(format!("the rounding is R{held:.6}, not R{radius}"));
    }
    for e in s.entities.iter() {
        let EntityKind::Line(l) = e.kind else { continue };
        let a = at(bench, sketch, l.start);
        let b = at(bench, sketch, l.end);
        let touches_here = [arc.start, arc.end].contains(&l.start) || [arc.start, arc.end].contains(&l.end);
        if touches_here && (Segment2 { from: a, to: b }.line_distance(centre) - radius).abs() > SAME {
            faults.push(format!(
                "the line {a:?} -> {b:?} stands {:.6} off the centre, not {radius}",
                Segment2 { from: a, to: b }.line_distance(centre)
            ));
        }
    }
    faults
}

/// A bench and the sketch drawn in it.
struct Drawn {
    bench: Bench,
    sketch: Id<SketchRec>,
}

/// A square of 10 at the origin drawn by the rectangle tool, its sides held level and upright, as the released probe
/// drew it, its corner at (10, 0) rounded R2.
fn rounded_square(name: &str) -> Drawn {
    let mut bench = Bench::new(name);
    let sketch = bench.sketch();
    bench.rect(sketch, Rect { centre: Point2 { x: 5.0, y: 5.0 }, half: Vec2 { x: 5.0, y: 5.0 } });
    let corner = point_at(&bench.sketch_held(sketch), Point2 { x: 10.0, y: 0.0 }).expect("the corner at (10, 0)");
    bench.run(&corner_cut(sketch, CornerSet::Vertex(corner), CornerTool::Fillet { radius: lit(2.0) }));
    Drawn { bench, sketch }
}

/// The dimension of the radius of the rounding of `sketch`.
fn radius_key(bench: &Bench, sketch: Id<SketchRec>) -> ValueKey {
    let s = bench.sketch_held(sketch);
    let arc = rounding(&s, None).expect("the rounding");
    let constraint = s
        .constraints
        .iter()
        .find(|c| matches!(c.kind, ConstraintKind::Diameter { centre, .. } if centre == arc.centre))
        .map(|c| c.id)
        .expect("the radius of the rounding");
    ValueKey::Dimension(DimensionValue { sketch, constraint })
}

#[test]
fn a_rounding_touches_its_sides_after_its_radius_and_a_side_are_sized() {
    let mut faults = Vec::new();
    let Drawn { mut bench, sketch } = rounded_square("ported-corner-shape-resized");
    faults.extend(touching(&bench, sketch, 2.0).into_iter().map(|f| format!("made R2: {f}")));
    let key = radius_key(&bench, sketch);
    let _four = bench.set(key, ValueInput::Literal(4.0));
    bench.settle();
    faults.extend(touching(&bench, sketch, 4.0).into_iter().map(|f| format!("R2 -> R4: {f}")));
    let s = bench.sketch_held(sketch);
    let outside: Vec<Point2> = s
        .points
        .iter()
        .filter(|p| !s.frame.holds(p.id))
        .map(|p| p.at)
        .filter(|p| p.x < -0.5 || p.y < -0.5 || p.x > 10.5 || p.y > 10.5)
        .collect();
    if !outside.is_empty() || !s.contours.iter().any(|c| matches!(c.closure, qymcad_doc::ContourClosure::Closed)) {
        faults.push(format!("R4: points outside the square at {outside:?}, or no closed contour"));
    }
    let Drawn { mut bench, sketch } = rounded_square("ported-corner-shape-sided");
    let held = bench.sketch_held(sketch);
    let low = point_at(&held, Point2::ORIGIN).expect("(0, 0)");
    let high = point_at(&held, Point2 { x: 0.0, y: 10.0 }).expect("(0, 10)");
    bench.run(&constrain(sketch, ConstraintKind::Fixed { point: low }, HeldTie::Refused));
    let left = ConstraintKind::Distance { first: low, second: high, axis: DistanceAxis::Aligned };
    bench.run(&dimension(sketch, left, 20.0, HeldSize::Refused));
    faults.extend(touching(&bench, sketch, 2.0).into_iter().map(|f| format!("the left side to 20: {f}")));
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_rounding_of_a_line_and_an_arc_touches_both() {
    let mut bench = Bench::new("ported-corner-shape-line-arc");
    let sketch = bench.sketch();
    let line = lines(&mut bench, sketch, &[Leg { from: Point2::ORIGIN, to: Point2 { x: 10.0, y: 0.0 } }])[0];
    let start = ends(&bench.sketch_held(sketch), line).start;
    let big = Point2 { x: 5.0, y: 5.0 };
    let arc = curves(&bench.draw(
        sketch,
        Shape::Arc(ArcBy::Centre {
            centre: Spot::At(big),
            start: Spot::On(start),
            end: Point2 { x: 10.0, y: 10.0 },
            turning: Turning::CounterClockwise,
        }),
    ))[0];
    let radius = 1.5;
    bench.run(&corner_cut(
        sketch,
        CornerSet::Pair { first: line, second: arc, near: Point2::ORIGIN },
        CornerTool::Fillet { radius: lit(radius) },
    ));
    let s = bench.sketch_held(sketch);
    let fillet = rounding(&s, Some(big)).expect("the rounding arc");
    let centre = at(&bench, sketch, fillet.centre);
    let to_big = centre.distance(big);
    let wide = 50f64.sqrt();
    let mut faults = Vec::new();
    if (centre.y.abs() - radius).abs() > SAME {
        faults.push(format!("touching y = 0 puts the centre {radius} off it, not at {centre:?}"));
    }
    if (to_big - (wide - radius)).abs() > SAME && (to_big - (wide + radius)).abs() > SAME {
        faults.push(format!("touching the arc of R{wide:.4} puts the centres R +- r apart, not {to_big:.6}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A ROUNDING SIZED ANEW LEAVES THE CORNERS IT DOES NOT TOUCH WHERE THEY STOOD: the square of 10 at the origin rounded
/// R2 at (10, 0), its radius typed 4 - the three other corners stand at (0, 0), (0, 10) and (10, 10) within 1e-6, and
/// the two sides of the rounded corner keep their lines (x = 10 and y = 0), as a person resizing a rounding in a
/// pro-CAD program sees only the rounding change. Reported behaviour: the rounding R4 of a square with no dimensions
/// moved a side of the square by 0.76.
#[test]
fn a_rounding_sized_anew_leaves_the_corners_it_does_not_touch_where_they_stood() {
    let Drawn { mut bench, sketch } = rounded_square("rounding-resized-keeps-the-square");
    let key = radius_key(&bench, sketch);
    let _four = bench.set(key, ValueInput::Literal(4.0));
    bench.settle();
    let s = bench.sketch_held(sketch);
    let mut faults = Vec::new();
    for corner in [Point2::ORIGIN, Point2 { x: 0.0, y: 10.0 }, Point2 { x: 10.0, y: 10.0 }] {
        if point_at(&s, corner).is_none() {
            faults.push(format!("no corner stands at {corner:?}"));
        }
    }
    let off_sides: Vec<Point2> = s
        .points
        .iter()
        .filter(|p| !s.frame.holds(p.id))
        .map(|p| p.at)
        .filter(|p| p.x > 10.0 + 1e-6 || p.y < -1e-6)
        .collect();
    if !off_sides.is_empty() {
        faults.push(format!("points beyond the sides of the square: {off_sides:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The centre of the circle of `sketch` standing at `at`.
fn circle_at(sketch: &SketchRec, at: Point2) -> Id<SketchPointRec> {
    sketch
        .entities
        .iter()
        .find_map(|e| {
            let EntityKind::Circle { centre, .. } = e.kind else { return None };
            sketch.point_at(centre).is_some_and(|p| p.distance(at) < 1e-6).then_some(centre)
        })
        .expect("a circle there")
}

/// A CIRCLE BESIDE THE ONE SIZED KEEPS ITS OWN SIZE: a circle R5 about the origin, its centre fixed, and a circle R10
/// touching it from outside about (15, 0) with no size, the first typed R8: the second keeps R10 and moves out to stand
/// 18 off, to the 0.005 the solve that pulls sizes softly leaves (measured R9.9953 at 17.9953) - holding the points a
/// value does not size held its centre and left its radius free, and it gave way by shrinking to R7 in place.
#[test]
fn a_circle_beside_the_one_sized_keeps_its_own_size() {
    let mut bench = Bench::new("circle-beside-keeps-its-size");
    let sketch = bench.sketch();
    let draw = |centre: Point2, radius: f64| {
        Shape::Circle(qymcad_ops::CircleBy::Centre {
            centre: Spot::At(centre),
            rim: Point2 { x: centre.x + radius, y: centre.y },
        })
    };
    bench.draw(sketch, draw(Point2::ORIGIN, 5.0));
    bench.draw(sketch, draw(Point2 { x: 15.0, y: 0.0 }, 10.0));
    let s = bench.sketch_held(sketch);
    let first = circle_at(&s, Point2::ORIGIN);
    let second = circle_at(&s, Point2 { x: 15.0, y: 0.0 });
    bench.run(&constrain(sketch, ConstraintKind::Fixed { point: first }, HeldTie::Refused));
    let touch = ConstraintKind::CircleTangent {
        first_centre: first,
        second_centre: second,
        touch: qymcad_doc::Touch::External,
    };
    bench.run(&constrain(sketch, touch, HeldTie::Refused));
    let size = ConstraintKind::Diameter { centre: first, size: qymcad_doc::RoundSize::Radius };
    bench.run(&dimension(sketch, size, 5.0, HeldSize::Refused));
    let key = {
        let s = bench.sketch_held(sketch);
        let constraint = s
            .constraints
            .iter()
            .find(|c| matches!(c.kind, ConstraintKind::Diameter { centre, .. } if centre == first))
            .map(|c| c.id)
            .expect("the radius");
        ValueKey::Dimension(DimensionValue { sketch, constraint })
    };
    let _eight = bench.set(key, ValueInput::Literal(8.0));
    bench.settle();
    let s = bench.sketch_held(sketch);
    let radius = s.entities.iter().find_map(|e| {
        let EntityKind::Circle { centre, radius } = e.kind else { return None };
        (centre == second).then_some(radius)
    });
    let off = s.point_at(second).map(|p| p.distance(Point2::ORIGIN));
    assert!(
        radius.is_some_and(|r| (r.mm - 10.0).abs() < 0.01) && off.is_some_and(|d| (d - 18.0).abs() < 0.01),
        "the second circle is R{radius:?}, its centre {off:?} off the first"
    );
}
