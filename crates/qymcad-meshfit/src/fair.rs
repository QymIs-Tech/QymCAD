//! THE EDGES NO LINE, CIRCLE OR ELLIPSE FITS DRAWN SMOOTH ([`drawn`]). The border of two regions runs along the sides of
//! triangles, in teeth as long as the triangles are; between two surfaces that cross it belongs on the line they cross
//! in, and between two that meet smoothly anywhere on the band where both lie within the tolerance. So the border is
//! laid at even steps, smoothed, and brought back onto both surfaces, as smooth as leaves it on both; one no smoothing
//! leaves there keeps the sides of the mesh.

use qymcad_math::linalg::{DenseMatrix, Entry, Shape, SparseRows, solve_spd};
use qymcad_math::measure::Segment3;
use qymcad_math::{Point3, Vec3};
use qymcad_value::real;

use crate::boundary::{Beyond, Boundaries, Edge};
use crate::curve::{Traced, curve_miss, off_both};
use crate::grower::Grower;
use crate::partition::Partition;
use crate::surface::{Near, Surface};
use crate::{EdgeEnds, FaceLoop, Stopped};

/// The points a border is laid at: two per point of it, 12 to 160.
const LAID_LEAST: usize = 12;
const LAID_MOST: usize = 160;

/// The steps bringing a point onto two surfaces: each doubles the digits, and a point starts within a tooth of them.
const ONTO_STEPS: usize = 5;

/// Two surfaces whose normals part by a sine under this cross at a graze: a point is brought to the middle between them,
/// not along them to where they cross.
const GRAZING: f64 = 0.17;

/// How many distance tolerances a point of a drawn border may stand off each of its surfaces, past the sag of the mesh.
const OFF_WITHIN: f64 = 2.0;

/// The weight an end of a border is held by: its corner is where other borders end too.
const PINNED: f64 = 1e8;

/// The shortest wave a smoothing leaves, in points: under it nothing is smoothed.
const SHORTEST_WAVE: f64 = 6.0;

/// The share of the mean width of a face its border may be moved by: past it the borders of a thin face, each drawn by
/// itself, cross one another. On a lobed ball with its corners moved by 0.02 mm, 404 faces, that left 341 sides of the
/// drawn body open.
const NARROW: f64 = 0.25;

/// A border turning back on itself by more than this cosine between two steps is no smooth curve.
const TURNS_BACK: f64 = 0.5;

/// Every edge of `bounds` still without a curve, between two regions on surfaces, drawn smooth where it can be: its
/// points replaced and its curve said to run through them.
pub(crate) fn drawn(
    g: &Grower<'_>,
    bounds: &mut Boundaries,
    traced: &mut [Traced],
    part: &Partition,
) -> Result<(), Stopped> {
    g.heard()?;
    let places: Vec<usize> = (0..bounds.edges.len()).filter(|&e| traced[e] == Traced::Unfitted).collect();
    let widths = widths(g, bounds, part);
    let made = g.each(&places, |&e| {
        let edge = &bounds.edges[e];
        let Beyond::Region(right) = edge.right else { return None };
        let pair = Pair::of([part.surface(edge.left)?, part.surface(right)?])?;
        if part.plain(edge.left) || part.plain(right) {
            return None;
        }
        let room =
            Room { off: OFF_WITHIN * g.tol.distance + g.sag, aside: NARROW * widths[edge.left].min(widths[right]) };
        smooth(&Border { points: &edge.points, ends: edge.ends, pair }, room)
    })?;
    for (e, laid) in places.into_iter().zip(made) {
        if let Some(Laid { points, area }) = laid {
            let edge = &mut bounds.edges[e];
            edge.moved = area;
            edge.points = points;
            traced[e] = Traced::Drawn;
        }
    }
    for (edge, curve) in bounds.edges.iter_mut().zip(traced.iter()).filter(|(_, t)| !matches!(t, Traced::Drawn)) {
        let off = edge.points.iter().map(|p| curve_miss(curve, *p).length()).fold(0.0, f64::max);
        edge.moved = off * length(edge);
    }
    Ok(())
}

/// A border drawn smooth, and the area between it and the sides of the mesh.
struct Laid {
    points: Vec<Point3>,
    area: f64,
}

/// The length of an edge along its points.
fn length(edge: &Edge) -> f64 {
    edge.points.windows(2).map(|side| side[0].distance(side[1])).sum()
}

/// The mean width of every region: twice its area by the length of its borders.
fn widths(g: &Grower<'_>, bounds: &Boundaries, part: &Partition) -> Vec<f64> {
    let border = |walk: &FaceLoop| walk.uses.iter().map(|used| length(&bounds.edges[used.edge])).sum::<f64>();
    let mut out = Vec::with_capacity(bounds.loops.len());
    for (r, walks) in bounds.loops.iter().enumerate() {
        let area: f64 = part.tris(r).iter().map(|&t| g.area(t)).sum();
        out.push(2.0 * area / walks.iter().map(border).sum::<f64>().max(f64::MIN_POSITIVE));
    }
    out
}

/// How far two lines that run beside each other part.
struct Gap {
    farthest: f64,
    /// The area between them, at the most: each step of the one laid now by how far it stands from the one before.
    area: f64,
}

/// A border as it was and as it is laid now.
#[derive(Clone, Copy)]
struct Moved<'a> {
    was: &'a [Point3],
    now: &'a [Point3],
}

/// How far a border moved parts from where it was.
fn apart(border: Moved<'_>) -> Gap {
    let sides: Vec<Segment3> =
        border.was.windows(2).filter_map(|side| Segment3::new(side[0], side[1] - side[0])).collect();
    let off = |p: Point3| sides.iter().map(|side| side.nearest(p).distance(p)).fold(f64::INFINITY, f64::min);
    let mut gap = Gap { farthest: 0.0, area: 0.0 };
    for side in border.now.windows(2) {
        let by = off(side[1]);
        gap.farthest = gap.farthest.max(by);
        gap.area += by * side[0].distance(side[1]);
    }
    gap
}

/// The surfaces a border is held to: the two it parts, or the one of them that is no free form - a free form has no
/// place of its own, the kernel fills it from its border.
#[derive(Clone, Copy)]
struct Pair<'a> {
    first: &'a Surface,
    second: Option<&'a Surface>,
}

impl Pair<'_> {
    /// The surfaces of the two `beside` a border it is held to; `None` for two free forms, and for two sides of one
    /// surface, which cross nowhere.
    fn of(beside: [&Surface; 2]) -> Option<Pair<'_>> {
        let [one, other] = beside;
        let free = |s: &Surface| matches!(s, Surface::Free { .. });
        match (free(one), free(other)) {
            (true, true) => None,
            (true, false) => Some(Pair { first: other, second: None }),
            (false, true) => Some(Pair { first: one, second: None }),
            (false, false) => (one != other).then_some(Pair { first: one, second: Some(other) }),
        }
    }
}

/// A border as the mesh has it.
struct Border<'a> {
    points: &'a [Point3],
    ends: EdgeEnds,
    pair: Pair<'a>,
}

/// How far a border may be moved.
#[derive(Clone, Copy)]
struct Room {
    /// Off the surfaces it is held to.
    off: f64,
    /// From the sides of the mesh, along the surfaces.
    aside: f64,
}

/// `border` as smooth as it can be within its `room`: smoothed over the whole of it first, then over half as long a
/// wave at a time.
fn smooth(border: &Border<'_>, room: Room) -> Option<Laid> {
    let laid = evenly(border)?;
    let mut wave = real(laid.len());
    while wave >= SHORTEST_WAVE {
        let onto = smoothed(&laid, wave, border.ends)
            .and_then(|points| onto_both(&points, border, room.off))
            .filter(|points| runs_on(points, border.ends));
        if let Some(points) = onto {
            let gap = apart(Moved { was: border.points, now: &points });
            if gap.farthest <= room.aside {
                return Some(Laid { points, area: gap.area });
            }
        }
        wave /= 2.0;
    }
    None
}

/// The sides of `border` at even steps along them, its ends kept; the last point of a closed one stands a step before
/// the first. `None` for a border of no length.
fn evenly(border: &Border<'_>) -> Option<Vec<Point3>> {
    let closed = border.ends == EdgeEnds::Closed;
    let mut line = border.points.to_vec();
    if closed {
        line.push(*line.first()?);
    }
    let mut run = vec![0.0];
    for side in line.windows(2) {
        run.push(run.last()? + side[0].distance(side[1]));
    }
    let length = *run.last()?;
    if !length.is_finite() || length <= 0.0 {
        return None;
    }
    let count = (2 * line.len()).clamp(LAID_LEAST, LAID_MOST);
    let steps = if closed { count } else { count - 1 };
    let mut out = Vec::with_capacity(count);
    let mut side = 0;
    for k in 0..count {
        let at = length * real(k) / real(steps);
        while side + 2 < run.len() && run[side + 1] < at {
            side += 1;
        }
        let long = (run[side + 1] - run[side]).max(f64::MIN_POSITIVE);
        out.push(line[side] + (line[side + 1] - line[side]) * ((at - run[side]) / long).clamp(0.0, 1.0));
    }
    Some(out)
}

/// `laid` smoothed: nearest to itself with its second differences weighed so that a wave of `wave` points is halved. The
/// ends of an open line stay.
fn smoothed(laid: &[Point3], wave: f64, ends: EdgeEnds) -> Option<Vec<Point3>> {
    let closed = ends == EdgeEnds::Closed;
    let count = laid.len();
    let weight = (wave / core::f64::consts::TAU).powi(4);
    let hold = |k: usize| if !closed && (k == 0 || k + 1 == count) { PINNED * (1.0 + weight) } else { 1.0 };
    let mut system = SparseRows::new(Shape { rows: count, columns: count });
    for k in 0..count {
        system.push(Entry { row: k, column: k, value: hold(k) });
    }
    let bends = if closed { count } else { count - 2 };
    (0..bends).for_each(|k| bend(&mut system, [k, (k + 1) % count, (k + 2) % count], weight));
    let sides: Vec<Vec<f64>> =
        laid.iter().enumerate().map(|(k, p)| vec![p.x * hold(k), p.y * hold(k), p.z * hold(k)]).collect();
    let solved = solve_spd(&system, &DenseMatrix::from_rows(&sides)?).ok()?;
    let along = |axis: usize| solved.column_values(axis);
    let mut out: Vec<Point3> =
        along(0)?.into_iter().zip(along(1)?).zip(along(2)?).map(|((x, y), z)| Point3 { x, y, z }).collect();
    if !closed {
        out[0] = laid[0];
        out[count - 1] = laid[count - 1];
    }
    Some(out)
}

/// The square of the second difference of the points `run`, weighed by `weight`, put into `system`: its lower half.
fn bend(system: &mut SparseRows, run: [usize; 3], weight: f64) {
    for (row, by) in run.iter().zip([1.0, -2.0, 1.0]) {
        for (column, and) in run.iter().zip([1.0, -2.0, 1.0]).filter(|(column, _)| *column <= row) {
            system.push(Entry { row: *row, column: *column, value: weight * by * and });
        }
    }
}

/// `points` brought onto the surfaces `border` is held to, the ends of an open one left; `None` where one stays farther
/// than `off` from one of them.
fn onto_both(points: &[Point3], border: &Border<'_>, off: f64) -> Option<Vec<Point3>> {
    let pair = border.pair;
    let closed = border.ends == EdgeEnds::Closed;
    let last = points.len() - 1;
    let moved = points.iter().enumerate().map(|(k, p)| {
        if !closed && (k == 0 || k == last) {
            return Some(*p);
        }
        let mut at = *p;
        for _ in 0..ONTO_STEPS {
            let one = pair.first.near(at)?;
            at = at
                - match pair.second {
                    Some(second) => step_back([one, second.near(at)?]),
                    None => one.normal.get() * one.off,
                };
        }
        let near = |s: &Surface| s.near(at).is_some_and(|near| near.off.abs() <= off);
        (near(pair.first) && pair.second.is_none_or(near)).then_some(at)
    });
    moved.collect()
}

/// The shortest step off which both misses come to nothing; across the middle of the two where they meet at a graze.
fn step_back(both: [Near; 2]) -> Vec3 {
    let [one, other] = both;
    let first = one.normal.get();
    if first.cross(other.normal.get()).length() >= GRAZING {
        return off_both(both);
    }
    let turned = if first.dot(other.normal.get()) < 0.0 { -1.0 } else { 1.0 };
    let middle = (first + other.normal.get() * turned).unit();
    middle.map_or(Vec3::ZERO, |way| way.get() * f64::midpoint(one.off, other.off * turned))
}

/// Whether the points run on, none turned back on the step before it.
fn runs_on(points: &[Point3], ends: EdgeEnds) -> bool {
    let closed = ends == EdgeEnds::Closed;
    let count = points.len();
    let steps = if closed { count } else { count - 1 };
    let way = |k: usize| (points[(k + 1) % count] - points[k % count]).unit();
    let turns = if closed { count } else { steps - 1 };
    (0..turns).all(|k| match (way(k), way(k + 1)) {
        (Some(before), Some(after)) => before.get().dot(after.get()) >= TURNS_BACK,
        (Some(_) | None, _) => false,
    })
}
