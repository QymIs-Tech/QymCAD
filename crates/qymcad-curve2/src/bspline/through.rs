//! A spline through nodes: the tangents of the nodes solved for continuous curvature, the spline of nodes and
//! tangents, and the nodes and tangents read back off a spline.

use qymcad_math::{Point2, Vec2, tol};

use super::{BSpline, CubicSpan, Net, NodeTangents, ORDER, Place, PlaneSystem, Side, SplineRefusal, SplineThrough};
use crate::{Closure, Span};

impl BSpline {
    /// The spline through the nodes of `spec`, open or closed, as a sketch draws it: through every node with its
    /// curvature unbroken, the spans by the lengths of their chords, natural (no curvature) at the free ends of an
    /// open one; a node with a handle held by it. A closed spec of two nodes is drawn open. The knots run from 0 to 1.
    ///
    /// Tangents taken from the neighbours of each node alone (Catmull-Rom) leave the curve smooth to the tangent only:
    /// the curvature jumps at every node, and a fillet along a body swept from such a spline was refused at any
    /// radius. Hence the solved system.
    ///
    /// # Errors
    /// [`SplineRefusal::TooFewNodes`] for fewer than two nodes; [`SplineRefusal::NoFit`] when the tangents cannot be
    /// solved; [`SplineRefusal::NotFinite`] for a non-finite node or handle.
    pub fn through(spec: &SplineThrough) -> Result<BSpline, SplineRefusal> {
        let nodes = &spec.nodes;
        if nodes.len() < 2 {
            return Err(SplineRefusal::TooFewNodes { nodes: nodes.len() });
        }
        let handles_finite = spec.handles.iter().flatten().all(|h| finite(h.arrive) && finite(h.leave));
        if !nodes.iter().all(|p| p.is_finite()) || !handles_finite {
            return Err(SplineRefusal::NotFinite);
        }
        let closure = if nodes.len() < 3 { Closure::Open } else { spec.closure };
        let tangents = node_tangents(nodes, &spec.handles, closure).ok_or(SplineRefusal::NoFit)?;
        of_hermite(nodes, &tangents, closure)
    }

    /// The tangents [`BSpline::through`] lays the spline of `spec` by, one per node: a held node's own, the rest
    /// solved for continuous curvature. A sketch draws the handles of the free nodes by them.
    ///
    /// # Errors
    /// As [`BSpline::through`].
    pub fn tangents_through(spec: &SplineThrough) -> Result<Vec<NodeTangents>, SplineRefusal> {
        let nodes = &spec.nodes;
        if nodes.len() < 2 {
            return Err(SplineRefusal::TooFewNodes { nodes: nodes.len() });
        }
        let closure = if nodes.len() < 3 { Closure::Open } else { spec.closure };
        node_tangents(nodes, &spec.handles, closure).ok_or(SplineRefusal::NoFit)
    }

    /// The spline as a sketch holds it: a node at every knot, with the tangents of the spans on either side (the
    /// derivative times the width of the span), every node held. A closed spline's last node, its first again, is
    /// left out. [`BSpline::through`] of the result is this spline again, its knots scaled to run from 0 to 1.
    #[must_use]
    pub fn hermite(&self) -> SplineThrough {
        let range = self.range();
        let mut at = vec![range.from];
        at.extend(self.inner_knots());
        at.push(range.to);
        let last = at.len() - 1;
        let mut nodes = Vec::with_capacity(at.len());
        let mut tangents: Vec<NodeTangents> = Vec::with_capacity(at.len());
        for (index, u) in at.iter().enumerate() {
            nodes.push(self.at(*u));
            let arrive = (index > 0).then(|| self.velocity_on(*u, Side::Before) * (u - at[index - 1]));
            let leave = (index < last).then(|| self.velocity_on(*u, Side::After) * (at[index + 1] - u));
            let both = match (arrive, leave) {
                (Some(arrive), Some(leave)) => NodeTangents { arrive, leave },
                (Some(arrive), None) => NodeTangents { arrive, leave: arrive },
                (None, Some(leave)) => NodeTangents { arrive: leave, leave },
                (None, None) => NodeTangents { arrive: Vec2::ZERO, leave: Vec2::ZERO },
            };
            tangents.push(both);
        }
        let closure = self.closure();
        if closure == Closure::Closed && nodes.len() > 2 {
            nodes.pop();
            if let Some(end) = tangents.pop() {
                tangents[0].arrive = end.arrive;
            }
        }
        SplineThrough { nodes, handles: tangents.into_iter().map(Some).collect(), closure }
    }
}

/// True when both components are finite.
fn finite(v: Vec2) -> bool {
    v.x.is_finite() && v.y.is_finite()
}

/// How many times wider or narrower a span may stand than its share of the length before it is given that share: a
/// chain of smooth spans each faster at one end than at the other carries its pace on and on, and within a thousand
/// times the parameter still tells every span apart.
const PACE_MOST: f64 = 1e3;

/// The widths of parameter of the spans, the first of them 1.
///
/// Where two spans meet smoothly the width keeps the pace the same on either side of the node (the derivative
/// `arrive / h` at the end of one span is `leave / h'` at the start of the next), so the curve is as smooth in its
/// parameter as in its shape. At a corner there is no pace to keep: the span takes the width of its share of the
/// length laid before it, as does one that left that share by more than [`PACE_MOST`].
///
/// Reported behaviour: an outline of a drawing, 5888 cubic pieces with 1800 corners in one spline, had its pace
/// carried across every corner, the widths ran 3.8e9 to 1, and the pieces of no width were laid as nothing.
fn widths(nodes: &[Point2], tangents: &[NodeTangents], spans: usize) -> Vec<f64> {
    let count = nodes.len();
    let mut out: Vec<f64> = Vec::with_capacity(spans);
    let mut along = 0.0;
    let mut laid = 0.0;
    for (k, tangent) in tangents.iter().enumerate().take(spans) {
        let next = (k + 1) % count;
        let leave = tangent.leave * (1.0 / 3.0);
        let arrive = tangents[next].arrive * (1.0 / 3.0);
        let middle = (nodes[next] - arrive) - (nodes[k] + leave);
        let length = (leave.length() + middle.length() + arrive.length()).max(tol::SAME_POINT.mm);
        let width = out.last().map_or(1.0, |before: &f64| {
            let share = length * along / laid;
            let paced = same_way(tangent).then(|| before * tangent.leave.length() / tangent.arrive.length());
            paced.filter(|width| (share / PACE_MOST..=share * PACE_MOST).contains(width)).unwrap_or(share)
        });
        along += width;
        laid += length;
        out.push(width);
    }
    out
}

/// True when the curve runs on through a node without a corner: both its tangents have a direction, and one direction.
fn same_way(tangent: &NodeTangents) -> bool {
    let arrive = tangent.arrive.length();
    let leave = tangent.leave.length();
    arrive > tol::DIRECTION
        && leave > tol::DIRECTION
        && tangent.arrive.dot(tangent.leave) > 0.0
        && tangent.arrive.cross(tangent.leave).abs() <= arrive * leave * tol::TANGENT.sin()
}

/// The spline of nodes and their tangents: each span a cubic from its node to the next, as wide as [`widths`] says.
/// The knots are scaled to run from 0 to 1.
fn of_hermite(nodes: &[Point2], tangents: &[NodeTangents], closure: Closure) -> Result<BSpline, SplineRefusal> {
    let count = nodes.len();
    let spans = match closure {
        Closure::Closed => count,
        Closure::Open => count.saturating_sub(1),
    };
    let mut knots = Vec::with_capacity(spans + 1);
    knots.push(0.0);
    let mut along = 0.0;
    for width in widths(nodes, tangents, spans) {
        along += width;
        knots.push(along);
    }
    let pieces: Vec<CubicSpan> = (0..spans)
        .map(|k| {
            let width = knots[k + 1] - knots[k];
            let next = (k + 1) % count;
            CubicSpan {
                from: nodes[k],
                leave: tangents[k].leave * (1.0 / width),
                to: nodes[next],
                arrive: tangents[next].arrive * (1.0 / width),
                run: Span { from: knots[k], to: knots[k + 1] },
            }
        })
        .collect();
    // THE KNOTS RUN FROM 0 TO 1 BEFORE THE KNOTS OF THE NODES ARE TAKEN AWAY, first to last: as the sketch laid its
    // splines. Taken away last to first before the knots were scaled, the poles stood apart from the sketch's in the
    // last bits, and a closed spline on a rectangle, its four nearest points to its centre 9.72 mm off, answered another
    // of the four.
    let mut net = Net::of_spans(&pieces).ok_or(SplineRefusal::TooFewNodes { nodes: 0 })?;
    let (low, high) = (knots[0], knots[spans]);
    let width = high - low;
    net.knots.iter_mut().for_each(|k| *k = (*k - low) / width);
    let inner: Vec<f64> = net.knots[ORDER..net.poles.len()].to_vec();
    for u in inner.iter().copied().fold(Vec::new(), |mut once: Vec<f64>, u| {
        if once.last() != Some(&u) {
            once.push(u);
        }
        once
    }) {
        net.remove_all(u);
    }
    BSpline::new(net.knots, net.poles, Closure::Open)?.closed(closure)
}

/// A neighbour of a node in the equation of its tangent: the node, its weight in the equation, and its derivative
/// by length where its handle holds it.
struct Neighbour {
    node: usize,
    weight: f64,
    held: Option<Vec2>,
}

/// The tangents of every node: those of its handle where a node has one, the rest solved so the curve runs through
/// the nodes with its curvature unbroken (a C2 cubic spline in the chord lengths), natural at the free ends of an
/// open one. `None` when the system has no single answer.
fn node_tangents(points: &[Point2], handles: &[Option<NodeTangents>], closure: Closure) -> Option<Vec<NodeTangents>> {
    let count = points.len();
    let closed = closure == Closure::Closed;
    let given: Vec<Option<NodeTangents>> = (0..count).map(|node| handles.get(node).copied().flatten()).collect();
    // the length of span k, from node k to the next: its chord, never below the distance that makes two points one
    let chord = |span: usize| points[span % count].distance(points[(span + 1) % count]).max(tol::SAME_POINT.mm);
    let free: Vec<usize> = (0..count).filter(|node| given[*node].is_none()).collect();
    let mut place: Vec<Option<usize>> = vec![None; count];
    for (unknown, node) in free.iter().enumerate() {
        place[*node] = Some(unknown);
    }
    // THE EQUATION OF NODE k in m, the derivative by length along the chords, divided by the lengths of its two spans
    // so the matrix is symmetric:
    //   m[k-1] / h[k-1] + 2 (1 / h[k-1] + 1 / h[k]) m[k] + m[k+1] / h[k]
    //     = 3 ((p[k] - p[k-1]) / h[k-1]^2 + (p[k+1] - p[k]) / h[k]^2),
    // the curvature the same on either side; at a free end of an open spline the half on its one span. A neighbour
    // held by its handle goes to the right side.
    let mut system = PlaneSystem::of_size(free.len());
    for (unknown, node) in free.iter().copied().enumerate() {
        let before = (closed || node > 0).then(|| (node + count - 1) % count);
        let after = (closed || node + 1 < count).then(|| (node + 1) % count);
        let mut diagonal = 0.0;
        let mut side = Vec2::ZERO;
        let mut neighbours = Vec::with_capacity(2);
        if let Some(other) = before {
            let length = chord(other);
            diagonal += 2.0 / length;
            side += (points[node] - points[other]) * (3.0 / (length * length));
            let held = given[other].map(|handle| handle.leave * (1.0 / length));
            neighbours.push(Neighbour { node: other, weight: 1.0 / length, held });
        }
        if let Some(other) = after {
            let length = chord(node);
            diagonal += 2.0 / length;
            side += (points[other] - points[node]) * (3.0 / (length * length));
            let held = given[other].map(|handle| handle.arrive * (1.0 / length));
            neighbours.push(Neighbour { node: other, weight: 1.0 / length, held });
        }
        system.add(Place { row: unknown, column: unknown }, diagonal);
        for neighbour in neighbours {
            match (neighbour.held, place[neighbour.node]) {
                (Some(slope), _) => side -= slope * neighbour.weight,
                (None, Some(column)) if column < unknown => {
                    system.add(Place { row: unknown, column }, neighbour.weight);
                }
                (None, Some(_) | None) => {}
            }
        }
        system.sides[unknown] = side;
    }
    let solved = if free.is_empty() { Vec::new() } else { system.solve()? };
    let tangents = (0..count)
        .map(|node| {
            given[node].unwrap_or_else(|| {
                let slope = place[node].and_then(|slot| solved.get(slot)).copied().unwrap_or(Vec2::ZERO);
                // each span a unit of its own parameter: the derivative by length times the chord of the span
                let into = if closed || node > 0 { chord((node + count - 1) % count) } else { chord(node) };
                let out = if closed || node + 1 < count { chord(node) } else { into };
                NodeTangents { arrive: slope * into, leave: slope * out }
            })
        })
        .collect();
    Some(tangents)
}
