//! The clamped cubic B-spline of the plane: the one form a spline has, in a sketch, in a profile and in the kernel.
//!
//! Degree 3, clamped: the first four knots are equal and so are the last four, so the curve starts at its first pole
//! and ends at its last. Its parameter runs the knot range ([`BSpline::range`]). A point and its derivatives are read
//! from the basis functions; a piece is cut out by inserting knots at its ends (Boehm) until the curve passes through
//! a pole there; a knot is taken away where the curve stays the same (Piegl and Tiller, The NURBS Book, A5.8), so a
//! spline through nodes keeps one knot a node. A spline through nodes is interpolated with continuous curvature
//! ([`BSpline::through`]); a curve of another form is fitted by least squares ([`BSpline::approximate`]).
//!
//! The fields are private and [`BSpline::new`] checks them, on construction and on reading a file, so no later index
//! into the knots or the poles can fall outside them.

mod basis;
mod fit;
mod laid;
mod near;
mod refusal;
mod runs;
mod through;

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use qymcad_math::linalg::{self, Entry, Place, Shape, SparseRows};
use qymcad_math::{Length, Point2, Vec2, tol};

use crate::{Closure, CubicBezier, Map2, Span};

pub use fit::{Approximation, FitSample};

/// The degree of every B-spline of the program.
const DEGREE: usize = 3;

/// The number of poles one knot span is made of.
const ORDER: usize = DEGREE + 1;

/// How far a pole moved by the removal of a knot may stand from where the curve needs it. A knot is taken away only
/// where the curve stays the same within this: 1e-9 mm keeps every node of a spline drawn through nodes as a knot
/// (only a node the curve passes with unbroken third derivative goes), and still removes the knots of the joints of
/// spans laid as Bezier pieces, whose poles agree to about 1e-12 mm.
const KNOT_REMOVAL: Length = Length::mm(1e-9);

/// A clamped cubic B-spline: `poles + 4` knots, non-decreasing, the first four and the last four equal, no inner
/// knot more than three times; closed or open as it was made. Whether it closes is stored, not read off the poles:
/// an open spline whose ends happen to meet was drawn open and keeps its ends.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "SplineRecord", into = "SplineRecord")]
pub struct BSpline {
    knots: Vec<f64>,
    poles: Vec<Point2>,
    closure: Closure,
    /// What the spline was laid as and how long it is, remembered once worked out: shared by its clones, never part
    /// of what it is (equality, the file) - see [`laid`].
    laid: Arc<laid::Laid>,
}

/// Why a spline was not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplineRefusal {
    /// A cubic needs four poles at the least.
    TooFewPoles {
        /// The poles given.
        poles: usize,
    },
    /// A clamped cubic has four knots more than poles.
    KnotCount {
        /// The knots given.
        knots: usize,
    },
    /// A knot or a pole is not a finite number.
    NotFinite,
    /// A knot is smaller than the one before it.
    Decreasing {
        /// The index of the knot.
        at: usize,
    },
    /// The first four or the last four knots are not equal, or the knot range is empty.
    Unclamped,
    /// An inner knot stands four times or more: the curve would break there.
    InnerKnotRepeated {
        /// The index of the knot.
        at: usize,
    },
    /// A spline through nodes needs two nodes at the least.
    TooFewNodes {
        /// The nodes given.
        nodes: usize,
    },
    /// A spline said to be closed does not come back to its start: its first and last poles stand apart.
    NotClosed,
    /// The piece asked for has no length of parameter inside the curve.
    EmptyPiece,
    /// The least squares system of a fit or of an interpolation has no single answer.
    NoFit,
}

/// A spline asked to run through nodes: the input of [`BSpline::through`] and the output of [`BSpline::hermite`].
#[derive(Clone, Debug, PartialEq)]
pub struct SplineThrough {
    /// The nodes, in order. A closed spline does not repeat its first node at the end.
    pub nodes: Vec<Point2>,
    /// The tangents a node is held by, one entry per node; a missing or `None` entry leaves the node free.
    pub handles: Vec<Option<NodeTangents>>,
    /// Whether the spline closes on itself through its first node.
    pub closure: Closure,
}

/// The two tangents of a node: the derivative the span before it ends with and the span after it starts with, each
/// span taken as a unit of its own parameter (what a sketch keeps in a node's handle).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct NodeTangents {
    /// The tangent the curve arrives with.
    pub arrive: Vec2,
    /// The tangent the curve leaves with.
    pub leave: Vec2,
}

/// A point of a curve and its first two derivatives by the parameter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Derivatives {
    /// The point.
    pub point: Point2,
    /// The first derivative.
    pub velocity: Vec2,
    /// The second derivative.
    pub acceleration: Vec2,
}

/// A cubic span by its ends and the derivatives there, over the run `run` of the parameter of the spline it belongs
/// to: the derivatives are by that parameter, so spans of one curve meet at its pace.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubicSpan {
    /// Where the span starts.
    pub from: Point2,
    /// The derivative it leaves its start with.
    pub leave: Vec2,
    /// Where the span ends.
    pub to: Point2,
    /// The derivative it arrives at its end with.
    pub arrive: Vec2,
    /// The run of the parameter it covers.
    pub run: Span,
}

/// The serde form of a spline: read through [`BSpline::new`], so a broken file is refused, not indexed.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct SplineRecord {
    knots: Vec<f64>,
    poles: Vec<Point2>,
    closure: StoredClosure,
}

/// The serde form of [`Closure`].
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
enum StoredClosure {
    Open,
    Closed,
}

/// The unchecked working form of knots and poles inside the algorithms: an unclamped periodic net of a closed fit
/// passes through it before it is cut clamped.
#[derive(Clone, Debug)]
struct Net {
    knots: Vec<f64>,
    poles: Vec<Point2>,
}

/// What one knot insertion did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Inserted {
    /// The knot stands once more.
    Done,
    /// The knot already stands as often as the degree, or lies outside the net.
    Full,
}

/// What one knot removal did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Removed {
    /// The knot stands once less and the curve is the same.
    Done,
    /// Taking it away would change the curve, or it is an end.
    Kept,
}

/// Which side of a knot a derivative is read on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    /// The span that ends at the knot.
    Before,
    /// The span that starts at the knot.
    After,
}

/// A symmetric positive definite system with one right side per plane axis: the lower triangle (entries at one
/// place sum), and the sides.
#[derive(Clone, Debug)]
struct PlaneSystem {
    lower: SparseRows,
    sides: Vec<Vec2>,
}

impl BSpline {
    /// The spline of these knots and poles, open or closed as `closure` says, checked.
    ///
    /// # Errors
    /// A [`SplineRefusal`] naming the first broken rule: too few poles, a wrong knot count, a non-finite number,
    /// decreasing knots, unclamped ends or an empty range, an inner knot four times or more, a closed spline whose
    /// first and last poles stand farther apart than [`tol::SAME_POINT`].
    pub fn new(knots: Vec<f64>, poles: Vec<Point2>, closure: Closure) -> Result<BSpline, SplineRefusal> {
        let count = poles.len();
        if count < ORDER {
            return Err(SplineRefusal::TooFewPoles { poles: count });
        }
        if knots.len() != count + ORDER {
            return Err(SplineRefusal::KnotCount { knots: knots.len() });
        }
        if !knots.iter().all(|k| k.is_finite()) || !poles.iter().all(|p| p.is_finite()) {
            return Err(SplineRefusal::NotFinite);
        }
        if let Some(at) = knots.windows(2).position(|w| w[1] < w[0]) {
            return Err(SplineRefusal::Decreasing { at: at + 1 });
        }
        let (lo, hi) = (knots[DEGREE], knots[count]);
        let clamped = knots[..ORDER].iter().all(|k| same_knot(KnotPair { stored: *k, sought: lo }))
            && knots[count..].iter().all(|k| same_knot(KnotPair { stored: *k, sought: hi }))
            && knots[ORDER] > lo
            && knots[count - 1] < hi;
        if !clamped {
            return Err(SplineRefusal::Unclamped);
        }
        if let Some(at) = (ORDER..count).find(|index| multiplicity(&knots, knots[*index]) > DEGREE) {
            return Err(SplineRefusal::InnerKnotRepeated { at });
        }
        let apart = poles[0].distance(poles[count - 1]);
        let together = apart <= tol::SAME_POINT.mm;
        if closure == Closure::Closed && !together {
            return Err(SplineRefusal::NotClosed);
        }
        Ok(BSpline { knots, poles, closure, laid: Arc::default() })
    }

    /// The cubic Bezier piece as a spline: the same curve, its knots 0 four times and 1 four times.
    #[must_use]
    pub fn bezier(piece: CubicBezier) -> BSpline {
        BSpline {
            knots: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
            poles: vec![piece.start, piece.start_pull, piece.end_pull, piece.end],
            closure: Closure::Open,
            laid: Arc::default(),
        }
    }

    /// The open spline of cubic spans that follow on, each by its ends and its derivatives: the spans laid as Bezier
    /// pieces (each inner knot three times) and every inner knot taken away as far as the curve allows, so a joint
    /// smooth to the curvature keeps one knot, a joint smooth to the tangent two, a corner three.
    ///
    /// # Errors
    /// [`SplineRefusal::TooFewNodes`] for no span; any refusal of [`BSpline::new`] when the runs do not follow on.
    pub fn of_spans(spans: &[CubicSpan]) -> Result<BSpline, SplineRefusal> {
        let mut net = Net::of_spans(spans).ok_or(SplineRefusal::TooFewNodes { nodes: 0 })?;
        let inner: Vec<f64> = spans.iter().rev().skip(1).map(|s| s.run.to).collect();
        for u in inner {
            net.remove_all(u);
        }
        BSpline::new(net.knots, net.poles, Closure::Open)
    }

    /// The knots.
    #[must_use]
    pub fn knots(&self) -> &[f64] {
        &self.knots
    }

    /// The poles.
    #[must_use]
    pub fn poles(&self) -> &[Point2] {
        &self.poles
    }

    /// The parameter range: from the first knot to the last.
    #[must_use]
    pub fn range(&self) -> Span {
        Span { from: self.knots[DEGREE], to: self.knots[self.poles.len()] }
    }

    /// Whether the spline closes on itself, as it was made. A closed spline has no ends; a piece of it may run
    /// through the seam.
    #[must_use]
    pub fn closure(&self) -> Closure {
        self.closure
    }

    /// The number of spans between distinct knots.
    #[must_use]
    pub fn spans(&self) -> usize {
        self.inner_knots().len() + 1
    }

    /// The knots strictly inside the range, each once.
    #[must_use]
    pub fn inner_knots(&self) -> Vec<f64> {
        let mut out: Vec<f64> = Vec::new();
        for k in &self.knots[ORDER..self.poles.len()] {
            if out.last().is_none_or(|last| !same_knot(KnotPair { stored: *last, sought: *k })) {
                out.push(*k);
            }
        }
        out
    }

    /// The point at `t`, held within the range, by de Boor's rule: the poles of the span blended pairwise, three
    /// rounds. The sketch read its splines so; the sum of the basis functions times the poles stands apart from it in
    /// the last bits, and a probe at the bounding box centre of a spline symmetric about it (two nearest points 9.72 mm
    /// off) went from one of the two to the other.
    #[must_use]
    pub fn at(&self, t: f64) -> Point2 {
        let t = self.held(t);
        let span = self.span_of(t);
        let mut d: [Point2; ORDER] = core::array::from_fn(|j| self.poles[span - DEGREE + j]);
        for round in 1..=DEGREE {
            for j in (round..=DEGREE).rev() {
                let k = span - DEGREE + j;
                let den = self.knots[k + DEGREE + 1 - round] - self.knots[k];
                let share = if den.abs() < 1e-300 { 0.0 } else { (t - self.knots[k]) / den };
                d[j] = blend(Blend { from: d[j - 1], to: d[j], share });
            }
        }
        d[DEGREE]
    }

    /// The point and its first two derivatives at `t`, held within the range.
    #[must_use]
    pub fn derivatives(&self, t: f64) -> Derivatives {
        let t = self.held(t);
        self.derivatives_in(self.span_of(t), t)
    }

    /// The first derivative at `t`.
    #[must_use]
    pub fn velocity(&self, t: f64) -> Vec2 {
        self.derivatives(t).velocity
    }

    /// The same curve with knot `knot` inserted `times` more times, three in all at the most (Boehm; The NURBS
    /// Book, A5.1). A knot outside the range is not inserted.
    #[must_use]
    pub fn inserted(&self, knot: f64, times: usize) -> BSpline {
        let mut net = self.net();
        for _ in 0..times {
            if net.insert(knot) == Inserted::Full {
                break;
            }
        }
        BSpline { knots: net.knots, poles: net.poles, closure: self.closure, laid: Arc::default() }
    }

    /// The same curve with knot `knot` taken away as many times as the curve allows unchanged (within 1e-9 mm).
    #[must_use]
    pub fn without_knot(&self, knot: f64) -> BSpline {
        let mut net = self.net();
        net.remove_all(knot);
        BSpline { knots: net.knots, poles: net.poles, closure: self.closure, laid: Arc::default() }
    }

    /// The piece of the curve over `span`, the same curve over the same parameter, clamped at both ends and open
    /// (a piece of a closed spline too). `span` is held within the range; a span running backwards gives the piece
    /// run backwards.
    ///
    /// # Errors
    /// [`SplineRefusal::EmptyPiece`] when the span has no length of parameter inside the range.
    pub fn piece(&self, span: Span) -> Result<BSpline, SplineRefusal> {
        if span.to < span.from {
            return Ok(self.piece(Span { from: span.to, to: span.from })?.reversed());
        }
        let range = self.range();
        let (from, to) = (span.from.max(range.from), span.to.min(range.to));
        if to <= from {
            return Err(SplineRefusal::EmptyPiece);
        }
        // the whole of an open spline is the spline itself, with what it remembers of its laying: a curve met only at
        // its ends is one piece, and the arrangement asks the length and the points of the piece again and again
        if self.closure == Closure::Open && self.spans_exactly(Span { from, to }) {
            return Ok(self.clone());
        }
        let net = self.net().cut(Span { from, to }).ok_or(SplineRefusal::EmptyPiece)?;
        BSpline::new(net.knots, net.poles, Closure::Open)
    }

    /// THE CUBIC OF A NET WHOSE ENDS ARE FREE, clamped over `span` (`from < to`, inside the range the net covers): each
    /// end inserted until it stands three times, where the curve passes through a pole, and the poles and knots beyond
    /// it dropped (The NURBS Book, A5.1). A file that leaves the ends of a cubic free (a uniform knot vector) gives the
    /// curve it means, exactly, rather than a spline fitted to it with several times its poles.
    ///
    /// # Errors
    /// [`SplineRefusal::KnotCount`], [`SplineRefusal::TooFewPoles`], [`SplineRefusal::NotFinite`] or
    /// [`SplineRefusal::Decreasing`] for a net that is no cubic; [`SplineRefusal::EmptyPiece`] where the span holds no
    /// curve; the refusals of [`BSpline::new`] for what the cut leaves.
    pub fn clamped_over(knots: Vec<f64>, poles: Vec<Point2>, span: Span) -> Result<BSpline, SplineRefusal> {
        let count = poles.len();
        if count < ORDER {
            return Err(SplineRefusal::TooFewPoles { poles: count });
        }
        if knots.len() != count + ORDER {
            return Err(SplineRefusal::KnotCount { knots: knots.len() });
        }
        if !knots.iter().all(|k| k.is_finite()) || !poles.iter().all(|p| p.is_finite()) {
            return Err(SplineRefusal::NotFinite);
        }
        if let Some(at) = knots.windows(2).position(|w| w[1] < w[0]) {
            return Err(SplineRefusal::Decreasing { at: at + 1 });
        }
        let covered = knots[DEGREE] <= span.from && span.from < span.to && span.to <= knots[count];
        if !covered {
            return Err(SplineRefusal::EmptyPiece);
        }
        let net = Net { knots, poles }.cut(span).ok_or(SplineRefusal::EmptyPiece)?;
        BSpline::new(net.knots, net.poles, Closure::Open)
    }

    /// The curve as cubic Bezier pieces, one per span: every inner knot inserted until it stands three times (The
    /// NURBS Book, A5.6).
    #[must_use]
    pub fn beziers(&self) -> Vec<CubicBezier> {
        let mut net = self.net();
        for u in self.inner_knots() {
            while net.insert(u) == Inserted::Done {}
        }
        net.poles
            .windows(ORDER)
            .step_by(DEGREE)
            .map(|w| CubicBezier { start: w[0], start_pull: w[1], end_pull: w[2], end: w[3] })
            .collect()
    }

    /// Whether `span` reaches both ends with every knot of them standing there: a cut there cuts nothing off.
    fn spans_exactly(&self, span: Span) -> bool {
        let inner = self.poles.len();
        self.knots[..ORDER].iter().all(|k| k.total_cmp(&span.from).is_eq())
            && self.knots[inner..].iter().all(|k| k.total_cmp(&span.to).is_eq())
    }

    /// The same curve run the other way, over the same range.
    #[must_use]
    pub fn reversed(&self) -> BSpline {
        let range = self.range();
        BSpline {
            knots: self.knots.iter().rev().map(|k| range.from + range.to - k).collect(),
            poles: self.poles.iter().rev().copied().collect(),
            closure: self.closure,
            laid: Arc::new(self.laid.turned()),
        }
    }

    /// The curve taken through a rigid map of the plane: the spline of the mapped poles.
    #[must_use]
    pub fn mapped(&self, map: Map2) -> BSpline {
        BSpline {
            knots: self.knots.clone(),
            poles: self.poles.iter().map(|p| map.point(*p)).collect(),
            closure: self.closure,
            laid: Arc::default(),
        }
    }

    /// The curve gone by `by` WITH WHAT IT REMEMBERS of its laying ([`laid`]): the points it was laid as, gone by as
    /// much, and its length. They are what laying the curve again gives to the rounding of a sum, not to the bit, so
    /// only what a frame of a drag carries is made so ([`crate::arrange::Regions::carried`]); every other shift is
    /// [`BSpline::mapped`].
    #[must_use]
    pub(crate) fn carried(&self, by: Vec2) -> BSpline {
        BSpline { laid: Arc::new(self.laid.carried(by)), ..self.mapped(Map2::shift(by)) }
    }

    /// This curve and `next`, which starts where this one ends, as one open spline: `next` keeps the width of its
    /// parameter and follows on after this one's range; the knot of the joint is taken away as far as the curve
    /// allows. A join that closes a loop is made closed by [`BSpline::closed`].
    #[must_use]
    pub fn joined(&self, next: &BSpline) -> BSpline {
        let n = self.poles.len();
        let hi = self.range().to;
        let shift = hi - next.range().from;
        let mut knots: Vec<f64> = self.knots[..n].to_vec();
        knots.extend([hi; DEGREE]);
        knots.extend(next.knots[ORDER..].iter().map(|k| k + shift));
        let mut poles = self.poles.clone();
        poles.extend_from_slice(&next.poles[1..]);
        let mut joined_net = Net { knots, poles };
        joined_net.remove_all(hi);
        BSpline { knots: joined_net.knots, poles: joined_net.poles, closure: Closure::Open, laid: Arc::default() }
    }

    /// The same curve over the run `run` of the parameter: each knot stands at the same share of the new run as it
    /// stood of the old range, the end knots at the ends of `run` exactly. A sketch keeps every spline over 0..1, and
    /// a piece cut out of one keeps the knots it stood at on the whole curve; two splines joined at a share of the
    /// parameter are first put over their shares.
    ///
    /// # Errors
    /// [`SplineRefusal::Unclamped`] for a run of no length or running backwards; [`SplineRefusal::NotFinite`] for a
    /// run that is not finite.
    pub fn over(&self, run: Span) -> Result<BSpline, SplineRefusal> {
        if !(run.from.is_finite() && run.to.is_finite()) {
            return Err(SplineRefusal::NotFinite);
        }
        if run.to <= run.from {
            return Err(SplineRefusal::Unclamped);
        }
        let range = self.range();
        let (width, onto) = (range.to - range.from, run.to - run.from);
        let knots = self
            .knots
            .iter()
            .map(|k| match *k {
                k if k <= range.from => run.from,
                k if k >= range.to => run.to,
                k => run.from + (k - range.from) / width * onto,
            })
            .collect();
        BSpline::new(knots, self.poles.clone(), self.closure)
    }

    /// The same curve said closed or open.
    ///
    /// # Errors
    /// [`SplineRefusal::NotClosed`] when it is said closed and its first and last poles stand apart.
    pub fn closed(self, closure: Closure) -> Result<BSpline, SplineRefusal> {
        BSpline::new(self.knots, self.poles, closure)
    }

    /// The parameter held within the range.
    fn held(&self, t: f64) -> f64 {
        let range = self.range();
        if t.is_nan() { range.from } else { t.clamp(range.from, range.to) }
    }

    /// The index of the knot span holding `t`: `i` with `knots[i] <= t < knots[i + 1]`, the last span holding the
    /// end of the range.
    fn span_of(&self, t: f64) -> usize {
        span_index(&self.knots, t)
    }

    /// The point and its derivatives at `t` by the polynomial of knot span `span`: the derivatives as splines of
    /// degree two and one over the differences of the poles (The NURBS Book, 3.3).
    fn derivatives_in(&self, span: usize, t: f64) -> Derivatives {
        let at = basis::SpanAt { span, t };
        let cubic = basis::functions(&self.knots, at, 3);
        let square = basis::functions(&self.knots, at, 2);
        let straight = basis::functions(&self.knots, at, 1);
        let knots = &self.knots;
        let poles = &self.poles;
        let first = |index: usize| -> Vec2 {
            let den = knots[index + ORDER] - knots[index + 1];
            if den > 0.0 { (poles[index + 1] - poles[index]) * (3.0 / den) } else { Vec2::ZERO }
        };
        let second = |index: usize| -> Vec2 {
            let den = knots[index + ORDER] - knots[index + 2];
            if den > 0.0 { (first(index + 1) - first(index)) * (2.0 / den) } else { Vec2::ZERO }
        };
        let base = span - DEGREE;
        let mut point = Vec2::ZERO;
        for (offset, weight) in cubic.iter().enumerate() {
            point += poles[base + offset].to_vec() * *weight;
        }
        let mut velocity = Vec2::ZERO;
        for (offset, weight) in square.iter().take(DEGREE).enumerate() {
            velocity += first(base + offset) * *weight;
        }
        let acceleration = second(base) * straight[0] + second(base + 1) * straight[1];
        Derivatives { point: Point2::ORIGIN + point, velocity, acceleration }
    }

    /// The first derivative at knot `u`, by the span ending there or the span starting there.
    fn velocity_on(&self, u: f64, side: Side) -> Vec2 {
        let span = match side {
            Side::Before => self.knots.partition_point(|k| *k < u).saturating_sub(1),
            Side::After => self.knots.partition_point(|k| *k <= u).saturating_sub(1),
        };
        self.derivatives_in(span.clamp(DEGREE, self.poles.len() - 1), u).velocity
    }

    /// The points laid within `sag`, laid by `lay` the first time this spline (or a clone of it) is asked.
    pub(crate) fn laid_points(&self, sag: Length, lay: impl FnOnce() -> Vec<Point2>) -> Vec<Point2> {
        self.laid.points(sag, lay)
    }

    /// The length, measured by `measure` the first time this spline (or a clone of it) is asked.
    pub(crate) fn kept_length(&self, measure: impl FnOnce() -> f64) -> f64 {
        self.laid.length(measure)
    }

    /// The working form.
    fn net(&self) -> Net {
        Net { knots: self.knots.clone(), poles: self.poles.clone() }
    }
}

impl Net {
    /// The net of cubic spans that follow on, laid as Bezier pieces: each inner knot three times. `None` for no span.
    fn of_spans(spans: &[CubicSpan]) -> Option<Net> {
        let first = spans.first()?;
        let mut net = Net { knots: vec![first.run.from; ORDER], poles: vec![first.from] };
        for s in spans {
            let third = (s.run.to - s.run.from) / 3.0;
            net.poles.push(s.from + s.leave * third);
            net.poles.push(s.to - s.arrive * third);
            net.poles.push(s.to);
            net.knots.extend([s.run.to; DEGREE]);
        }
        net.knots.extend(spans.last().map(|s| s.run.to));
        Some(net)
    }

    /// Insert knot `u` once, the curve unchanged (Boehm).
    fn insert(&mut self, u: f64) -> Inserted {
        let count = self.poles.len();
        let span = self.knots.partition_point(|k| *k <= u).saturating_sub(1);
        let times = multiplicity(&self.knots, u);
        let Some(last) = span.checked_sub(times) else { return Inserted::Full };
        if times >= DEGREE || span < DEGREE || last >= count || span + 1 >= self.knots.len() {
            return Inserted::Full;
        }
        let mut poles = Vec::with_capacity(count + 1);
        poles.extend_from_slice(&self.poles[..=span - DEGREE]);
        for index in span + 1 - DEGREE..=last {
            let share = (u - self.knots[index]) / (self.knots[index + DEGREE] - self.knots[index]);
            poles.push(self.poles[index - 1].lerp(self.poles[index], share));
        }
        poles.extend_from_slice(&self.poles[last..]);
        self.poles = poles;
        self.knots.insert(span + 1, u);
        Inserted::Done
    }

    /// Take knot `u` away once where the curve stays within [`KNOT_REMOVAL`] (Piegl and Tiller, The NURBS Book,
    /// A5.8).
    fn remove(&mut self, u: f64) -> Removed {
        let times = multiplicity(&self.knots, u);
        let Some(at) = self.knots.iter().rposition(|k| same_knot(KnotPair { stored: *k, sought: u })) else {
            return Removed::Kept;
        };
        // a knot standing more than the degree times is an end of the curve, not a joint to smooth away
        if times > DEGREE || at <= DEGREE || at >= self.poles.len() {
            return Removed::Kept;
        }
        let (first, last) = (at - DEGREE, at - times);
        let off = first - 1;
        let mut temp = vec![Vec2::ZERO; last - off + 2];
        temp[0] = self.poles[off].to_vec();
        temp[last + 1 - off] = self.poles[last + 1].to_vec();
        let alpha = |index: usize| (u - self.knots[index]) / (self.knots[index + ORDER] - self.knots[index]);
        let (mut low_at, mut high_at) = (first, last);
        let (mut low_slot, mut high_slot) = (1, last - off);
        while high_at > low_at {
            let (low, high) = (alpha(low_at), alpha(high_at));
            temp[low_slot] = (self.poles[low_at].to_vec() - temp[low_slot - 1] * (1.0 - low)) * (1.0 / low);
            temp[high_slot] = (self.poles[high_at].to_vec() - temp[high_slot + 1] * high) * (1.0 / (1.0 - high));
            low_at += 1;
            low_slot += 1;
            high_at -= 1;
            high_slot -= 1;
        }
        let gap = if high_at < low_at {
            (temp[low_slot - 1] - temp[high_slot + 1]).length()
        } else {
            let low = alpha(low_at);
            (self.poles[low_at].to_vec() - (temp[low_slot + 1] * low + temp[low_slot - 1] * (1.0 - low))).length()
        };
        let finite = gap.is_finite() && temp.iter().all(|v| v.x.is_finite() && v.y.is_finite());
        if !finite || gap > KNOT_REMOVAL.mm {
            return Removed::Kept;
        }
        let (mut low_at, mut high_at) = (first, last);
        while high_at > low_at {
            self.poles[low_at] = Point2::ORIGIN + temp[low_at - off];
            self.poles[high_at] = Point2::ORIGIN + temp[high_at - off];
            low_at += 1;
            high_at -= 1;
        }
        // the pole at the middle of an even run stands twice; one goes
        self.poles.remove((2 * at - times - DEGREE) / 2);
        self.knots.remove(at);
        Removed::Done
    }

    /// Knot `u` taken away as many times as the curve allows.
    fn remove_all(&mut self, u: f64) {
        while multiplicity(&self.knots, u) > 0 && self.remove(u) == Removed::Done {}
    }

    /// The clamped net of the curve over `span` (`from < to`, inside the range the net covers): each end inserted
    /// until it stands three times and the curve passes through a pole there, the poles between taken. Of an
    /// unclamped periodic net, the piece over one period is the curve clamped.
    fn cut(mut self, span: Span) -> Option<Net> {
        for u in [span.from, span.to] {
            while self.insert(u) == Inserted::Done {}
        }
        // a knot standing three times from index f on has the curve pass through pole f - 1 there; a clamped end,
        // four times from index 0, through pole 0
        let first = |u: f64| self.knots.iter().position(|k| same_knot(KnotPair { stored: *k, sought: u }));
        let start = first(span.from)?.saturating_sub(1);
        let end = first(span.to)?.checked_sub(1)?;
        let poles = self.poles.get(start..=end)?.to_vec();
        let mut knots = vec![span.from; ORDER];
        knots.extend(self.knots.iter().copied().filter(|k| *k > span.from && *k < span.to));
        knots.extend([span.to; ORDER]);
        Some(Net { knots, poles })
    }
}

impl PlaneSystem {
    /// A system of `size` unknowns with no entries yet.
    fn of_size(size: usize) -> PlaneSystem {
        PlaneSystem { lower: SparseRows::new(Shape { rows: size, columns: size }), sides: vec![Vec2::ZERO; size] }
    }

    /// Add `value` to the matrix at `place`, kept in the lower triangle.
    fn add(&mut self, place: Place, value: f64) {
        let (row, column) = (place.row.max(place.column), place.row.min(place.column));
        self.lower.push(Entry { row, column, value });
    }

    /// The solution, one plane vector per unknown, by the sparse Cholesky factor of the program
    /// ([`linalg::solve_spd`]); `None` when the system is not positive definite or the answer not finite.
    fn solve(&self) -> Option<Vec<Vec2>> {
        let rows: Vec<Vec<f64>> = self.sides.iter().map(|v| vec![v.x, v.y]).collect();
        let sides = linalg::DenseMatrix::from_rows(&rows)?;
        let solved = linalg::solve_spd(&self.lower, &sides).ok()?;
        let firsts = solved.column_values(0)?;
        let seconds = solved.column_values(1)?;
        let out: Vec<Vec2> = firsts.iter().zip(seconds.iter()).map(|(x, y)| Vec2 { x: *x, y: *y }).collect();
        (out.len() == self.sides.len()).then_some(out)
    }
}

/// Two points blended at a share: `from * (1 - share) + to * share`, in that order of the sums, as de Boor's rule
/// blends the poles.
#[derive(Clone, Copy, Debug)]
struct Blend {
    from: Point2,
    to: Point2,
    share: f64,
}

/// The blend of [`Blend`].
fn blend(b: Blend) -> Point2 {
    let keep = 1.0 - b.share;
    Point2 { x: b.from.x * keep + b.to.x * b.share, y: b.from.y * keep + b.to.y * b.share }
}

/// The index of the knot span of a clamped knot vector holding `t`.
fn span_index(knots: &[f64], t: f64) -> usize {
    let count = knots.len() - ORDER;
    if t >= knots[count] {
        return count - 1;
    }
    knots.partition_point(|k| *k <= t).saturating_sub(1).clamp(DEGREE, count - 1)
}

/// How many times knot value `u` stands in the knots.
fn multiplicity(knots: &[f64], u: f64) -> usize {
    knots.iter().filter(|k| same_knot(KnotPair { stored: **k, sought: u })).count()
}

/// Whether two knot values are the same stored value. Knots are compared exactly: a knot inserted at `u` stores `u`
/// itself, and the algorithms count how often that very value stands; a tolerance here would merge distinct spans.
fn same_knot(knots: KnotPair) -> bool {
    knots.stored.total_cmp(&knots.sought).is_eq()
}

/// A stored knot value and the value it is compared with by [`same_knot`].
#[derive(Clone, Copy, Debug)]
struct KnotPair {
    /// The knot as it stands in the knots.
    stored: f64,
    /// The value looked for.
    sought: f64,
}

impl TryFrom<SplineRecord> for BSpline {
    type Error = SplineRefusal;
    fn try_from(record: SplineRecord) -> Result<BSpline, SplineRefusal> {
        let closure = match record.closure {
            StoredClosure::Open => Closure::Open,
            StoredClosure::Closed => Closure::Closed,
        };
        BSpline::new(record.knots, record.poles, closure)
    }
}

impl From<BSpline> for SplineRecord {
    fn from(b: BSpline) -> SplineRecord {
        let closure = match b.closure {
            Closure::Open => StoredClosure::Open,
            Closure::Closed => StoredClosure::Closed,
        };
        SplineRecord { knots: b.knots, poles: b.poles, closure }
    }
}
