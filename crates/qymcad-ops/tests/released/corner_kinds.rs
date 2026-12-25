//! A CORNER OF ANY TWO CURVES IS ROUNDED AND CHAMFERED IN THE SKETCH: a line, an arc, an open spline and an arc of an
//! ellipse arriving at a point, each of them leaving it, every pair rounded by 2, chamfered by 2 and chamfered by legs
//! of 2 and 3. After each cut the sketch holds the two sides and the cut alone - an arc for a rounding, a line for a
//! chamfer - the ends of the cut stand on the curves the sides were, the sides left lie along those curves, and each
//! side ends where the cut does. Each of the
//! 16 roundings holds its corner when the far end of a side is dragged.

use qymcad_curve2::Curve;
use qymcad_doc::{EntityKind, EntityRec, Id, SketchRec, SplineEnds, Turning, ValueInput};
use qymcad_math::{Length, Point2};
use qymcad_ops::{
    ArcBy, CornerCut, CornerSet, CornerTool, DragPoints, EllipseArcBy, EllipseBy, LineBy, OpRequest, Shape, SketchOp,
    SplineBy, Spot, Stitch,
};
use qymcad_session::GestureStep;

use crate::bench::{Bench, curves};
use crate::kit::{corner_cut, point_at};

/// How far a point may stand off the curve it is on.
const ON: f64 = 1e-6;

/// A kind of curve at the corner.
#[derive(Clone, Copy, Debug)]
enum Kind {
    Line,
    Arc,
    OpenSpline,
    ArcOfEllipse,
}

const KINDS: [Kind; 4] = [Kind::Line, Kind::Arc, Kind::OpenSpline, Kind::ArcOfEllipse];

/// The chord and the length of the arc asked, mm: every pair takes it. Against the bends of the spline the chord of a
/// rounding goes from 1.55 to 8.5 at once as its radius grows past 7.1, and a chord of 2 is none it can have.
const MEASURED: f64 = 0.5;

/// A cut of the corner.
#[derive(Clone, Copy, Debug)]
enum Cut {
    Fillet,
    FilletChord,
    FilletArc,
    Chamfer,
    ChamferTwo,
}

/// The curve of `kind` arriving at the origin from the left.
fn arriving(kind: Kind) -> Shape {
    match kind {
        Kind::Line => {
            Shape::Line(LineBy { from: Spot::At(Point2 { x: -12.0, y: 0.0 }), to: Spot::At(Point2 { x: 0.0, y: 0.0 }) })
        }
        Kind::Arc => Shape::Arc(ArcBy::Centre {
            centre: Spot::At(Point2 { x: -6.0, y: 0.0 }),
            start: Spot::At(Point2 { x: -6.0, y: -6.0 }),
            end: Point2 { x: 0.0, y: 0.0 },
            turning: Turning::CounterClockwise,
        }),
        Kind::OpenSpline => Shape::Spline(SplineBy {
            nodes: [
                Point2 { x: -12.0, y: -3.0 },
                Point2 { x: -8.0, y: 1.0 },
                Point2 { x: -4.0, y: -2.0 },
                Point2 { x: 0.0, y: 0.0 },
            ]
            .map(Spot::At)
            .to_vec(),
            ends: SplineEnds::Open,
        }),
        // the left end of an ellipse 10 by 5 centred at (6, -4), from the origin round to (0, -8)
        Kind::ArcOfEllipse => Shape::EllipseArc(EllipseArcBy {
            ellipse: EllipseBy {
                centre: Spot::At(Point2 { x: 6.0, y: -4.0 }),
                major: Point2 { x: 16.0, y: -4.0 },
                through: Point2 { x: 6.0, y: 1.0 },
            },
            start: Point2 { x: 0.0, y: 0.0 },
            end: Point2 { x: 0.0, y: -8.0 },
        }),
    }
}

/// The curve of `kind` leaving the origin to the right.
fn leaving(kind: Kind) -> Shape {
    match kind {
        Kind::Line => {
            Shape::Line(LineBy { from: Spot::At(Point2 { x: 0.0, y: 0.0 }), to: Spot::At(Point2 { x: 8.0, y: 10.0 }) })
        }
        Kind::Arc => Shape::Arc(ArcBy::Centre {
            centre: Spot::At(Point2 { x: -4.68, y: 3.72 }),
            start: Spot::At(Point2 { x: 0.0, y: 0.0 }),
            end: Point2 { x: 0.9, y: 5.92 },
            turning: Turning::CounterClockwise,
        }),
        Kind::OpenSpline => Shape::Spline(SplineBy {
            nodes: [
                Point2 { x: 0.0, y: 0.0 },
                Point2 { x: 3.0, y: 5.0 },
                Point2 { x: 7.0, y: 6.0 },
                Point2 { x: 10.0, y: 11.0 },
            ]
            .map(Spot::At)
            .to_vec(),
            ends: SplineEnds::Open,
        }),
        // the lower end of an upright ellipse 10 by 5 centred at (4, 6), from the origin down round to (8, 0)
        Kind::ArcOfEllipse => Shape::EllipseArc(EllipseArcBy {
            ellipse: EllipseBy {
                centre: Spot::At(Point2 { x: 4.0, y: 6.0 }),
                major: Point2 { x: 4.0, y: 16.0 },
                through: Point2 { x: 9.0, y: 6.0 },
            },
            start: Point2 { x: 0.0, y: 0.0 },
            end: Point2 { x: 8.0, y: 0.0 },
        }),
    }
}

/// The tool of `cut`.
fn tool(cut: Cut) -> CornerTool {
    let lit = ValueInput::Literal;
    match cut {
        Cut::Fillet => CornerTool::Fillet { radius: lit(2.0) },
        Cut::FilletChord => CornerTool::FilletChord { chord: lit(MEASURED) },
        Cut::FilletArc => CornerTool::FilletArc { length: lit(MEASURED) },
        Cut::Chamfer => CornerTool::Chamfer { first: lit(2.0), second: lit(2.0) },
        Cut::ChamferTwo => CornerTool::Chamfer { first: lit(2.0), second: lit(3.0) },
    }
}

/// How far `q` stands off the nearest of `sides`.
fn off(sides: &[Curve], q: Point2) -> f64 {
    sides.iter().map(|c| c.nearest(q).point.distance(q)).fold(f64::MAX, f64::min)
}

/// What is wrong with the sketch after `cut`, against the curves `sides` were before it.
fn wrong(sketch: &SketchRec, before: &[Id<EntityRec>], sides: &[Curve], cut: Cut) -> Option<String> {
    if sketch.entities.len() != 3 {
        return Some(format!("the sketch holds {} curves, not the two sides and the cut", sketch.entities.len()));
    }
    let Some(made) = sketch.entities.iter().find(|e| !before.contains(&e.id)) else {
        return Some("no curve of the cut".to_owned());
    };
    let right_kind = match cut {
        Cut::Fillet | Cut::FilletChord | Cut::FilletArc => matches!(made.kind, EntityKind::Arc { .. }),
        Cut::Chamfer | Cut::ChamferTwo => matches!(made.kind, EntityKind::Line(_)),
    };
    if !right_kind {
        return Some(format!("the cut is {:?}", made.kind));
    }
    let Some(ends) = sketch.curve(made).and_then(|c| c.ends()) else {
        return Some("the cut has no ends".to_owned());
    };
    let measure = match cut {
        Cut::FilletChord => Some(ends.start.distance(ends.end)),
        Cut::FilletArc => sketch.curve(made).map(|arc| arc.length()),
        Cut::Fillet | Cut::Chamfer | Cut::ChamferTwo => None,
    };
    if let Some(got) = measure.filter(|got| (got - MEASURED).abs() > 1e-6) {
        return Some(format!("the size asked is {MEASURED}, the rounding measures {got:.6}"));
    }
    for q in [ends.start, ends.end] {
        if off(sides, q) > ON {
            return Some(format!("an end of the cut stands {:.2e} off the curves", off(sides, q)));
        }
    }
    let cut_points: Vec<Point2> = vec![ends.start, ends.end];
    for side in sketch.entities.iter().filter(|e| before.contains(&e.id)) {
        let Some(curve) = sketch.curve(side) else {
            return Some("a side has no curve".to_owned());
        };
        let range = curve.range();
        let worst = (0..=50)
            .map(|k| off(sides, curve.at(range.from + (range.to - range.from) * f64::from(k) / 50.0)))
            .fold(0.0, f64::max);
        if worst > ON {
            return Some(format!("a side strays {worst:.2e} off the curve it was"));
        }
        let Some(side_ends) = curve.ends() else {
            return Some("a side has no ends".to_owned());
        };
        let meets = [side_ends.start, side_ends.end].iter().any(|s| cut_points.iter().any(|c| c.distance(*s) <= ON));
        if !meets {
            return Some("a side does not end where the cut does".to_owned());
        }
    }
    None
}

#[test]
fn every_pair_of_kinds_at_a_point_is_rounded_and_chamfered_with_its_sides_cut_back() {
    let mut failures = Vec::new();
    for first in KINDS {
        for second in KINDS {
            for cut in [Cut::Fillet, Cut::FilletChord, Cut::FilletArc, Cut::Chamfer, Cut::ChamferTwo] {
                let mut bench = Bench::new(&format!("ported-corner-{first:?}-{second:?}-{cut:?}"));
                let sketch = bench.sketch();
                let a = curves(&bench.draw(sketch, arriving(first)))[0];
                let b = curves(&bench.draw(sketch, leaving(second)))[0];
                // the ends standing at the origin made one, as a click on a point there makes them
                bench.run(&OpRequest::Sketch(SketchOp::Stitch(Stitch { sketch, within: Length::mm(1e-6) })));
                let held = bench.sketch_held(sketch);
                let sides: Vec<Curve> =
                    [a, b].iter().filter_map(|id| held.entities.get(*id).and_then(|e| held.curve(e))).collect();
                let Some(vertex) = point_at(&held, Point2 { x: 0.0, y: 0.0 }) else {
                    failures.push(format!("{cut:?} of {first:?} to {second:?}: no point at the corner"));
                    continue;
                };
                let request = corner_cut(sketch, CornerSet::Vertex(vertex), tool(cut));
                if !matches!(bench.outcome(&request), qymcad_session::OpOutcome::Done { .. }) {
                    failures.push(format!("{cut:?} of {first:?} to {second:?}: refused"));
                    continue;
                }
                if let Some(why) = wrong(&bench.sketch_held(sketch), &[a, b], &sides, cut) {
                    failures.push(format!("{cut:?} of {first:?} to {second:?}: {why}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{} of 80:\n{}", failures.len(), failures.join("\n"));
}

/// Where the first side of a corner of `kind` starts, away from the corner.
fn far_end(kind: Kind) -> Point2 {
    match kind {
        Kind::Line => Point2 { x: -12.0, y: 0.0 },
        Kind::Arc => Point2 { x: -6.0, y: -6.0 },
        Kind::OpenSpline => Point2 { x: -12.0, y: -3.0 },
        Kind::ArcOfEllipse => Point2 { x: 0.0, y: -8.0 },
    }
}

/// How far a fillet strays from holding its corner: how far its ends stand off the ends of its sides, how far it
/// leans off touching them there (the sine between a side and the square to the radius), how far apart its ends
/// stand, and its radius.
#[derive(Debug)]
struct Holding {
    off: f64,
    lean: f64,
    apart: f64,
    radius: f64,
}

/// An end of a side, by the parameter it stands at.
struct EndOf<'c> {
    side: &'c Curve,
    t: f64,
}

impl EndOf<'_> {
    fn place(&self) -> Point2 {
        self.side.at(self.t)
    }
}

/// How the arc `fillet` of `sketch` holds its corner; `None` where it is no arc with two ends.
fn holding(sketch: &SketchRec, fillet: Id<EntityRec>) -> Option<Holding> {
    let curve = sketch.entities.get(fillet).and_then(|e| sketch.curve(e))?;
    let Curve::Round(round) = &curve else { return None };
    let ends = curve.ends()?;
    let sides: Vec<Curve> = sketch.entities.iter().filter(|e| e.id != fillet).filter_map(|e| sketch.curve(e)).collect();
    let mut out = Holding { off: 0.0, lean: 0.0, apart: ends.start.distance(ends.end), radius: round.radius };
    for q in [ends.start, ends.end] {
        let nearest = sides
            .iter()
            .flat_map(|side| {
                let range = side.range();
                [range.from, range.to].map(|t| EndOf { side, t })
            })
            .min_by(|a, b| a.place().distance(q).total_cmp(&b.place().distance(q)))?;
        let side = nearest.side;
        let t = nearest.t;
        let radial = q - round.centre;
        let way = side.tangent(t)?.get();
        out.off = out.off.max(side.at(t).distance(q));
        out.lean = out.lean.max(way.dot(radial).abs() / radial.length());
    }
    Some(out)
}

/// A FILLET OF ANY TWO CURVES HOLDS ITS CORNER WHEN A SIDE IS DRAGGED: every pair rounded by 2, the far end of the first
/// side led 1 right and 1.5 down in six frames of one gesture, as the window drags it, and let go - the arc ends on both
/// sides within 1e-4, touches them there within 1e-3, keeps its radius of 2, and its ends stay apart. Reported
/// behaviour: a spline and a line rounded, the end of the line dragged - the arc shrank to nothing and was drawn as a
/// circle.
#[test]
fn every_fillet_holds_its_corner_when_a_side_is_dragged() {
    let mut failures = Vec::new();
    for first in KINDS {
        for second in KINDS {
            let label = format!("{first:?} to {second:?}");
            let mut bench = Bench::new(&format!("ported-fillet-dragged-{first:?}-{second:?}"));
            let sketch = bench.sketch();
            let a = curves(&bench.draw(sketch, arriving(first)))[0];
            let b = curves(&bench.draw(sketch, leaving(second)))[0];
            bench.run(&OpRequest::Sketch(SketchOp::Stitch(Stitch { sketch, within: Length::mm(1e-6) })));
            let Some(vertex) = point_at(&bench.sketch_held(sketch), Point2::ORIGIN) else {
                failures.push(format!("{label}: no point at the corner"));
                continue;
            };
            let cut = CornerCut { sketch, corners: CornerSet::Vertex(vertex), tool: tool(Cut::Fillet) };
            if !matches!(
                bench.outcome(&OpRequest::Sketch(SketchOp::Corner(cut))),
                qymcad_session::OpOutcome::Done { .. }
            ) {
                failures.push(format!("{label}: refused"));
                continue;
            }
            let far = far_end(first);
            let Some(end) = point_at(&bench.sketch_held(sketch), far) else {
                failures.push(format!("{label}: no far end of the first side"));
                continue;
            };
            for k in 1..=6_u32 {
                let f = f64::from(k) / 6.0;
                let to = Point2 { x: far.x + f, y: far.y - 1.5 * f };
                let drag = OpRequest::Sketch(SketchOp::DragPoints(DragPoints { sketch, grip: vec![end], to }));
                let step = if k == 1 { GestureStep::Begin(drag) } else { GestureStep::Update(drag) };
                let _framed = bench.session.gesture(step);
            }
            let _done = bench.session.gesture(GestureStep::Finish);
            let held = bench.sketch_held(sketch);
            let fillet = held.entities.iter().find(|e| e.id != a && e.id != b).map(|e| e.id);
            match fillet.and_then(|f| holding(&held, f)) {
                Some(h) if h.off < 1e-4 && h.lean < 1e-3 && h.apart > 1e-3 && (h.radius - 2.0).abs() < 1e-6 => {}
                Some(h) => failures.push(format!("{label}: {h:?}")),
                None => failures.push(format!("{label}: no fillet left")),
            }
        }
    }
    assert!(failures.is_empty(), "{} of 16:\n{}", failures.len(), failures.join("\n"));
}
