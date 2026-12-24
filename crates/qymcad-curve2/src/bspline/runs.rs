//! A spline taken apart at its corners: a file of drawings writes a whole outline as one spline, its sides and its
//! curves together, and a corner inside an edge is neither a point to draw from nor an edge the kernel cuts. What is
//! left inside a curve is smooth: a joint is an end of a curve or turns by nothing.

use qymcad_math::{Angle, Length, Point2, Unit2, Vec2, tol};

use super::{BSpline, NodeTangents, SplineRefusal, SplineThrough};
use crate::{Closure, CubicBezier, Curve, Segment2, Span};

/// The turn from which two spans meet at a corner. The outlines of a traced drawing turn by up to 0.01 rad at joints
/// that are smooth to the eye (3700 of the 5888 joints of one, rounded to six digits as they were written), and their
/// corners by a tenth of a radian and more.
const CORNER: Angle = Angle::radians(0.01);

/// How far a curve may be carried to make a joint of it smooth ([`evened`]), and a side run off the way of the first
/// piece of its line: past it the joint is a corner. As far as a file of drawings is read within. Measured over the
/// four drawings of clients: of their 3150 joints inside curves none is carried farther than 0.8e-3 mm.
const EVENED: Length = Length::mm(1e-3);

/// The most a cubic is carried by poles beside its ends carried by 1: `3t(1 - t)`, the sum of their weights, at 1/2.
const PULL_WEIGHT: f64 = 0.75;

/// A pull turned by less than this, mm, leaves the joint as it is: a tenth of what a knot is taken away within.
const STILL: Length = Length::mm(1e-10);

/// A span of the spline as its cubic piece, with the run of the parameter it takes.
struct Piece {
    run: Span,
    bezier: CubicBezier,
}

/// A run of spans told to be one curve: the parameter it takes and whether all of it is one straight.
struct Run {
    span: Span,
    form: Form,
}

/// What a span is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    Straight,
    Curved,
    /// Of no length: it goes with the span beside it.
    Point,
}

impl BSpline {
    /// THE CURVES THE SPLINE IS WITHOUT ITS CORNERS, in the order it runs: cut at every joint of two spans that turns
    /// by more than [`CORNER`] or cannot be made smooth within [`EVENED`], and where a straight span meets a curved
    /// one; straight spans going on one way as one line. Every other joint is made smooth ([`evened`]), so no curve
    /// holds a crease: a face swept from a crease holds it, however shallow, and the kernel offsets no such face. A
    /// spline with no corner, no straight span and nothing to make smooth is given back as it is.
    #[must_use]
    pub fn without_corners(&self) -> Vec<Curve> {
        let mut knots = vec![self.range().from];
        knots.extend(self.inner_knots());
        knots.push(self.range().to);
        let runs = knots.windows(2).map(|run| Span { from: run[0], to: run[1] });
        let pieces: Vec<Piece> = runs.zip(self.beziers()).map(|(run, bezier)| Piece { run, bezier }).collect();
        let mut out: Vec<Run> = Vec::new();
        let mut before: Option<&Piece> = None;
        // the first piece of the line being gathered: a side is told by it, never by the piece before, or a circle
        // written as a thousand short sides, each turning 0.006 rad, went on as one line
        let mut side: Option<&Piece> = None;
        for piece in &pieces {
            let form = form(&piece.bezier);
            if form == Form::Point {
                // the place is held by the spans on either side, within one point
                continue;
            }
            match (out.last_mut(), before) {
                (Some(last), Some(before))
                    if last.form == form && goes_on(&Joint { before, next: piece }, form, side) =>
                {
                    last.span.to = piece.run.to;
                }
                _ => {
                    out.push(Run { span: piece.run, form });
                    side = Some(piece);
                }
            }
            before = Some(piece);
        }
        if let [run @ Run { form: Form::Curved, .. }] = out.as_slice() {
            let smooth = evened(&pieces, run.span).and_then(|even| even.closed(self.closure()).ok());
            return vec![Curve::Spline(smooth.unwrap_or_else(|| self.clone()))];
        }
        out.into_iter()
            .filter_map(|run| match run.form {
                Form::Straight => {
                    Some(Curve::Line(Segment2 { from: self.at(run.span.from), to: self.at(run.span.to) }))
                }
                Form::Curved => evened(&pieces, run.span).or_else(|| self.piece(run.span).ok()).map(Curve::Spline),
                Form::Point => None,
            })
            .collect()
    }
}

/// What a span is: straight when both its pulls stand on the chord between its ends, within one point.
fn form(piece: &CubicBezier) -> Form {
    let chord = piece.end - piece.start;
    let pulls = [piece.start_pull - piece.start, piece.end_pull - piece.start];
    let Some(way) = chord.unit() else {
        let still = pulls.iter().all(|pull| pull.length() <= tol::SAME_POINT.mm);
        return if still { Form::Point } else { Form::Curved };
    };
    let length = chord.length();
    let on_chord = pulls.iter().all(|pull| {
        let along = way.get().dot(*pull);
        way.get().cross(*pull).abs() <= tol::SAME_POINT.mm
            && (-tol::SAME_POINT.mm..=length + tol::SAME_POINT.mm).contains(&along)
    });
    match on_chord {
        true if length <= tol::SAME_POINT.mm => Form::Point,
        true => Form::Straight,
        false => Form::Curved,
    }
}

/// Two pieces following on.
struct Joint<'p> {
    before: &'p Piece,
    next: &'p Piece,
}

/// True when the two pieces of `joint`, both of `form`, are one curve: curved, the joint makes one smooth; straight,
/// the next one ends on the way of `side`, the first piece of their line.
fn goes_on(joint: &Joint<'_>, form: Form, side: Option<&Piece>) -> bool {
    if turns(joint) {
        return false;
    }
    match form {
        Form::Curved => even(joint).is_some_and(|even| even.carried * PULL_WEIGHT <= EVENED.mm),
        Form::Straight => side.is_some_and(|side| {
            let from = side.bezier.start;
            let way = (side.bezier.end - from).unit();
            way.is_some_and(|way| way.get().cross(joint.next.bezier.end - from).abs() <= EVENED.mm)
        }),
        Form::Point => true,
    }
}

/// A joint made smooth.
struct Even {
    /// The pull the piece before arrives by, from its pole to the joint.
    arrive: Vec2,
    /// The pull the next piece leaves by, from the joint to its pole.
    leave: Vec2,
    /// How far the pole carried farther goes, mm.
    carried: f64,
}

/// The pulls of `joint` turned onto the way halfway between them, each as long as it was; `None` where one of them is
/// of no length or the two run against each other: no way is common to them.
fn even(joint: &Joint<'_>) -> Option<Even> {
    let arrive = joint.before.bezier.end - joint.before.bezier.end_pull;
    let leave = joint.next.bezier.start_pull - joint.next.bezier.start;
    if arrive.length().min(leave.length()) <= tol::SAME_POINT.mm {
        return None;
    }
    let way = (arrive.unit()?.get() + leave.unit()?.get()).unit()?.get();
    let smooth = Even { arrive: way * arrive.length(), leave: way * leave.length(), carried: 0.0 };
    let carried = (smooth.arrive - arrive).length().max((smooth.leave - leave).length());
    Some(Even { carried, ..smooth })
}

/// THE CURVE OF THE PIECES WITHIN `span` WITH EVERY JOINT MADE SMOOTH ([`even`]), open; `None` where every joint is
/// smooth as it stands, or the curve cannot be laid. The spans are laid again by their nodes and their tangents
/// ([`BSpline::through`]), whose pace carries on through a smooth node, so no knot of it stands three times.
fn evened(pieces: &[Piece], span: Span) -> Option<BSpline> {
    // the pieces stand in the order of the parameter: an outline of 5832 joints holds 3164 runs of them
    let first = pieces.partition_point(|piece| piece.run.from < span.from);
    let past = pieces.partition_point(|piece| piece.run.to <= span.to);
    let run: Vec<&Piece> = pieces.get(first..past)?.iter().filter(|piece| form(&piece.bezier) != Form::Point).collect();
    let joints: Vec<Even> =
        run.windows(2).map(|two| even(&Joint { before: two[0], next: two[1] })).collect::<Option<_>>()?;
    if joints.iter().all(|joint| joint.carried <= STILL.mm) {
        return None;
    }
    let (first, last) = (&run.first()?.bezier, &run.last()?.bezier);
    let mut nodes: Vec<Point2> = run.iter().map(|piece| piece.bezier.start).collect();
    nodes.push(last.end);
    let end = |pull: Vec2| Some(NodeTangents { arrive: pull * 3.0, leave: pull * 3.0 });
    let mut handles = vec![end(first.start_pull - first.start)];
    handles.extend(joints.iter().map(|to| Some(NodeTangents { arrive: to.arrive * 3.0, leave: to.leave * 3.0 })));
    handles.push(end(last.end - last.end_pull));
    let laid: Result<BSpline, SplineRefusal> =
        BSpline::through(&SplineThrough { nodes, handles, closure: Closure::Open });
    laid.ok()
}

/// True when the way the next piece leaves by turns off the way the one before arrives by.
fn turns(joint: &Joint<'_>) -> bool {
    match (arriving(&joint.before.bezier), leaving(&joint.next.bezier)) {
        (Some(arrive), Some(leave)) => {
            let (arrive, leave) = (arrive.get(), leave.get());
            arrive.dot(leave) <= 0.0 || arrive.cross(leave).abs() > CORNER.sin()
        }
        _ => true,
    }
}

/// The way a piece leaves its start: towards the first of its poles standing off it. A side written as a cubic has its
/// pulls on its ends, where the derivative is zero and says no way.
fn leaving(piece: &CubicBezier) -> Option<Unit2> {
    [piece.start_pull, piece.end_pull, piece.end]
        .into_iter()
        .map(|pole| pole - piece.start)
        .find(|way| way.length() > tol::SAME_POINT.mm)
        .and_then(Vec2::unit)
}

/// The way a piece arrives at its end: from the last of its poles standing off it.
fn arriving(piece: &CubicBezier) -> Option<Unit2> {
    [piece.end_pull, piece.start_pull, piece.start]
        .into_iter()
        .map(|pole| piece.end - pole)
        .find(|way| way.length() > tol::SAME_POINT.mm)
        .and_then(Vec2::unit)
}
