//! THE FIGURES OF A SKETCH: a rectangle, a polygon and a slot are figures of one record, each holding itself by its
//! own constraints; a hexagon stays regular when its radius changes and breaks into plain lines when a side goes; the
//! sizes of a slot tell the dimensions they are held by; a polygon given other sides keeps its first side and corner
//! and what is tied to them; an angle on a side of a rectangle turns its width and height to run along its sides.

use qymcad_doc::{
    AnyId, ConstraintKind, DimensionValue, DistanceAxis, EntityKind, EntityRec, FigureRec, FigureShape, Id, LinePoints,
    SketchItem, SketchItemValue, SketchRec, ValueInput, ValueKey,
};
use qymcad_math::Point2;
use qymcad_ops::{
    FigureSize, HeldSize, HeldTie, LineBy, OpRequest, PolygonBy, PolygonFit, RectBy, SetFigure, Shape, SketchItems,
    SketchOp, SketchSize, SlotBy, Spot, ValueField, value_key_of,
};

use crate::bench::{Bench, at, curves};
use crate::kit::{Leg, SAME, ends, freedom, kinds, lines, rect};
use crate::ties::{constrain, dimension};

/// A hexagon in a circle of R10 about the origin.
fn hexagon() -> Shape {
    Shape::Polygon(PolygonBy {
        first: Spot::At(Point2::ORIGIN),
        second: Point2 { x: 10.0, y: 0.0 },
        sides: ValueInput::Literal(6.0),
        fit: PolygonFit::Inscribed,
    })
}

/// The first figure of `sketch` of the shape `shape` picks.
fn figure_of(sketch: &SketchRec, shape: fn(&FigureShape) -> bool) -> Option<FigureRec> {
    sketch.figures.iter().find(|f| shape(&f.shape)).cloned()
}

/// The dimension the size `size` of `figure` is held by.
fn size_key(bench: &Bench, figure: Id<FigureRec>, size: SketchSize) -> Option<ValueKey> {
    value_key_of(ValueField::SketchSize(size), AnyId::Figure(figure), &bench.session.read().doc())
}

/// The number a value key reads now.
fn reads(bench: &Bench, key: &ValueKey) -> Option<f64> {
    bench.session.read().head().evaluation.number(key).ok()
}

#[test]
fn a_rectangle_a_polygon_and_a_slot_are_figures_of_one_record() {
    let mut bench = Bench::new("ported-figure-kinds");
    let sketch = bench.sketch();
    bench.draw(
        sketch,
        Shape::Rect(RectBy::Corners { first: Spot::At(Point2::ORIGIN), opposite: Point2 { x: 20.0, y: 10.0 } }),
    );
    bench.draw(
        sketch,
        Shape::Polygon(PolygonBy {
            first: Spot::At(Point2 { x: 40.0, y: 5.0 }),
            second: Point2 { x: 46.0, y: 5.0 },
            sides: ValueInput::Literal(6.0),
            fit: PolygonFit::Inscribed,
        }),
    );
    bench.draw(
        sketch,
        Shape::Slot(SlotBy {
            first: Spot::At(Point2 { x: 60.0, y: 5.0 }),
            second: Point2 { x: 70.0, y: 5.0 },
            width: ValueInput::Literal(3.0),
        }),
    );
    let s = bench.sketch_held(sketch);
    let shapes: Vec<&str> = s
        .figures
        .iter()
        .map(|f| match f.shape {
            FigureShape::Rectangle(_) => "rectangle",
            FigureShape::Polygon(_) => "polygon",
            FigureShape::Slot => "slot",
        })
        .collect();
    let mut faults = Vec::new();
    if shapes != ["rectangle", "polygon", "slot"] {
        faults.push(format!("the figures of the sketch are {shapes:?}"));
    }
    let frame = rect(&s).expect("the rectangle");
    let sides = [frame.sides.first, frame.sides.second, frame.sides.third, frame.sides.fourth];
    let rectangle = figure_of(&s, |f| matches!(f, FigureShape::Rectangle(_))).expect("the rectangle");
    if rectangle.curves.len() != 4 || !sides.iter().all(|side| rectangle.curves.contains(side)) {
        faults.push(format!("the curves of the rectangle are {:?}, not its four sides {sides:?}", rectangle.curves));
    }
    for figure in s.figures.iter() {
        if figure.own.is_empty() || !figure.own.iter().all(|c| s.constraints.get(*c).is_some()) {
            faults.push(format!("{:?} holds itself by {:?}", figure.shape, figure.own));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_hexagon_stays_regular_and_breaks_when_a_side_goes() {
    let mut bench = Bench::new("ported-figure-hexagon");
    let sketch = bench.sketch();
    bench.draw(sketch, hexagon());
    let held = bench.sketch_held(sketch);
    let polygon = figure_of(&held, |f| matches!(f, FigureShape::Polygon(_))).expect("the hexagon");
    let mut faults = Vec::new();
    if polygon.curves.len() != 7 {
        faults
            .push(format!("the hexagon is a figure of {} curves, not its six sides and circle", polygon.curves.len()));
    }
    let radius = size_key(&bench, polygon.id, SketchSize::PolygonRadius);
    let key = radius.expect("the radius of the hexagon is held");
    let _set = bench.set(key, ValueInput::Literal(14.0));
    bench.settle();
    let now = bench.sketch_held(sketch);
    let centre = now
        .entities
        .iter()
        .find_map(|e| if let EntityKind::Circle { centre, .. } = e.kind { Some(centre) } else { None })
        .expect("the circle");
    let c = at(&bench, sketch, centre);
    let sides: Vec<LinePoints> =
        now.entities.iter().filter_map(|e| if let EntityKind::Line(l) = e.kind { Some(l) } else { None }).collect();
    for side in &sides {
        let a = at(&bench, sketch, side.start);
        let b = at(&bench, sketch, side.end);
        if (a.distance(c) - 14.0).abs() > SAME || (a.distance(b) - 14.0).abs() > SAME {
            faults.push(format!("a side from {a:?} to {b:?} is off the hexagon of R14"));
        }
    }
    let side: Id<EntityRec> = polygon
        .curves
        .iter()
        .copied()
        .find(|e| matches!(now.entities.get(*e).map(|e| &e.kind), Some(EntityKind::Line(_))))
        .expect("a side");
    bench.run(&OpRequest::Sketch(SketchOp::DeleteItems(qymcad_ops::DeleteItems {
        sketch,
        items: SketchItems { entities: vec![side], ..SketchItems::default() },
    })));
    let broken = bench.sketch_held(sketch);
    if !broken.figures.is_empty() {
        faults.push("a hexagon with a side deleted is still a figure".to_owned());
    }
    if let Some(stays) = polygon.own.iter().find(|c| broken.constraints.get(**c).is_some()) {
        faults.push(format!("an own constraint of the broken hexagon stays: {stays:?}"));
    }
    if kinds(&broken).lines != 5 {
        faults.push(format!("{} lines left, not the other five sides", kinds(&broken).lines));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_size_of_a_slot_tells_the_dimension_it_is_held_by() {
    let mut bench = Bench::new("ported-figure-slot-sizes");
    let sketch = bench.sketch();
    bench.draw(
        sketch,
        Shape::Slot(SlotBy {
            first: Spot::At(Point2 { x: 10.0, y: 8.0 }),
            second: Point2 { x: 20.0, y: 8.0 },
            width: ValueInput::Literal(3.0),
        }),
    );
    let figure = bench.sketch_held(sketch).figures.iter().next().map(|f| f.id).expect("the slot");
    let mut faults = Vec::new();
    if let Some(told) = size_key(&bench, figure, SketchSize::SlotLength) {
        faults.push(format!("a slot drawn tells a dimension of its length it does not hold: {told:?}"));
    }
    let size = FigureSize::Slot { length: Some(ValueInput::Literal(15.0)), width: Some(ValueInput::Literal(8.0)) };
    bench.run(&OpRequest::Sketch(SketchOp::SetFigure(SetFigure { sketch, figure, size, references: Vec::new() })));
    let mut told = |size: SketchSize, want: f64| {
        let held = size_key(&bench, figure, size).and_then(|k| reads(&bench, &k));
        if held.is_none_or(|v| (v - want).abs() > SAME) {
            faults.push(format!("{size:?} is told by a dimension reading {held:?}, not {want}"));
        }
    };
    told(SketchSize::SlotLength, 15.0);
    told(SketchSize::SlotWidth, 8.0);
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_polygon_given_other_sides_keeps_its_first_side_and_the_corner_a_line_ends_at() {
    let mut bench = Bench::new("ported-figure-polygon-sides");
    let sketch = bench.sketch();
    bench.draw(sketch, hexagon());
    let held = bench.sketch_held(sketch);
    let polygon = figure_of(&held, |f| matches!(f, FigureShape::Polygon(_))).expect("the hexagon");
    let side = polygon
        .curves
        .iter()
        .copied()
        .find(|e| matches!(held.entities.get(*e).map(|e| &e.kind), Some(EntityKind::Line(_))))
        .expect("a side");
    let first = ends(&held, side).start;
    let line = curves(&bench.draw(
        sketch,
        Shape::Line(LineBy { from: Spot::At(Point2 { x: 30.0, y: 30.0 }), to: Spot::At(Point2 { x: 20.0, y: 20.0 }) }),
    ))[0];
    let end = ends(&bench.sketch_held(sketch), line).end;
    // a coincidence of two ends of curves makes them one point, the one named first kept
    let tie = ConstraintKind::Coincident { first: end, second: first };
    bench.run(&constrain(sketch, tie, HeldTie::Refused));
    let sides = ValueKey::SketchItem(SketchItemValue { sketch, item: SketchItem::PolygonSides(polygon.id) });
    let mut faults = Vec::new();
    let corner = |s: &SketchRec| s.entities.get(side).map(|_| ends(s, side).start);
    if corner(&bench.sketch_held(sketch)) != Some(end) {
        faults.push("the coincidence did not make the end of the line the first corner".to_owned());
    }
    for n in [8.0, 4.0] {
        let _set = bench.set(sides.clone(), ValueInput::Literal(n));
        bench.settle();
        let s = bench.sketch_held(sketch);
        if s.entities.get(side).is_none() {
            faults.push(format!("{n} sides: the first side is another line"));
        }
        if corner(&s) != Some(end) || ends(&s, line).end != end {
            faults.push(format!("{n} sides: the line no longer ends at the first corner"));
        }
        if reads(&bench, &sides) != Some(n) {
            faults.push(format!("{n} sides: the polygon holds {:?} sides", reads(&bench, &sides)));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn an_angle_on_a_side_turns_the_width_and_height_of_the_rectangle_along_its_sides() {
    let mut bench = Bench::new("ported-figure-angle-dimensions");
    let sketch = bench.sketch();
    bench.draw(
        sketch,
        Shape::Rect(RectBy::Corners {
            first: Spot::At(Point2 { x: 10.0, y: 10.0 }),
            opposite: Point2 { x: 50.0, y: 40.0 },
        }),
    );
    let corners = rect(&bench.sketch_held(sketch)).expect("the rectangle").corners;
    let width =
        ConstraintKind::Distance { first: corners.first, second: corners.second, axis: DistanceAxis::Horizontal };
    let height =
        ConstraintKind::Distance { first: corners.second, second: corners.third, axis: DistanceAxis::Vertical };
    bench.run(&dimension(sketch, width, 40.0, HeldSize::Refused));
    bench.run(&dimension(sketch, height, 30.0, HeldSize::Refused));
    let leg =
        Leg { from: Point2 { x: 10.0, y: 10.0 }, to: Point2 { x: 40.0, y: 10.0 - 30.0 * 20f64.to_radians().tan() } };
    let drawn = lines(&mut bench, sketch, &[leg])[0];
    let line = ends(&bench.sketch_held(sketch), drawn);
    for point in [line.start, line.end] {
        bench.run(&constrain(sketch, ConstraintKind::Fixed { point }, HeldTie::Refused));
    }
    let side = LinePoints { start: corners.first, end: corners.second };
    let made = bench.run(&dimension(
        sketch,
        ConstraintKind::AngleLines { first: line, second: side },
        20.0,
        HeldSize::Refused,
    ));
    let angle = made
        .iter()
        .find_map(|id| if let AnyId::Constraint(made) = id { Some(*made) } else { None })
        .expect("the angle");
    let _set = bench.set(ValueKey::Dimension(DimensionValue { sketch, constraint: angle }), ValueInput::Literal(35.0));
    bench.settle();
    let first_at = at(&bench, sketch, corners.first);
    let second_at = at(&bench, sketch, corners.second);
    let third_at = at(&bench, sketch, corners.third);
    let w = first_at.distance(second_at);
    let h = second_at.distance(third_at);
    let turn = (second_at - first_at).heading().to_radians().to_degrees();
    let s = bench.sketch_held(sketch);
    let axes: Vec<DistanceAxis> = s
        .constraints
        .iter()
        .filter_map(|tie| {
            let ConstraintKind::Distance { first, second, axis } = tie.kind else { return None };
            let sized = [[corners.first, corners.second], [corners.second, corners.third]];
            sized.contains(&[first, second]).then_some(axis)
        })
        .collect();
    let mut faults = Vec::new();
    let solved = freedom(&bench, sketch);
    if solved.unsolved != 0 || (w - 40.0).abs() > SAME || (h - 30.0).abs() > SAME || (turn - 15.0).abs() > 1e-4 {
        faults.push(format!("turned to 15 deg: sides {w:.4} x {h:.4} at {turn:.4} deg, {solved:?}"));
    }
    if axes != [DistanceAxis::Aligned, DistanceAxis::Aligned] {
        faults.push(format!("the width and height of the turned rectangle run {axes:?}, not along its sides"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
