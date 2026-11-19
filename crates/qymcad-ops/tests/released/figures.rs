//! A sketch rectangle is one figure, held by its own sides and turn, never by the axes; a dragged corner changes its
//! size and not its turn; a side or an own constraint deleted breaks it into plain lines held as they plainly stand,
//! with nothing over-defined; a slot holds the length and the width it is given; every figure - a rectangle drawn any
//! way or turned by an angle dimension, a polygon, a slot - names as its own exactly the constraints it holds its shape
//! by, and none a person laid on it; an angle dimension on a side turns the rectangle
//! with nothing held twice, and once deleted the rectangle holds its turn against a drag.

use std::collections::BTreeSet;

use qymcad_doc::{
    AnyId, ConstraintKind, ConstraintRec, DimensionValue, EntityKind, EntityUse, FigureShape, Id, LinePoints,
    RectFrame, SketchPointRec, SketchRec, ValueInput, ValueKey,
};
use qymcad_math::{Point2, Vec2};
use qymcad_ops::{
    DeleteItems, DragPoints, FigureSize, HeldSize, HeldTie, OpRequest, PolygonBy, PolygonFit, RectBy, SetFigure, Shape,
    SketchItems, SketchOp, SlotBy, Spot,
};

use crate::bench::{Bench, at};
use crate::kit::{Leg, SAME, freedom, kinds, lines, rect};
use crate::ties::{constrain, dimension};

/// A way the rectangle 40 x 30 is drawn and the turn of its first side, deg.
#[derive(Clone, Copy, Debug)]
enum Way {
    /// By the corners (10, 10) and (50, 40).
    Corners,
    /// From its centre (30, 25) to the corner (50, 40).
    Centre,
    /// By three points, turned 30 deg about (10, 10).
    ThreePoints,
}

impl Way {
    fn turn(self) -> f64 {
        match self {
            Way::Corners | Way::Centre => 0.0,
            Way::ThreePoints => 30.0,
        }
    }

    fn shape(self) -> RectBy {
        let cos = 30f64.to_radians().cos();
        let sin = 30f64.to_radians().sin();
        match self {
            Way::Corners => {
                RectBy::Corners { first: Spot::At(Point2 { x: 10.0, y: 10.0 }), opposite: Point2 { x: 50.0, y: 40.0 } }
            }
            Way::Centre => {
                RectBy::Centre { centre: Spot::At(Point2 { x: 30.0, y: 25.0 }), corner: Point2 { x: 50.0, y: 40.0 } }
            }
            Way::ThreePoints => RectBy::ThreePoints {
                first: Spot::At(Point2 { x: 10.0, y: 10.0 }),
                second: Point2 { x: 10.0 + 40.0 * cos, y: 10.0 + 40.0 * sin },
                across: Point2 { x: 10.0 + 40.0 * cos - 30.0 * sin, y: 10.0 + 40.0 * sin + 30.0 * cos },
            },
        }
    }
}

/// A rectangle drawn `way` in a fresh sketch.
struct Drawn {
    bench: Bench,
    sketch: Id<SketchRec>,
}

fn drawn(name: &str, way: Way) -> Drawn {
    let mut bench = Bench::new(&format!("ported-figure-{name}-{way:?}"));
    let sketch = bench.sketch();
    bench.draw(sketch, Shape::Rect(way.shape()));
    Drawn { bench, sketch }
}

/// The turn of the first side, deg, the lengths of the first two sides, and how far its first corner stands from
/// square (the cosine between the two sides there).
#[derive(Debug)]
struct Stands {
    turn: f64,
    width: f64,
    height: f64,
    off_square: f64,
}

fn stands(bench: &Bench, sketch: Id<SketchRec>, frame: RectFrame) -> Stands {
    let place = |p: Id<SketchPointRec>| at(bench, sketch, p);
    let first = place(frame.corners.first);
    let second = place(frame.corners.second);
    let fourth = place(frame.corners.fourth);
    let along = Vec2 { x: second.x - first.x, y: second.y - first.y };
    let across = Vec2 { x: fourth.x - first.x, y: fourth.y - first.y };
    let width = along.length();
    let height = across.length();
    Stands {
        turn: along.heading().to_radians().to_degrees(),
        width,
        height,
        off_square: along.dot(across) / (width * height),
    }
}

/// How many constraints of `sketch` `pick` takes.
fn count(sketch: &SketchRec, pick: fn(&ConstraintKind) -> bool) -> usize {
    sketch.constraints.iter().filter(|c| pick(&c.kind)).count()
}

#[test]
fn a_rectangle_drawn_any_way_is_one_figure_held_by_its_shape_with_a_centre() {
    let mut faults = Vec::new();
    for way in [Way::Corners, Way::Centre, Way::ThreePoints] {
        let Drawn { bench, sketch } = drawn("held", way);
        let s = bench.sketch_held(sketch);
        if s.figures.len() != 1 {
            faults.push(format!("{way:?}: {} figures, not one", s.figures.len()));
            continue;
        }
        let Some(frame) = rect(&s) else {
            faults.push(format!("{way:?}: the figure is no rectangle"));
            continue;
        };
        if count(&s, |k| matches!(k, ConstraintKind::Horizontal { .. } | ConstraintKind::Vertical { .. })) > 0 {
            faults.push(format!("{way:?}: the rectangle is held level or upright"));
        }
        let turns: Vec<f64> = s
            .constraints
            .iter()
            .filter_map(|c| match &c.kind {
                ConstraintKind::Orientation { turn, .. } => Some(turn.to_degrees()),
                ConstraintKind::Fixed { .. }
                | ConstraintKind::FixedRadius { .. }
                | ConstraintKind::Horizontal { .. }
                | ConstraintKind::Vertical { .. }
                | ConstraintKind::Coincident { .. }
                | ConstraintKind::Distance { .. }
                | ConstraintKind::Parallel { .. }
                | ConstraintKind::Perpendicular { .. }
                | ConstraintKind::Equal { .. }
                | ConstraintKind::Angle { .. }
                | ConstraintKind::Collinear { .. }
                | ConstraintKind::Midpoint { .. }
                | ConstraintKind::MidpointOnArc { .. }
                | ConstraintKind::Tangent { .. }
                | ConstraintKind::CircleTangent { .. }
                | ConstraintKind::Symmetric { .. }
                | ConstraintKind::PointOnLine { .. }
                | ConstraintKind::EqualRadius { .. }
                | ConstraintKind::PointOnCircle { .. }
                | ConstraintKind::PointOnEllipse { .. }
                | ConstraintKind::PointOnCurve { .. }
                | ConstraintKind::TangentCurves { .. }
                | ConstraintKind::Concentric { .. }
                | ConstraintKind::AngleLines { .. }
                | ConstraintKind::Diameter { .. }
                | ConstraintKind::DistancePL { .. }
                | ConstraintKind::EdgeDistance { .. }
                | ConstraintKind::CurveDistance { .. }
                | ConstraintKind::ArcLength { .. } => None,
            })
            .collect();
        if !turns.iter().any(|t| (t - way.turn()).abs() < 1e-9) {
            faults.push(format!("{way:?}: no turn of its own at {} deg: {turns:?}", way.turn()));
        }
        let sides = s.entities.iter().filter(|e| e.usage == EntityUse::Geometry).count();
        let diagonals = s.entities.iter().filter(|e| e.usage == EntityUse::Construction).count();
        let want = if matches!(way, Way::Centre) { 2 } else { 0 };
        if sides != 4 || diagonals != want {
            faults.push(format!("{way:?}: {sides} sides and {diagonals} diagonals, not 4 and {want}"));
        }
        let place = |p| at(&bench, sketch, p);
        let middle = |p: Point2, q: Point2| Point2 { x: f64::midpoint(p.x, q.x), y: f64::midpoint(p.y, q.y) };
        let m = place(frame.centre);
        let ac = middle(place(frame.corners.first), place(frame.corners.third));
        let bd = middle(place(frame.corners.second), place(frame.corners.fourth));
        if m.distance(ac) > SAME || m.distance(bd) > SAME {
            faults.push(format!("{way:?}: the centre {m:?} is not the middle of the diagonals"));
        }
        let left = freedom(&bench, sketch);
        if left.free != 4 || left.redundant != 0 {
            faults.push(format!("{way:?}: {} freedoms and {} redundant, not 4 and 0", left.free, left.redundant));
        }
        if matches!(way, Way::Centre) && m.distance(Point2 { x: 30.0, y: 25.0 }) > SAME {
            faults.push(format!("drawn from (30, 25): the centre stands at {m:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_dragged_corner_changes_the_size_of_a_rectangle_and_not_its_turn() {
    let mut faults = Vec::new();
    for way in [Way::Corners, Way::ThreePoints] {
        let Drawn { mut bench, sketch } = drawn("dragged", way);
        let frame = rect(&bench.sketch_held(sketch)).expect("the rectangle");
        let before = stands(&bench, sketch, frame);
        let corner = frame.corners.third;
        let from = at(&bench, sketch, corner);
        bench.run(&OpRequest::Sketch(SketchOp::DragPoints(DragPoints {
            sketch,
            grip: vec![corner],
            to: Point2 { x: from.x + 7.0, y: from.y + 3.0 },
        })));
        let after = stands(&bench, sketch, frame);
        if (after.turn - before.turn).abs() > 1e-6 || after.off_square.abs() > 1e-6 {
            faults.push(format!("{way:?}: the drag turned the rectangle: {before:?} -> {after:?}"));
        }
        if (after.width - before.width).abs() < 1e-3 && (after.height - before.height).abs() < 1e-3 {
            faults.push(format!("{way:?}: the drag changed nothing"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Deletes `items` of `sketch`.
fn delete(bench: &mut Bench, sketch: Id<SketchRec>, items: SketchItems) {
    bench.run(&OpRequest::Sketch(SketchOp::DeleteItems(DeleteItems { sketch, items })));
}

#[test]
fn a_rectangle_losing_a_side_leaves_three_plain_lines_without_its_centre_and_diagonals() {
    let Drawn { mut bench, sketch } = drawn("side-gone", Way::Centre);
    let frame = rect(&bench.sketch_held(sketch)).expect("the rectangle");
    delete(&mut bench, sketch, SketchItems { entities: vec![frame.sides.first], ..SketchItems::default() });
    let s = bench.sketch_held(sketch);
    assert!(s.figures.is_empty(), "the figure stayed");
    assert!(s.entities.iter().all(|e| e.usage == EntityUse::Geometry), "a diagonal stayed");
    assert!(s.points.get(frame.centre).is_none(), "the centre stayed");
    let own = |k: &ConstraintKind| {
        matches!(
            k,
            ConstraintKind::Orientation { .. }
                | ConstraintKind::Midpoint { .. }
                | ConstraintKind::Parallel { .. }
                | ConstraintKind::Perpendicular { .. }
        )
    };
    assert_eq!(count(&s, own), 0, "a constraint of the figure stayed: {:?}", s.constraints);
    assert_eq!(kinds(&s).lines, 3, "the other three sides did not stay");
}

/// The unit way of every line of `sketch`, after its first corner is dragged by (7, 4).
fn ways_after_a_drag(bench: &mut Bench, sketch: Id<SketchRec>) -> Vec<Vec2> {
    let s = bench.sketch_held(sketch);
    let ends: Vec<LinePoints> =
        s.entities.iter().filter_map(|e| if let EntityKind::Line(l) = e.kind { Some(l) } else { None }).collect();
    let corner = ends[0].start;
    let from = at(bench, sketch, corner);
    bench.run(&OpRequest::Sketch(SketchOp::DragPoints(DragPoints {
        sketch,
        grip: vec![corner],
        to: Point2 { x: from.x + 7.0, y: from.y + 4.0 },
    })));
    ends.iter()
        .map(|l| {
            let a = at(bench, sketch, l.start);
            let b = at(bench, sketch, l.end);
            let length = a.distance(b);
            Vec2 { x: (b.x - a.x) / length, y: (b.y - a.y) / length }
        })
        .collect()
}

#[test]
fn an_upright_rectangle_broken_leaves_its_lines_level_and_upright_and_a_turned_one_square() {
    let Drawn { mut bench, sketch } = drawn("broken-upright", Way::Corners);
    let frame = rect(&bench.sketch_held(sketch)).expect("the rectangle");
    delete(&mut bench, sketch, SketchItems { entities: vec![frame.sides.third], ..SketchItems::default() });
    let s = bench.sketch_held(sketch);
    let level = count(&s, |k| matches!(k, ConstraintKind::Horizontal { .. }));
    let upright = count(&s, |k| matches!(k, ConstraintKind::Vertical { .. }));
    assert!(level == 1 && upright == 2, "{level} level and {upright} upright: {:?}", s.constraints);
    assert_eq!(freedom(&bench, sketch).redundant, 0, "the lines left are over-defined");
    let ways = ways_after_a_drag(&mut bench, sketch);
    assert!(ways.iter().all(|w| w.x.abs() < 1e-6 || w.y.abs() < 1e-6), "the drag pulled them off the axes: {ways:?}");

    let Drawn { mut bench, sketch } = drawn("broken-turned", Way::ThreePoints);
    let frame = rect(&bench.sketch_held(sketch)).expect("the rectangle");
    delete(&mut bench, sketch, SketchItems { entities: vec![frame.sides.third], ..SketchItems::default() });
    assert!(!bench.sketch_held(sketch).constraints.is_empty(), "nothing was laid on the lines of a turned rectangle");
    assert_eq!(freedom(&bench, sketch).redundant, 0, "the lines left are over-defined");
    let ways = ways_after_a_drag(&mut bench, sketch);
    let mut square = 0;
    let mut parallel = 0;
    for (i, a) in ways.iter().enumerate() {
        for b in &ways[i + 1..] {
            square += usize::from(a.dot(*b).abs() < 1e-6);
            parallel += usize::from((a.x * b.y - a.y * b.x).abs() < 1e-6);
        }
    }
    assert!(square == 2 && parallel == 1, "the drag pulled the turned lines out of square: {ways:?}");
}

#[test]
fn the_two_sides_of_one_length_left_are_held_equal_and_not_parallel_over_level() {
    let Drawn { mut bench, sketch } = drawn("broken-equal", Way::Corners);
    let frame = rect(&bench.sketch_held(sketch)).expect("the rectangle");
    delete(&mut bench, sketch, SketchItems { entities: vec![frame.sides.fourth], ..SketchItems::default() });
    let s = bench.sketch_held(sketch);
    let equal = count(&s, |k| matches!(k, ConstraintKind::Equal { .. }));
    let parallel = count(&s, |k| matches!(k, ConstraintKind::Parallel { .. }));
    assert!(equal == 1 && parallel == 0, "{equal} equal, {parallel} parallel: {:?}", s.constraints);
    assert_eq!(freedom(&bench, sketch).redundant, 0, "the lines left are over-defined");
}

#[test]
fn a_rectangle_broken_by_an_own_constraint_keeps_its_four_sides_level_and_upright() {
    let Drawn { mut bench, sketch } = drawn("broken-tie", Way::Corners);
    let s = bench.sketch_held(sketch);
    let own: Id<ConstraintRec> = s.figures.iter().next().and_then(|f| f.own.first().copied()).expect("an own tie");
    delete(&mut bench, sketch, SketchItems { constraints: vec![own], ..SketchItems::default() });
    let s = bench.sketch_held(sketch);
    assert!(s.figures.is_empty(), "setup: the rectangle is broken");
    let level = count(&s, |k| matches!(k, ConstraintKind::Horizontal { .. }));
    let upright = count(&s, |k| matches!(k, ConstraintKind::Vertical { .. }));
    assert!(level == 2 && upright == 2, "{level} level and {upright} upright: {:?}", s.constraints);
    assert_eq!(freedom(&bench, sketch).redundant, 0, "the sides left are over-defined");
}

/// The ends of a slot as they stand: the distance between the centres of its two arcs, and their radii.
#[derive(Debug)]
struct SlotEnds {
    apart: Option<f64>,
    radii: Vec<f64>,
}

/// What a slot should hold: the length between the centres of its ends and their radius.
#[derive(Clone, Copy)]
struct SlotWant {
    length: f64,
    radius: f64,
}

/// The ends of the slot of `sketch`.
fn slot_ends(bench: &Bench, sketch: Id<SketchRec>) -> SlotEnds {
    let s = bench.sketch_held(sketch);
    let arcs: Vec<qymcad_doc::ArcPoints> =
        s.entities.iter().filter_map(|e| if let EntityKind::Arc(arc) = e.kind { Some(arc) } else { None }).collect();
    let place = |p| at(bench, sketch, p);
    let radii = arcs.iter().map(|a| place(a.centre).distance(place(a.start))).collect();
    let apart = (arcs.len() == 2).then(|| place(arcs[0].centre).distance(place(arcs[1].centre)));
    SlotEnds { apart, radii }
}

/// A SLOT HOLDS ITS LENGTH AND ITS WIDTH: drawn 30 between the centres of its ends and 10 across, its ends stand 30
/// apart with radii of 5; sized 40 long and 12 across, 40 apart with radii of 6.
#[test]
fn a_slot_holds_the_length_and_the_width_it_is_given() {
    let mut bench = Bench::new("ported-figure-slot");
    let sketch = bench.sketch();
    let _made = bench.draw(
        sketch,
        Shape::Slot(SlotBy {
            first: Spot::At(Point2 { x: 0.0, y: 0.0 }),
            second: Point2 { x: 30.0, y: 0.0 },
            width: ValueInput::Literal(10.0),
        }),
    );
    let holds = |ends: &SlotEnds, want: SlotWant| {
        ends.apart.is_some_and(|d| (d - want.length).abs() < SAME)
            && ends.radii.iter().all(|r| (r - want.radius).abs() < SAME)
    };
    let drawn = slot_ends(&bench, sketch);
    assert!(holds(&drawn, SlotWant { length: 30.0, radius: 5.0 }), "drawn 30 x 10: {drawn:?}");
    let figure = bench
        .sketch_held(sketch)
        .figures
        .iter()
        .find(|f| matches!(f.shape, FigureShape::Slot))
        .map(|f| f.id)
        .expect("the slot is a figure");
    let size = FigureSize::Slot { length: Some(ValueInput::Literal(40.0)), width: Some(ValueInput::Literal(12.0)) };
    bench.run(&OpRequest::Sketch(SketchOp::SetFigure(SetFigure { sketch, figure, size, references: Vec::new() })));
    let sized = slot_ends(&bench, sketch);
    assert!(holds(&sized, SlotWant { length: 40.0, radius: 6.0 }), "sized 40 x 12: {sized:?}");
}

/// A RECTANGLE DRAWN AS CONSTRUCTION IS A RECTANGLE: drawn 40 x 30 from the origin as construction, it is one figure
/// that reads as a rectangle, its four sides construction.
#[test]
fn a_rectangle_drawn_as_construction_is_a_rectangle() {
    let mut bench = Bench::new("ported-figure-construction-rect");
    let sketch = bench.sketch();
    let shape = Shape::Rect(RectBy::Corners {
        first: Spot::At(Point2 { x: 0.0, y: 0.0 }),
        opposite: Point2 { x: 40.0, y: 30.0 },
    });
    let _drawn = bench.draw_as(sketch, shape, EntityUse::Construction);
    let s = bench.sketch_held(sketch);
    assert_eq!(s.figures.len(), 1, "a rectangle drawn as construction is {} figures", s.figures.len());
    assert!(rect(&s).is_some(), "the figure of a rectangle drawn as construction is no rectangle");
    let sides: Vec<EntityUse> = s.entities.iter().map(|e| e.usage).collect();
    assert!(
        sides.len() == 4 && sides.iter().all(|usage| *usage == EntityUse::Construction),
        "its sides are {sides:?}, not four of construction"
    );
}

/// A figure of the matrix of own constraints.
#[derive(Clone, Copy, Debug)]
enum Figure {
    /// A rectangle drawn `Way`, a corner fixed by a person.
    Rectangle(Way),
    /// A rectangle by its corners 20 deg off a line fixed at -20 deg, by an angle dimension on its first side.
    TurnedByAnAngle,
    /// A hexagon in a circle of R10 about the origin, its centre fixed by a person.
    Polygon,
    /// A slot of 20 between its centres and 4 wide, a side held level by a person.
    Slot,
}

/// The constraint among the records `made`.
fn constraint_made(made: &[AnyId]) -> Id<ConstraintRec> {
    made.iter().find_map(|id| if let AnyId::Constraint(c) = id { Some(*c) } else { None }).expect("a constraint")
}

/// A figure drawn and the constraints a person laid on it afterwards.
struct Laid {
    drawn: Drawn,
    laid: BTreeSet<Id<ConstraintRec>>,
}

/// `figure` drawn in a fresh sketch, and the constraints a person laid on it afterwards.
fn laid_on(figure: Figure) -> Laid {
    let mut laid = BTreeSet::new();
    let drawn = match figure {
        Figure::Rectangle(way) => {
            let Drawn { mut bench, sketch } = drawn("own", way);
            let corner = rect(&bench.sketch_held(sketch)).expect("the rectangle").corners.first;
            laid.insert(constraint_made(&bench.run(&constrain(
                sketch,
                ConstraintKind::Fixed { point: corner },
                HeldTie::Refused,
            ))));
            Drawn { bench, sketch }
        }
        Figure::TurnedByAnAngle => {
            let Drawn { mut bench, sketch } = drawn("own-turned", Way::Corners);
            let line = lines(
                &mut bench,
                sketch,
                &[Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 30.0, y: -30.0 * 20f64.to_radians().tan() } }],
            )[0];
            let line = crate::kit::ends(&bench.sketch_held(sketch), line);
            for point in [line.start, line.end] {
                laid.insert(constraint_made(&bench.run(&constrain(
                    sketch,
                    ConstraintKind::Fixed { point },
                    HeldTie::Refused,
                ))));
            }
            let corners = rect(&bench.sketch_held(sketch)).expect("the rectangle").corners;
            let side = LinePoints { start: corners.first, end: corners.second };
            bench.run(&dimension(
                sketch,
                ConstraintKind::AngleLines { first: line, second: side },
                20.0,
                HeldSize::Refused,
            ));
            Drawn { bench, sketch }
        }
        Figure::Polygon => {
            let mut bench = Bench::new("ported-figure-own-polygon");
            let sketch = bench.sketch();
            bench.draw(
                sketch,
                Shape::Polygon(PolygonBy {
                    first: Spot::At(Point2::ORIGIN),
                    second: Point2 { x: 10.0, y: 0.0 },
                    sides: ValueInput::Literal(6.0),
                    fit: PolygonFit::Inscribed,
                }),
            );
            let held = bench.sketch_held(sketch);
            let centre = held
                .entities
                .iter()
                .find_map(|e| if let EntityKind::Circle { centre, .. } = e.kind { Some(centre) } else { None })
                .expect("the circle of the polygon");
            laid.insert(constraint_made(&bench.run(&constrain(
                sketch,
                ConstraintKind::Fixed { point: centre },
                HeldTie::Refused,
            ))));
            Drawn { bench, sketch }
        }
        Figure::Slot => {
            let mut bench = Bench::new("ported-figure-own-slot");
            let sketch = bench.sketch();
            bench.draw(
                sketch,
                Shape::Slot(SlotBy {
                    first: Spot::At(Point2::ORIGIN),
                    second: Point2 { x: 20.0, y: 0.0 },
                    width: ValueInput::Literal(4.0),
                }),
            );
            let held = bench.sketch_held(sketch);
            let side = held
                .entities
                .iter()
                .find_map(|e| if let EntityKind::Line(ends) = e.kind { Some(ends) } else { None })
                .expect("a side of the slot");
            let level = ConstraintKind::Horizontal { first: side.start, second: side.end };
            laid.insert(constraint_made(&bench.run(&constrain(sketch, level, HeldTie::Refused))));
            Drawn { bench, sketch }
        }
    };
    Laid { drawn, laid }
}

#[test]
fn every_figure_names_its_own_constraints_and_nothing_laid_on_it() {
    let figures = [
        Figure::Rectangle(Way::Corners),
        Figure::Rectangle(Way::Centre),
        Figure::Rectangle(Way::ThreePoints),
        Figure::TurnedByAnAngle,
        Figure::Polygon,
        Figure::Slot,
    ];
    let mut faults = Vec::new();
    for figure in figures {
        let Laid { drawn: Drawn { bench, sketch }, laid } = laid_on(figure);
        let s = bench.sketch_held(sketch);
        let own: BTreeSet<Id<ConstraintRec>> = s.figures.iter().flat_map(|f| f.own.iter().copied()).collect();
        let shape: BTreeSet<Id<ConstraintRec>> =
            s.constraints.iter().filter(|c| c.dimension.is_none() && !laid.contains(&c.id)).map(|c| c.id).collect();
        let kind = |c: &Id<ConstraintRec>| s.constraints.get(*c).map(|c| format!("{:?}", c.kind)).unwrap_or_default();
        let shown: Vec<String> = shape.difference(&own).map(kind).collect();
        let hidden: Vec<String> = own.difference(&shape).map(kind).collect();
        if own.is_empty() || !shown.is_empty() || !hidden.is_empty() {
            faults.push(format!(
                "{figure:?}: {} own; of its shape not own: {shown:?}; own not of its shape: {hidden:?}",
                own.len()
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn an_angle_dimension_on_a_side_turns_the_rectangle_and_once_deleted_leaves_its_turn_held() {
    let Laid { drawn: Drawn { mut bench, sketch }, laid: _ } = laid_on(Figure::TurnedByAnAngle);
    let held = bench.sketch_held(sketch);
    let angle = held
        .constraints
        .iter()
        .find(|c| matches!(c.kind, ConstraintKind::AngleLines { .. }))
        .map(|c| c.id)
        .expect("the angle dimension");
    let frame = rect(&held).expect("the rectangle");
    let key = ValueKey::Dimension(DimensionValue { sketch, constraint: angle });
    let _set = bench.set(key, ValueInput::Literal(35.0));
    bench.settle();
    let mut faults = Vec::new();
    let turned = stands(&bench, sketch, frame);
    if (turned.turn - 15.0).abs() > 1e-4 || turned.off_square.abs() > 1e-6 {
        faults.push(format!("35 deg against a line at -20: the rectangle stands {turned:?}, not at 15 deg and square"));
    }
    let f = freedom(&bench, sketch);
    if f.redundant != 0 || f.conflicts != 0 {
        faults.push(format!("the rectangle holds a turn of its own beside the angle: {f:?}"));
    }
    delete(&mut bench, sketch, SketchItems { constraints: vec![angle], ..SketchItems::default() });
    let before = stands(&bench, sketch, frame);
    let corner = frame.corners.third;
    let from = at(&bench, sketch, corner);
    bench.run(&OpRequest::Sketch(SketchOp::DragPoints(DragPoints {
        sketch,
        grip: vec![corner],
        to: Point2 { x: from.x + 5.0, y: from.y - 9.0 },
    })));
    let after = stands(&bench, sketch, frame);
    if (after.turn - before.turn).abs() > 1e-6 {
        faults.push(format!("the angle deleted, a dragged corner turned the rectangle: {before:?} -> {after:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
