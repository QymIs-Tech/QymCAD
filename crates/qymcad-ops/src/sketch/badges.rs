//! The ties a drawing would lay, before the click: what a drawing tool shows as badges while the pointer moves. The one
//! job owned here: the shape is laid on a scratch copy of the document by the drawing's own laying
//! ([`super::draw::lay_shape`]), asked for the ties it suggests by the drawing's own rules ([`super::draw::suggested`])
//! and each tie judged as the write judges it ([`super::draw::keep_independent`]: kept only where it holds something
//! the sketch does not hold already by the rank of its rows, with the probe's solve), so a badge before the click is a
//! tie the click lays, and no tool works out "level", "square" or "on the curve" a second time.

use qymcad_doc::{ConstraintKind, Id, LinePoints, SketchPointRec, SketchRec, Touch};
use qymcad_math::Point2;

use super::draw::{keep_independent, lay_shape, suggested};
use super::touch::foot_share;
use super::work::Work;
use crate::scratch::on_scratch;
use crate::{CheckCtx, DrawShape, Operation, SketchOp, Ties};

/// A tie a drawing would lay, and where its badge stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TieMark {
    /// What the tie holds.
    pub tie: TieKind,
    /// Where its badge stands, in the coordinates of the sketch.
    pub at: Point2,
}

/// What a tie a drawing lays holds: a tie of what it landed on or lines up with, or a round curve drawn touching another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TieKind {
    /// A line lies level.
    Horizontal,
    /// A line stands upright.
    Vertical,
    /// A line stands square to a line it shares an end with.
    Perpendicular,
    /// A line runs parallel to a line drawn before.
    Parallel,
    /// A line is as long as a line drawn before.
    Equal,
    /// A point stands in the middle of a line or an arc.
    Midpoint,
    /// A point stands on a curve or an axis of the sheet.
    OnCurve,
    /// A round curve touches the curve it was drawn against.
    Tangent,
}

/// THE TIES a drawing `op` would lay with the shape, each with where its badge stands: none when the drawing asks for
/// no ties ([`Ties::None`]) or the shape cannot be laid (a shape of no size, a sketch not there). A tie the probe's
/// solve cannot judge is left out, as the write leaves it out (see the module documentation).
#[must_use]
pub fn draw_ties(ctx: &CheckCtx<'_>, op: &DrawShape) -> Vec<TieMark> {
    if op.ties != Ties::Auto {
        return Vec::new();
    }
    let mut marks = Vec::new();
    let probe = ctx.probe;
    let name = SketchOp::Draw(op.clone()).name(&ctx.view);
    // the scratch starts from the revision the tool reads and its numbers as they stand: it runs on every move of the
    // pointer while a shape is drawn, so the document is not copied, keyed or evaluated again
    let _refused = on_scratch(ctx, name, &mut |edit| {
        let evaluation = super::work::numbers(edit);
        let mut work = Work::open(edit, op.sketch)?;
        let laid = lay_shape(&mut work, op)?;
        let ties = suggested(&work, &laid, &op.shape);
        for tie in keep_independent(&mut work, &evaluation, ties, super::solve::Solver::Probe(probe))? {
            marks.extend(mark_of(&work.sketch, &tie));
        }
        Ok(())
    });
    marks
}

/// The badge of a tie of the drawing: a tie of a line over the line it holds (square at the end the two lines share),
/// a tie of a point at the point, a touching where the two curves touch.
fn mark_of(sketch: &SketchRec, tie: &ConstraintKind) -> Option<TieMark> {
    let at = |point: Id<SketchPointRec>| sketch.point_at(point);
    let middle = |line: LinePoints| Some(at(line.start)?.lerp(at(line.end)?, 0.5));
    let mark = |tie: TieKind, place: Option<Point2>| place.map(|at| TieMark { tie, at });
    match *tie {
        ConstraintKind::Horizontal { first, second } => {
            mark(TieKind::Horizontal, middle(LinePoints { start: first, end: second }))
        }
        ConstraintKind::Vertical { first, second } => {
            mark(TieKind::Vertical, middle(LinePoints { start: first, end: second }))
        }
        ConstraintKind::Perpendicular { first, second } => {
            let shared = [second.start, second.end].into_iter().find(|p| *p == first.start || *p == first.end);
            mark(TieKind::Perpendicular, shared.and_then(at).or_else(|| middle(second)))
        }
        ConstraintKind::Parallel { second, .. } => mark(TieKind::Parallel, middle(second)),
        ConstraintKind::Equal { second, .. } => mark(TieKind::Equal, middle(second)),
        ConstraintKind::Midpoint { point, .. } | ConstraintKind::MidpointOnArc { point, .. } => {
            mark(TieKind::Midpoint, at(point))
        }
        ConstraintKind::PointOnLine { point, .. }
        | ConstraintKind::PointOnCircle { point, .. }
        | ConstraintKind::PointOnEllipse { point, .. }
        | ConstraintKind::PointOnCurve { point, .. } => mark(TieKind::OnCurve, at(point)),
        ConstraintKind::Tangent { line, centre, .. } => {
            let share = foot_share(sketch, line, centre)?;
            mark(TieKind::Tangent, Some(at(line.start)?.lerp(at(line.end)?, share)))
        }
        ConstraintKind::CircleTangent { first_centre, second_centre, touch } => {
            mark(TieKind::Tangent, touching(sketch, Centres { first: first_centre, second: second_centre }, touch))
        }
        ConstraintKind::TangentCurves { at_end, .. } => mark(TieKind::Tangent, at_end.and_then(at)),
        ConstraintKind::Fixed { .. }
        | ConstraintKind::FixedRadius { .. }
        | ConstraintKind::Orientation { .. }
        | ConstraintKind::Coincident { .. }
        | ConstraintKind::Distance { .. }
        | ConstraintKind::Angle { .. }
        | ConstraintKind::Collinear { .. }
        | ConstraintKind::Symmetric { .. }
        | ConstraintKind::EqualRadius { .. }
        | ConstraintKind::Concentric { .. }
        | ConstraintKind::AngleLines { .. }
        | ConstraintKind::Diameter { .. }
        | ConstraintKind::DistancePL { .. }
        | ConstraintKind::EdgeDistance { .. }
        | ConstraintKind::CurveDistance { .. }
        | ConstraintKind::ArcLength { .. } => None,
    }
}

/// The centres of two round curves that touch.
#[derive(Clone, Copy)]
struct Centres {
    first: Id<SketchPointRec>,
    second: Id<SketchPointRec>,
}

/// Where two round curves about `centres` touch: on the line of their centres, the first curve's radius from its
/// centre, toward the second centre when they touch from outside or the second lies inside the first, away from it
/// when the first lies inside the second.
fn touching(sketch: &SketchRec, centres: Centres, touch: Touch) -> Option<Point2> {
    let first = sketch.point_at(centres.first)?;
    let way = (sketch.point_at(centres.second)? - first).unit()?.get();
    let radius = |centre: Id<SketchPointRec>| sketch.radius_about(centre).map(|r| r.mm);
    let near = radius(centres.first)?;
    let toward = match touch {
        Touch::External => true,
        Touch::Internal => near >= radius(centres.second)?,
    };
    Some(if toward { first + way * near } else { first - way * near })
}
