//! The cap of a plane section, computed from the mesh alone: the closed slice a plane cuts through a body.
//!
//! A section that leaves bodies hollow does not read as a section. The cap is computed from the mesh because a mesh
//! is always there: an imported mesh file has no exact body, a body opened from a file has none until it is built,
//! and over a thousand bodies a boolean per body is too slow. The triangles the plane crosses give segments, the
//! segments are welded and stitched into loops, the loops are sorted into outlines and holes by nesting, and each
//! outline with its holes goes through [`triangulate`].

use qymcad_math::{Angle, Frame3, Plane, Point2, Point3};

use crate::mesh::{Mesh, Triangle3};
use crate::stitch::{Link, chains};
use crate::triangulate::{TriangulateRefusal, triangulate};
use crate::weld::{Weld, weld_distance};
use qymcad_math::{ring_area, ring_holds};

/// Segment ends are welded at this many times the distance under which a corner counts as lying in the plane. The
/// two triangles at a side compute its crossing from the same two corners and agree to rounding; ten times the
/// weld absorbs the spread of crossings computed along sides of very different lengths and still stays five decades
/// under the size of the mesh.
const STITCH_REACH: f64 = 10.0;

/// How many weld distances a plane that leaves the slice open is moved aside: four times the reach of the stitch, so
/// the corners lying in the plane stand clear of the moved one, and 4e-5 of the diagonal of the mesh.
const ASIDE: f64 = 4.0 * STITCH_REACH;

/// One region of a cap: an outline and the holes directly inside it, in the cap's frame.
#[derive(Clone, Debug, PartialEq)]
pub struct CapRegion {
    /// The outline.
    pub outer: Vec<Point2>,
    /// The holes directly inside it (an island inside a hole is a region of its own).
    pub holes: Vec<Vec<Point2>>,
}

/// The cap of a plane section.
#[derive(Clone, Debug, PartialEq)]
pub struct SectionCap {
    /// The frame of the plane the regions are laid out in: [`Frame3::from_normal`] of the plane, its origin moved to
    /// the point of the plane nearest the mesh's centre.
    pub frame: Frame3,
    /// The regions of the slice.
    pub regions: Vec<CapRegion>,
    /// The triangles of the cap in space, facing along the plane's normal.
    pub triangles: Vec<Triangle3>,
    /// How many walks along the slice ended without closing: the mesh is open where the plane cuts it. Zero for a
    /// closed mesh.
    pub open_chains: usize,
    /// The regions that could not be cut into triangles, and why; their area is missing from
    /// [`SectionCap::triangles`].
    pub refused: Vec<TriangulateRefusal>,
}

impl Mesh {
    /// The cap the plane cuts through the mesh (see the module). An empty cap when the plane misses the mesh.
    ///
    /// A side of a triangle lying in the plane counts as part of the slice: a section taken exactly along a face of
    /// the body otherwise loses a piece of its outline, the loop does not close and there is no cap at all.
    ///
    /// A plane passing exactly through a face of the mesh whose neighbours stand on both sides of it (the end wall of
    /// a thread's groove, cut along the axis) leaves the slice ambiguous and a walk open. Then, and only when a corner
    /// of the mesh lies in the plane, the slice is taken [`ASIDE`] weld distances to one side of the plane and,
    /// failing that, to the other; a slice aside is taken only when it closes and is not emptier than the exact one,
    /// since moved off an outer face it would miss the body. An M20 shaft cut along its axis left one walk open exactly
    /// and none aside. A mesh open where the plane cuts it costs one slice, as before.
    #[must_use]
    pub fn section(&self, plane: Plane) -> SectionCap {
        let exact = self.section_exactly(plane);
        let near = weld_distance(self.bounds());
        if exact.open_chains == 0 || !self.vertices().iter().any(|v| plane.depth(*v).abs() <= near) {
            return exact;
        }
        let aside = |by: f64| Plane { origin: plane.origin + plane.normal.get() * by, normal: plane.normal };
        let fits = |cap: &SectionCap| cap.open_chains == 0 && (!cap.triangles.is_empty() || exact.triangles.is_empty());
        [near * ASIDE, -near * ASIDE].into_iter().map(|by| self.section_exactly(aside(by))).find(fits).unwrap_or(exact)
    }

    /// The cap the plane cuts through the mesh, the plane taken as it is.
    fn section_exactly(&self, plane: Plane) -> SectionCap {
        let bounds = self.bounds();
        let centre = bounds.centre().unwrap_or(plane.origin);
        let frame = Frame3::from_normal(Plane { origin: plane.project(centre), normal: plane.normal }, Angle::ZERO);
        let near = weld_distance(bounds);
        let mut weld = Weld::new(near * STITCH_REACH);
        let mut links = Vec::new();
        for t in self.placed_triangles() {
            if let Some(cut) = cut_of(t, plane, near) {
                let from = weld.node(cut.from);
                let to = weld.node(cut.to);
                links.push(Link { from, to });
            }
        }
        let flat: Vec<Point2> = weld.points().iter().map(|p| frame.project(*p)).collect();
        let found = chains(&links, flat.len());
        let loops: Vec<Vec<Point2>> = found
            .closed
            .iter()
            .map(|chain| chain.iter().map(|&n| flat[n]).collect::<Vec<Point2>>())
            .filter(|ring| encloses(ring, near))
            .collect();
        let regions: Vec<CapRegion> = nest(&loops)
            .into_iter()
            .map(|nested| CapRegion {
                outer: loops[nested.outer].clone(),
                holes: nested.holes.into_iter().map(|hole| loops[hole].clone()).collect(),
            })
            .collect();
        let mut triangles = Vec::new();
        let mut refused = Vec::new();
        for region in &regions {
            match triangulate(&region.outer, &region.holes) {
                Ok(cut) => triangles.extend(
                    cut.iter().map(|t| Triangle3 { corners: t.corners.map(|corner| frame.lift(corner.point)) }),
                ),
                Err(why) => refused.push(why),
            }
        }
        SectionCap { frame, regions, triangles, open_chains: found.open, refused }
    }
}

/// The piece of the slice one triangle gives.
struct Cut {
    from: Point3,
    to: Point3,
}

/// The piece of the slice in triangle `t`: between the points where its sides cross the plane, or along its side
/// lying in the plane when its third corner is off it. A corner within `near` of the plane lies in it.
fn cut_of(t: Triangle3, plane: Plane, near: f64) -> Option<Cut> {
    let depth = t.corners.map(|p| plane.depth(p));
    let above = depth.iter().filter(|d| **d > near).count();
    let below = depth.iter().filter(|d| **d < -near).count();
    let on = 3 - above - below;
    if above > 0 && below > 0 {
        let mut points: Vec<Point3> = Vec::with_capacity(2);
        for (k, (&here, &corner)) in depth.iter().zip(&t.corners).enumerate() {
            let there = depth[(k + 1) % 3];
            if here.abs() <= near {
                points.push(corner);
            }
            if (here > near && there < -near) || (here < -near && there > near) {
                points.push(corner.lerp(t.corners[(k + 1) % 3], here / (here - there)));
            }
        }
        match points[..] {
            [from, to] if from.distance(to) > near => Some(Cut { from, to }),
            _ => None,
        }
    } else if on == 2 && above + below == 1 {
        let k = (0..3).find(|&k| depth[k].abs() <= near && depth[(k + 1) % 3].abs() <= near)?;
        Some(Cut { from: t.corners[k], to: t.corners[(k + 1) % 3] })
    } else {
        None
    }
}

/// True when a loop is a region at all: three points or more and wider than the weld distance on average (its area
/// over its length). A sliver where the plane grazes an edge is not a region.
pub(crate) fn encloses(ring: &[Point2], near: f64) -> bool {
    let length: f64 = ring.iter().zip(ring.iter().cycle().skip(1)).map(|(a, b)| a.distance(*b)).sum();
    ring.len() >= 3 && ring_area(ring).abs() > near * length
}

/// A region of loops, by their places in the list given.
pub(crate) struct Nested {
    /// The outline.
    pub(crate) outer: usize,
    /// The holes directly inside it.
    pub(crate) holes: Vec<usize>,
}

/// The loops sorted into regions: a loop is an outline when an even number of larger loops hold it, and the loops
/// one level deeper that it holds are its holes.
///
/// Whether a loop holds another is asked of a point known to lie inside the other, never of its centroid: on a
/// C-shaped loop the centroid lies outside the loop, the nesting came out wrong and parts of the cap were filled
/// wrongly.
pub(crate) fn nest(loops: &[Vec<Point2>]) -> Vec<Nested> {
    let areas: Vec<f64> = loops.iter().map(|ring| ring_area(ring).abs()).collect();
    let probes: Vec<Option<Point2>> = loops.iter().map(|ring| probe(ring)).collect();
    let holds = |outer: usize, inner: usize| {
        outer != inner && areas[outer] > areas[inner] && probes[inner].is_some_and(|p| ring_holds(&loops[outer], p))
    };
    let depth: Vec<usize> = (0..loops.len()).map(|i| (0..loops.len()).filter(|&j| holds(j, i)).count()).collect();
    (0..loops.len())
        .filter(|&i| depth[i].is_multiple_of(2))
        .map(|i| Nested {
            outer: i,
            holes: (0..loops.len()).filter(|&j| depth[j] == depth[i] + 1 && holds(i, j)).collect(),
        })
        .collect()
}

/// A point inside the loop: halfway from a corner to the middle of its two neighbours, at the first corner where
/// that point is inside. `None` for a loop with no such corner (a loop of no width).
fn probe(ring: &[Point2]) -> Option<Point2> {
    let n = ring.len();
    (0..n).find_map(|k| {
        let prev = ring[(k + n - 1) % n];
        let next = ring[(k + 1) % n];
        let candidate = ring[k].lerp(prev.lerp(next, 0.5), 0.5);
        ring_holds(ring, candidate).then_some(candidate)
    })
}
