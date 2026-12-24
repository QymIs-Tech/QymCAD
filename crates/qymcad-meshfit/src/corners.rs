//! THE CORNERS SEATED ON THE CURVES THAT END IN THEM ([`seated`]). A corner of the solid is found at a corner of the
//! mesh and placed on the surfaces meeting there; where two of them are tangent the place may slide along both, and
//! the curve they touch along runs up to `sqrt(2 x tolerance x radius)` aside. Left there, the kernel spanned the gap
//! by the tolerance of the corner: on a smooth handle recognised within 0.01 mm corners stood up to 0.56 mm off the
//! curves ending in them, and the borders of the faces were drawn open there.

use qymcad_math::Point3;

use crate::boundary::{Beyond, Boundaries, Edge};
use crate::curve::{Traced, curve_miss};
use crate::partition::Partition;
use crate::refine::{Meeting, settle};
use crate::surface::Surface;
use crate::{EdgeEnds, Stop, Stopped, Tolerance, heard};

/// How many distance tolerances a corner may stand off a curve ending in it; a curve it stands farther off runs through
/// the points of its edge instead.
const CORNER_WITHIN: f64 = 3.0;

/// The residuals of one curve: across its plane and within it, a line's two ways across.
const CURVE_ROWS: usize = 3;

/// A corner and what it should lie on: the curves of the edges ending in it, and the surfaces meeting there.
struct Seat<'a> {
    curves: Vec<&'a Traced>,
    surfaces: Vec<&'a Surface>,
}

impl Meeting for Seat<'_> {
    fn unknowns(&self) -> usize {
        3
    }

    fn rows(&self) -> usize {
        CURVE_ROWS * self.curves.len() + self.surfaces.len()
    }

    fn residuals(&self, at: &[f64], out: &mut [f64]) {
        let point = Point3 { x: at[0], y: at[1], z: at[2] };
        let (on_curves, on_surfaces) = out.split_at_mut(CURVE_ROWS * self.curves.len());
        for (rows, curve) in on_curves.chunks_mut(CURVE_ROWS).zip(&self.curves) {
            let miss = curve_miss(curve, point);
            rows.copy_from_slice(&[miss.x, miss.y, miss.z]);
        }
        for (row, surface) in on_surfaces.iter_mut().zip(&self.surfaces) {
            *row = surface.signed(point).unwrap_or(0.0);
        }
    }
}

/// The corners of `bounds` moved onto the curves of the edges ending in them, and a curve no corner can be seated on
/// given up for the points of its edge. A corner of a region left as mesh, and one at an open border, stays the
/// mesh's own: the sides beside it end there.
pub(crate) fn seated(
    bounds: &mut Boundaries,
    traced: &mut [Traced],
    part: &Partition,
    tol: &Tolerance,
    stop: &dyn Stop,
) -> Result<(), Stopped> {
    for (v, ends) in edges_ending(bounds).iter().enumerate() {
        heard(stop)?;
        let corner = Corner { start: bounds.vertices[v], ends, stands: stands(bounds, part, ends) };
        bounds.vertices[v] = corner.seat(traced, CORNER_WITHIN * tol.distance);
    }
    for edge in &mut bounds.edges {
        ends_moved(edge, &bounds.vertices);
    }
    Ok(())
}

/// The edges ending in every corner, each once.
fn edges_ending(bounds: &Boundaries) -> Vec<Vec<usize>> {
    let mut ending: Vec<Vec<usize>> = vec![Vec::new(); bounds.vertices.len()];
    for (e, edge) in bounds.edges.iter().enumerate() {
        if let EdgeEnds::Between { start, end } = edge.ends {
            ending[start].push(e);
            if end != start {
                ending[end].push(e);
            }
        }
    }
    ending
}

/// Whether a corner may move.
enum Stands<'a> {
    /// Along the surfaces that meet in it.
    Among(Vec<&'a Surface>),
    /// Nowhere: a region left as mesh, or nothing at all, lies beside it.
    Fixed,
}

/// How the corner the edges `ends` end in stands.
fn stands<'a>(bounds: &Boundaries, part: &'a Partition, ends: &[usize]) -> Stands<'a> {
    let beside = ends.iter().flat_map(|&e| [Beyond::Region(bounds.edges[e].left), bounds.edges[e].right]);
    let surfaces: Option<Vec<&Surface>> = beside
        .map(|side| match side {
            Beyond::Region(r) => part.surface(r),
            Beyond::Open => None,
        })
        .collect();
    surfaces.map_or(Stands::Fixed, Stands::Among)
}

/// A corner to be seated: where it was found, the edges ending in it, and what it stands on.
struct Corner<'a> {
    start: Point3,
    ends: &'a [usize],
    stands: Stands<'a>,
}

impl Corner<'_> {
    /// Where the corner is seated: on every curve ending in it `within` that far, the curve it stands farthest off given
    /// up in `traced` until it is.
    fn seat(&self, traced: &mut [Traced], within: f64) -> Point3 {
        loop {
            let curves: Vec<&Traced> =
                self.ends.iter().map(|&e| &traced[e]).filter(|t| !matches!(t, Traced::Unfitted)).collect();
            if curves.is_empty() {
                return self.start;
            }
            let at = self.settled(curves);
            let off = |e: usize| curve_miss(&traced[e], at).length();
            let worst = self.ends.iter().copied().max_by(|&a, &b| off(a).total_cmp(&off(b)));
            let Some(given_up) = worst.filter(|&e| off(e) > within) else { return at };
            traced[given_up] = Traced::Unfitted;
        }
    }

    /// The place nearest to `curves` and to the surfaces meeting here; where it was found, for a corner that stays.
    fn settled(&self, curves: Vec<&Traced>) -> Point3 {
        let Stands::Among(surfaces) = &self.stands else { return self.start };
        let seat = Seat { curves, surfaces: surfaces.clone() };
        match settle(&[self.start.x, self.start.y, self.start.z], &seat).as_slice() {
            [x, y, z] => Point3 { x: *x, y: *y, z: *z },
            _ => self.start,
        }
    }
}

/// The first and the last point of `edge` put where its corners stand now.
fn ends_moved(edge: &mut Edge, vertices: &[Point3]) {
    let EdgeEnds::Between { start, end } = edge.ends else { return };
    if let Some(first) = edge.points.first_mut() {
        *first = vertices[start];
    }
    if let Some(last) = edge.points.last_mut() {
        *last = vertices[end];
    }
}
