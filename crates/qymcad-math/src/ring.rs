//! A ring of points in the plane: a closed polygon given by its corners, the last joined back to the first. Its
//! signed area and whether a point lies inside it, read by the mesh section, the triangulation and the loops of a
//! region alike; and the ring a cloud of points is held in ([`hull`]).

use crate::{Point2, Vec2, tol};

/// The signed area of `ring`, positive when it runs counter-clockwise (the shoelace sum of its edges).
#[must_use]
pub fn ring_area(ring: &[Point2]) -> f64 {
    let doubled: f64 = ring.iter().zip(ring.iter().cycle().skip(1)).map(|(a, b)| a.to_vec().cross(b.to_vec())).sum();
    doubled * 0.5
}

/// Whether `p` lies inside `ring` by the parity of the edges a ray from it along +X crosses. A point on the ring may
/// fall either way.
#[must_use]
pub fn ring_holds(ring: &[Point2], p: Point2) -> bool {
    odd_crossings(ring, p, &mut (0..ring.len()))
}

/// Whether a ray from `p` along +X crosses an odd number of the edges of `ring` named by `edges` (edge `i` runs from
/// corner `i` to the next): [`ring_holds`] over every edge, or over the edges a band around `p.y` keeps, the rest
/// lying wholly above or below the ray.
#[must_use]
pub fn odd_crossings(ring: &[Point2], p: Point2, edges: &mut dyn Iterator<Item = usize>) -> bool {
    let n = ring.len();
    let mut inside = false;
    for i in edges {
        let (Some(a), Some(b)) = (ring.get(i), ring.get((i + 1) % n.max(1))) else { continue };
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            inside = !inside;
        }
    }
    inside
}

/// THE CONVEX HULL of `points`: the corners of the smallest convex ring that holds every one of them,
/// counter-clockwise, those on a straight run of it left out. Fewer than three points, or points of one line, give
/// the ends alone; a point that is no number is passed over.
#[must_use]
pub fn hull(points: impl IntoIterator<Item = Point2>) -> Vec<Point2> {
    let mut sorted: Vec<Point2> = points.into_iter().filter(|p| p.is_finite()).collect();
    if sorted.len() > MANY {
        drop_inner(&mut sorted);
    }
    sorted.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    sorted.dedup();
    if sorted.len() < 3 {
        return sorted;
    }
    let mut ring = half_hull(sorted.iter().copied());
    ring.pop();
    ring.extend(half_hull(sorted.iter().rev().copied()));
    ring.pop();
    ring
}

/// Past so many points those well inside are left out before the rest is sorted: the outline of a mesh of a million
/// triangles stands on a few of its half a million corners.
const MANY: usize = 1000;

/// A side of a convex ring run counter-clockwise: where it begins and the way it runs, of length one.
#[derive(Clone, Copy)]
struct Side {
    from: Point2,
    way: Vec2,
}

/// `points` WITHOUT THOSE INSIDE the ring of the eight farthest along the axes and their bisectors, each farther from
/// every side of it than two points of one place stand apart: no corner of the hull is among them.
fn drop_inner(points: &mut Vec<Point2>) {
    let ways = [
        Vec2 { x: 1.0, y: 0.0 },
        Vec2 { x: 1.0, y: 1.0 },
        Vec2 { x: 0.0, y: 1.0 },
        Vec2 { x: -1.0, y: 1.0 },
        Vec2 { x: -1.0, y: 0.0 },
        Vec2 { x: -1.0, y: -1.0 },
        Vec2 { x: 0.0, y: -1.0 },
        Vec2 { x: 1.0, y: -1.0 },
    ];
    let farthest = |way: Vec2| {
        let along = |p: &Point2| p.to_vec().dot(way);
        points.iter().copied().max_by(|a, b| along(a).total_cmp(&along(b)))
    };
    // eight points at most: this hull is sorted as it is
    let ring = hull(ways.into_iter().filter_map(farthest));
    if ring.len() < 3 {
        return;
    }
    let ends = ring.iter().zip(ring.iter().cycle().skip(1));
    let sides: Vec<Side> =
        ends.filter_map(|(from, to)| Some(Side { from: *from, way: (*to - *from).unit()?.get() })).collect();
    points.retain(|p| sides.iter().any(|side| side.way.cross(*p - side.from) <= tol::SAME_POINT.mm));
}

/// One side of the hull of `sorted`, from its first point to its last, every turn of it to the left.
fn half_hull(sorted: impl Iterator<Item = Point2>) -> Vec<Point2> {
    let mut side: Vec<Point2> = Vec::new();
    for p in sorted {
        while let [.., a, b] = side.as_slice() {
            if (*b - *a).cross(p - *b) > 0.0 {
                break;
            }
            side.pop();
        }
        side.push(p);
    }
    side
}
