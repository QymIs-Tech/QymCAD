//! A POLYGON DRAGGED BY A CORNER STAYS A POLYGON: frame after frame of a gesture its sides stay as many, end to end,
//! of one length, its corners on its circle - inscribed and circumscribed, with its radius held by its dimension or
//! with that dimension deleted (the radius free, the corner dragging it).
//!
//! Reported behaviour: a polygon dragged by a corner fell apart - its sides came off one another and the figure was no
//! longer closed.

use qymcad_doc::{EntityKind, FigureShape, Id, SketchRec, ValueInput};
use qymcad_math::{Point2, Vec2};
use qymcad_ops::{DragPoints, OpRequest, PolygonBy, PolygonFit, Shape, SketchOp, Spot};
use qymcad_session::{GestureStep, OpOutcome};

use crate::bench::Bench;

/// How near two ends that meet, or a corner and its circle, stand after a frame, mm.
const NEAR: f64 = 1e-6;

/// The centre the polygon is drawn about.
const CENTRE: Point2 = Point2 { x: 0.0, y: 0.0 };

/// How far the second click stands from the centre, mm.
const REACH: f64 = 15.0;

/// The frames of the drag.
const FRAMES: u32 = 12;

/// The sides of the polygon in order, each as its two ends, and the first point of the first side.
struct Sides {
    ends: Vec<[Point2; 2]>,
    first: Option<Id<qymcad_doc::SketchPointRec>>,
}

/// The sides of the one polygon of `sketch`.
fn sides_of(bench: &Bench, sketch: Id<SketchRec>) -> Sides {
    let held = bench.sketch_held(sketch);
    let Some(figure) = held.figures.iter().find(|f| matches!(f.shape, FigureShape::Polygon(_))) else {
        return Sides { ends: Vec::new(), first: None };
    };
    let mut first = None;
    let ends = figure
        .curves
        .iter()
        .filter_map(|curve| match &held.entities.get(*curve)?.kind {
            EntityKind::Line(line) => {
                first.get_or_insert(line.start);
                Some([held.point_at(line.start)?, held.point_at(line.end)?])
            }
            EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => {
                None
            }
        })
        .collect();
    Sides { ends, first }
}

/// What is wrong with `sides` against a polygon of `count` sides.
fn faults(sides: &Sides, count: usize) -> Vec<String> {
    let mut out = Vec::new();
    if sides.ends.len() != count {
        out.push(format!("{} sides, not {count}", sides.ends.len()));
        return out;
    }
    let lengths: Vec<f64> = sides.ends.iter().map(|[a, b]| a.distance(*b)).collect();
    for (at, [_, end]) in sides.ends.iter().enumerate() {
        let next = sides.ends.get((at + 1) % count).map(|[start, _]| *start);
        if next.is_none_or(|start| start.distance(*end) > NEAR) {
            out.push(format!("side {at} ends at {end:?}, the next starts at {next:?}"));
        }
    }
    let longest = lengths.iter().copied().fold(0.0_f64, f64::max);
    let shortest = lengths.iter().copied().fold(f64::INFINITY, f64::min);
    if longest - shortest > NEAR || shortest < 1.0 {
        out.push(format!("the sides are {lengths:?}"));
    }
    out
}

/// The way the corner is led.
#[derive(Clone, Copy, Debug)]
enum Path {
    /// A quarter turn round and out.
    Around,
    /// Straight through the centre to as far on the other side. Reported behaviour: a corner dragged through the
    /// centre broke the polygon.
    ThroughCentre,
}

/// Whether the radius of the polygon keeps its dimension.
#[derive(Clone, Copy, Debug)]
enum Radius {
    Held,
    Free,
}

/// How a corner is led, with what radius, about what centre.
#[derive(Clone, Copy, Debug)]
struct Led {
    radius: Radius,
    path: Path,
    centre: Centre,
}

/// Where the centre of the polygon stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Centre {
    /// A point of its own, free.
    Free,
    /// On the origin of the sketch, fixed: the corner dragged leaves the centre where it is.
    OnOrigin,
}

#[test]
fn a_polygon_dragged_by_a_corner_keeps_its_sides_end_to_end_frame_after_frame() {
    let mut faults_all = Vec::new();
    for fit in [PolygonFit::Inscribed, PolygonFit::Circumscribed] {
        for count in [3_usize, 4, 5, 6, 8] {
            let leds = [Radius::Held, Radius::Free].into_iter().flat_map(|radius| {
                [Path::Around, Path::ThroughCentre]
                    .into_iter()
                    .flat_map(move |path| [Centre::Free, Centre::OnOrigin].map(|centre| Led { radius, path, centre }))
            });
            for led in leds {
                let Led { radius, path, centre } = led;
                let name = format!("{fit:?} {count} {led:?}");
                let mut bench = Bench::new(&format!("polygon-corner-{fit:?}-{count}-{radius:?}-{path:?}-{centre:?}"));
                let sketch = bench.sketch();
                let first = match centre {
                    Centre::Free => Spot::At(CENTRE),
                    Centre::OnOrigin => Spot::On(bench.sketch_held(sketch).frame.origin),
                };
                let shape = Shape::Polygon(PolygonBy {
                    first,
                    second: CENTRE + Vec2 { x: REACH, y: 0.0 },
                    sides: ValueInput::Literal(f64::from(u32::try_from(count).unwrap_or(0))),
                    fit,
                });
                let _made = bench.draw(sketch, shape);
                if let Radius::Free = radius {
                    // the dimension of the circle's diameter deleted: the radius left to the drag
                    let held = bench.sketch_held(sketch);
                    let constraints: Vec<_> = held
                        .constraints
                        .iter()
                        .filter(|c| matches!(c.kind, qymcad_doc::ConstraintKind::Diameter { .. }))
                        .map(|c| c.id)
                        .collect();
                    let items = qymcad_ops::SketchItems { constraints, ..qymcad_ops::SketchItems::default() };
                    let _gone = bench.session.run(&crate::bench::delete_items(sketch, items));
                }
                let drawn = sides_of(&bench, sketch);
                let Some(corner) = drawn.first else {
                    faults_all.push(format!("{name}: GUARD no polygon drawn"));
                    continue;
                };
                let from = drawn.ends.first().map_or(CENTRE, |[start, _]| *start);
                // the corner led a quarter turn round and out, a little each frame, as a hand drags it
                for k in 1..=FRAMES {
                    let t = f64::from(k) / f64::from(FRAMES);
                    let to = match path {
                        Path::Around => {
                            let turn = t * std::f64::consts::FRAC_PI_2;
                            let reach = from.distance(CENTRE) * (1.0 + 0.5 * t);
                            let start = (from.y - CENTRE.y).atan2(from.x - CENTRE.x);
                            CENTRE + Vec2 { x: reach * (start + turn).cos(), y: reach * (start + turn).sin() }
                        }
                        // from the corner through the centre to the place across it, a little off the line so no
                        // frame lands on the centre itself
                        Path::ThroughCentre => from + (CENTRE - from) * (2.0 * t) + Vec2 { x: 0.0, y: 0.3 * t },
                    };
                    let request =
                        OpRequest::Sketch(SketchOp::DragPoints(DragPoints { sketch, grip: vec![corner], to }));
                    let step = if k == 1 { GestureStep::Begin(request) } else { GestureStep::Update(request) };
                    let outcome = bench.session.gesture(step);
                    if !matches!(outcome, OpOutcome::Pending) {
                        faults_all.push(format!("{name} frame {k}: {outcome:?}"));
                        break;
                    }
                    let now = faults(&sides_of(&bench, sketch), count);
                    if !now.is_empty() {
                        faults_all.push(format!("{name} frame {k}: {now:?}"));
                        break;
                    }
                }
                let _done = bench.session.gesture(GestureStep::Finish);
                let after = faults(&sides_of(&bench, sketch), count);
                if !after.is_empty() {
                    faults_all.push(format!("{name} let go: {after:?}"));
                }
            }
        }
    }
    assert!(faults_all.is_empty(), "{}", faults_all.join("\n"));
}
