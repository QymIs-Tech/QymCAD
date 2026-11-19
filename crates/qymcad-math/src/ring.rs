//! A ring of points in the plane: a closed polygon given by its corners, the last joined back to the first. Its
//! signed area and whether a point lies inside it, read by the mesh section, the triangulation and the loops of a
//! region alike.

use crate::Point2;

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
