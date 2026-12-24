//! Where regions meet: the corners and the edges of the faces a mesh was split into, before any curve is fitted to
//! them.
//!
//! A side of a triangle whose neighbour lies in another region - or that has no neighbour - is a side of a border, and
//! the region on its left walks it along the triangle's winding. A region's border sides link into loops by turning
//! about the corner each ends in, through the region's own triangles. Where the region across changes along a loop,
//! the loop passes a corner of the solid; a loop along which it never changes is one closed edge, a washer's round
//! edge. Every corner of a border side is a corner of triangles of both regions, so it lies on both surfaces within
//! the tolerance: a false corner can stand no farther from a true one than two tangent surfaces stay within the
//! tolerance of each other, about sqrt(2 x tolerance x radius) - 0.09 mm on a bar rounded by 2 mm.

use std::collections::{BTreeMap, HashMap};

use qymcad_math::Point3;

use crate::partition::Partition;
use crate::prep::Prepared;
use crate::refine::{Meeting, settle};
use crate::surface::Surface;
use crate::{EdgeEnds, EdgeUse, FaceLoop, Stop, Stopped, Way, heard};

/// What lies across a side from the region it belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Beyond {
    Region(usize),
    Open,
}

/// An edge between two regions.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Edge {
    /// The region on the left of the edge as its points run, seen from outside.
    pub(crate) left: usize,
    pub(crate) right: Beyond,
    pub(crate) ends: EdgeEnds,
    /// The mesh corners it runs through, in order; where it has ends, the first and the last are the placed corners.
    pub(crate) points: Vec<Point3>,
    /// The area between the sides of the mesh it was found on and the curve it is drawn along, at the most, mm^2.
    pub(crate) moved: f64,
}

/// The corners and the edges of the regions, and how each region is bounded.
#[derive(Clone, Debug, Default)]
pub(crate) struct Boundaries {
    /// The corners of the solid, placed on every surface meeting there.
    pub(crate) vertices: Vec<Point3>,
    /// The mesh corner each corner of the solid was found at.
    pub(crate) corners: Vec<usize>,
    pub(crate) edges: Vec<Edge>,
    /// For every region, its loops.
    pub(crate) loops: Vec<Vec<FaceLoop>>,
    /// Walks cut short where turning about a corner found no way on (a side three triangles share).
    pub(crate) broken: usize,
}

/// A side of a triangle: side `side` runs from corner `side` to corner `side + 1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct SideAt {
    triangle: usize,
    side: usize,
}

/// The mesh read for the walk.
struct Walker<'a> {
    p: &'a Prepared,
    part: &'a Partition,
}

impl Walker<'_> {
    fn owner(&self, t: usize) -> Beyond {
        self.part.owner(t).map_or(Beyond::Open, Beyond::Region)
    }

    fn across(&self, s: SideAt) -> Beyond {
        self.p.neighbours[s.triangle][s.side].map_or(Beyond::Open, |u| self.owner(u))
    }

    fn border(&self, s: SideAt) -> bool {
        self.across(s) != self.owner(s.triangle)
    }

    fn from(&self, s: SideAt) -> usize {
        self.p.triangles[s.triangle][s.side]
    }

    fn to(&self, s: SideAt) -> usize {
        self.p.triangles[s.triangle][(s.side + 1) % 3]
    }

    /// The side across `s`, running the other way; `None` where the mesh has no single neighbour.
    fn twin(&self, s: SideAt) -> Option<SideAt> {
        let u = self.p.neighbours[s.triangle][s.side]?;
        let corners = self.p.triangles[u];
        (0..3)
            .find(|&j| corners[j] == self.to(s) && corners[(j + 1) % 3] == self.from(s))
            .map(|side| SideAt { triangle: u, side })
    }

    /// THE NEXT SIDE OF THE SAME BORDER after `s`: turn about the corner it ends in, through the region's own
    /// triangles, until a side of the border starts there; `None` where the turn finds no way on.
    fn next(&self, s: SideAt) -> Option<SideAt> {
        let mut at = SideAt { triangle: s.triangle, side: (s.side + 1) % 3 };
        for _ in 0..self.p.triangles.len() {
            if self.border(at) {
                return Some(at);
            }
            let twin = self.twin(at)?;
            at = SideAt { triangle: twin.triangle, side: (twin.side + 1) % 3 };
        }
        None
    }
}

/// The corners and edges of the regions of `part`.
pub(crate) fn boundaries(p: &Prepared, part: &Partition, stop: &dyn Stop) -> Result<Boundaries, Stopped> {
    let walker = Walker { p, part };
    let regions = part.places();
    let mut out = Boundaries { loops: vec![Vec::new(); regions], ..Boundaries::default() };
    let mut seen = vec![false; 3 * p.triangles.len()];
    let mut walks: Vec<Vec<Vec<SideAt>>> = vec![Vec::new(); regions];
    for region in part.ids() {
        heard(stop)?;
        for &t in part.tris(region) {
            for side in 0..3 {
                let start = SideAt { triangle: t, side };
                if seen[3 * t + side] || !walker.border(start) {
                    continue;
                }
                let mut sides = Vec::new();
                let mut s = start;
                while !seen[3 * s.triangle + s.side] {
                    seen[3 * s.triangle + s.side] = true;
                    sides.push(s);
                    let Some(next) = walker.next(s) else {
                        out.broken += 1;
                        break;
                    };
                    s = next;
                }
                walks[region].push(sides);
            }
        }
    }
    let vertex_at = corners_of(&walker, &walks, &mut out, stop)?;
    edges_of(&walker, &walks, &vertex_at, &mut out, stop)?;
    Ok(out)
}

/// THE CORNERS: where the region across changes along a loop, placed on every surface meeting there. The mesh corner
/// of each corner of the solid, to its place in [`Boundaries::vertices`].
fn corners_of(
    walker: &Walker<'_>,
    walks: &[Vec<Vec<SideAt>>],
    out: &mut Boundaries,
    stop: &dyn Stop,
) -> Result<BTreeMap<usize, usize>, Stopped> {
    let mut vertex_at: BTreeMap<usize, usize> = BTreeMap::new();
    let mut meeting: Vec<Vec<usize>> = Vec::new();
    for (region, loops) in walks.iter().enumerate() {
        heard(stop)?;
        for sides in loops {
            let count = sides.len();
            for i in 0..count {
                let before = walker.across(sides[(i + count - 1) % count]);
                let here = walker.across(sides[i]);
                if before == here {
                    continue;
                }
                let corner = walker.from(sides[i]);
                let next = meeting.len();
                let v = *vertex_at.entry(corner).or_insert(next);
                if v == next {
                    meeting.push(Vec::new());
                }
                for face in [Beyond::Region(region), before, here] {
                    if let Beyond::Region(r) = face
                        && !meeting[v].contains(&r)
                    {
                        meeting[v].push(r);
                    }
                }
            }
        }
    }
    out.vertices = vec![Point3::ORIGIN; meeting.len()];
    out.corners = vec![0; meeting.len()];
    for (&corner, &v) in &vertex_at {
        heard(stop)?;
        let on: Vec<&Surface> = meeting[v].iter().filter_map(|&r| walker.part.surface(r)).collect();
        out.vertices[v] = place(walker.p.points[corner], &on);
        out.corners[v] = corner;
    }
    Ok(vertex_at)
}

/// THE EDGES: a loop cut at every corner it passes; the same run walked back by the region across is the same edge.
fn edges_of(
    walker: &Walker<'_>,
    walks: &[Vec<Vec<SideAt>>],
    vertex_at: &BTreeMap<usize, usize>,
    out: &mut Boundaries,
    stop: &dyn Stop,
) -> Result<(), Stopped> {
    let mut edge_of: HashMap<SideAt, EdgeUse> = HashMap::new();
    for (region, region_walks) in walks.iter().enumerate() {
        heard(stop)?;
        for sides in region_walks {
            let count = sides.len();
            let cuts: Vec<usize> = (0..count).filter(|&i| vertex_at.contains_key(&walker.from(sides[i]))).collect();
            let runs: Vec<Vec<SideAt>> = if cuts.is_empty() {
                vec![sides.clone()]
            } else {
                (0..cuts.len())
                    .map(|cut| {
                        let first = cuts[cut];
                        let last = cuts[(cut + 1) % cuts.len()];
                        let length = match (last + count - first) % count {
                            0 => count,
                            shorter => shorter,
                        };
                        (0..length).map(|step| sides[(first + step) % count]).collect()
                    })
                    .collect()
            };
            let mut uses = Vec::new();
            for run in runs {
                let Some(&head) = run.first() else { continue };
                if let Some(back) = walker.twin(head).and_then(|twin| edge_of.get(&twin)) {
                    let way = match back.way {
                        Way::Along => Way::Against,
                        Way::Against => Way::Along,
                    };
                    uses.push(EdgeUse { edge: back.edge, way });
                    continue;
                }
                let edge = out.edges.len();
                let ends = if cuts.is_empty() {
                    EdgeEnds::Closed
                } else {
                    let tail = run[run.len() - 1];
                    EdgeEnds::Between {
                        start: vertex_at.get(&walker.from(head)).copied().unwrap_or(0),
                        end: vertex_at.get(&walker.to(tail)).copied().unwrap_or(0),
                    }
                };
                let mut points: Vec<Point3> = run.iter().map(|&s| walker.p.points[walker.from(s)]).collect();
                if let EdgeEnds::Between { start, end } = ends {
                    points[0] = out.vertices[start];
                    points.push(out.vertices[end]);
                }
                out.edges.push(Edge { left: region, right: walker.across(head), ends, points, moved: 0.0 });
                for &s in &run {
                    edge_of.insert(s, EdgeUse { edge, way: Way::Along });
                }
                uses.push(EdgeUse { edge, way: Way::Along });
            }
            out.loops[region].push(FaceLoop { uses });
        }
    }
    Ok(())
}

/// How far a point lies off each surface it should lie on.
struct OnSurfaces<'a> {
    surfaces: Vec<&'a Surface>,
}

impl Meeting for OnSurfaces<'_> {
    fn unknowns(&self) -> usize {
        3
    }

    fn rows(&self) -> usize {
        self.surfaces.len()
    }

    fn residuals(&self, at: &[f64], out: &mut [f64]) {
        let point = Point3 { x: at[0], y: at[1], z: at[2] };
        for (row, surface) in out.iter_mut().zip(&self.surfaces) {
            *row = surface.signed(point).unwrap_or(0.0);
        }
    }
}

/// The point nearest `start` that lies on every surface of `on` as nearly as they allow. Three planes meet in one
/// point, found to the last digit; where the surfaces are tangent the point may slide along them, and the leash of
/// [`settle`] keeps it by `start`. A free form pulls a corner nowhere: its border is the mesh's.
pub(crate) fn place(start: Point3, on: &[&Surface]) -> Point3 {
    let surfaces: Vec<&Surface> =
        on.iter().copied().filter(|s| !matches!(s, Surface::Spline(_) | Surface::Free { .. })).collect();
    if surfaces.is_empty() {
        return start;
    }
    let settled = settle(&[start.x, start.y, start.z], &OnSurfaces { surfaces });
    match settled.as_slice() {
        [x, y, z] => Point3 { x: *x, y: *y, z: *z },
        _ => start,
    }
}

#[cfg(test)]
mod tests;
