//! A copy carries the dimensions of what it copies and lays them where the copy lays the curves: a copy, a mirror
//! about an axis and about a point, a linear and a circular pattern, of a circle with its diameter or its radius, an
//! arc with its radius, a slanted line with its length, a rectangle with its width and height and an ellipse with its
//! half axis, and a paste from the clipboard 30 right and 40 up carries them too. A source with no dimension gives
//! copies with none. A text turned and copied without a font keeps its
//! words and its turn. A shape drawn on the origin moves off it, the origin staying.
//!
//! The place the label of each dimension stands at is not compared: the released matrix compared it on its own screen
//! offsets.

use qymcad_doc::{
    AnyId, ConstraintKind, ConstraintRec, CurveRef, DimensionValue, DistanceAxis, EntityKind, EntityRec, FigureShape,
    Id, LinePoints, RoundSize, SketchRec, SplineEnds, Turning, ValueInput, ValueKey,
};
use qymcad_math::{Angle, Point2, Vec2};
use qymcad_ops::{
    ArcBy, CircleBy, ClipHow, ClipRequest, EllipseBy, GeomPick, HeldSize, HeldTie, ItemTransform, LineBy, LinearLayout,
    MirrorAbout, MirrorItems, OpRequest, PatternLayout, PatternRowBy, PolygonBy, PolygonFit, RectBy, Shape, SketchOp,
    SketchPattern, SplineBy, Spot, TextBy, TransformItems,
};

use crate::bench::{Bench, curves, points};
use crate::kit::{Leg, SAME, ends, freedom, lines, point_at, rect, transformed};
use crate::ties::{constrain, dimension};

mod ties;
use ties::held_by_symmetry;

/// A shape of the matrix: what it is called, how it is drawn, which dimensions it is given.
struct Source {
    name: &'static str,
    shape: Shape,
    sizes: Sizes,
}

/// The dimensions a shape of the matrix is given.
#[derive(Clone, Copy, Debug)]
enum Sizes {
    Round(RoundSize),
    Length,
    WidthAndHeight,
    HalfAxis,
    None,
}

/// A copying tool of the matrix and the maps of the sheet taking the source onto each copy.
struct Tool {
    name: &'static str,
    copying: Copying,
    maps: &'static [Map],
}

/// How a tool of the matrix copies.
#[derive(Clone, Copy, Debug)]
enum Copying {
    /// Copied 50 down.
    Copy,
    /// Mirrored across the upright axis of the sheet.
    Mirror,
    /// Mirrored about a point standing at the origin.
    MirrorAboutPoint,
    /// Three in a row 50 apart downwards.
    Linear,
    /// Four or three over a whole turn about the origin.
    Circular(f64),
    /// Copied into the clipboard from the origin and pasted at (30, 40).
    Paste,
}

/// A map of the sheet.
#[derive(Clone, Copy, Debug)]
enum Map {
    /// Moved by this much.
    Shift(Vec2),
    /// Turned about the origin by this many degrees.
    Turn(f64),
    /// Mirrored across the upright axis.
    MirrorX,
}

impl Map {
    fn of(self, p: Point2) -> Point2 {
        match self {
            Map::Shift(by) => Point2 { x: p.x + by.x, y: p.y + by.y },
            Map::Turn(deg) => {
                let sin = deg.to_radians().sin();
                let cos = deg.to_radians().cos();
                Point2 { x: cos * p.x - sin * p.y, y: sin * p.x + cos * p.y }
            }
            Map::MirrorX => Point2 { x: -p.x, y: p.y },
        }
    }
}

const DOWN: Vec2 = Vec2 { x: 0.0, y: -50.0 };
/// Where a paste of the matrix lays what the clipboard holds.
const PASTED_AT: Vec2 = Vec2 { x: 30.0, y: 40.0 };
const TOOLS: [Tool; 7] = [
    Tool { name: "copy", copying: Copying::Copy, maps: &[Map::Shift(DOWN)] },
    Tool { name: "mirror", copying: Copying::Mirror, maps: &[Map::MirrorX] },
    Tool { name: "mirror about a point", copying: Copying::MirrorAboutPoint, maps: &[Map::Turn(180.0)] },
    Tool {
        name: "linear pattern",
        copying: Copying::Linear,
        maps: &[Map::Shift(DOWN), Map::Shift(Vec2 { x: 0.0, y: -100.0 })],
    },
    Tool {
        name: "circular pattern of 90 deg",
        copying: Copying::Circular(4.0),
        maps: &[Map::Turn(90.0), Map::Turn(180.0), Map::Turn(270.0)],
    },
    Tool {
        name: "circular pattern of 120 deg",
        copying: Copying::Circular(3.0),
        maps: &[Map::Turn(120.0), Map::Turn(240.0)],
    },
    Tool { name: "paste", copying: Copying::Paste, maps: &[Map::Shift(PASTED_AT)] },
];

fn sources() -> Vec<Source> {
    let circle = || {
        Shape::Circle(CircleBy::Centre {
            centre: Spot::At(Point2 { x: 30.0, y: 10.0 }),
            rim: Point2 { x: 35.0, y: 10.0 },
        })
    };
    let slanted = || {
        Shape::Line(LineBy { from: Spot::At(Point2 { x: 20.0, y: 5.0 }), to: Spot::At(Point2 { x: 40.0, y: 15.0 }) })
    };
    let sin = 0.3f64.sin();
    let cos = 0.3f64.cos();
    vec![
        Source { name: "a circle with its diameter", shape: circle(), sizes: Sizes::Round(RoundSize::Diameter) },
        Source { name: "a circle with its radius", shape: circle(), sizes: Sizes::Round(RoundSize::Radius) },
        Source {
            name: "an arc with its radius",
            shape: Shape::Arc(ArcBy::Centre {
                centre: Spot::At(Point2 { x: 30.0, y: 10.0 }),
                start: Spot::At(Point2 { x: 36.0, y: 10.0 }),
                end: Point2 { x: 30.0, y: 16.0 },
                turning: Turning::CounterClockwise,
            }),
            sizes: Sizes::Round(RoundSize::Radius),
        },
        Source { name: "a slanted line with its length", shape: slanted(), sizes: Sizes::Length },
        Source {
            name: "a rectangle with its width and height",
            shape: Shape::Rect(RectBy::Corners {
                first: Spot::At(Point2 { x: 20.0, y: 2.0 }),
                opposite: Point2 { x: 30.0, y: 10.0 },
            }),
            sizes: Sizes::WidthAndHeight,
        },
        Source {
            name: "an ellipse with its half axis",
            shape: Shape::Ellipse(EllipseBy {
                centre: Spot::At(Point2 { x: 40.0, y: 20.0 }),
                major: Point2 { x: 40.0 + 8.0 * cos, y: 20.0 + 8.0 * sin },
                through: Point2 { x: 40.0 - 4.0 * sin, y: 20.0 + 4.0 * cos },
            }),
            sizes: Sizes::HalfAxis,
        },
        Source { name: "a line with no dimension", shape: slanted(), sizes: Sizes::None },
    ]
}

/// Gives the curve `curve` of `sketch` the dimensions `sizes` says.
fn size(bench: &mut Bench, sketch: Id<SketchRec>, curve: Id<EntityRec>, sizes: Sizes) {
    let s = bench.sketch_held(sketch);
    let kind = s.entities.get(curve).map(|e| e.kind.clone()).expect("the curve");
    let place = |p| s.point_at(p).expect("a point of the curve");
    let corner = |x, y| point_at(&s, Point2 { x, y }).expect("a corner of the rectangle");
    let mut asked: Vec<Asked> = Vec::new();
    match sizes {
        Sizes::Round(round) => {
            let at = match kind {
                EntityKind::Circle { centre, radius } => {
                    Some(Asked { kind: ConstraintKind::Diameter { centre, size: round }, value: radius.mm })
                }
                EntityKind::Arc(arc) => Some(Asked {
                    kind: ConstraintKind::Diameter { centre: arc.centre, size: round },
                    value: place(arc.centre).distance(place(arc.start)),
                }),
                EntityKind::Line(_) | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => None,
            };
            let mut one = at.expect("a round curve");
            if round == RoundSize::Diameter {
                one.value *= 2.0;
            }
            asked.push(one);
        }
        Sizes::Length => {
            let EntityKind::Line(l) = kind else { panic!("a line") };
            let kind = ConstraintKind::Distance { first: l.start, second: l.end, axis: DistanceAxis::Aligned };
            asked.push(Asked { kind, value: 20f64.hypot(10.0) });
        }
        Sizes::WidthAndHeight => {
            let width = ConstraintKind::Distance {
                first: corner(20.0, 2.0),
                second: corner(30.0, 2.0),
                axis: DistanceAxis::Horizontal,
            };
            let height = ConstraintKind::Distance {
                first: corner(30.0, 2.0),
                second: corner(30.0, 10.0),
                axis: DistanceAxis::Vertical,
            };
            asked.extend([Asked { kind: width, value: 10.0 }, Asked { kind: height, value: 8.0 }]);
        }
        Sizes::HalfAxis => {
            let EntityKind::Ellipse { frame, .. } = kind else { panic!("an ellipse") };
            let kind =
                ConstraintKind::Distance { first: frame.centre, second: frame.major, axis: DistanceAxis::Aligned };
            asked.push(Asked { kind, value: 8.0 });
        }
        Sizes::None => {}
    }
    for one in asked {
        bench.run(&dimension(sketch, one.kind, one.value, HeldSize::Refused));
    }
}

/// A dimension asked: what it measures and its value.
struct Asked {
    kind: ConstraintKind,
    value: f64,
}

/// A dimension as it stands: the places of the points it measures and its value.
#[derive(Debug)]
struct Laid {
    ends: Vec<Point2>,
    value: f64,
}

/// Every dimension of `sketch` as it stands.
fn laid(bench: &Bench, sketch: Id<SketchRec>) -> Vec<Laid> {
    let s = bench.sketch_held(sketch);
    let read = bench.session.read();
    s.constraints
        .iter()
        .filter(|c| c.dimension.is_some())
        .map(|c| {
            let mut ends = Vec::new();
            c.kind.each_point(&mut |p| ends.extend(s.point_at(p)));
            let key = ValueKey::Dimension(DimensionValue { sketch, constraint: c.id });
            Laid { ends, value: read.head().evaluation.number(&key).unwrap_or(f64::NAN) }
        })
        .collect()
}

/// Places found and the places they should stand on.
#[derive(Clone, Copy)]
struct Placed<'a> {
    found: &'a [Point2],
    ends: &'a [Point2],
}

/// Whether the places found stand on the places asked in either order.
fn on(placed: Placed<'_>) -> bool {
    let Placed { found, ends } = placed;
    let same = |a: &[Point2], b: &[Point2]| a.len() == b.len() && a.iter().zip(b).all(|(p, q)| p.distance(*q) < SAME);
    let back: Vec<Point2> = ends.iter().rev().copied().collect();
    same(found, ends) || same(found, &back)
}

/// Copies `taken` of `sketch` as `copying` says.
fn copy(bench: &mut Bench, sketch: Id<SketchRec>, taken: Vec<Id<EntityRec>>, copying: Copying) {
    if let Copying::Paste = copying {
        let pick = GeomPick { sketch, entities: taken, base: Point2::ORIGIN, how: ClipHow::Copy };
        let _held = bench.session.clip(ClipRequest::Geometry(pick));
        let at = Point2::ORIGIN + PASTED_AT;
        let paste = bench.session.read().clipboard().and_then(|clip| clip.paste_geometry(sketch, at));
        bench.run(&paste.expect("a paste of the geometry held"));
        return;
    }
    let op = match copying {
        Copying::Paste => return,
        Copying::Copy => SketchOp::Transform(TransformItems {
            sketch,
            entities: taken,
            texts: Vec::new(),
            points: Vec::new(),
            how: ItemTransform::Copy { by: DOWN },
        }),
        Copying::Mirror => SketchOp::Mirror(MirrorItems {
            sketch,
            entities: taken,
            points: Vec::new(),
            about: MirrorAbout::Axis(qymcad_doc::Axis2::Y),
            mirror: None,
        }),
        Copying::MirrorAboutPoint => {
            let pivot = points(&bench.draw(sketch, Shape::Point(Spot::At(Point2 { x: 0.0, y: 0.0 }))))[0];
            SketchOp::Mirror(MirrorItems {
                sketch,
                entities: taken,
                points: Vec::new(),
                about: MirrorAbout::Point(pivot),
                mirror: None,
            })
        }
        Copying::Linear => SketchOp::Pattern(SketchPattern {
            sketch,
            pattern: None,
            source: taken,
            points: Vec::new(),
            layout: PatternLayout::Linear(Box::new(LinearLayout {
                first: PatternRowBy {
                    count: ValueInput::Literal(3.0),
                    step_x: ValueInput::Literal(0.0),
                    step_y: ValueInput::Literal(-50.0),
                },
                second: None,
            })),
        }),
        Copying::Circular(count) => SketchOp::Pattern(SketchPattern {
            sketch,
            pattern: None,
            source: taken,
            points: Vec::new(),
            layout: PatternLayout::Circular {
                centre: Point2 { x: 0.0, y: 0.0 },
                count: ValueInput::Literal(count),
                total_angle: ValueInput::Literal(360.0),
            },
        }),
    };
    bench.run(&OpRequest::Sketch(op));
}

#[test]
fn a_copy_carries_every_dimension_of_its_source_onto_the_places_the_map_takes_it_to() {
    let mut faults = Vec::new();
    for source in sources() {
        // a mirror holds its image by symmetry, not by dimensions carried (`a_mirror_holds_its_image_by_symmetry`)
        for tool in TOOLS.iter().filter(|tool| !held_by_symmetry(tool.copying)) {
            let mut bench = Bench::new(&format!("ported-copies-{}-{}", source.name, tool.name));
            let sketch = bench.sketch();
            let made = bench.draw(sketch, source.shape.clone());
            let taken = curves(&made);
            size(&mut bench, sketch, taken[0], source.sizes);
            let before = laid(&bench, sketch);
            copy(&mut bench, sketch, taken, tool.copying);
            let after = laid(&bench, sketch);
            let name = format!("{}, {}", source.name, tool.name);
            if after.len() != before.len() * (1 + tool.maps.len()) {
                let want = before.len() * (1 + tool.maps.len());
                faults.push(format!("{name}: {} dimensions, not {want}", after.len()));
            }
            for (k, map) in tool.maps.iter().enumerate() {
                for d in &before {
                    let ends: Vec<Point2> = d.ends.iter().map(|p| map.of(*p)).collect();
                    let found = after
                        .iter()
                        .any(|c| (c.value - d.value).abs() < SAME && on(Placed { found: &c.ends, ends: &ends }));
                    if !found {
                        faults.push(format!("{name}: copy {}: no dimension of {:.3} on {ends:?}", k + 1, d.value));
                    }
                }
            }
        }
    }
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

/// A TEXT IS TURNED AND COPIED WITHOUT A FONT: the text "I" at the origin, 7 high, with no outlines, turned 90 deg
/// about (10, 0) stands at (10, -10) turned 90; copied 20 up, a second text "I" stands at (10, 10) turned 90, and the
/// first stays.
#[test]
fn a_text_turns_and_copies_without_a_font() {
    let mut bench = Bench::new("ported-text-turned-copied");
    let sketch = bench.sketch();
    let made = bench.draw(
        sketch,
        Shape::Text(TextBy {
            at: Point2::ORIGIN,
            content: String::from("I"),
            height: ValueInput::Literal(7.0),
            turn: Angle::degrees(0.0),
            outlines: Vec::new(),
            font: None,
        }),
    );
    let text = made.iter().find_map(|id| if let AnyId::Text(t) = id { Some(*t) } else { None }).expect("a text");
    let carry = |how| {
        OpRequest::Sketch(SketchOp::Transform(TransformItems {
            sketch,
            entities: Vec::new(),
            texts: vec![text],
            points: Vec::new(),
            how,
        }))
    };
    bench.run(&carry(ItemTransform::Rotate { about: Point2 { x: 10.0, y: 0.0 }, by: ValueInput::Literal(90.0) }));
    let s = bench.sketch_held(sketch);
    let turned = s.texts.get(text).expect("the text");
    assert!(
        turned.at.distance(Point2 { x: 10.0, y: -10.0 }) < SAME && (turned.turn.to_degrees() - 90.0).abs() < SAME,
        "turned about (10, 0): at {:?}, turned {:?}",
        turned.at,
        turned.turn
    );
    let copied = bench.run(&carry(ItemTransform::Copy { by: Vec2 { x: 0.0, y: 20.0 } }));
    let copy = copied.iter().find_map(|id| if let AnyId::Text(t) = id { Some(*t) } else { None }).expect("a copy");
    let s = bench.sketch_held(sketch);
    let c = s.texts.get(copy).expect("the copy");
    assert!(
        c.at.distance(Point2 { x: 10.0, y: 10.0 }) < SAME && (c.turn.to_degrees() - 90.0).abs() < SAME && c.text == "I",
        "the copy: at {:?}, turned {:?}, says {}",
        c.at,
        c.turn,
        c.text
    );
    assert_eq!(s.texts.len(), 2, "the original went with its copy");
}

/// A SHAPE DRAWN ON THE ORIGIN LEAVES IT WHEN MOVED: a circle of 5 drawn about the origin point of the sheet itself and
/// moved by (10, 0) stands
/// about (10, 0) with its radius; a line drawn from the origin to (30, 0) and moved by (0, 10) runs (0, 10) ->
/// (30, 10); the origin of the sheet stays at (0, 0).
#[test]
fn a_shape_drawn_on_the_origin_moves_off_it_and_the_origin_stays() {
    let mut bench = Bench::new("ported-moved-off-the-origin");
    let sketch = bench.sketch();
    let origin = bench.sketch_held(sketch).frame.origin;
    let circle = curves(
        &bench
            .draw(sketch, Shape::Circle(CircleBy::Centre { centre: Spot::On(origin), rim: Point2 { x: 5.0, y: 0.0 } })),
    )[0];
    bench.run(&transformed(sketch, vec![circle], ItemTransform::Move { by: Vec2 { x: 10.0, y: 0.0 } }));
    let s = bench.sketch_held(sketch);
    let Some(EntityKind::Circle { centre, .. }) = s.entities.get(circle).map(|e| e.kind.clone()) else {
        panic!("the circle moved is gone")
    };
    let at = s.point_at(centre);
    assert!(at.is_some_and(|c| c.distance(Point2 { x: 10.0, y: 0.0 }) < SAME), "the circle stands about {at:?}");
    assert_ne!(centre, origin, "the circle moved still stands on the origin point");
    let zero = |s: &SketchRec| s.point_at(origin);
    assert_eq!(zero(&s), Some(Point2::ORIGIN), "the origin of the sheet moved with the circle");
    let radius = s.entities.get(circle).and_then(|e| s.radius_of(e)).map(|r| r.mm);
    assert!(radius.is_some_and(|r| (r - 5.0).abs() < SAME), "the circle moved has a radius of {radius:?}");
    let line = curves(
        &bench.draw(sketch, Shape::Line(LineBy { from: Spot::On(origin), to: Spot::At(Point2 { x: 30.0, y: 0.0 }) })),
    )[0];
    bench.run(&transformed(sketch, vec![line], ItemTransform::Move { by: Vec2 { x: 0.0, y: 10.0 } }));
    let s = bench.sketch_held(sketch);
    let ends = ends(&s, line);
    let place = |p| s.point_at(p);
    let start = place(ends.start);
    let end = place(ends.end);
    let runs = start.is_some_and(|p| p.distance(Point2 { x: 0.0, y: 10.0 }) < SAME)
        && end.is_some_and(|p| p.distance(Point2 { x: 30.0, y: 10.0 }) < SAME);
    assert!(runs, "the line moved runs {start:?} -> {end:?}");
    assert_ne!(ends.start, origin, "the line moved still starts on the origin point");
    assert_eq!(zero(&s), Some(Point2::ORIGIN), "the origin of the sheet moved with the line");
}

/// A figure of the matrix of copies.
#[derive(Clone, Copy, Debug)]
enum Figure {
    /// A rectangle by three points, turned 30 deg.
    Turned,
    /// A rectangle 10 x 7 turned 20 deg off a line fixed beside it by an angle dimension.
    TurnedByAnAngle,
    /// A rectangle from its centre (14, 8) to the corner (20, 12).
    FromCentre,
    /// A hexagon about (14, 8), its radius laid as a dimension.
    Polygon,
    /// A slot between (10, 8) and (20, 12), 3 wide.
    Slot,
}

/// `figure` drawn into `sketch`: the curves a person takes it by.
fn figure_drawn(bench: &mut Bench, sketch: Id<SketchRec>, figure: Figure) -> Vec<Id<EntityRec>> {
    let made = match figure {
        Figure::Turned => bench.draw(
            sketch,
            Shape::Rect(RectBy::ThreePoints {
                first: Spot::At(Point2 { x: 10.0, y: 5.0 }),
                second: Point2 { x: 18.66, y: 10.0 },
                across: Point2 { x: 15.66, y: 15.2 },
            }),
        ),
        Figure::TurnedByAnAngle => {
            let made = bench.draw(
                sketch,
                Shape::Rect(RectBy::Corners {
                    first: Spot::At(Point2 { x: 10.0, y: 5.0 }),
                    opposite: Point2 { x: 20.0, y: 12.0 },
                }),
            );
            let leg = Leg { from: Point2 { x: 10.0, y: -10.0 }, to: Point2 { x: 20.0, y: -14.0 } };
            let drawn = lines(bench, sketch, &[leg])[0];
            let line = ends(&bench.sketch_held(sketch), drawn);
            for point in [line.start, line.end] {
                bench.run(&constrain(sketch, ConstraintKind::Fixed { point }, HeldTie::Refused));
            }
            let corners = rect(&bench.sketch_held(sketch)).expect("the rectangle").corners;
            let side = LinePoints { start: corners.first, end: corners.second };
            let angle = ConstraintKind::AngleLines { first: line, second: side };
            bench.run(&dimension(sketch, angle, 20.0, HeldSize::Refused));
            made
        }
        Figure::FromCentre => bench.draw(
            sketch,
            Shape::Rect(RectBy::Centre {
                centre: Spot::At(Point2 { x: 14.0, y: 8.0 }),
                corner: Point2 { x: 20.0, y: 12.0 },
            }),
        ),
        // the polygon lays the radius of its circle as it is drawn
        Figure::Polygon => bench.draw(
            sketch,
            Shape::Polygon(PolygonBy {
                first: Spot::At(Point2 { x: 14.0, y: 8.0 }),
                second: Point2 { x: 20.0, y: 10.0 },
                sides: ValueInput::Literal(6.0),
                fit: PolygonFit::Inscribed,
            }),
        ),
        Figure::Slot => bench.draw(
            sketch,
            Shape::Slot(qymcad_ops::SlotBy {
                first: Spot::At(Point2 { x: 10.0, y: 8.0 }),
                second: Point2 { x: 20.0, y: 12.0 },
                width: ValueInput::Literal(3.0),
            }),
        ),
    };
    curves(&made)
}

/// How many radii and diameters `sketch` holds.
fn radii(sketch: &SketchRec) -> usize {
    sketch.constraints.iter().filter(|c| matches!(c.kind, ConstraintKind::Diameter { .. })).count()
}

/// A FIGURE COPIED IS A FIGURE: every tool of the matrix copying a rectangle turned, turned by an angle and drawn from
/// its centre, a polygon with its radius and a slot lays a figure record for each copy on curves of its own, held by
/// as many constraints of its own as the figure copied, with the radius of the polygon on each copy's circle, no two
/// rectangles sharing a centre, and the sketch standing as its constraints hold it. Reported behaviour: the copies
/// were plain curves - a mirrored rectangle fell apart under a dragged corner, a copied polygon had no circle of its
/// own to hold its corners; a paste from the clipboard laid plain curves still.
#[test]
fn every_figure_copied_by_every_tool_is_a_figure() {
    let figures = [Figure::Turned, Figure::TurnedByAnAngle, Figure::FromCentre, Figure::Polygon, Figure::Slot];
    let mut faults = Vec::new();
    for figure in figures {
        for tool in &TOOLS {
            let name = format!("{figure:?}, {}", tool.name);
            let mut bench = Bench::new(&format!("ported-copied-figure-{figure:?}-{}", tool.name));
            let sketch = bench.sketch();
            let taken = figure_drawn(&mut bench, sketch, figure);
            let before = bench.sketch_held(sketch);
            let old: Vec<Id<EntityRec>> = before.entities.iter().map(|e| e.id).collect();
            let own_of = |s: &SketchRec| s.figures.iter().map(|f| f.own.len()).sum::<usize>();
            copy(&mut bench, sketch, taken, tool.copying);
            let after = bench.sketch_held(sketch);
            let times = 1 + tool.maps.len();
            if after.figures.len() != before.figures.len() * times {
                faults.push(format!("{name}: {} figures, not {}", after.figures.len(), before.figures.len() * times));
            }
            for copied in after.figures.iter().filter(|f| before.figures.get(f.id).is_none()) {
                if copied.curves.iter().any(|c| old.contains(c) || after.entities.get(*c).is_none()) {
                    faults.push(format!("{name}: a copy's figure holds {:?}", copied.curves));
                }
            }
            // a mirror holds its image by symmetry, not by the figure's own ties and sizes carried
            let carried = if held_by_symmetry(tool.copying) { 1 } else { times };
            if own_of(&after) != own_of(&before) * carried {
                faults.push(format!("{name}: {} own constraints, not {}", own_of(&after), own_of(&before) * carried));
            }
            if radii(&after) != radii(&before) * carried {
                faults.push(format!(
                    "{name}: {} radii, not {}: a copy lost its size",
                    radii(&after),
                    radii(&before) * carried
                ));
            }
            let centres: Vec<_> = after
                .figures
                .iter()
                .filter_map(|f| if let FigureShape::Rectangle(frame) = f.shape { Some(frame.centre) } else { None })
                .collect();
            if centres.iter().enumerate().any(|(k, c)| centres[..k].contains(c)) {
                faults.push(format!("{name}: two rectangles share a centre: {centres:?}"));
            }
            let solved = freedom(&bench, sketch);
            if solved.unsolved != 0 || solved.conflicts != 0 {
                faults.push(format!("{name}: the copy does not stand as its constraints hold it: {solved:?}"));
            }
        }
    }
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}
