//! The one triangulation of the program: a polygon with holes cut into triangles by ear clipping, each hole first
//! joined to the polygon by a bridge. Section caps, profile caps and the polygons of mesh files all come here.
//!
//! Reported behaviour: the bridge to a hole went to the nearest vertex of the polygon without asking whether the
//! two could see each other, so on a notched outline it ran across the notch; and when no ear was found the last
//! corner was clipped anyway, which laid triangles over one another (one cap covered 103.5 per cent of its outline).
//! Here a bridge is taken only when it stays inside the material and crosses no side, a polygon with no ear is
//! refused, and the triangles' area is checked against the polygon's before they are handed back.

use qymcad_math::{Angle, Box2, Frame3, Plane, Point2, Point3, Unit3, Vec3, tol};
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

/// A cross product of two sides below this share of the square of the polygon's size counts as zero. The cross
/// product has the dimension of an area, so the cut is an area: an absolute 1e-12 counted almost every corner of a
/// thread's shallow flanks as inside the ear on a part of hundreds of millimetres, no ear was found, and the section
/// of a threaded part was filled only across its smooth portion (5 of 424 triangles fell in the thread).
const AREA_NOISE: f64 = 1e-10;

/// The share of the polygon's area by which the triangles' total area may differ from it. A correct clipping agrees
/// to rounding (about 1e-15 relative); a polygon crossing itself or a hole outside its outline is off by a whole
/// piece of area. 1e-9 lies between the two by six decades either way.
const AREA_AGREEMENT: f64 = 1e-9;

/// Which ring of the input a point belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ring {
    /// The outline.
    Outer,
    /// A hole, by its place in the list of holes.
    Hole {
        /// The place in the list of holes, from 0.
        index: usize,
    },
}

/// Where a corner of a triangle came from: a ring and the place of the point in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RingCorner {
    /// The ring.
    pub ring: Ring,
    /// The place of the point in the ring as given (before repeated points were dropped).
    pub index: usize,
}

/// A corner of a triangle of [`triangulate`]: the point and where it came from, so a reader of a mesh file can map
/// the triangle back to its own vertex places.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner2 {
    /// The point.
    pub point: Point2,
    /// Where it came from.
    pub from: RingCorner,
}

/// A triangle in the plane, counter-clockwise (see [`crate::Triangle`] for the array of corners).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Triangle2 {
    /// The corners, counter-clockwise.
    pub corners: [Corner2; 3],
}

impl Triangle2 {
    /// The area, positive for a counter-clockwise triangle.
    #[must_use]
    pub fn signed_area(self) -> f64 {
        let [first, second, third] = self.corners;
        turn(Triad { first: first.point, second: second.point, third: third.point }) * 0.5
    }
}

/// Why a polygon was not cut into triangles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriangulateRefusal {
    /// A ring of fewer than three distinct points.
    TooFewPoints {
        /// The ring.
        ring: Ring,
        /// The distinct points it has.
        points: usize,
    },
    /// A ring holding a point that is NaN or infinite.
    NotFinite {
        /// The ring.
        ring: Ring,
    },
    /// A ring that encloses no area: its points lie on one line.
    NoArea {
        /// The ring.
        ring: Ring,
    },
    /// A hole that does not lie inside the outline.
    HoleOutside {
        /// The place of the hole.
        hole: usize,
    },
    /// A hole no corner of the polygon can be joined to without crossing a side: it crosses the outline or another
    /// hole.
    HoleNotBridged {
        /// The place of the hole.
        hole: usize,
    },
    /// The rings cross themselves or each other: no ear is left to clip, or the triangles do not cover the polygon's
    /// area once.
    Crossing,
}

impl Ring {
    fn phrase(self) -> Phrase {
        match self {
            Ring::Outer => Phrase::new(key!("mesh-ring-outer")),
            Ring::Hole { index } => Phrase::new(key!("mesh-ring-hole")).with("number", Arg::place(index)),
        }
    }
}

impl Said for TriangulateRefusal {
    fn phrase(&self) -> Phrase {
        let ring = |key, ring: Ring| Phrase::new(key).with("ring", Arg::Phrase(Box::new(ring.phrase())));
        match *self {
            TriangulateRefusal::TooFewPoints { ring: at, points } => {
                ring(key!("mesh-triangulate-too-few-points"), at).with("points", Arg::count(points))
            }
            TriangulateRefusal::NotFinite { ring: at } => ring(key!("mesh-triangulate-not-finite"), at),
            TriangulateRefusal::NoArea { ring: at } => ring(key!("mesh-triangulate-no-area"), at),
            TriangulateRefusal::HoleOutside { hole } => {
                Phrase::new(key!("mesh-triangulate-hole-outside")).with("number", Arg::place(hole))
            }
            TriangulateRefusal::HoleNotBridged { hole } => {
                Phrase::new(key!("mesh-triangulate-hole-not-bridged")).with("number", Arg::place(hole))
            }
            TriangulateRefusal::Crossing => Phrase::new(key!("mesh-triangulate-crossing")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            TriangulateRefusal::TooFewPoints { .. }
            | TriangulateRefusal::NotFinite { .. }
            | TriangulateRefusal::NoArea { .. }
            | TriangulateRefusal::HoleOutside { .. }
            | TriangulateRefusal::HoleNotBridged { .. }
            | TriangulateRefusal::Crossing => Tone::Refusal,
        }
    }
}

/// The triangles of the polygon `outer` with the holes `holes`, counter-clockwise, covering the polygon once.
///
/// The rings may run either way and may repeat their first point at the end; points repeated in a row are dropped.
/// A convex polygon without holes is fanned at once, so a cap of hundreds of corners costs nothing; otherwise each
/// hole, rightmost first, is joined by a bridge from its rightmost point to the nearest corner it can see, and the
/// one polygon left is clipped ear by ear.
///
/// # Errors
///
/// A [`TriangulateRefusal`]: a ring that is too short, not finite or flat; a hole outside the outline or not
/// bridgeable; rings crossing themselves or each other.
pub fn triangulate(outer: &[Point2], holes: &[Vec<Point2>]) -> Result<Vec<Triangle2>, TriangulateRefusal> {
    let size = Box2::of_points(outer.iter().chain(holes.iter().flatten()).copied()).size().length();
    let noise = AREA_NOISE * size * size;
    let outline = prepared(outer, Ring::Outer, noise)?;
    let outline_points: Vec<Point2> = outline.iter().map(|c| c.point).collect();
    let mut expected = ring_area(&outline);
    let mut waiting = Vec::with_capacity(holes.len());
    for (index, hole) in holes.iter().enumerate() {
        let mut corners = prepared(hole, Ring::Hole { index }, noise)?;
        if !qymcad_math::ring_holds(&outline_points, corners[0].point) {
            return Err(TriangulateRefusal::HoleOutside { hole: index });
        }
        expected -= ring_area(&corners).abs();
        corners.reverse();
        waiting.push(Waiting { index, corners });
    }
    if waiting.is_empty() && is_convex(&outline, noise) {
        return Ok(fan(&outline));
    }
    // a ring between two convex loops - the section of a tube - is laid in one walk round it; anything the walk does
    // not cover exactly goes the general way
    if let [hole] = waiting.as_slice()
        && let Some(triangles) = annulus(Loops2 { outer: &outline, hole: &hole.corners }, noise)
        && (triangles.iter().map(|t| t.signed_area()).sum::<f64>() - expected).abs()
            <= AREA_AGREEMENT * expected.abs() + noise
    {
        return Ok(triangles);
    }
    // Bridged rightmost first, so a later hole's bridge runs to the left of every bridge already made.
    waiting.sort_by(|a, b| rightmost_x(&a.corners).total_cmp(&rightmost_x(&b.corners)));
    let mut polygon = outline;
    while let Some(hole) = waiting.pop() {
        bridge(&mut polygon, &hole, &waiting, noise)?;
    }
    let triangles = clip(polygon, noise)?;
    let covered: f64 = triangles.iter().map(|t| t.signed_area()).sum();
    if (covered - expected).abs() > AREA_AGREEMENT * expected.abs() + noise {
        return Err(TriangulateRefusal::Crossing);
    }
    Ok(triangles)
}

/// The points of a polygon in space laid onto its own plane, counter-clockwise about the normal the polygon's
/// winding gives (Newell's normal), in the frame [`Frame3::from_normal`] makes of that plane: what a
/// reader of a mesh file does with a polygon of more than three corners before [`triangulate`]. `None` for a
/// polygon with no area or a point that is not finite.
#[must_use]
pub fn flatten(points: &[Point3]) -> Option<Vec<Point2>> {
    let first = *points.first()?;
    let mut newell = Vec3::ZERO;
    for (k, here) in points.iter().enumerate() {
        let next = points[(k + 1) % points.len()];
        newell += Vec3 {
            x: (here.y - next.y) * (here.z + next.z),
            y: (here.z - next.z) * (here.x + next.x),
            z: (here.x - next.x) * (here.y + next.y),
        };
    }
    let normal: Unit3 = newell.unit()?;
    let frame = Frame3::from_normal(Plane { origin: first, normal }, Angle::ZERO);
    let flat: Vec<Point2> = points.iter().map(|p| frame.project(*p)).collect();
    flat.iter().all(|p| p.is_finite()).then_some(flat)
}

/// Three points in the order a turn is read through them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Triad {
    pub(crate) first: Point2,
    pub(crate) second: Point2,
    pub(crate) third: Point2,
}

/// Twice the signed area of the triangle `first`, `second`, `third`: positive when it turns counter-clockwise.
pub(crate) fn turn(points: Triad) -> f64 {
    (points.second - points.first).cross(points.third - points.first)
}

/// A hole waiting for its bridge, clockwise.
struct Waiting {
    index: usize,
    corners: Vec<Corner2>,
}

/// The ring checked, its repeated points dropped, turned counter-clockwise. The caller turns a hole clockwise after
/// measuring it, so the material lies on the left of every ring.
fn prepared(points: &[Point2], ring: Ring, noise: f64) -> Result<Vec<Corner2>, TriangulateRefusal> {
    if points.iter().any(|p| !p.is_finite()) {
        return Err(TriangulateRefusal::NotFinite { ring });
    }
    let mut corners: Vec<Corner2> = Vec::with_capacity(points.len());
    for (index, &point) in points.iter().enumerate() {
        if corners.last().is_none_or(|last| last.point.distance(point) > tol::SAME_POINT.mm) {
            corners.push(Corner2 { point, from: RingCorner { ring, index } });
        }
    }
    while corners.len() > 1
        && corners.first().zip(corners.last()).is_some_and(|(a, b)| a.point.distance(b.point) <= tol::SAME_POINT.mm)
    {
        corners.pop();
    }
    if corners.len() < 3 {
        return Err(TriangulateRefusal::TooFewPoints { ring, points: corners.len() });
    }
    let area = ring_area(&corners);
    if area.abs() * 2.0 <= noise {
        return Err(TriangulateRefusal::NoArea { ring });
    }
    if area < 0.0 {
        corners.reverse();
    }
    Ok(corners)
}

fn ring_area(corners: &[Corner2]) -> f64 {
    let points: Vec<Point2> = corners.iter().map(|c| c.point).collect();
    qymcad_math::ring_area(&points)
}

fn rightmost_x(corners: &[Corner2]) -> f64 {
    corners.iter().map(|c| c.point.x).fold(f64::NEG_INFINITY, f64::max)
}

fn is_convex(ring: &[Corner2], noise: f64) -> bool {
    (0..ring.len()).all(|k| {
        let corner = Neighbours::at(ring, k);
        turn(Triad { first: corner.prev, second: corner.tip, third: corner.next }) > noise
    })
}

/// The outline (counter-clockwise) and the one hole (clockwise, as it waits to be bridged) of a ring.
#[derive(Clone, Copy)]
struct Loops2<'a> {
    outer: &'a [Corner2],
    hole: &'a [Corner2],
}

/// THE RING BETWEEN TWO CONVEX LOOPS, the hole inside the outline, IN ONE WALK ROUND IT: both loops counter-clockwise,
/// each started at its corner of the least angle about the middle of the hole, the triangles laid by stepping
/// whichever loop's next corner comes first by that angle. Each corner is met once, so a ring of 1225 + 1225 corners
/// takes 2450 steps, where clipping ears took 0.7 s. `None` when a loop is not convex or a triangle would not turn
/// counter-clockwise by more than `noise`: the general way then.
fn annulus(loops: Loops2<'_>, noise: f64) -> Option<Vec<Triangle2>> {
    // the outline comes counter-clockwise as prepared, the hole clockwise as it waits to be bridged: turned back
    let outer = loops.outer.to_vec();
    let hole: Vec<Corner2> = loops.hole.iter().rev().copied().collect();
    if outer.len() < 3 || hole.len() < 3 || !is_convex(&outer, noise) || !is_convex(&hole, noise) {
        return None;
    }
    let count = f64::from(u32::try_from(hole.len()).ok()?);
    let sum = hole.iter().fold(Point2::ORIGIN.to_vec(), |sum, c| sum + c.point.to_vec());
    let centre = Point2::ORIGIN + sum * (1.0 / count);
    let base =
        outer.iter().chain(&hole).map(|c| (c.point - centre).heading().to_radians()).fold(f64::INFINITY, f64::min);
    // the angle about the centre, unwound into [base, base + 2 pi)
    let angle = |p: Point2| {
        let a = (p - centre).heading().to_radians();
        if a < base { a + core::f64::consts::TAU } else { a }
    };
    let started = |ring: Vec<Corner2>| -> Vec<Corner2> {
        let first = (0..ring.len()).min_by(|a, b| angle(ring[*a].point).total_cmp(&angle(ring[*b].point))).unwrap_or(0);
        ring[first..].iter().chain(&ring[..first]).copied().collect()
    };
    let outer = started(outer);
    let hole = started(hole);
    // the angle of the k-th corner of a loop walked from its start, the start met again a whole turn on
    let at = |ring: &[Corner2], k: usize| {
        let a = angle(ring[k % ring.len()].point);
        if k >= ring.len() { a + core::f64::consts::TAU } else { a }
    };
    let mut triangles = Vec::with_capacity(outer.len() + hole.len());
    let mut i = 0;
    let mut j = 0;
    while i < outer.len() || j < hole.len() {
        let step_outer = j >= hole.len() || (i < outer.len() && at(&outer, i + 1) <= at(&hole, j + 1));
        let triangle = if step_outer {
            let made = [hole[j % hole.len()], outer[i % outer.len()], outer[(i + 1) % outer.len()]];
            i += 1;
            made
        } else {
            let made = [hole[j % hole.len()], outer[i % outer.len()], hole[(j + 1) % hole.len()]];
            j += 1;
            made
        };
        let laid = Triangle2 { corners: triangle };
        if laid.signed_area() * 2.0 <= noise {
            return None;
        }
        triangles.push(laid);
    }
    Some(triangles)
}

fn fan(ring: &[Corner2]) -> Vec<Triangle2> {
    ring.windows(2).skip(1).map(|pair| Triangle2 { corners: [ring[0], pair[0], pair[1]] }).collect()
}

/// A corner of a ring with the points before and after it.
#[derive(Clone, Copy)]
struct Neighbours {
    prev: Point2,
    tip: Point2,
    next: Point2,
}

impl Neighbours {
    /// The corner at `k` of a ring of at least one point.
    fn at(ring: &[Corner2], k: usize) -> Neighbours {
        let n = ring.len();
        Neighbours { prev: ring[(k + n - 1) % n].point, tip: ring[k].point, next: ring[(k + 1) % n].point }
    }

    /// True when the direction from the tip toward `toward` runs into the material (the left of a ring with the
    /// material on its left), strictly away from both sides.
    fn opens_to(self, toward: Point2, noise: f64) -> bool {
        let convex = turn(Triad { first: self.tip, second: self.next, third: self.prev }) >= 0.0;
        if convex {
            turn(Triad { first: self.tip, second: toward, third: self.prev }) > noise
                && turn(Triad { first: toward, second: self.tip, third: self.next }) > noise
        } else {
            !(turn(Triad { first: self.tip, second: toward, third: self.next }) >= -noise
                && turn(Triad { first: toward, second: self.tip, third: self.prev }) >= -noise)
        }
    }
}

/// Joins `hole` (clockwise) into `polygon` (counter-clockwise) by a bridge from the hole's rightmost point to the
/// nearest corner of the polygon it can see, then back.
fn bridge(
    polygon: &mut Vec<Corner2>,
    hole: &Waiting,
    waiting: &[Waiting],
    noise: f64,
) -> Result<(), TriangulateRefusal> {
    let ring = &hole.corners;
    let from = (0..ring.len())
        .max_by(|&a, &b| ring[a].point.x.total_cmp(&ring[b].point.x).then(ring[b].point.y.total_cmp(&ring[a].point.y)))
        .unwrap_or(0);
    let start = ring[from].point;
    let current: &[Corner2] = polygon;
    let mut order: Vec<usize> = (0..current.len()).collect();
    order.sort_by(|&a, &b| current[a].point.distance(start).total_cmp(&current[b].point.distance(start)));
    let sides =
        || rings_sides(current).chain(rings_sides(ring)).chain(waiting.iter().flat_map(|w| rings_sides(&w.corners)));
    let seen = order.into_iter().find(|&to| {
        let end = current[to].point;
        end.distance(start) > tol::SAME_POINT.mm
            && Neighbours::at(current, to).opens_to(start, noise)
            && Neighbours::at(ring, from).opens_to(end, noise)
            && !sides().any(|side| blocks(Meeting { bridge: Segment { a: start, b: end }, side }, noise))
    });
    let Some(to) = seen else { return Err(TriangulateRefusal::HoleNotBridged { hole: hole.index }) };
    let mut merged = Vec::with_capacity(polygon.len() + ring.len() + 2);
    merged.extend_from_slice(&polygon[..=to]);
    merged.extend(ring[from..].iter().chain(&ring[..from]).copied());
    merged.push(ring[from]);
    merged.push(polygon[to]);
    merged.extend_from_slice(&polygon[to + 1..]);
    *polygon = merged;
    Ok(())
}

/// A straight piece between two points.
#[derive(Clone, Copy)]
struct Segment {
    a: Point2,
    b: Point2,
}

/// A bridge between two rings and a side of a ring it is checked against.
#[derive(Clone, Copy)]
struct Meeting {
    bridge: Segment,
    side: Segment,
}

fn rings_sides(ring: &[Corner2]) -> impl Iterator<Item = Segment> + '_ {
    ring.iter().zip(ring.iter().cycle().skip(1)).map(|(a, b)| Segment { a: a.point, b: b.point })
}

/// True when `side` stops the bridge `bridge`: it crosses it, or one of its ends lies on it. A side meeting the
/// bridge at one of the bridge's own ends does not stop it (the sides at the two joined corners).
fn blocks(meeting: Meeting, noise: f64) -> bool {
    let Meeting { bridge, side } = meeting;
    let at_end = |p: Point2| p.distance(bridge.a) <= tol::SAME_POINT.mm || p.distance(bridge.b) <= tol::SAME_POINT.mm;
    if at_end(side.a) || at_end(side.b) {
        return false;
    }
    let side_a = turn(Triad { first: bridge.a, second: bridge.b, third: side.a });
    let side_b = turn(Triad { first: bridge.a, second: bridge.b, third: side.b });
    let bridge_a = turn(Triad { first: side.a, second: side.b, third: bridge.a });
    let bridge_b = turn(Triad { first: side.a, second: side.b, third: bridge.b });
    let apart = |u: f64, w: f64| (u > noise && w < -noise) || (u < -noise && w > noise);
    if apart(side_a, side_b) && apart(bridge_a, bridge_b) {
        return true;
    }
    let on_bridge = |p: Point2, across: f64| {
        let run = bridge.b - bridge.a;
        let along = (p - bridge.a).dot(run);
        across.abs() <= noise && along > 0.0 && along < run.dot(run)
    };
    on_bridge(side.a, side_a) || on_bridge(side.b, side_b)
}

/// The ears of a counter-clockwise polygon, clipped one by one.
fn clip(polygon: Vec<Corner2>, noise: f64) -> Result<Vec<Triangle2>, TriangulateRefusal> {
    let mut left = polygon;
    let mut out = Vec::with_capacity(left.len());
    let mut start = 0;
    while left.len() > 3 {
        match find_ear(&left, start, noise) {
            Some(Ear::Cut(k)) => {
                let n = left.len();
                out.push(Triangle2 { corners: [left[(k + n - 1) % n], left[k], left[(k + 1) % n]] });
                left.remove(k);
                start = k.saturating_sub(1);
            }
            Some(Ear::Straight(k)) => {
                left.remove(k);
                start = k.saturating_sub(1);
            }
            None => return Err(TriangulateRefusal::Crossing),
        }
    }
    let last = (left.len() == 3).then(|| Triangle2 { corners: [left[0], left[1], left[2]] });
    out.extend(last.filter(|t| t.signed_area() * 2.0 > noise));
    Ok(out)
}

/// A corner that can go.
enum Ear {
    /// A convex corner with nothing of the polygon inside it: cut off as a triangle.
    Cut(usize),
    /// A corner that does not turn (on a straight run, or the tip of a spike of no width): dropped with no triangle,
    /// it holds no area.
    Straight(usize),
}

fn find_ear(left: &[Corner2], start: usize, noise: f64) -> Option<Ear> {
    let n = left.len();
    let begin = start % n;
    (begin..n).chain(0..begin).find_map(|k| {
        let corner = Neighbours::at(left, k);
        let bend = turn(Triad { first: corner.prev, second: corner.tip, third: corner.next });
        if bend.abs() <= noise {
            Some(Ear::Straight(k))
        } else if bend > noise && !blocked(left, k, corner, noise) {
            Some(Ear::Cut(k))
        } else {
            None
        }
    })
}

/// True when a reflex corner of the polygon lies inside or on the ear at `k`. Only reflex corners can stop an ear;
/// a convex corner lying on the ear's side is common once holes are bridged in and stops nothing. A reflex corner on
/// the ear's border does stop it: otherwise the ear covers the notch (725 instead of 700 on a C-shaped profile).
/// Corners at the very place of one of the ear's own (the two ends of a bridge) are skipped.
fn blocked(left: &[Corner2], k: usize, ear: Neighbours, noise: f64) -> bool {
    let n = left.len();
    let own = |p: Point2| {
        p.distance(ear.prev) <= tol::SAME_POINT.mm
            || p.distance(ear.tip) <= tol::SAME_POINT.mm
            || p.distance(ear.next) <= tol::SAME_POINT.mm
    };
    (0..n).filter(|&j| j != k && j != (k + 1) % n && j != (k + n - 1) % n).any(|j| {
        let other = Neighbours::at(left, j);
        let point = other.tip;
        !own(point)
            && turn(Triad { first: other.prev, second: other.tip, third: other.next }) < -noise
            && turn(Triad { first: ear.prev, second: ear.tip, third: point }) >= -noise
            && turn(Triad { first: ear.tip, second: ear.next, third: point }) >= -noise
            && turn(Triad { first: ear.next, second: ear.prev, third: point }) >= -noise
    })
}
