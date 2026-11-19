//! TWO CURVES OF ANY KIND MADE TO TOUCH MEET WHERE THEY RUN THE SAME WAY: a line, a circle, an ellipse and a spline
//! with one another, side by side and far apart, made to touch by the tangency the tool lays, stand within 0.02 mm of
//! each other where they come nearest, their ways there within 1 deg.
//!
//! Reported behaviour: a tangency took a line and a circle only.

use qymcad_curve2::Curve;
use qymcad_doc::{CurveRef, EntityKind, EntityRec, Id, LinePoints, SketchRec, SplineEnds};
use qymcad_math::Point2;
use qymcad_ops::{
    AddConstraint, CircleBy, EllipseBy, HeldTie, LineBy, OpRequest, Shape, SketchOp, SplineBy, Spot, TouchPair,
    tangency,
};

use crate::bench::{Bench, curves};

/// A curve of a case, by how it is drawn.
#[derive(Clone, Copy, Debug)]
enum Laid {
    LineLeft,
    CircleLeft,
    EllipseRight,
    EllipseLeft,
    SplineRight,
    SplineLeft,
    WideEllipse,
    WavyLeft,
    WavyRight,
}

/// An open spline through `nodes`.
fn spline(nodes: [[f64; 2]; 4]) -> Shape {
    Shape::Spline(SplineBy { nodes: nodes.map(|[x, y]| Spot::At(Point2 { x, y })).to_vec(), ends: SplineEnds::Open })
}

/// An ellipse about its centre with its half axes along X and Y.
struct Oval {
    centre: Point2,
    along_x: f64,
    along_y: f64,
}

fn ellipse(oval: &Oval) -> Shape {
    let Oval { centre, along_x, along_y } = *oval;
    Shape::Ellipse(EllipseBy {
        centre: Spot::At(centre),
        major: Point2 { x: centre.x + along_x, y: centre.y },
        through: Point2 { x: centre.x, y: centre.y + along_y },
    })
}

impl Laid {
    fn shape(self) -> Shape {
        match self {
            Laid::LineLeft => Shape::Line(LineBy {
                from: Spot::At(Point2 { x: 0.0, y: -10.0 }),
                to: Spot::At(Point2 { x: 4.0, y: 10.0 }),
            }),
            Laid::CircleLeft => {
                Shape::Circle(CircleBy::Centre { centre: Spot::At(Point2::ORIGIN), rim: Point2 { x: 5.0, y: 0.0 } })
            }
            Laid::EllipseRight => ellipse(&Oval { centre: Point2 { x: 18.0, y: 0.0 }, along_x: 6.0, along_y: 3.0 }),
            Laid::EllipseLeft => ellipse(&Oval { centre: Point2::ORIGIN, along_x: 6.0, along_y: 3.0 }),
            Laid::SplineRight => spline([[14.0, -8.0], [17.0, -2.0], [16.0, 4.0], [19.0, 9.0]]),
            Laid::SplineLeft => spline([[-2.0, -8.0], [1.0, -2.0], [0.0, 4.0], [3.0, 9.0]]),
            Laid::WideEllipse => ellipse(&Oval { centre: Point2 { x: 28.0, y: 30.0 }, along_x: 8.0, along_y: 4.0 }),
            Laid::WavyLeft => spline([[20.0, 30.0], [25.0, 35.0], [31.0, 27.0], [36.0, 32.0]]),
            Laid::WavyRight => spline([[46.0, 28.0], [51.0, 34.0], [56.0, 26.0], [61.0, 31.0]]),
        }
    }
}

/// The reference a tangency takes the curve `id` of `sketch` by.
fn reference(sketch: &SketchRec, id: Id<EntityRec>) -> CurveRef {
    match sketch.entities.get(id).map(|e| e.kind.clone()) {
        Some(EntityKind::Line(l)) => CurveRef::Line(LinePoints { start: l.start, end: l.end }),
        Some(EntityKind::Circle { centre, .. }) => CurveRef::Round { centre },
        Some(EntityKind::Arc(arc)) => CurveRef::Arc(arc),
        Some(EntityKind::Ellipse { frame, span, .. }) => CurveRef::Oval { ellipse: frame, span },
        Some(EntityKind::Spline { .. }) => CurveRef::Spline { curve: id },
        None => panic!("no curve {id:?}"),
    }
}

/// How many even places along the second curve the nearest one to the first is looked for among.
const LOOKS: u32 = 4000;
/// How many golden sections narrow the nearest place round the best of the even places.
const NARROWINGS: u32 = 80;

/// How far apart two curves stand where they come nearest, and the angle between their ways there, deg.
struct Touch {
    apart: f64,
    turn: f64,
}

fn touch(pair: [&Curve; 2]) -> Option<Touch> {
    let [first, second] = pair;
    // where two curves touch the gap grows as the square of the way off the touching, so the nearest place is found
    // along the second curve by its parameter, among even places and then by golden sections round the best of them:
    // the place nearest a polyline of 1 um and the places the curves' nearest points settle on in turn stood 0.005 mm
    // and 6 deg off a line touching a spline at its end
    let gap = |t: f64| {
        let p = second.at(t);
        first.nearest(p).point.distance(p)
    };
    let range = second.range();
    let step = (range.to - range.from) / f64::from(LOOKS);
    let best = (0..=LOOKS).map(|k| range.from + step * f64::from(k)).min_by(|a, b| gap(*a).total_cmp(&gap(*b)))?;
    let mut low = (best - step).max(range.from);
    let mut high = (best + step).min(range.to);
    let golden = (5.0_f64.sqrt() - 1.0) / 2.0;
    for _ in 0..NARROWINGS {
        let left = high - golden * (high - low);
        let right = low + golden * (high - low);
        if gap(left) < gap(right) {
            high = right;
        } else {
            low = left;
        }
    }
    let t = f64::midpoint(low, high);
    let q = second.at(t);
    let on_first = first.nearest(q);
    let ways = [first.tangent(on_first.t)?, second.tangent(t)?];
    let cos = ways[0].get().dot(ways[1].get()).abs().min(1.0);
    Some(Touch { apart: on_first.point.distance(q), turn: cos.acos().to_degrees() })
}

/// A pair of the matrix.
struct Case {
    name: &'static str,
    first: Laid,
    second: Laid,
}

#[test]
fn every_pair_made_to_touch_meets_where_it_runs_the_same_way() {
    let cases = [
        Case { name: "a line and an ellipse", first: Laid::LineLeft, second: Laid::EllipseRight },
        Case { name: "a line and a spline", first: Laid::LineLeft, second: Laid::SplineRight },
        Case { name: "a circle and an ellipse", first: Laid::CircleLeft, second: Laid::EllipseRight },
        Case { name: "an ellipse and a spline", first: Laid::EllipseLeft, second: Laid::SplineRight },
        Case { name: "two splines", first: Laid::SplineLeft, second: Laid::SplineRight },
        Case { name: "an ellipse and a spline far apart", first: Laid::WideEllipse, second: Laid::WavyRight },
        Case { name: "two splines far apart", first: Laid::WavyLeft, second: Laid::WavyRight },
    ];
    let mut faults = Vec::new();
    for case in cases {
        let mut bench = Bench::new(&format!("ported-touch-any-{}", case.name));
        let sketch = bench.sketch();
        let first = curves(&bench.draw(sketch, case.first.shape()))[0];
        let second = curves(&bench.draw(sketch, case.second.shape()))[0];
        let held = bench.sketch_held(sketch);
        let pair = TouchPair { first: reference(&held, first), second: reference(&held, second) };
        let Some(found) = tangency(&held, &pair) else {
            faults.push(format!("{}: the two cannot be made to touch", case.name));
            continue;
        };
        for kind in std::iter::once(found.touching).chain(found.held) {
            let _laid = bench.run(&OpRequest::Sketch(SketchOp::Constrain(AddConstraint {
                sketch,
                kind,
                if_held: HeldTie::Refused,
            })));
        }
        let s = bench.sketch_held(sketch);
        let a = s.entities.get(first).and_then(|e| s.curve(e));
        let b = s.entities.get(second).and_then(|e| s.curve(e));
        let (Some(a), Some(b)) = (a, b) else {
            faults.push(format!("{}: a curve is gone", case.name));
            continue;
        };
        match touch([&a, &b]) {
            Some(t) if t.apart <= 0.02 && t.turn <= 1.0 => {}
            Some(t) => faults.push(format!("{}: {:.4} apart, ways {:.2} deg apart", case.name, t.apart, t.turn)),
            None => faults.push(format!("{}: no way of a curve where they come nearest", case.name)),
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
