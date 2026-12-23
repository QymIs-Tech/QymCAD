//! A spline taken apart at its corners: a file of drawings writes a whole outline as one spline, its sides and its
//! curves together, and a corner inside an edge is neither a point to draw from nor an edge the kernel cuts.

use qymcad_math::{Angle, Unit2, Vec2, tol};

use super::BSpline;
use crate::{CubicBezier, Curve, Segment2, Span};

/// The turn from which two spans meet at a corner. The outlines of a traced drawing turn by up to 0.01 rad at joints
/// that are smooth to the eye (3700 of the 5888 joints of one, rounded to six digits as they were written), and their
/// corners by a tenth of a radian and more.
const CORNER: Angle = Angle::radians(0.01);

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
    /// by more than [`CORNER`], and where a straight span meets a curved one; straight spans going on one way as one
    /// line. A spline with no corner and no straight span is given back as it is.
    #[must_use]
    pub fn without_corners(&self) -> Vec<Curve> {
        let mut knots = vec![self.range().from];
        knots.extend(self.inner_knots());
        knots.push(self.range().to);
        let runs = knots.windows(2).map(|run| Span { from: run[0], to: run[1] });
        let pieces: Vec<Piece> = runs.zip(self.beziers()).map(|(run, bezier)| Piece { run, bezier }).collect();
        let mut out: Vec<Run> = Vec::new();
        let mut before: Option<&Piece> = None;
        for piece in &pieces {
            let form = form(&piece.bezier);
            if form == Form::Point {
                // the place is held by the spans on either side, within one point
                continue;
            }
            match (out.last_mut(), before) {
                (Some(last), Some(before)) if last.form == form && !turns(&Joint { before, next: piece }) => {
                    last.span.to = piece.run.to;
                }
                _ => out.push(Run { span: piece.run, form }),
            }
            before = Some(piece);
        }
        if let [Run { form: Form::Curved, .. }] = out.as_slice() {
            return vec![Curve::Spline(self.clone())];
        }
        out.into_iter()
            .filter_map(|run| match run.form {
                Form::Straight => {
                    Some(Curve::Line(Segment2 { from: self.at(run.span.from), to: self.at(run.span.to) }))
                }
                Form::Curved => self.piece(run.span).ok().map(Curve::Spline),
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
