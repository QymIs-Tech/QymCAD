//! A drawing landed as a sketch: the one job of turning the exact curves of a drawing file into the points and curves
//! of a sketch.
//!
//! The sketch is made by the sketch family's own create on the seat asked for (so a sketch on a face of another part
//! gets its reference as any other does), the file is embedded and named by it, and the curves are laid in: a segment
//! as a line, a circle and an arc of one as themselves, an ellipse and an arc of one as an ellipse, a spline as the
//! sketch's Hermite spline through the ends of its cubic pieces. The ends of the curves are welded within
//! [`tol::WELD`] into shared points, so a chain of the file is a chain of the sketch whose contours close. The contours
//! are found by the settle of the same step, as for every sketch an edit made or changed ([`crate::OpsSettle`]), so
//! the landed sketch holds its closed regions with ids before any node reads it. The first pass over the curves is made
//! by the job that reads the file ([`drawn_ahead`]), and the landed sketch takes over what it found.

use std::collections::BTreeSet;

use qymcad_curve2::weld::Grid;
use qymcad_curve2::{Arc2, BSpline, Closure, Curve, EllipseArc2, Map2, Segment2, Sweep};
use qymcad_doc::{
    ArcPoints, ArriveTangent, AutoName, BasePlane, Edit, EllipseFrame, EllipseSpan, EllipseValues, EntityKind,
    EntityRec, EntityUse, FrameShift, Id, IdAlloc, LeaveTangent, LinePoints, Name, NameKind, Refusal, RefusalPlace,
    SketchFrame, SketchPlane, SketchPointRec, SketchRec, SplineEnds, SplineNode, StoreEdit, Turning,
};
use qymcad_math::{Box2, Length, Point2, SeatRule, Vec2, tol};
use qymcad_phrase::{Phrase, key};

use super::import::embed;
use crate::operation::said;
use crate::sketch::{Blank, blank};
use crate::{Applied, ApplyCtx, CheckCtx, LandDrawing, NewSketch, Operation, SketchOp};

/// The factor between a span of a cubic Bezier piece and the Hermite tangent at its end: the derivative of a cubic
/// Bezier over its own span [0, 1] at an end is three times the step to the control point beside it.
const BEZIER_TO_HERMITE: f64 = 3.0;

/// Why a drawing may not land: it holds no curve, a curve is not finite or lies past the largest coordinate, or the
/// sketch family refuses a sketch on that seat in that part.
pub(super) fn drawing_refusal(ctx: &CheckCtx<'_>, land: &LandDrawing) -> Option<Refusal> {
    lay(land.curves.curves()).err().or_else(|| create_of(land).refusal(ctx))
}

/// Lands a drawing: the sketch made on its seat, the file embedded and named by it, the curves laid in.
///
/// # Errors
///
/// The refusal of the sketch family's create, of the laying, or of a store.
pub(super) fn land_drawing(edit: &mut Edit<'_>, land: &LandDrawing, ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal> {
    let plan = lay(land.curves.curves())?;
    let before: BTreeSet<Id<SketchRec>> = edit.view().sketches().iter().map(|s| s.id).collect();
    let mut applied = create_of(land).apply(edit, ctx)?;
    let made = edit
        .view()
        .sketches()
        .iter()
        .map(|s| s.id)
        .find(|s| !before.contains(s))
        .ok_or_else(|| said(Phrase::new(key!("land-drawing-no-sketch")), RefusalPlace::Whole))?;
    let embedded = embed(edit, &land.source)?;
    let source = embedded.source;
    applied.made.extend(embedded.made());
    let points: Vec<Id<SketchPointRec>> = plan.points.iter().map(|_| edit.new_id()).collect();
    let curves: Vec<Id<EntityRec>> = plan.curves.iter().map(|_| edit.new_id()).collect();
    let mut sketches = edit.sketches();
    let record =
        sketches.get_mut(made).ok_or_else(|| said(Phrase::new(key!("land-drawing-no-sketch")), RefusalPlace::Whole))?;
    record.source = Some(source);
    lay_in(record, &plan, Given { points: &points, curves: &curves })?;
    if let Some(ahead) = land.curves.ahead() {
        record.take_over_regions(ahead);
    }
    Ok(applied)
}

/// The ids given to the points and the curves of a laying, in their order.
#[derive(Clone, Copy)]
struct Given<'a> {
    points: &'a [Id<SketchPointRec>],
    curves: &'a [Id<EntityRec>],
}

/// Lays `plan` into `record` under the ids `given`.
fn lay_in(record: &mut SketchRec, plan: &Laid, given: Given<'_>) -> Result<(), Refusal> {
    let mut points = StoreEdit::over(&mut record.points);
    for (id, at) in given.points.iter().zip(&plan.points) {
        points.insert(SketchPointRec::drawn(*id, *at))?;
    }
    let mut entities = StoreEdit::over(&mut record.entities);
    for (id, curve) in given.curves.iter().zip(&plan.curves) {
        if let Some(kind) = curve.kind(given.points) {
            entities.insert(EntityRec { id: *id, kind, usage: EntityUse::Geometry })?;
        }
    }
    Ok(())
}

/// THE SKETCH `curves` MAKE, before there is a document to land them in: the points and curves of the landing under ids
/// of its own, given in the same order, on a plane that says nothing of where they land.
///
/// # Errors
///
/// The refusal of the laying or of a store.
pub(crate) fn drawn_ahead(curves: &[Curve]) -> Result<SketchRec, Refusal> {
    let plan = lay(curves)?;
    let mut ids = IdAlloc::past(1, None);
    let frame = SketchFrame {
        anchor: ids.fresh(),
        origin: ids.fresh(),
        x_guide: ids.fresh(),
        y_guide: ids.fresh(),
        shift: FrameShift::Projected,
        seat: SeatRule::FromOutside,
    };
    let name = Name::Auto(AutoName { kind: NameKind::Sketch, ordinal: 1 });
    let plane = SketchPlane::World(BasePlane::Xy);
    let mut sketch = blank(Blank { id: ids.fresh(), name, plane, frame })?;
    let points: Vec<Id<SketchPointRec>> = plan.points.iter().map(|_| ids.fresh()).collect();
    let curves: Vec<Id<EntityRec>> = plan.curves.iter().map(|_| ids.fresh()).collect();
    lay_in(&mut sketch, &plan, Given { points: &points, curves: &curves })?;
    Ok(sketch)
}

/// The create of the sketch a drawing lands in.
fn create_of(land: &LandDrawing) -> SketchOp {
    SketchOp::Create(NewSketch { seat: land.seat.clone(), part: land.part, origin: Point2::ORIGIN })
}

/// The place of a laid point among the points of a laying.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PointAt {
    index: usize,
}

/// A spline node as laid: its point and the tangents of the pieces on either side.
#[derive(Clone, Copy, Debug)]
struct LaidNode {
    point: PointAt,
    arrive: Vec2,
    leave: Vec2,
}

/// A curve as laid, standing on points of the laying.
#[derive(Clone, Debug)]
enum LaidCurve {
    Line { start: PointAt, end: PointAt },
    Arc { centre: PointAt, start: PointAt, end: PointAt, turning: Turning },
    Circle { centre: PointAt, radius: f64 },
    Ellipse { centre: PointAt, major: PointAt, minor: PointAt, span: Option<LaidSpan> },
    Spline { nodes: Vec<LaidNode>, ends: SplineEnds },
}

/// The stretch an arc of an ellipse takes, as laid.
#[derive(Clone, Copy, Debug)]
struct LaidSpan {
    from: PointAt,
    to: PointAt,
    turning: Turning,
}

/// The points and curves of a drawing, before ids are given.
#[derive(Debug, Default)]
struct Laid {
    points: Vec<Point2>,
    curves: Vec<LaidCurve>,
}

/// The ends of a laid curve, welded.
#[derive(Clone, Copy)]
struct LaidEnds {
    start: PointAt,
    end: PointAt,
}

/// The laying of `curves`, or why it is refused.
fn lay(curves: &[Curve]) -> Result<Laid, Refusal> {
    if curves.is_empty() {
        return Err(said(Phrase::new(key!("land-drawing-empty")), RefusalPlace::Whole));
    }
    if curves.iter().any(|curve| !curve.is_finite()) {
        return Err(said(Phrase::new(key!("land-drawing-curve-not-finite")), RefusalPlace::Whole));
    }
    let placed = to_the_zero(curves);
    let curves = placed.as_deref().unwrap_or(curves);
    // A FILE WRITES A WHOLE OUTLINE AS ONE SPLINE, its sides and corners inside it: a corner is an end of the sketch's
    // curves, to draw from and to dimension, and an edge of the body, not a crease inside one. Reported behaviour: an
    // extrusion of such an outline came out broken.
    let curves: Vec<Curve> = curves
        .iter()
        .flat_map(|curve| match curve {
            Curve::Spline(spline) => spline.without_corners(),
            Curve::Line(_) | Curve::Round(_) | Curve::Oval(_) => vec![curve.clone()],
        })
        .collect();
    let mut layer = Layer { grid: Grid::new(tol::WELD), welded: Vec::new(), laid: Laid::default() };
    let mut at = 0;
    while let Some(curve) = curves.get(at) {
        let run = smooth_run(&curves[at..]);
        if run.is_empty() {
            layer.curve(curve)?;
            at += 1;
        } else {
            let laid = layer.spline(&run)?;
            layer.laid.curves.push(laid);
            at += run.len();
        }
    }
    Ok(layer.laid)
}

/// WHERE A DRAWING LIES IN ITS SKETCH: as the file places it while the zero of the file is on the drawing or inside its
/// box - the zero is then a place its author chose, a corner or a centre - else with the middle of its box at the zero
/// of the sketch. `None` when it stays. A file keeps where on a large sheet the drawing stood. Reported behaviour: a
/// cliche 100 x 130 mm stood 1.3 m from the zero of the sketch it was brought into.
fn to_the_zero(curves: &[Curve]) -> Option<Vec<Curve>> {
    let ends = curves.iter().filter_map(Curve::ends).flat_map(|e| [e.start, e.end]);
    // only a curve that may reach out of the box so far is laid for it: a drawing of 3 236 curves took 42 ms
    let bounds = curves.iter().fold(Box2::of_points(ends), |all, curve| {
        if all.union(curve.held_in()) == all { all } else { all.union(curve.bounds()) }
    });
    if bounds.distance(Point2::ORIGIN) <= tol::WELD.mm {
        return None;
    }
    let by = Map2::shift(Point2::ORIGIN - bounds.centre()?);
    Some(curves.iter().map(|curve| curve.mapped(by)).collect())
}

/// THE PIECES OF A SPLINE GOING ON SMOOTHLY ONE INTO THE NEXT from the first of `curves`, laid as one spline: each
/// starts where the one before ends, the way it ends with, to a millionth of a radian; a corner between two ends the
/// spline. Measured on the released program's own SVG: its 16 cubic
/// pieces came in as 16 splines, the released program laid 7 curves. Empty when the first curve is no spline.
fn smooth_run(curves: &[Curve]) -> Vec<&BSpline> {
    let mut run: Vec<&BSpline> = Vec::new();
    for curve in curves {
        let Curve::Spline(next) = curve else { break };
        if let Some(before) = run.last()
            && !goes_on(Joint { before, next })
        {
            break;
        }
        run.push(next);
    }
    run
}

/// How far apart two ends are one joint, mm.
const JOINT: f64 = 1e-9;

/// Two splines met one after the other in a drawing.
#[derive(Clone, Copy)]
struct Joint<'a> {
    before: &'a BSpline,
    next: &'a BSpline,
}

/// Whether the next spline of `joint` starts where the one before ends, the way that one ends with.
fn goes_on(joint: Joint<'_>) -> bool {
    let Joint { before, next } = joint;
    let end = before.range().to;
    let start = next.range().from;
    let way = before.velocity(end);
    let next_way = next.velocity(start);
    let lengths = way.length() * next_way.length();
    before.at(end).distance(next.at(start)) < JOINT
        && lengths > 0.0
        && way.cross(next_way).abs() < tol::SAME_WAY * lengths
        && way.dot(next_way) > 0.0
}

/// The laying in progress: the weld of the ends and what has been laid.
struct Layer {
    grid: Grid,
    /// For every slot of the weld, the laid point it is.
    welded: Vec<PointAt>,
    laid: Laid,
}

impl Layer {
    /// A point of its own, never welded: a centre, the end of an axis, a node inside a spline.
    fn own(&mut self, at: Point2) -> PointAt {
        self.laid.points.push(at);
        PointAt { index: self.laid.points.len() - 1 }
    }

    /// An end of a curve, welded with the ends laid before within the weld's cell.
    fn end(&mut self, at: Point2) -> Result<PointAt, Refusal> {
        let slot = self.grid.weld(at).map_err(|e| Refusal::told(&e, RefusalPlace::Whole))?;
        if let Some(point) = self.welded.get(slot.index()) {
            return Ok(*point);
        }
        let point = self.own(at);
        self.welded.push(point);
        Ok(point)
    }

    /// The welded ends of an open curve.
    fn ends(&mut self, curve: &Curve) -> Result<Option<LaidEnds>, Refusal> {
        match curve.ends() {
            Some(ends) => Ok(Some(LaidEnds { start: self.end(ends.start)?, end: self.end(ends.end)? })),
            None => Ok(None),
        }
    }

    /// Lays one curve.
    fn curve(&mut self, curve: &Curve) -> Result<(), Refusal> {
        let laid = match curve {
            Curve::Line(Segment2 { .. }) => match self.ends(curve)? {
                Some(LaidEnds { start, end }) if start != end => LaidCurve::Line { start, end },
                // A segment shorter than the weld is one point: it bounds nothing.
                Some(_) | None => return Ok(()),
            },
            Curve::Round(Arc2 { centre, radius, sweep, .. }) => {
                let ends = self.ends(curve)?;
                let centre = self.own(*centre);
                match ends {
                    Some(LaidEnds { start, end }) => LaidCurve::Arc { centre, start, end, turning: turning(*sweep) },
                    None => LaidCurve::Circle { centre, radius: *radius },
                }
            }
            Curve::Oval(EllipseArc2 { centre, major, minor, sweep, .. }) => {
                let ends = self.ends(curve)?;
                let span = ends.map(|e| LaidSpan { from: e.start, to: e.end, turning: turning(*sweep) });
                let major = self.own(*centre + *major);
                let minor = self.own(*centre + *minor);
                let centre = self.own(*centre);
                LaidCurve::Ellipse { centre, major, minor, span }
            }
            Curve::Spline(spline) => self.spline(&[spline])?,
        };
        self.laid.curves.push(laid);
        Ok(())
    }

    /// Lays a run of splines going on smoothly one into the next as one spline of the sketch, the Hermite spline
    /// through the ends of their cubic pieces, each node leaving and arriving by the derivatives of the pieces on
    /// either side, so the laid curve is the file's curve. The run is closed where a spline of its own closes, or where
    /// the last of several goes on smoothly into the first.
    fn spline(&mut self, run: &[&BSpline]) -> Result<LaidCurve, Refusal> {
        let pieces: Vec<qymcad_curve2::CubicBezier> = run.iter().flat_map(|spline| spline.beziers()).collect();
        let closed = match run {
            [one] => one.closure() == Closure::Closed,
            [first, .., last] => goes_on(Joint { before: last, next: first }),
            [] => false,
        };
        let ends = match (pieces.first(), pieces.last(), closed) {
            (Some(first), Some(last), false) => {
                Some(LaidEnds { start: self.end(first.start)?, end: self.end(last.end)? })
            }
            (_, _, true) | (None, _, _) | (_, None, _) => None,
        };
        let mut nodes: Vec<LaidNode> = Vec::with_capacity(pieces.len() + 1);
        for (index, piece) in pieces.iter().enumerate() {
            let leave = (piece.start_pull - piece.start) * BEZIER_TO_HERMITE;
            let arrive = match index.checked_sub(1).and_then(|i| pieces.get(i)) {
                Some(before) => (before.end - before.end_pull) * BEZIER_TO_HERMITE,
                None if closed => pieces.last().map_or(leave, |last| (last.end - last.end_pull) * BEZIER_TO_HERMITE),
                None => leave,
            };
            let point = match ends {
                Some(LaidEnds { start, .. }) if index == 0 => start,
                Some(_) | None => self.own(piece.start),
            };
            nodes.push(LaidNode { point, arrive, leave });
        }
        if let Some(LaidEnds { end, .. }) = ends
            && let Some(last) = pieces.last()
        {
            let tangent = (last.end - last.end_pull) * BEZIER_TO_HERMITE;
            nodes.push(LaidNode { point: end, arrive: tangent, leave: tangent });
        }
        let ends = if closed { SplineEnds::Closed } else { SplineEnds::Open };
        Ok(LaidCurve::Spline { nodes, ends })
    }
}

/// The way an arc runs by the sign of its sweep; a whole curve runs counter-clockwise.
fn turning(sweep: Sweep) -> Turning {
    match sweep {
        Sweep::Part(angle) => Turning::of_signed(angle.to_radians()),
        Sweep::Whole => Turning::CounterClockwise,
    }
}

impl LaidCurve {
    /// The curve of the sketch, standing on the ids given to the laid points; `None` when a point it stands on was
    /// given no id.
    fn kind(&self, points: &[Id<SketchPointRec>]) -> Option<EntityKind> {
        let id = |at: PointAt| points.get(at.index).copied();
        let kind = match self {
            LaidCurve::Line { start, end } => EntityKind::Line(LinePoints { start: id(*start)?, end: id(*end)? }),
            LaidCurve::Arc { centre, start, end, turning } => EntityKind::Arc(ArcPoints {
                centre: id(*centre)?,
                start: id(*start)?,
                end: id(*end)?,
                turning: *turning,
            }),
            LaidCurve::Circle { centre, radius } => {
                EntityKind::Circle { centre: id(*centre)?, radius: Length::mm(*radius) }
            }
            LaidCurve::Ellipse { centre, major, minor, span } => {
                let span = match span {
                    Some(s) => Some(EllipseSpan { from: id(s.from)?, to: id(s.to)?, turning: s.turning }),
                    None => None,
                };
                EntityKind::Ellipse {
                    frame: EllipseFrame { centre: id(*centre)?, major: id(*major)?, minor: id(*minor)? },
                    span,
                    values: Box::new(EllipseValues { width: None, height: None, turn: None }),
                }
            }
            LaidCurve::Spline { nodes, ends } => EntityKind::Spline {
                nodes: nodes
                    .iter()
                    .map(|n| {
                        Some(SplineNode {
                            point: id(n.point)?,
                            arrive: ArriveTangent::Given(n.arrive),
                            leave: if n.leave == n.arrive {
                                LeaveTangent::AsArrived
                            } else {
                                LeaveTangent::Given(n.leave)
                            },
                        })
                    })
                    .collect::<Option<Vec<SplineNode>>>()?,
                ends: *ends,
            },
        };
        Some(kind)
    }
}
