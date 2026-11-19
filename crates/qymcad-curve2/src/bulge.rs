//! A chain of lines and arcs said as a bulge polyline, and back: the form a sketch stitches its lines and arcs into
//! before an offset, and the form the copy it lays is read from.
//!
//! A vertex holds where a span starts and the span's bulge, `tan(sweep / 4)`: zero for a line, positive for an arc
//! running counter-clockwise. A closed polyline's last span runs from its last vertex back to its first; an open one
//! ends at its last vertex, whose bulge says nothing.

use qymcad_math::{Angle, Point2, tol};

use crate::boolean2::{BulgeSpan, spans_of};
use crate::{Arc2, Closure, Contour, ContourRefusal, Curve, Sweep, TaggedEdge};

/// A vertex of a bulge polyline: where its span starts, and the span's bulge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bulge {
    /// Where the span starts.
    pub at: Point2,
    /// `tan(sweep / 4)` of the span, signed: positive counter-clockwise, zero for a line.
    pub bulge: f64,
}

impl Contour<usize> {
    /// The contour of a bulge polyline, every span an edge tagged by the place of the vertex it starts at: a span of
    /// bulge zero a line, any other an arc, a span past a half turn (bulge above one) one arc. A span shorter than
    /// `tol::SAME_POINT` is left out: a polyline that repeats its first point at its end closes without it.
    ///
    /// # Errors
    ///
    /// The refusals of [`Contour::new`]; [`ContourRefusal::NoEdges`] for fewer than two vertices.
    pub fn of_bulges(vertices: &[Bulge], closure: Closure) -> Result<Contour<usize>, ContourRefusal> {
        let count = vertices.len();
        let spans = match closure {
            Closure::Closed => count,
            Closure::Open => count.saturating_sub(1),
        };
        let edges = (0..spans)
            .filter_map(|k| {
                let from = vertices.get(k)?;
                let to = vertices.get((k + 1) % count)?;
                let curve = BulgeSpan { from: from.at, to: to.at, bulge: from.bulge }.curve()?;
                Some(TaggedEdge { curve, tag: k })
            })
            .collect();
        Contour::new(edges).map(|c| c.kept(closure))
    }
}

impl<T: Copy> Contour<T> {
    /// The contour as a bulge polyline: a vertex for every line and every arc (an arc past a half turn one vertex), a
    /// whole circle two halves, an ellipse or a spline straight spans within `tol::PROFILE_WELD`. An open contour ends
    /// with a vertex at its end, of bulge zero.
    #[must_use]
    pub fn bulges(&self) -> Vec<Bulge> {
        let mut out: Vec<Bulge> = Vec::new();
        for edge in self.edges() {
            match &edge.curve {
                Curve::Line(s) => out.push(Bulge { at: s.from, bulge: 0.0 }),
                Curve::Round(Arc2 { sweep: Sweep::Part(sweep), .. }) => {
                    out.push(Bulge { at: edge.curve.at(0.0), bulge: (0.25 * sweep.to_radians()).tan() });
                }
                Curve::Round(Arc2 { sweep: Sweep::Whole, .. }) | Curve::Oval(_) | Curve::Spline(_) => {
                    out.extend(spans_of(&edge.curve).into_iter().map(|s| Bulge { at: s.from, bulge: s.bulge }));
                }
            }
        }
        if self.closure() == Closure::Open
            && let Some(end) = self.edges().last().and_then(|e| e.curve.ends())
        {
            out.push(Bulge { at: end.end, bulge: 0.0 });
        }
        out
    }
}

/// The curves of a run of spans on one input arc, neighbouring arcs of one circle made one arc: an arc past a half
/// turn is laid as two halves (`spans_of`), and its offset or its piece of a boolean comes back as two. A sketch keeps
/// one arc, as it drew it. Arcs are joined while they run the same way and the sum stays short of a whole turn.
pub(crate) fn arcs_joined(curves: Vec<Curve>) -> Vec<Curve> {
    let mut out: Vec<Curve> = Vec::with_capacity(curves.len());
    for curve in curves {
        if let (Some(Curve::Round(first)), Curve::Round(next)) = (out.last_mut(), &curve)
            && let Some(joined) = one_arc(Following { first, next })
        {
            *first = joined;
            continue;
        }
        out.push(curve);
    }
    out
}

/// Two arcs, the second following the first.
#[derive(Clone, Copy)]
struct Following<'a> {
    first: &'a Arc2,
    next: &'a Arc2,
}

/// The arc `first` then `next` make, where they lie on one circle, run the same way, the one starting where the
/// other ends, and stay short of a whole turn together.
fn one_arc(arcs: Following<'_>) -> Option<Arc2> {
    let Following { first, next } = arcs;
    let (Sweep::Part(one), Sweep::Part(other)) = (first.sweep, next.sweep) else { return None };
    let (one, other) = (one.to_radians(), other.to_radians());
    let same_circle =
        first.centre.distance(next.centre) <= tol::WELD.mm && (first.radius - next.radius).abs() <= tol::WELD.mm;
    let end = Curve::Round(*first).at(1.0);
    let start = Curve::Round(*next).at(0.0);
    let sum = one + other;
    let joins = same_circle
        && one * other > 0.0
        && end.distance(start) <= tol::WELD.mm
        && sum.abs() < core::f64::consts::TAU - tol::PARALLEL.to_radians();
    joins.then_some(Arc2 { sweep: Sweep::Part(Angle::radians(sum)), ..*first })
}
