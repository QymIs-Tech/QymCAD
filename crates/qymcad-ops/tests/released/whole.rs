//! A RECTANGLE IS TAKEN WHOLE: drawn from its centre and sized 8 x 6 it keeps its centre; taken by its four sides it
//! turns 30 deg as one shape, square and of its sizes; rounded R3 all round with its width and height dimensioned, it
//! turns 30 deg with every arc a quarter and moves by (10, 5) whole, the sketch solving after each.
//!
//! Reported behaviour: Rotate of a rectangle 45 x 35 with its sizes, rounded R3 all round, was refused as held - the
//! rectangle stood on the axes and every arc had flipped outward into three quarters of a circle.

use qymcad_curve2::{Curve, Sweep};
use qymcad_doc::{ConstraintKind, DistanceAxis, EntityRec, Id, RectFrame, SketchPointRec, SketchRec, ValueInput};
use qymcad_math::{Point2, Vec2};
use qymcad_ops::{
    CornerSet, CornerTool, FigureSize, HeldSize, ItemTransform, OpRequest, RectBy, SetFigure, Shape, SketchOp, Spot,
};

use crate::bench::Bench;
use crate::kit::{SAME, corner_cut, freedom, lit, rect, transformed};
use crate::ties::dimension;

/// The frame of the one rectangle of `sketch`.
fn frame(bench: &Bench, sketch: Id<SketchRec>) -> RectFrame {
    rect(&bench.sketch_held(sketch)).expect("the rectangle")
}

/// The four sides of `frame`.
fn sides(frame: RectFrame) -> Vec<Id<EntityRec>> {
    vec![frame.sides.first, frame.sides.second, frame.sides.third, frame.sides.fourth]
}

/// Where a point of `sketch` stands.
fn place(bench: &Bench, sketch: Id<SketchRec>, point: Id<SketchPointRec>) -> Point2 {
    bench.sketch_held(sketch).point_at(point).expect("the point")
}

/// The run of a side of `frame` from one corner to the next.
struct Side {
    from: Id<SketchPointRec>,
    to: Id<SketchPointRec>,
}

/// The vector of `side` as it stands.
fn along(bench: &Bench, sketch: Id<SketchRec>, side: &Side) -> Vec2 {
    place(bench, sketch, side.to) - place(bench, sketch, side.from)
}

/// The first and second sides of `frame`, corner to corner.
fn first_two(frame: RectFrame) -> [Side; 2] {
    let c = frame.corners;
    [Side { from: c.first, to: c.second }, Side { from: c.second, to: c.third }]
}

/// A bench and the sketch drawn in it.
struct Drawn {
    bench: Bench,
    sketch: Id<SketchRec>,
}

/// A rectangle by its corners (0, 0) and (45, 35) in a fresh sketch.
fn drawn(name: &str) -> Drawn {
    let mut bench = Bench::new(name);
    let sketch = bench.sketch();
    bench.draw(
        sketch,
        Shape::Rect(RectBy::Corners { first: Spot::At(Point2::ORIGIN), opposite: Point2 { x: 45.0, y: 35.0 } }),
    );
    Drawn { bench, sketch }
}

/// The sketch solves with nothing arguing.
fn solves(bench: &Bench, sketch: Id<SketchRec>) -> Option<String> {
    let f = freedom(bench, sketch);
    (f.unsolved != 0 || f.conflicts != 0).then(|| format!("unsolved {}, conflicts {}", f.unsolved, f.conflicts))
}

#[test]
fn a_rectangle_drawn_from_its_centre_sized_keeps_its_centre() {
    let mut bench = Bench::new("ported-whole-centre");
    let sketch = bench.sketch();
    let centre = Point2 { x: 10.0, y: 20.0 };
    bench.draw(sketch, Shape::Rect(RectBy::Centre { centre: Spot::At(centre), corner: Point2 { x: 30.0, y: 50.0 } }));
    let figure = bench.sketch_held(sketch).figures.iter().next().map(|f| f.id).expect("the rectangle");
    let size = FigureSize::Rect { width: ValueInput::Literal(8.0), height: ValueInput::Literal(6.0) };
    bench.run(&OpRequest::Sketch(SketchOp::SetFigure(SetFigure { sketch, figure, size, references: Vec::new() })));
    let c = frame(&bench, sketch).corners;
    let first = place(&bench, sketch, c.first);
    let third = place(&bench, sketch, c.third);
    let mid = first.lerp(third, 0.5);
    let sides = first_two(frame(&bench, sketch)).map(|side| along(&bench, sketch, &side));
    // the width runs along X and the height along Y, whichever side of the frame comes first
    let width = sides.iter().find(|u| u.x.abs() > u.y.abs()).map(|u| u.length());
    let height = sides.iter().find(|u| u.y.abs() > u.x.abs()).map(|u| u.length());
    assert!(mid.distance(centre) < SAME, "the centre moved to {mid:?}");
    assert!(
        width.is_some_and(|w| (w - 8.0).abs() < SAME) && height.is_some_and(|h| (h - 6.0).abs() < SAME),
        "sized {width:?} along X by {height:?} along Y, not 8 by 6"
    );
}

#[test]
fn a_rectangle_taken_by_its_sides_turns_as_a_whole() {
    let Drawn { mut bench, sketch } = drawn("ported-whole-turned");
    let rect = frame(&bench, sketch);
    let [first, second] = first_two(rect);
    let before = [along(&bench, sketch, &first).length(), along(&bench, sketch, &second).length()];
    let turn = ItemTransform::Rotate { about: Point2::ORIGIN, by: lit(30.0) };
    bench.run(&transformed(sketch, sides(rect), turn));
    let u = along(&bench, sketch, &first);
    let v = along(&bench, sketch, &second);
    let mut faults = Vec::new();
    let turned = u.heading().to_radians().to_degrees();
    if (turned - 30.0).abs() > SAME {
        faults.push(format!("the first side stands at {turned} deg, not 30"));
    }
    if u.dot(v).abs() > SAME {
        faults.push(format!("the corner is no longer square: {u:?} {v:?}"));
    }
    if (u.length() - before[0]).abs() > SAME || (v.length() - before[1]).abs() > SAME {
        faults.push(format!("the sides changed: {before:?} -> {} x {}", u.length(), v.length()));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The radius every corner of the rounded rectangle is rounded by, mm.
const ROUNDED: f64 = 3.0;

/// A rectangle 45 x 35 at the origin, its width and height dimensioned, its four corners rounded R3.
fn rounded(name: &str) -> Drawn {
    let Drawn { mut bench, sketch } = drawn(name);
    let rect = frame(&bench, sketch);
    let [first, second] = first_two(rect);
    let sized = |side: Side, size: f64| {
        let across = ConstraintKind::Distance { first: side.from, second: side.to, axis: DistanceAxis::Aligned };
        dimension(sketch, across, size, HeldSize::Refused)
    };
    bench.run(&sized(first, 45.0));
    bench.run(&sized(second, 35.0));
    bench.run(&corner_cut(sketch, CornerSet::Curves(sides(rect)), CornerTool::Fillet { radius: lit(ROUNDED) }));
    Drawn { bench, sketch }
}

/// How far each arc of `sketch` turns, deg.
fn sweeps(bench: &Bench, sketch: Id<SketchRec>) -> Vec<f64> {
    let held = bench.sketch_held(sketch);
    held.entities
        .iter()
        .filter_map(|e| match held.curve(e) {
            Some(Curve::Round(arc)) => match arc.sweep {
                Sweep::Part(turn) => Some(turn.to_degrees().abs()),
                Sweep::Whole => None,
            },
            Some(Curve::Line(_) | Curve::Oval(_) | Curve::Spline(_)) | None => None,
        })
        .collect()
}

#[test]
fn a_rounded_rectangle_turns_by_its_sides() {
    let Drawn { mut bench, sketch } = rounded("ported-whole-rounded-turned");
    let rect = frame(&bench, sketch);
    assert_eq!(sweeps(&bench, sketch).len(), 4, "GUARD: four corners rounded");
    let turn = ItemTransform::Rotate { about: Point2 { x: 22.5, y: 17.5 }, by: lit(30.0) };
    bench.run(&transformed(sketch, sides(rect), turn));
    let [first, _] = first_two(rect);
    let u = along(&bench, sketch, &first);
    let turned = u.heading().to_radians().to_degrees().rem_euclid(180.0);
    let arcs = sweeps(&bench, sketch);
    let mut faults = Vec::new();
    if (turned - 30.0).abs() > SAME {
        faults.push(format!("the bottom side turned to {turned} deg, not 30"));
    }
    if arcs.len() != 4 || arcs.iter().any(|a| (a - 90.0).abs() > SAME) {
        faults.push(format!("the arcs after the turn are not quarters: {arcs:?}"));
    }
    let held = bench.sketch_held(sketch);
    let radii: Vec<f64> = held
        .entities
        .iter()
        .filter(|e| matches!(e.kind, qymcad_doc::EntityKind::Arc(_)))
        .filter_map(|e| held.radius_of(e).map(|r| r.mm))
        .collect();
    if radii.len() != 4 || radii.iter().any(|r| (r - ROUNDED).abs() > SAME) {
        faults.push(format!("the arcs after the turn hold the radii {radii:?}, not {ROUNDED}"));
    }
    faults.extend(solves(&bench, sketch));
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_rounded_rectangle_moves_by_its_sides() {
    let Drawn { mut bench, sketch } = rounded("ported-whole-rounded-moved");
    let rect = frame(&bench, sketch);
    let before = bench.sketch_held(sketch);
    let by = Vec2 { x: 10.0, y: 5.0 };
    bench.run(&transformed(sketch, sides(rect), ItemTransform::Move { by }));
    let after = bench.sketch_held(sketch);
    let mut faults: Vec<String> = before
        .points
        .iter()
        .filter(|p| !before.frame.holds(p.id))
        .filter_map(|p| {
            let now = after.points.get(p.id)?.at;
            ((now - p.at - by).length() > SAME).then(|| format!("{:?} went {:?}", p.id, now - p.at))
        })
        .collect();
    faults.extend(solves(&bench, sketch));
    assert!(faults.is_empty(), "the rounded rectangle did not move whole by (10, 5): {faults:#?}");
}
