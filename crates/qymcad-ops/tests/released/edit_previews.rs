//! AN EDIT LEAVES WHAT ITS PREVIEW SHOWS, for every kind of curve: a line, an arc, a circle, an arc of an ellipse, an
//! ellipse and a spline, fenced by uprights at x = -4 and x = 4 with a target upright at x = 12. Trim takes away the
//! piece `trim_lines` drew and keeps the rest; Break cuts where `break_marks` marked; Extend of an open curve leaves
//! the curve `extend_lines` drew, its end free, placed on a short line across it by a tie, or joined to one; an end
//! joined to another curve stays where it is, in the preview and in the edit alike, but for a spline, which grows by a
//! node past its end. A trim leaves no point that nothing draws, and the pieces
//! of a curve broken are curves of its own kind, a circle and an ellipse breaking into arcs of themselves.
//!
//! Reported behaviour: the preview was drawn by one function and the edit made by another for each kind; the end of a
//! line or of an arc of an ellipse placed on a line came back under the solve after Extend had moved it; the end of an
//! arc or of a line joined to another curve was moved and pulled it along.

use qymcad_curve2::{Curve, Segment2};
use qymcad_doc::{ConstraintKind, EntityKind, EntityRec, Id, LinePoints, SketchRec, SplineEnds, Turning};
use qymcad_math::{Length, Point2};
use qymcad_ops::{
    ArcBy, BreakAt, CircleBy, EllipseArcBy, EllipseBy, ExtendCurve, ExtendEnds, ExtendTill, HeldTie, LineBy, OpRequest,
    Shape, SheetLine, SketchOp, SplineBy, Spot, TrimAt, break_marks, extend_lines, trim_lines,
};
use qymcad_session::OpOutcome;

use crate::bench::{Bench, curves};
use crate::kit::{Leg, ends, point_at};
use crate::ties::constrain;

/// The height the level line of the matrix is drawn at, mm.
const LEVEL: f64 = 1.0;

/// How finely a curve is laid out into points for the comparisons, mm.
const SAG: Length = Length::mm(1e-4);

/// A kind of curve of the matrix.
#[derive(Clone, Copy, Debug)]
enum Kind {
    /// A level line from (-10, 1) to (8, 1), held level.
    Line,
    /// An arc of R8 about the origin from -150 deg round the bottom to 30 deg.
    Arc,
    /// A circle of R8 about the origin.
    Circle,
    /// An arc of the ellipse 9 by 5 about the origin from -150 deg round the bottom to 30 deg.
    ArcOfEllipse,
    /// The ellipse 9 by 5 about the origin.
    Ellipse,
    /// A spline through (-10, -2), (0, 3), (9, 0).
    Spline,
}

impl Kind {
    fn open(self) -> bool {
        matches!(self, Kind::Line | Kind::Arc | Kind::ArcOfEllipse | Kind::Spline)
    }
}

/// A point at `deg` round an ellipse of half axes `a` along X and `b` along Y about the origin.
fn round(axes: Point2, deg: f64) -> Point2 {
    Point2 { x: axes.x * deg.to_radians().cos(), y: axes.y * deg.to_radians().sin() }
}

/// A curve of the matrix drawn in a sketch fenced by its three uprights.
struct Fenced {
    bench: Bench,
    sketch: Id<SketchRec>,
    curve: Id<EntityRec>,
}

fn fenced(kind: Kind, name: &str) -> Fenced {
    let mut bench = Bench::new(&format!("ported-previews-{kind:?}-{name}"));
    let sketch = bench.sketch();
    for x in [-4.0, 4.0, 12.0] {
        let upright = Leg { from: Point2 { x, y: -20.0 }, to: Point2 { x, y: 20.0 } };
        bench.draw(sketch, Shape::Line(LineBy { from: Spot::At(upright.from), to: Spot::At(upright.to) }));
    }
    let ring = Point2 { x: 8.0, y: 8.0 };
    let oval = Point2 { x: 9.0, y: 5.0 };
    let shape = match kind {
        Kind::Line => Shape::Line(LineBy {
            from: Spot::At(Point2 { x: -10.0, y: LEVEL }),
            to: Spot::At(Point2 { x: 8.0, y: LEVEL }),
        }),
        Kind::Arc => Shape::Arc(ArcBy::Centre {
            centre: Spot::At(Point2::ORIGIN),
            start: Spot::At(round(ring, -150.0)),
            end: round(ring, 30.0),
            turning: Turning::CounterClockwise,
        }),
        Kind::Circle => {
            Shape::Circle(CircleBy::Centre { centre: Spot::At(Point2::ORIGIN), rim: Point2 { x: 8.0, y: 0.0 } })
        }
        Kind::ArcOfEllipse => Shape::EllipseArc(EllipseArcBy {
            ellipse: EllipseBy {
                centre: Spot::At(Point2::ORIGIN),
                major: Point2 { x: 9.0, y: 0.0 },
                through: Point2 { x: 0.0, y: 5.0 },
            },
            start: round(oval, -150.0),
            end: round(oval, 30.0),
        }),
        Kind::Ellipse => Shape::Ellipse(EllipseBy {
            centre: Spot::At(Point2::ORIGIN),
            major: Point2 { x: 9.0, y: 0.0 },
            through: Point2 { x: 0.0, y: 5.0 },
        }),
        Kind::Spline => Shape::Spline(SplineBy {
            nodes: [Point2 { x: -10.0, y: -2.0 }, Point2 { x: 0.0, y: 3.0 }, Point2 { x: 9.0, y: 0.0 }]
                .map(Spot::At)
                .to_vec(),
            ends: SplineEnds::Open,
        }),
    };
    let curve = curves(&bench.draw(sketch, shape))[0];
    if let Kind::Line = kind {
        let l = ends(&bench.sketch_held(sketch), curve);
        bench.run(&constrain(sketch, ConstraintKind::Horizontal { first: l.start, second: l.end }, HeldTie::Refused));
    }
    Fenced { bench, sketch, curve }
}

/// The curve `id` of `sketch` as it stands, `None` where it is gone.
fn curve_of(sketch: &SketchRec, id: Id<EntityRec>) -> Option<Curve> {
    sketch.entities.get(id).and_then(|e| sketch.curve(e))
}

/// How far `p` stands from the nearest curve of `sketch`.
fn off_every_curve(sketch: &SketchRec, p: Point2) -> f64 {
    sketch
        .entities
        .iter()
        .filter_map(|e| sketch.curve(e))
        .map(|c| c.nearest(p).point.distance(p))
        .fold(f64::INFINITY, f64::min)
}

/// How far `p` stands from the polyline of `points`.
fn off_points(points: &[Point2], p: Point2) -> f64 {
    points
        .windows(2)
        .map(|w| Curve::Line(Segment2 { from: w[0], to: w[1] }).nearest(p).point.distance(p))
        .fold(f64::INFINITY, f64::min)
}

/// How many even places along a curve the click between the fence is chosen among.
const CLICK_PLACES: u32 = 400;

/// The place of `curve` nearest the middle of the fence, below its top: where a person clicks the piece between.
fn middle_below(curve: &Curve) -> Point2 {
    // even places along the curve, as a polyline lays a line by its two ends alone
    let range = curve.range();
    (0..=CLICK_PLACES)
        .map(|k| curve.at(range.from + (range.to - range.from) * f64::from(k) / f64::from(CLICK_PLACES)))
        .filter(|q| q.y < 3.5)
        .min_by(|a, b| a.x.abs().total_cmp(&b.x.abs()))
        .expect("a place of the curve")
}

/// The one line a preview drew, as points.
fn shown_points(shown: &[SheetLine]) -> Option<Vec<Point2>> {
    match shown {
        [line] => Some(crate::kit::points_of(line)),
        _ => None,
    }
}

fn trimmed(kind: Kind) -> Result<(), String> {
    let Fenced { mut bench, sketch, curve } = fenced(kind, "trim");
    let held = bench.sketch_held(sketch);
    let before = curve_of(&held, curve).ok_or("no curve laid")?;
    let click = middle_below(&before);
    let op = TrimAt { sketch, entity: curve, near: click };
    let span = shown_points(&trim_lines(&held, &op)).ok_or("no preview of one piece")?;
    let (Some(&from), Some(&to)) = (span.first(), span.last()) else { return Err("an empty preview".into()) };
    if !matches!(bench.outcome(&OpRequest::Sketch(SketchOp::Trim(op))), OpOutcome::Done { .. }) {
        return Err("the trim did nothing".into());
    }
    let after = bench.sketch_held(sketch);
    for q in before.polyline(Length::mm(1e-2)) {
        let on_span = off_points(&span, q) < 1e-3;
        let near_its_ends = q.distance(from) < 0.05 || q.distance(to) < 0.05;
        let left = off_every_curve(&after, q);
        if on_span && !near_its_ends && left < 1e-3 {
            return Err(format!("{q:?} of the piece the preview took away is still drawn"));
        }
        if off_points(&span, q) > 0.05 && left > 1e-6 {
            return Err(format!("{q:?} off the piece the preview took away is gone, {left:.2e} from every curve"));
        }
    }
    let used: Vec<_> = after.entities.iter().flat_map(|e| e.kind.points()).collect();
    let loose: Vec<Point2> =
        after.points.iter().filter(|p| !after.frame.holds(p.id) && !used.contains(&p.id)).map(|p| p.at).collect();
    if !loose.is_empty() {
        return Err(format!("points nothing draws are left at {loose:?}"));
    }
    if let Kind::Line = kind {
        // the pieces of the line: the line itself and the curves the trim made, not the uprights of the fence
        let off_level: Vec<Point2> = after
            .entities
            .iter()
            .filter(|e| e.id == curve || held.entities.get(e.id).is_none())
            .filter_map(|e| if let EntityKind::Line(l) = e.kind { Some(l) } else { None })
            .flat_map(|l| [l.start, l.end])
            .filter_map(|p| after.point_at(p))
            .filter(|q| (q.y - LEVEL).abs() > 1e-6)
            .collect();
        if !off_level.is_empty() {
            return Err(format!("the pieces of the line stand off its straight at {off_level:?}"));
        }
        return pieces_held_on_one_straight(&mut bench, sketch);
    }
    Ok(())
}

/// The two pieces of a trimmed level line stay on one straight when the far end of one is dragged 3 up: the cut points
/// are held on the straight of the line, so the pieces do not part (released: two `PointOnLine` ties of the cut points
/// on the line's ends).
fn pieces_held_on_one_straight(bench: &mut Bench, sketch: Id<SketchRec>) -> Result<(), String> {
    let held = bench.sketch_held(sketch);
    let level: Vec<[Point2; 2]> = held
        .entities
        .iter()
        .filter_map(|e| if let EntityKind::Line(l) = e.kind { Some(l) } else { None })
        .filter_map(|l| Some([held.points.get(l.start)?.at, held.points.get(l.end)?.at]))
        .filter(|[a, b]| (a.y - LEVEL).abs() < 1e-6 && (b.y - LEVEL).abs() < 1e-6)
        .collect();
    let far = level.iter().flatten().copied().max_by(|a, b| a.x.abs().total_cmp(&b.x.abs())).ok_or("no piece")?;
    let point = point_at(&held, far).ok_or("no far end")?;
    let to = Point2 { x: far.x, y: LEVEL + 3.0 };
    bench.run(&OpRequest::Sketch(SketchOp::DragPoints(qymcad_ops::DragPoints { sketch, grip: vec![point], to })));
    let after = bench.sketch_held(sketch);
    let pieces: Vec<Point2> = level
        .iter()
        .flatten()
        .filter_map(|q| held.points.iter().find(|p| p.at.distance(*q) < 1e-9).and_then(|p| after.points.get(p.id)))
        .map(|p| p.at)
        .collect();
    let [Some(a), Some(b)] = [pieces.first().copied(), pieces.last().copied()] else {
        return Err("the pieces are gone".into());
    };
    let way = b - a;
    let off = pieces.iter().map(|q| ((*q - a).x * way.y - (*q - a).y * way.x).abs() / way.length()).fold(0.0, f64::max);
    if level.len() != 2 || off > 1e-6 {
        return Err(format!("{} pieces; the far end dragged, they stand {off:.2e} off one straight", level.len()));
    }
    Ok(())
}

fn broken(kind: Kind) -> Result<(), String> {
    let Fenced { mut bench, sketch, curve } = fenced(kind, "break");
    let held = bench.sketch_held(sketch);
    let before = curve_of(&held, curve).ok_or("no curve laid")?;
    let click = middle_below(&before);
    let op = BreakAt { sketch, entity: curve, at: click };
    let marks: Vec<Point2> = break_marks(&held, &op).iter().map(|m| m.at).collect();
    let outcome = bench.outcome(&OpRequest::Sketch(SketchOp::Break(op)));
    if marks.is_empty() || !matches!(outcome, OpOutcome::Done { .. }) {
        return Err(format!("the break did nothing: marks {marks:?}, {outcome:?}"));
    }
    let after = bench.sketch_held(sketch);
    let piece_ends: Vec<Point2> = after
        .entities
        .iter()
        .filter_map(|e| after.curve(e))
        .filter_map(|c| c.ends())
        .flat_map(|e| [e.start, e.end])
        .collect();
    for q in &marks {
        if !piece_ends.iter().any(|e| e.distance(*q) < 1e-6) {
            return Err(format!("no piece ends at {q:?}, where the preview cut"));
        }
    }
    let own_kind = |e: &EntityKind| match kind {
        Kind::Line => matches!(e, EntityKind::Line(_)),
        Kind::Arc | Kind::Circle => matches!(e, EntityKind::Arc(_)),
        Kind::ArcOfEllipse | Kind::Ellipse => matches!(e, EntityKind::Ellipse { .. }),
        Kind::Spline => matches!(e, EntityKind::Spline { .. }),
    };
    let pieces: Vec<&EntityKind> =
        after.entities.iter().filter(|e| held.entities.get(e.id).is_none() || e.id == curve).map(|e| &e.kind).collect();
    if pieces.len() < 2 || !pieces.iter().all(|e| own_kind(e)) {
        return Err(format!("the pieces of the break are {pieces:?}, not two or more of the kind broken"));
    }
    if let Some(gone) = before.polyline(Length::mm(1e-2)).into_iter().find(|q| off_every_curve(&after, *q) > 1e-6) {
        return Err(format!("{gone:?} of the curve is gone after the break"));
    }
    if let Kind::Line = kind {
        let level = after.constraints.iter().filter(|c| matches!(c.kind, ConstraintKind::Horizontal { .. })).count();
        if level < 2 {
            return Err(format!("{level} halves held level, not both"));
        }
    }
    Ok(())
}

/// How the right end of the curve stands before Extend.
#[derive(Clone, Copy, Debug)]
enum EndHeld {
    Free,
    /// Placed by a tie on a short line laid across it through the end.
    PlacedOnALine,
    /// The start of a short line across it: a corner.
    Joined,
}

fn extended(kind: Kind, held: EndHeld) -> Result<(), String> {
    let Fenced { mut bench, sketch, curve } = fenced(kind, &format!("extend-{held:?}"));
    let drawn = bench.sketch_held(sketch);
    let before = curve_of(&drawn, curve).ok_or("no curve laid")?;
    let path = before.polyline(SAG);
    let start = path.first().copied().ok_or("an empty curve")?;
    let finish = path.last().copied().ok_or("an empty curve")?;
    let right = start.x > finish.x;
    let end = if right { start } else { finish };
    let inner = if right { path[1] } else { path[path.len() - 2] };
    let way = (end - inner) * (1.0 / end.distance(inner));
    let across = Point2 { x: end.x - way.y * 3.0, y: end.y + way.x * 3.0 };
    match held {
        EndHeld::Free => {}
        EndHeld::PlacedOnALine => {
            let back = Point2 { x: end.x + way.y * 3.0, y: end.y - way.x * 3.0 };
            let line =
                curves(&bench.draw(sketch, Shape::Line(LineBy { from: Spot::At(across), to: Spot::At(back) })))[0];
            let now = bench.sketch_held(sketch);
            let l = ends(&now, line);
            let point = now
                .points
                .iter()
                .filter(|p| p.at.distance(end) < 1e-6 && p.id != l.start && p.id != l.end && !now.frame.holds(p.id))
                .map(|p| p.id)
                .next()
                .ok_or("no point at the end")?;
            let on = ConstraintKind::PointOnLine { point, line: LinePoints { start: l.start, end: l.end } };
            bench.run(&constrain(sketch, on, HeldTie::Refused));
        }
        EndHeld::Joined => {
            let at = point_at(&bench.sketch_held(sketch), end).map_or(Spot::At(end), Spot::On);
            bench.draw(sketch, Shape::Line(LineBy { from: at, to: Spot::At(across) }));
        }
    }
    let ready = bench.sketch_held(sketch);
    let before = curve_of(&ready, curve).ok_or("the curve is gone before the extension")?;
    let op = ExtendCurve {
        sketch,
        entity: curve,
        near: Point2 { x: end.x - 0.01, y: end.y },
        ends: ExtendEnds::Nearer,
        till: ExtendTill::Next,
    };
    let preview = shown_points(&extend_lines(&ready, &op));
    let outcome = bench.outcome(&OpRequest::Sketch(SketchOp::Extend(op)));
    let after = bench.sketch_held(sketch);
    let got = curve_of(&after, curve).ok_or("the curve is gone after the extension")?;
    let stays = matches!(held, EndHeld::Joined) && !matches!(kind, Kind::Spline);
    let Some(want) = preview else {
        let moved =
            before.polyline(Length::mm(1e-2)).into_iter().map(|q| got.nearest(q).point.distance(q)).fold(0.0, f64::max);
        let ends_moved = match (before.ends(), got.ends()) {
            (Some(b), Some(g)) => b.start.distance(g.start) + b.end.distance(g.end),
            _ => f64::INFINITY,
        };
        let did = matches!(outcome, OpOutcome::Done { .. }) || moved + ends_moved > 1e-9;
        return match (stays, did) {
            (true, false) => Ok(()),
            (true, true) => {
                Err(format!("the preview keeps the end joined, and the edit moved the curve ({outcome:?})"))
            }
            (false, _) => Err("no preview".into()),
        };
    };
    if stays {
        return Err("the preview stretches an end joined to another curve".into());
    }
    if !matches!(outcome, OpOutcome::Done { .. }) {
        return Err(format!("the extension did nothing: {outcome:?}"));
    }
    let worst = want.iter().map(|q| got.nearest(*q).point.distance(*q)).fold(0.0, f64::max);
    let (Some(&w0), Some(&w1)) = (want.first(), want.last()) else { return Err("an empty preview".into()) };
    let g = got.ends().ok_or("the extended curve has no ends")?;
    let apart = (w0.distance(g.start) + w1.distance(g.end)).min(w0.distance(g.end) + w1.distance(g.start));
    if worst > 1e-6 || apart > 1e-6 {
        return Err(format!("the curve stands {worst:.2e} off the preview, its ends {apart:.2e} from the preview's"));
    }
    if let EndHeld::PlacedOnALine = held {
        let tied = after.constraints.iter().any(|c| matches!(c.kind, ConstraintKind::PointOnLine { .. }));
        if tied {
            return Err("the tie that placed the end on the line was kept, and the solve pulls the end back".into());
        }
    }
    Ok(())
}

#[test]
fn every_edit_of_every_curve_leaves_what_its_preview_shows() {
    let kinds = [Kind::Line, Kind::Arc, Kind::Circle, Kind::ArcOfEllipse, Kind::Ellipse, Kind::Spline];
    let mut faults = Vec::new();
    for kind in kinds {
        if let Err(why) = trimmed(kind) {
            faults.push(format!("Trim of {kind:?}: {why}"));
        }
        if let Err(why) = broken(kind) {
            faults.push(format!("Break of {kind:?}: {why}"));
        }
        if kind.open() {
            for held in [EndHeld::Free, EndHeld::PlacedOnALine, EndHeld::Joined] {
                if let Err(why) = extended(kind, held) {
                    faults.push(format!("Extend of {kind:?} with its end {held:?}: {why}"));
                }
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
