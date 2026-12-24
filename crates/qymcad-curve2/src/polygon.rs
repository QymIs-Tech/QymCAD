//! Which loop of points holds which: whether every point of one polygon lies inside another, and whether one touches
//! the boundary of another. A sketch nests its contours by the points it laid them as - the points a person sees and
//! picks - not by the exact curves, so the answer is the one those points give.
//!
//! Each question sorts the edges of the outer polygon into bands across it by the height they span, widened by the
//! tolerance of a touch, and tries a point against the edges of its band alone. Tried against every edge, a loop of
//! a spline nested in another, 5 000 points each, took 140 ms to place at every rebuild of the sketch.

use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Box2, Point2, Span2};
use qymcad_value::{CellSide, grid_cell};

/// How far a point may stand from the outer boundary and still touch it, as a share of the diagonal of the outer
/// polygon's box: a tolerance relative to the size, as an absolute one reports false touches on a part hundreds of
/// millimetres across and misses real ones on a small part.
const TOUCH_SHARE: f64 = 1e-6;

/// The least touch distance, mm: a polygon of no size touches only what stands on it.
const TOUCH_LEAST: f64 = 1e-9;

/// The edges of a polygon sorted into bands across it by the height they span, widened by the touch distance.
pub(crate) struct Bands {
    /// The height the first band starts at.
    low: f64,
    /// The height of a band.
    step: f64,
    /// The touch distance of the polygon.
    touch: f64,
    /// The edges of each band, by the index of their first point.
    edges: Vec<Vec<usize>>,
}

impl Bands {
    /// The bands of `poly`, `sqrt(n)` of them for `n` points.
    pub(crate) fn of(poly: &[Point2]) -> Bands {
        let n = poly.len();
        did(WorkKind::EdgeBanded, n);
        let span = match Box2::of_points(poly.iter().copied()) {
            Box2::Spanned(span) => span,
            Box2::Empty => Span2 { min: Point2 { x: f64::MAX, y: f64::MAX }, max: Point2 { x: f64::MIN, y: f64::MIN } },
        };
        let (lo, hi) = (span.min, span.max);
        let touch = ((hi - lo).length() * TOUCH_SHARE).max(TOUCH_LEAST);
        let count = (n.isqrt() + usize::from(n.isqrt() * n.isqrt() < n)).max(1);
        let step = ((hi.y - lo.y) / qymcad_value::real(count)).max(1e-12);
        let mut edges = vec![Vec::new(); count];
        let band = |y: f64| band_of(BandAsk { y, low: lo.y, step, count });
        for i in 0..n {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            for band_edges in &mut edges[band(a.y.min(b.y) - touch)..=band(a.y.max(b.y) + touch)] {
                band_edges.push(i);
            }
        }
        Bands { low: lo.y, step, touch, edges }
    }

    /// [`holds_all`] by these bands, those of `loops.outer`.
    pub(crate) fn hold(&self, loops: Loops<'_>) -> bool {
        let Loops { outer, inner } = loops;
        !inner.is_empty()
            && outer.len() >= 3
            && inner.iter().all(|p| {
                let near = self.near(p.y);
                did(WorkKind::EdgeCrossed, near.len());
                qymcad_math::odd_crossings(outer, *p, &mut near.iter().copied())
            })
    }

    /// Where the edges of `outer`, those of these bands, cross the line of height `y`, from the lowest X on: `p` on
    /// that line lies inside where an odd number of them stand past it, the very places
    /// [`qymcad_math::odd_crossings`] reads one point against.
    pub(crate) fn crossings(&self, outer: &[Point2], y: f64) -> Vec<f64> {
        let near = self.near(y);
        did(WorkKind::EdgeCrossed, near.len());
        let count = outer.len().max(1);
        let edge = |i: &usize| Some(crate::Segment2 { from: *outer.get(*i)?, to: *outer.get((i + 1) % count)? });
        let ends = near.iter().filter_map(edge);
        let crossed = ends.filter(|edge| (edge.from.y > y) != (edge.to.y > y));
        let at_line = |edge: crate::Segment2| {
            let (a, b) = (edge.from, edge.to);
            a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x)
        };
        let mut at: Vec<f64> = crossed.map(at_line).collect();
        at.sort_by(f64::total_cmp);
        at
    }

    /// The edges of the band height `y` falls in; none for a height outside the polygon.
    fn near(&self, y: f64) -> &[usize] {
        let count = self.edges.len();
        let top = self.low + self.step * qymcad_value::real(count);
        if y < self.low - self.touch || y > top + self.touch {
            return &[];
        }
        &self.edges[band_of(BandAsk { y, low: self.low, step: self.step, count })]
    }
}

/// A height asked of the bands: the height, where the first band starts, the height of a band and how many there are.
#[derive(Clone, Copy)]
struct BandAsk {
    y: f64,
    low: f64,
    step: f64,
    count: usize,
}

/// The band a height falls in, the first below the polygon and the last above it.
fn band_of(ask: BandAsk) -> usize {
    let BandAsk { y, low, step, count } = ask;
    let last = count - 1;
    let Some(side) = CellSide::new(step) else { return 0 };
    match grid_cell(y - low, side) {
        Some(index) => usize::try_from(index).map_or(0, |index| index.min(last)),
        // a height past the reach of any coordinate is below the first band or above the last
        None if y > low => last,
        None => 0,
    }
}

/// Two loops of points asked about together: the one that may hold and the one that may be held.
#[derive(Clone, Copy, Debug)]
pub struct Loops<'a> {
    /// The loop that may hold the other.
    pub outer: &'a [Point2],
    /// The loop that may be held.
    pub inner: &'a [Point2],
}

/// Whether every point of `inner` lies inside `outer`, by a ray from it along +X crossing the edges of `outer` an odd
/// number of times. False for an empty `inner` or an `outer` of fewer than three points.
#[must_use]
pub fn holds_all(loops: Loops<'_>) -> bool {
    !loops.inner.is_empty() && Bands::of(loops.outer).hold(loops)
}

/// Whether a point of `inner` reaches the boundary of `outer`, within a millionth of the diagonal of the box of
/// `outer`. Such a loop is no hole of the outer one: an inner loop that touches the outer forms no face, and the whole
/// region holding it would vanish. False when either has fewer than three points.
#[must_use]
pub fn touches(loops: Loops<'_>) -> bool {
    let Loops { outer, inner } = loops;
    if outer.len() < 3 || inner.len() < 3 {
        return false;
    }
    let bands = Bands::of(outer);
    let touch = bands.touch;
    inner.iter().any(|a| {
        bands.near(a.y).iter().any(|&i| {
            let (b, c) = (outer[i], outer[(i + 1) % outer.len()]);
            crate::Segment2 { from: b, to: c }.distance(*a) <= touch
        })
    })
}

/// The circle the corners of a regular polygon stand on: its middle, its radius and the angle of its first corner from
/// +X, in radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RegularRing {
    /// The middle of the polygon.
    pub middle: Point2,
    /// The radius of the circle of the corners.
    pub radius: f64,
    /// The angle of the first corner from the middle, in radians.
    pub first: f64,
}

/// One corner of a regular polygon: its place counted counter-clockwise from the first, and how many corners the
/// polygon has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegularCorner {
    /// The corner, 0 for the first.
    pub index: usize,
    /// The corners of the polygon.
    pub sides: usize,
}

impl RegularRing {
    /// THE TURN FROM ONE CORNER TO THE NEXT of a regular polygon of `sides` corners, counter-clockwise: a whole turn
    /// over the corners. The one step a polygon is laid by and its corners are held by.
    #[must_use]
    pub fn step(sides: usize) -> qymcad_math::Angle {
        qymcad_math::Angle::radians(core::f64::consts::TAU / qymcad_value::real(sides))
    }

    /// HALF THE TURN FROM ONE CORNER TO THE NEXT, `pi / sides`: the turn from a corner to the middle of the side after
    /// it, seen from the middle of the polygon.
    #[must_use]
    pub fn half_step(sides: usize) -> qymcad_math::Angle {
        qymcad_math::Angle::radians(RegularRing::step(sides).to_radians() / 2.0)
    }

    /// THE APOTHEM OF A REGULAR POLYGON OF `sides` OVER THE RADIUS OF ITS CORNERS, `cos(pi / sides)`: what a polygon
    /// about a circle (its sides touching it) multiplies by to find the circle, and divides by to find its corners.
    #[must_use]
    pub fn apothem_share(sides: usize) -> f64 {
        RegularRing::half_step(sides).to_radians().cos()
    }

    /// THE CORNER `at` OF THE REGULAR POLYGON ON THIS RING: the drawing of a polygon, its preview and a polygon
    /// profile of a feature lay their corners by it.
    #[must_use]
    pub fn corner(self, at: RegularCorner) -> Point2 {
        let angle = self.first + RegularRing::step(at.sides).to_radians() * qymcad_value::real(at.index);
        self.middle + qymcad_math::Vec2::at_heading(qymcad_math::Angle::radians(angle)) * self.radius
    }
}
