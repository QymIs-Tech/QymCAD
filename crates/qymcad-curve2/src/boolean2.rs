//! Plane booleans of closed contours, and the bulge-polyline backend they share with the chain offset. The one job
//! owned here is "combine regions"; [`crate::Contour::offset`] borrows the backend for the offset of a chain.
//!
//! The work is done on bulge polylines (`cavalier_contours`): a line is a span of bulge zero, an arc a span of bulge
//! `tan(sweep / 4)`, an ellipse or a spline is laid as straight spans within `tol::PROFILE_WELD`. Every span of the
//! answer is then traced back to the edge it lies on (at the offset distance, for an offset), so the answer is made of
//! the exact input curves again, each piece carrying the tag of the edge it came from: a line or an arc span is that
//! curve already; a run of spans on an ellipse or a spline is replaced by the piece of the exact curve (or of its exact
//! offset) between the run's ends.

use cavalier_contours::polyline::{BooleanOp, PlineSource, PlineSourceMut, PlineVertex, Polyline};

use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Angle, Length, Point2, Unit2, Vec2, tol};

use crate::{Arc2, Closure, Contour, Curve, Ends2, Segment2, Sweep, TaggedEdge, Winding};

mod along;
mod corner;
mod joint;
mod merged;
mod traced;
use along::{Cover, Exact, laid_along};
use corner::Corner;
use joint::{Answer, Joint, Settled};
use merged::{subtract, union};
pub(crate) use traced::Traced;

/// The boolean of two sets of regions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// What `a` covers and `b` does not.
    Subtract,
    /// What either covers.
    Union,
    /// What both cover.
    Intersect,
    /// What exactly one of them covers.
    Exclusive,
}

/// How close a span of the answer must lie to an input span (at the offset distance) to be traced back to it.
/// `cavalier_contours` merges positions within 1e-5 mm (its `pos_equal_eps`); 1e-4 mm leaves a decade over that and
/// stays ten times under the 1e-3 mm the kernel joins ends at.
const TRACE: Length = Length::mm(1e-4);

/// The two sides [`apply`] combines; a subtraction takes `second` out of `first`.
#[derive(Clone, Copy, Debug)]
pub struct Operands<'a, T: Copy> {
    /// The contours of the first side.
    pub first: &'a [Contour<T>],
    /// The contours of the second side.
    pub second: &'a [Contour<T>],
}

/// The combination of the closed contours of `operands.first` with those of `operands.second`. Each closed contour is a
/// region of its own, whatever its winding; open contours are left out. The answer's outer loops run counter-clockwise
/// and its holes clockwise; every edge is a piece of an input curve and carries that curve's tag.
///
/// Several contours on a side are taken one by one: a union merges each into the answer so far, a subtraction cuts
/// each of `b` out of every piece of `a`, an intersection keeps the common part of every pair, and the exclusive
/// combination is the two subtractions. A hole made by one step is kept as a hole of the answer.
#[must_use]
pub fn apply<T: Copy>(operands: Operands<'_, T>, op: Op) -> Vec<Contour<T>> {
    combined(operands, op, Windings::Canonical)
}

/// As [`apply`], every loop of the answer running the way the backend laid it, not turned to a winding: the free
/// contours of a sketch take the answer as the released program took it, an outer loop clockwise where it came so.
#[must_use]
pub fn apply_as_laid<T: Copy>(operands: Operands<'_, T>, op: Op) -> Vec<Contour<T>> {
    combined(operands, op, Windings::AsLaid)
}

/// Whether the loops of an answer are turned to run outer counter-clockwise and holes clockwise.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Windings {
    Canonical,
    AsLaid,
}

/// The combination of [`apply`], its loops turned as `windings` says.
fn combined<T: Copy>(operands: Operands<'_, T>, op: Op, windings: Windings) -> Vec<Contour<T>> {
    let mut sources = Sources::default();
    let sides = Sides {
        first: operands.first.iter().filter_map(|c| sources.lay_region(c)).collect(),
        second: operands.second.iter().filter_map(|c| sources.lay_region(c)).collect(),
    };
    let answer = match op {
        Op::Subtract => subtract(sides.first, &sides.second),
        Op::Union => union(sides.first.into_iter().chain(sides.second)),
        Op::Intersect => intersect(&sides),
        Op::Exclusive => {
            let mut there = subtract(sides.first.clone(), &sides.second);
            let back = subtract(sides.second, &sides.first);
            there.outer.extend(back.outer);
            there.holes.extend(back.holes);
            there
        }
    };
    let traced = sources.traced(Trace { distance: 0.0 });
    let rebuild = |pline: &Polyline<f64>, winding: Winding| {
        let laid = sources.rebuild(pline, &traced);
        match windings {
            Windings::Canonical => laid.map(|c| c.canonical(winding)),
            Windings::AsLaid => laid,
        }
    };
    answer
        .outer
        .iter()
        .filter_map(|p| rebuild(p, Winding::CounterClockwise))
        .chain(answer.holes.iter().filter_map(|p| rebuild(p, Winding::Clockwise)))
        .collect()
}

/// Loops of an answer: the outer ones and the holes.
#[derive(Default)]
struct Loops {
    outer: Vec<Polyline<f64>>,
    holes: Vec<Polyline<f64>>,
}

/// Two polylines a boolean is taken of, in order.
#[derive(Clone, Copy)]
struct Pair<'a> {
    first: &'a Polyline<f64>,
    second: &'a Polyline<f64>,
}

/// The boolean of two polylines, its outer loops and holes added to `into`.
fn combine(pair: Pair<'_>, op: BooleanOp, into: &mut Loops) {
    let result = pair.first.boolean(pair.second, op);
    into.outer.extend(result.pos_plines.into_iter().map(|r| r.pline));
    into.holes.extend(result.neg_plines.into_iter().map(|r| r.pline));
}

/// The two sides of a boolean, laid.
struct Sides {
    first: Vec<Polyline<f64>>,
    second: Vec<Polyline<f64>>,
}

/// The common part of every pair.
fn intersect(sides: &Sides) -> Loops {
    let mut answer = Loops::default();
    for first in &sides.first {
        for second in &sides.second {
            combine(Pair { first, second }, BooleanOp::And, &mut answer);
        }
    }
    answer
}

/// One straight or circular span of a bulge polyline.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BulgeSpan {
    /// Where it starts.
    pub(crate) from: Point2,
    /// Where it ends.
    pub(crate) to: Point2,
    /// `tan(sweep / 4)`, signed: positive counter-clockwise, zero for a straight span.
    pub(crate) bulge: f64,
}

impl BulgeSpan {
    /// The exact curve of the span; `None` for a span of no length.
    pub(crate) fn curve(self) -> Option<Curve> {
        let chord = self.to - self.from;
        let length = chord.length();
        if length <= tol::SAME_POINT.mm {
            return None;
        }
        let sweep = 4.0 * self.bulge.atan();
        if sweep.abs() <= tol::PARALLEL.to_radians() {
            return Some(Curve::Line(Segment2 { from: self.from, to: self.to }));
        }
        let half = 0.5 * sweep;
        let radius = 0.5 * length / half.sin();
        let left = chord.left() * (1.0 / length);
        let centre = self.from.lerp(self.to, 0.5) + left * (radius * half.cos());
        let start = (self.from - centre).heading().to_radians();
        Some(Curve::Round(Arc2 {
            centre,
            radius: radius.abs(),
            start: Angle::radians(start),
            sweep: Sweep::Part(Angle::radians(sweep)),
        }))
    }
}

/// The spans a curve is laid as: a line one, an arc one or two (an arc past a half turn is halved, its bulge then
/// below one), a whole circle two halves, an ellipse or a spline straight spans within `tol::PROFILE_WELD`.
pub(crate) fn spans_of(curve: &Curve) -> Vec<BulgeSpan> {
    let straight = |points: &[Point2]| -> Vec<BulgeSpan> {
        points
            .windows(2)
            .filter_map(|w| match w {
                [from, to] => Some(BulgeSpan { from: *from, to: *to, bulge: 0.0 }),
                _ => None,
            })
            .collect()
    };
    match curve {
        Curve::Line(s) => vec![BulgeSpan { from: s.from, to: s.to, bulge: 0.0 }],
        Curve::Round(a) => {
            let sweep = match a.sweep {
                Sweep::Whole => core::f64::consts::TAU,
                Sweep::Part(s) => s.to_radians(),
            };
            if sweep.abs() <= core::f64::consts::PI {
                vec![BulgeSpan { from: curve.at(0.0), to: curve.at(1.0), bulge: (0.25 * sweep).tan() }]
            } else {
                let bulge = (0.125 * sweep).tan();
                vec![
                    BulgeSpan { from: curve.at(0.0), to: curve.at(0.5), bulge },
                    BulgeSpan { from: curve.at(0.5), to: curve.at(1.0), bulge },
                ]
            }
        }
        Curve::Oval(_) | Curve::Spline(_) => straight(&curve.polyline(tol::SAG_MIN)),
    }
}

/// The input of a boolean or an offset as laid: every edge, and every span with the edge it came from.
pub(crate) struct Sources<T: Copy> {
    edges: Vec<TaggedEdge<T>>,
    spans: Vec<SourceSpan>,
}

impl<T: Copy> Default for Sources<T> {
    fn default() -> Sources<T> {
        Sources { edges: Vec::new(), spans: Vec::new() }
    }
}

/// A sharp corner of two input lines: where it stands, and the ways of the line into it and of the line out of it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LineCorner {
    /// The corner.
    pub(crate) at: Point2,
    /// The way of the line that ends at it.
    pub(crate) into: Vec2,
    /// The way of the line that starts at it.
    pub(crate) out_of: Vec2,
}

/// A laid span, its exact curve, and the input edge it came from.
struct SourceSpan {
    span: BulgeSpan,
    curve: Curve,
    edge: usize,
}

/// What a span of the answer is traced back by: the signed distance it stands to the left of the input.
#[derive(Clone, Copy)]
pub(crate) struct Trace {
    /// Positive to the left of the input's way, zero for a boolean.
    pub(crate) distance: f64,
}

/// Where a span of the answer came from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    /// From this input edge.
    Edge(usize),
    /// A joint the offset put round a corner of the input.
    Joint,
}

impl<T: Copy> Sources<T> {
    /// The polyline of a closed contour, its spans remembered; `None` for an open contour or one of no spans.
    fn lay_region(&mut self, contour: &Contour<T>) -> Option<Polyline<f64>> {
        match contour.closure() {
            Closure::Closed => self.lay(contour),
            Closure::Open => None,
        }
    }

    /// The polyline of a contour, closed or open, its spans remembered; `None` for one of no spans.
    pub(crate) fn lay(&mut self, contour: &Contour<T>) -> Option<Polyline<f64>> {
        let closed = contour.closure() == Closure::Closed;
        let mut pline = if closed { Polyline::new_closed() } else { Polyline::new() };
        let mut last = None;
        for edge in contour.edges() {
            let index = self.edges.len();
            self.edges.push(edge.clone());
            for span in spans_of(&edge.curve) {
                let Some(curve) = span.curve() else { continue };
                pline.add(span.from.x, span.from.y, span.bulge);
                last = Some(span.to);
                self.spans.push(SourceSpan { span, curve, edge: index });
            }
        }
        if !closed && let Some(end) = last {
            pline.add(end.x, end.y, 0.0);
        }
        (pline.vertex_count() >= 2).then_some(pline)
    }

    /// The sharp corners of the input: points where a span of an input line ends and a span of another input line
    /// starts (the seam of a closed chain included), with the ways of the two.
    pub(crate) fn line_corners(&self) -> Vec<LineCorner> {
        let line = |s: &SourceSpan| matches!(self.edges.get(s.edge).map(|e| &e.curve), Some(Curve::Line(_)));
        let lines: Vec<&SourceSpan> = self.spans.iter().filter(|s| line(s)).collect();
        let way = |s: &SourceSpan| (s.span.to - s.span.from).unit().map(Unit2::get);
        let mut corners = Vec::new();
        for into in &lines {
            let out_of = lines
                .iter()
                .find(|out_of| out_of.edge != into.edge && into.span.to.distance(out_of.span.from) <= TRACE.mm);
            if let Some(out_of) = out_of
                && let (Some(into_way), Some(out_way)) = (way(into), way(out_of))
            {
                corners.push(LineCorner { at: into.span.to, into: into_way, out_of: out_way });
            }
        }
        corners
    }

    /// The input edge a span of the answer lies on at the distance `traced` to its left; a joint where none holds it.
    fn origin(&self, curve: &Curve, traced: &Traced) -> Origin {
        let mid = curve.at(0.5);
        let trace = traced.trace();
        // A span whose foot falls inside an input span is traced to it; a straight span that falls inside none (run
        // on to a sharp corner past the end of its input) is traced to the line it runs along.
        let foot = |source: &SourceSpan| beside(source, mid, trace);
        let best = match traced.near(mid) {
            Some(near) => best_of(near.iter().filter_map(|at| self.spans.get(*at)), foot),
            None => best_of(self.spans.iter(), foot),
        };
        best.or_else(|| self.run_on(curve, trace)).map_or(Origin::Joint, |b| Origin::Edge(b.edge))
    }

    /// The input line a straight span of an offset runs along past its end; `None` for any other span. The whole of
    /// every line is read, so all of them are gone through: an arc runs along none and is not asked.
    fn run_on(&self, curve: &Curve, trace: Trace) -> Option<Candidate> {
        let Curve::Line(span) = curve else { return None };
        if trace.distance.abs() <= TRACE.mm {
            return None;
        }
        best_of(self.spans.iter(), |source| match &source.curve {
            Curve::Line(line) => along_line(&Along { span, line }, trace),
            Curve::Round(_) | Curve::Oval(_) | Curve::Spline(_) => None,
        })
    }

    /// The contour of a polyline of the answer, every span traced back to its input edge: a line or arc span kept as
    /// it is, a run of spans on an ellipse or a spline replaced by the piece of `target(edge curve)` between the run's
    /// ends (the curve itself for a boolean, its exact offset for an offset), a joint of an offset laid between the
    /// exact offsets beside it ([`Sources::settled`]) and tagged as the edge before it. Where the pieces put in do not
    /// meet, the spans stay as they were laid, within [`tol::PROFILE_WELD`] of the curves. `None` where the spans
    /// make no contour either.
    pub(crate) fn rebuild_onto(
        &self,
        pline: &Polyline<f64>,
        traced: &Traced,
        target: &dyn Fn(&Curve) -> Vec<Curve>,
    ) -> Option<Contour<T>> {
        let closure = if pline.is_closed() { Closure::Closed } else { Closure::Open };
        let joined = |target: &dyn Fn(&Curve) -> Vec<Curve>| {
            let contour = Contour::joined(self.edges_onto(pline, traced, target), tol::PROFILE_WELD).ok()?;
            let whole = closure == Closure::Open || contour.closure() == Closure::Closed;
            whole.then(|| contour.kept(closure))
        };
        joined(target).or_else(|| joined(&|_| Vec::new()))
    }

    /// The edges of [`Sources::rebuild_onto`], in order, their ends brought together.
    fn edges_onto(
        &self,
        pline: &Polyline<f64>,
        traced: &Traced,
        target: &dyn Fn(&Curve) -> Vec<Curve>,
    ) -> Vec<TaggedEdge<T>> {
        let closure = if pline.is_closed() { Closure::Closed } else { Closure::Open };
        let spans = answer_spans(pline);
        let origins = self.resolved(&spans, traced, closure);
        let bent = |e: usize| self.edges.get(e).is_some_and(|x| !matches!(x.curve, Curve::Line(_)));
        let runs = runs_of(&origins, Seam { closure, joins: &bent });
        let all_round = closure == Closure::Closed && runs.len() == 1;
        let targets: Vec<Vec<Curve>> = runs.iter().map(|run| self.exact_of(run, target)).collect();
        let Settled { ends, joints } =
            self.settled(&Answer { spans: &spans, runs: &runs, targets: &targets, closure }, traced.trace());
        let mut edges: Vec<TaggedEdge<T>> = Vec::new();
        for (((run, candidates), own), joint) in runs.iter().zip(&targets).zip(&ends).zip(&joints) {
            let curves: Vec<&Curve> = run.spans.iter().filter_map(|k| spans.get(*k)).collect();
            match run.origin {
                Origin::Edge(e) => {
                    let Some(source) = self.edges.get(e) else { continue };
                    let cover = if all_round { Cover::AllRound } else { Cover::Part(*own) };
                    let laid = laid_along(source, &curves, &Exact { candidates, cover });
                    edges.extend(laid.into_iter().map(|curve| TaggedEdge { curve, tag: source.tag }));
                }
                Origin::Joint => {
                    let about = curves.first().and_then(|arc| self.corner_tag(arc, &origins, run));
                    let Some(tag) = about.or_else(|| self.joint_tag(&origins, run, closure)) else { continue };
                    match joint {
                        Joint::AsLaid => {
                            edges.extend(curves.iter().map(|c| TaggedEdge { curve: (*c).clone(), tag }));
                        }
                        Joint::Between(arc) => edges.push(TaggedEdge { curve: Curve::Round(*arc), tag }),
                        Joint::Met => {}
                    }
                }
            }
        }
        close_joints(&mut edges, closure);
        edges
    }

    /// The exact curves a run of spans stands for: `target` of the ellipse or the spline it is traced to; none for a
    /// line, an arc and a joint, kept as they were laid.
    fn exact_of(&self, run: &Run, target: &dyn Fn(&Curve) -> Vec<Curve>) -> Vec<Curve> {
        let Origin::Edge(edge) = run.origin else { return Vec::new() };
        match self.edges.get(edge).map(|x| &x.curve) {
            Some(curve @ (Curve::Oval(_) | Curve::Spline(_))) => target(curve),
            Some(Curve::Line(_) | Curve::Round(_)) | None => Vec::new(),
        }
    }

    /// The contour of a polyline of a boolean's answer: every piece on the input curve itself.
    fn rebuild(&self, pline: &Polyline<f64>, traced: &Traced) -> Option<Contour<T>> {
        self.rebuild_onto(pline, traced, &|c| vec![c.clone()])
    }

    /// The origin of every span, a joint between two spans of one laid ellipse or spline taken into it: an arc about
    /// a corner of its own laying, or any joint with the curve on either side. The arc about a corner alone tells it
    /// where a neighbour cuts the copy at that very arc: the offset of a side met a spline so, and the piece of the
    /// spline's exact offset stood 5e-3 off the arc left beside it.
    fn resolved(&self, spans: &[Curve], traced: &Traced, closure: Closure) -> Vec<Origin> {
        let mut origins: Vec<Origin> = spans.iter().map(|c| self.origin(c, traced)).collect();
        // of lines and arcs alone every joint stays one: none is asked of every span it may be a corner of
        if !self.edges.iter().any(|x| matches!(x.curve, Curve::Oval(_) | Curve::Spline(_))) {
            return origins;
        }
        for (k, span) in spans.iter().enumerate() {
            if origins.get(k) != Some(&Origin::Joint) {
                continue;
            }
            let before = neighbour(&origins, Look { from: k, step: Step::Back }, closure);
            let after = neighbour(&origins, Look { from: k, step: Step::On }, closure);
            let between = match (before, after) {
                (Some(Origin::Edge(b)), Some(Origin::Edge(a))) if a == b => Some(a),
                _ => None,
            };
            let laid =
                |e: &usize| self.edges.get(*e).is_some_and(|x| matches!(x.curve, Curve::Oval(_) | Curve::Spline(_)));
            if let Some(edge) = between.filter(laid).or_else(|| self.laid_corner(span).filter(laid))
                && let Some(slot) = origins.get_mut(k)
            {
                *slot = Origin::Edge(edge);
            }
        }
        origins
    }

    /// The edge two of whose laid spans meet at the centre of `span`, an arc of the answer.
    fn laid_corner(&self, span: &Curve) -> Option<usize> {
        let Curve::Round(arc) = span else { return None };
        self.spans.windows(2).find_map(|pair| match pair {
            [one, next] if one.edge == next.edge && one.span.to.distance(arc.centre) <= TRACE.mm => Some(one.edge),
            _ => None,
        })
    }

    /// The tag of a joint that is an arc about a corner of the input: of an edge that comes to the corner, the one
    /// before it in the answer first, then the one after it. Where both ends of the arc are cut off by other walls
    /// neither neighbour is an edge of the corner, and the input is gone through for one.
    fn corner_tag(&self, arc: &Curve, origins: &[Origin], run: &Run) -> Option<T> {
        let Curve::Round(arc) = arc else { return None };
        let comes = |edge: &TaggedEdge<T>| {
            [edge.curve.at(0.0), edge.curve.at(1.0)].iter().any(|end| end.distance(arc.centre) <= TRACE.mm)
        };
        let first = *run.spans.first()?;
        let beside = [Step::Back, Step::On].into_iter().filter_map(|step| {
            match neighbour(origins, Look { from: first, step }, Closure::Closed) {
                Some(Origin::Edge(e)) => self.edges.get(e),
                Some(Origin::Joint) | None => None,
            }
        });
        beside.chain(&self.edges).find(|edge| comes(edge)).map(|edge| edge.tag)
    }

    /// The tag of any other joint: the edge before it, or after it where it starts an open answer.
    fn joint_tag(&self, origins: &[Origin], run: &Run, closure: Closure) -> Option<T> {
        let first = *run.spans.first()?;
        let edge_at = |o: Option<Origin>| match o {
            Some(Origin::Edge(e)) => self.edges.get(e).map(|x| x.tag),
            Some(Origin::Joint) | None => None,
        };
        let count = origins.len();
        let back = (1..=count).map(|step| match closure {
            Closure::Closed => origins.get((first + count - step % count) % count).copied(),
            Closure::Open => first.checked_sub(step).and_then(|k| origins.get(k).copied()),
        });
        let on = (1..=count).map(|step| origins.get(first + step).copied());
        back.chain(on).find_map(edge_at)
    }
}

/// A traced input span: how far off the wanted distance a span of the answer stands from it, and its edge.
#[derive(Clone, Copy)]
struct Candidate {
    error: f64,
    edge: usize,
}

/// Which way to look for a neighbour of a span.
#[derive(Clone, Copy)]
enum Step {
    Back,
    On,
}

/// A look from one span to its neighbour.
#[derive(Clone, Copy)]
struct Look {
    from: usize,
    step: Step,
}

/// The origin of the span before or after a span, round the seam of a closed answer.
fn neighbour(origins: &[Origin], look: Look, closure: Closure) -> Option<Origin> {
    let count = origins.len();
    let k = look.from;
    let index = match (look.step, closure) {
        (Step::Back, Closure::Closed) => Some((k + count - 1) % count),
        (Step::On, Closure::Closed) => Some((k + 1) % count),
        (Step::Back, Closure::Open) => k.checked_sub(1),
        (Step::On, Closure::Open) => Some(k + 1),
    };
    index.and_then(|i| origins.get(i).copied())
}

/// A run of spans of the answer of one origin, by their indices in order.
struct Run {
    origin: Origin,
    spans: Vec<usize>,
}

/// The spans of an answer's polyline as exact curves, spans of no length left out.
fn answer_spans(pline: &Polyline<f64>) -> Vec<Curve> {
    let count = pline.vertex_count();
    let spans = if pline.is_closed() { count } else { count.saturating_sub(1) };
    (0..spans)
        .filter_map(|i| {
            let v: PlineVertex<f64> = pline.at(i);
            let w: PlineVertex<f64> = pline.at((i + 1) % count);
            BulgeSpan { from: Point2 { x: v.x, y: v.y }, to: Point2 { x: w.x, y: w.y }, bulge: v.bulge }.curve()
        })
        .collect()
}

/// Whether an answer closes, and which input edges have the run across its seam made one.
#[derive(Clone, Copy)]
struct Seam<'a> {
    closure: Closure,
    joins: &'a dyn Fn(usize) -> bool,
}

/// The runs of the spans: consecutive spans of one edge together (a line or an arc of the input gives one span a
/// run, an ellipse or a spline many), every joint a run of its own. A closed answer whose first and last runs are of
/// one curved edge starts the run before its seam, so the piece of the curve is one; on a line the spans stay in the
/// order the backend laid them, and the answer starts where it started.
fn runs_of(origins: &[Origin], seam: Seam<'_>) -> Vec<Run> {
    let Seam { closure, joins } = seam;
    let mut runs: Vec<Run> = Vec::new();
    for (k, origin) in origins.iter().enumerate() {
        match runs.last_mut() {
            Some(run) if run.origin == *origin && *origin != Origin::Joint => run.spans.push(k),
            Some(_) | None => runs.push(Run { origin: *origin, spans: vec![k] }),
        }
    }
    let wraps = closure == Closure::Closed
        && runs.len() > 1
        && matches!((runs.first(), runs.last()), (Some(first), Some(last))
            if first.origin == last.origin && matches!(first.origin, Origin::Edge(e) if joins(e)));
    if wraps
        && let Some(tail) = runs.pop()
        && let Some(head) = runs.first_mut()
    {
        let mut spans = tail.spans;
        spans.append(&mut head.spans);
        head.spans = spans;
    }
    runs
}

/// The ends of neighbouring edges brought together: of two lines, and of a line and an arc, to the corner of them
/// ([`Corner::closed`]), else where one of them is a line, which can move an end freely, or an arc beside the piece of
/// an ellipse or a spline, run on to the piece's end ([`reswept`]): the piece put in for a run ends within the laying
/// sag of where its neighbours end. A line takes the end beside it however far, an arc within [`PIECE_GAP`], so the
/// copies of a line and a spline meet end to end and not 3.8e-6 apart.
fn close_joints<T: Copy>(edges: &mut [TaggedEdge<T>], closure: Closure) {
    let count = edges.len();
    let joints = match closure {
        Closure::Closed => count,
        Closure::Open => count.saturating_sub(1),
    };
    let bent = |edges: &[TaggedEdge<T>], k: usize| {
        edges.get(k).is_some_and(|e| matches!(e.curve, Curve::Oval(_) | Curve::Spline(_)))
    };
    for k in 0..joints {
        let next = (k + 1) % count;
        let this = edges.get(k).and_then(|e| e.curve.ends());
        let after = edges.get(next).and_then(|e| e.curve.ends());
        let (Some(this), Some(after)) = (this, after) else { continue };
        if this.end == after.start {
            continue;
        }
        let corner = edges
            .get(k)
            .zip(edges.get(next))
            .and_then(|(into, out_of)| Corner { into: into.curve.clone(), out_of: out_of.curve.clone() }.closed());
        if let Some(Corner { into, out_of }) = corner {
            for (at, curve) in [(k, into), (next, out_of)] {
                if let Some(edge) = edges.get_mut(at) {
                    edge.curve = curve;
                }
            }
            continue;
        }
        let piece_after = bent(edges, next);
        let piece_before = bent(edges, k);
        if let Some(TaggedEdge { curve: Curve::Line(s), .. }) = edges.get_mut(next) {
            s.from = this.end;
        } else if let Some(TaggedEdge { curve: Curve::Line(s), .. }) = edges.get_mut(k) {
            s.to = after.start;
        } else if piece_after
            && let Some(TaggedEdge { curve: Curve::Round(arc), .. }) = edges.get_mut(k)
            && let Some(closed) = reswept(arc, Ends2 { start: this.start, end: after.start })
        {
            *arc = closed;
        } else if piece_before
            && let Some(TaggedEdge { curve: Curve::Round(arc), .. }) = edges.get_mut(next)
            && let Some(closed) = reswept(arc, Ends2 { start: this.end, end: after.end })
        {
            *arc = closed;
        }
    }
}

/// How far the end of a piece of an ellipse or a spline may stand off the arc beside it for the arc to be run on to
/// it: the joint arc of a chain offset met the copy of a spline 4e-3 off, the piece laid within the sag of its run.
const PIECE_GAP: Length = Length::mm(1e-2);

/// `arc` run between `ends` the way it ran, its centre moved onto the bisector of the two ends at the foot of the old
/// centre, so both ends stand on the new circle to round-off: the start of the copy of a spline stood 2e-5 off the
/// circle of the joint arc beside it, and the copy cannot be moved. `None` where an end moves more than [`PIECE_GAP`]
/// or off the circle by more than [`tol::PROFILE_WELD`], or where the sweep would turn other than by the ends moved:
/// a short arc never flips to the long way round.
fn reswept(arc: &Arc2, ends: Ends2) -> Option<Arc2> {
    let on_circle = |p: Point2| (p.distance(arc.centre) - arc.radius).abs() <= tol::PROFILE_WELD.mm;
    let Sweep::Part(sweep) = arc.sweep else { return None };
    let was = Curve::Round(*arc).ends()?;
    let moved = was.start.distance(ends.start).max(was.end.distance(ends.end));
    if moved > PIECE_GAP.mm || !on_circle(ends.start) || !on_circle(ends.end) {
        return None;
    }
    let middle = ends.start.lerp(ends.end, 0.5);
    let across = (ends.end - ends.start).left().unit()?.get();
    let centre = middle + across * across.dot(arc.centre - middle);
    let winding = Winding::of_signed(sweep.to_radians());
    let closed = Arc2::from_ends(centre, ends, winding)?;
    let Sweep::Part(turned) = closed.sweep else { return None };
    let turn = (turned.to_radians() - sweep.to_radians()).abs();
    (turn <= 2.0 * moved / arc.radius + tol::DIRECTION).then_some(closed)
}

/// The input span of `spans` `read` finds the answer's span nearest to, by the error it reads; the first of them where
/// two are as near. Those read are counted as [`WorkKind::EdgeMeasured`].
fn best_of<'a>(
    spans: impl Iterator<Item = &'a SourceSpan>,
    read: impl Fn(&SourceSpan) -> Option<f64>,
) -> Option<Candidate> {
    let mut measured = 0;
    let best = spans
        .inspect(|_| measured += 1)
        .filter_map(|source| read(source).map(|error| Candidate { error, edge: source.edge }))
        .min_by(|one, other| one.error.total_cmp(&other.error));
    did(WorkKind::EdgeMeasured, measured);
    best
}

/// How far the middle of `curve` stands off `source` against the distance traced, where its foot falls inside the
/// span and on the side traced; `None` elsewhere.
fn beside(source: &SourceSpan, mid: Point2, trace: Trace) -> Option<f64> {
    let want = trace.distance.abs();
    let foot = source.curve.nearest(mid);
    let error = (foot.point.distance(mid) - want).abs();
    let interior = foot.point.distance(source.span.from) > TRACE.mm && foot.point.distance(source.span.to) > TRACE.mm;
    let side_holds = want <= TRACE.mm
        || source.curve.tangent(foot.t).is_some_and(|u| u.get().cross(mid - foot.point) * trace.distance > 0.0);
    (error <= TRACE.mm && interior && side_holds).then_some(error)
}

/// A straight span of the answer and a straight input span it may run along.
#[derive(Clone, Copy)]
struct Along<'a> {
    /// The span of the answer.
    span: &'a Segment2,
    /// The input span.
    line: &'a Segment2,
}

/// How far a straight span of an offset stands off the whole line of a straight input span against the distance
/// traced, where it runs along that line on the side traced; `None` elsewhere. The whole line is read, not the span:
/// a span run on to a sharp corner reaches past the end of its input, and at a spike of 35 deg offset by 432 mm the
/// middle of the run-on stood past the end of its 429 mm side; read off the span, it was traced to no side and every
/// side of the offset took the tag of one.
fn along_line(along: &Along<'_>, trace: Trace) -> Option<f64> {
    let Along { span, line } = *along;
    let way = (line.to - line.from).unit()?.get();
    let run = span.to - span.from;
    let parallel = way.cross(run).abs() <= TRACE.mm && way.dot(run) > 0.0;
    let mid = span.from.lerp(span.to, 0.5);
    let error = (way.cross(mid - line.from) - trace.distance).abs();
    (parallel && error <= TRACE.mm).then_some(error)
}

#[cfg(test)]
mod tests;
