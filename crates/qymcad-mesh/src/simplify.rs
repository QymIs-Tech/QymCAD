//! A mesh made lighter within a deviation: corners welded where they coincide, then sides collapsed one by one,
//! cheapest first, while the corner left in their place stays within the deviation of the planes of every triangle
//! it stood on (quadric error metrics).
//!
//! A mesh exported from a modeller is as fine where it is flat as where it bends, and a body made of it carries
//! every triangle into every later operation: a 178 032-triangle mesh of a smooth handle became a body of 144 000
//! faces and a node that took minutes to rebuild after every change.

use core::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

use qymcad_math::{Length, Matrix3, Point3, Unit3, Vec3};

use crate::mesh::{Mesh, Triangle, Triangle3, VertexIndex};
use crate::topology::EdgeKey;
use crate::weld::{Weld, weld_distance};

/// How far a triangle next to a collapse may turn: when the cosine of its turn falls under this (about 78 deg) it is
/// taken for folding over, and the collapse is not made.
const MOST_TURN_COS: f64 = 0.2;

/// A quadric whose 3 x 3 part has a determinant under this share of the cube of its trace has no single point of
/// least error (the planes are parallel or meet in a line); the side's ends and middle are tried instead.
const SINGULAR_SHARE: f64 = 1e-9;

impl Mesh {
    /// The mesh made lighter (see the module): welded within a millionth of its size, then simplified while every
    /// corner stays within `within` of the planes of the triangles it replaced.
    ///
    /// A side with one triangle or more than two keeps both its corners where they are: a crack an exporter left is
    /// sewn by the kernel as it stands, and its two banks collapsed apart opened it past sewing (72 sides left open
    /// on a smooth handle and a body full of holes). `within` of zero or less gives the mesh back welded and whole.
    /// The surface's own normals are dropped: the corners they belonged to have moved.
    #[must_use]
    pub fn simplified(&self, within: Length) -> Mesh {
        let welded = Welded::of(self);
        if within.mm.is_nan() || within.mm <= 0.0 || welded.tris.is_empty() {
            return welded.compact();
        }
        let mut work = Work::new(welded, within.mm);
        work.collapse_all();
        work.finished()
    }
}

/// A symmetric 4 x 4 quadric of planes `a x + b y + c z + d = 0`, its ten distinct products summed with weights,
/// and the sum of the weights.
#[derive(Clone, Copy, Debug, Default)]
struct Quadric {
    aa: f64,
    ab: f64,
    ac: f64,
    ad: f64,
    bb: f64,
    bc: f64,
    bd: f64,
    cc: f64,
    cd: f64,
    dd: f64,
    weight: f64,
}

impl Quadric {
    /// The quadric of the plane through `through` square to `normal`, weighted by `weight` (the triangle's area).
    fn of_plane(normal: Unit3, through: Point3, weight: f64) -> Quadric {
        let n = normal.get();
        let d = -n.dot(through.to_vec());
        Quadric {
            aa: n.x * n.x * weight,
            ab: n.x * n.y * weight,
            ac: n.x * n.z * weight,
            ad: n.x * d * weight,
            bb: n.y * n.y * weight,
            bc: n.y * n.z * weight,
            bd: n.y * d * weight,
            cc: n.z * n.z * weight,
            cd: n.z * d * weight,
            dd: d * d * weight,
            weight,
        }
    }

    fn plus(self, o: Quadric) -> Quadric {
        Quadric {
            aa: self.aa + o.aa,
            ab: self.ab + o.ab,
            ac: self.ac + o.ac,
            ad: self.ad + o.ad,
            bb: self.bb + o.bb,
            bc: self.bc + o.bc,
            bd: self.bd + o.bd,
            cc: self.cc + o.cc,
            cd: self.cd + o.cd,
            dd: self.dd + o.dd,
            weight: self.weight + o.weight,
        }
    }

    /// The mean squared distance of `p` from the planes held, by their weights. The plain sum grows with every
    /// collapse however near the planes the point stays: on a ball of 57 120 triangles the sum held it at 19 254
    /// within 0.01 mm where the triangles' own sag allowed a tenth of that.
    fn error(self, p: Point3) -> f64 {
        let Point3 { x, y, z } = p;
        let sum = self.aa * x * x
            + 2.0 * self.ab * x * y
            + 2.0 * self.ac * x * z
            + 2.0 * self.ad * x
            + self.bb * y * y
            + 2.0 * self.bc * y * z
            + 2.0 * self.bd * y
            + self.cc * z * z
            + 2.0 * self.cd * z
            + self.dd;
        sum / self.weight.max(f64::MIN_POSITIVE)
    }

    /// The point of least error, where the 3 x 3 system has one (Cramer's rule over the determinants of
    /// [`Matrix3`]).
    fn optimum(self) -> Option<Point3> {
        let system = Matrix3 {
            x: Vec3 { x: self.aa, y: self.ab, z: self.ac },
            y: Vec3 { x: self.ab, y: self.bb, z: self.bc },
            z: Vec3 { x: self.ac, y: self.bc, z: self.cc },
        };
        let right = Vec3 { x: -self.ad, y: -self.bd, z: -self.cd };
        let determinant = system.determinant();
        let trace = (self.aa + self.bb + self.cc).abs();
        if !determinant.is_finite() || determinant.abs() < SINGULAR_SHARE * trace * trace * trace {
            return None;
        }
        let x = Matrix3 { x: right, ..system }.determinant() / determinant;
        let y = Matrix3 { y: right, ..system }.determinant() / determinant;
        let z = Matrix3 { z: right, ..system }.determinant() / determinant;
        Some(Point3 { x, y, z })
    }
}

/// The mesh welded: corner positions, and the triangles over them that kept three distinct corners.
struct Welded {
    pos: Vec<Point3>,
    tris: Vec<Triangle>,
}

impl Welded {
    fn of(mesh: &Mesh) -> Welded {
        let mut weld = Weld::new(weld_distance(mesh.bounds()));
        // A weld has no more nodes than the mesh had vertices, which fit `u32` by `Mesh::new`.
        let node: Vec<VertexIndex> = mesh
            .vertices()
            .iter()
            .map(|p| VertexIndex::of_slot(weld.node(*p)).unwrap_or(VertexIndex::new(0)))
            .collect();
        let tris = mesh
            .triangles()
            .iter()
            .map(|t| Triangle { corners: t.corners.map(|c| node[c.slot()]) })
            .filter(|t| {
                let [first, second, third] = t.corners;
                first != second && second != third && third != first
            })
            .collect();
        Welded { pos: weld.into_points(), tris }
    }

    /// The mesh of the triangles, keeping only the corners they use, numbered in the order they are met.
    fn compact(&self) -> Mesh {
        let mut renumbered: Vec<Option<VertexIndex>> = vec![None; self.pos.len()];
        let mut verts = Vec::new();
        let mut tris = Vec::with_capacity(self.tris.len());
        for t in &self.tris {
            let corners = t.corners.map(|c| {
                *renumbered[c.slot()].get_or_insert_with(|| {
                    verts.push(self.pos[c.slot()]);
                    // At most as many corners as the mesh had, which fit `u32` by `Mesh::new`.
                    VertexIndex::of_slot(verts.len() - 1).unwrap_or(c)
                })
            });
            tris.push(Triangle { corners });
        }
        Mesh::assembled(verts, tris, Vec::new())
    }
}

/// The two corners of a collapse: `dropped` goes into `kept`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pair {
    kept: usize,
    dropped: usize,
}

/// A collapse waiting in the heap: the pair's corners meet at `at`. Stale once either corner has changed since it
/// was reckoned.
struct Candidate {
    cost: f64,
    pair: Pair,
    stamp: Stamp,
    at: Point3,
}

/// How many times each corner of a candidate had changed when it was reckoned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stamp {
    kept: u32,
    dropped: u32,
}

impl PartialEq for Candidate {
    fn eq(&self, other: &Candidate) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Candidate {}

impl PartialOrd for Candidate {
    fn partial_cmp(&self, other: &Candidate) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Candidate {
    /// The cheapest first in a max-heap; ties by corner places, so the same mesh simplifies the same way every time.
    fn cmp(&self, other: &Candidate) -> Ordering {
        other
            .cost
            .total_cmp(&self.cost)
            .then_with(|| other.pair.kept.cmp(&self.pair.kept))
            .then_with(|| other.pair.dropped.cmp(&self.pair.dropped))
    }
}

/// Where a collapsed side's corner goes and what it costs.
struct Placed {
    at: Point3,
    cost: f64,
}

/// The state of a simplification.
struct Work {
    welded: Welded,
    within: f64,
    alive: Vec<bool>,
    around: Vec<Vec<usize>>,
    quadric: Vec<Quadric>,
    fixed: Vec<bool>,
    gone: Vec<bool>,
    drift: Vec<f64>,
    stamp: Vec<u32>,
    heap: BinaryHeap<Candidate>,
}

impl Work {
    fn new(welded: Welded, within: f64) -> Work {
        let n = welded.pos.len();
        let mut around: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut quadric = vec![Quadric::default(); n];
        let mut sides: HashMap<EdgeKey, u32> = HashMap::new();
        for (t, tri) in welded.tris.iter().enumerate() {
            let corners = tri.corners.map(|c| welded.pos[c.slot()]);
            let [first, ..] = corners;
            let doubled = Triangle3 { corners }.area_vector();
            for corner in tri.corners {
                around[corner.slot()].push(t);
                if let Some(normal) = doubled.unit() {
                    quadric[corner.slot()] =
                        quadric[corner.slot()].plus(Quadric::of_plane(normal, first, doubled.length() * 0.5));
                }
            }
            for side in tri.sides() {
                *sides.entry(side.key()).or_insert(0) += 1;
            }
        }
        let mut fixed = vec![false; n];
        for (key, count) in &sides {
            if *count != 2 {
                fixed[key.low.slot()] = true;
                fixed[key.high.slot()] = true;
            }
        }
        let alive = vec![true; welded.tris.len()];
        let mut work = Work {
            welded,
            within,
            alive,
            around,
            quadric,
            fixed,
            gone: vec![false; n],
            drift: vec![0.0; n],
            stamp: vec![0; n],
            heap: BinaryHeap::new(),
        };
        for key in sides.keys() {
            work.offer(Pair { kept: key.low.slot(), dropped: key.high.slot() });
        }
        work
    }

    /// Reckons the collapse of a pair and queues it when it is within the deviation.
    fn offer(&mut self, pair: Pair) {
        let q = self.quadric[pair.kept].plus(self.quadric[pair.dropped]);
        let placed = place(&q, &Ends { start: self.welded.pos[pair.kept], end: self.welded.pos[pair.dropped] });
        if placed.cost <= self.within * self.within {
            let stamp = self.stamp_of(pair);
            self.heap.push(Candidate { cost: placed.cost, pair, stamp, at: placed.at });
        }
    }

    fn stamp_of(&self, pair: Pair) -> Stamp {
        Stamp { kept: self.stamp[pair.kept], dropped: self.stamp[pair.dropped] }
    }

    /// The mesh the collapses left: the triangles still alive, their corners numbered anew. Reported behaviour: the
    /// triangles every collapse took out were written back with the rest, and a box of 1200 triangles came back as 1200.
    fn finished(self) -> Mesh {
        let Work { welded, alive, .. } = self;
        let tris = welded.tris.into_iter().zip(alive).filter_map(|(tri, kept)| kept.then_some(tri)).collect();
        Welded { pos: welded.pos, tris }.compact()
    }

    fn collapse_all(&mut self) {
        while let Some(c) = self.heap.pop() {
            let Pair { kept, dropped } = c.pair;
            let fresh = self.stamp_of(c.pair) == c.stamp;
            let free = !self.gone[kept] && !self.gone[dropped] && !self.fixed[kept] && !self.fixed[dropped];
            if fresh && free {
                self.try_collapse(&c);
            }
        }
    }

    /// The corners joined to `v` by a living triangle, sorted.
    fn ring(&self, v: usize) -> Vec<usize> {
        let mut out: Vec<usize> = self.around[v]
            .iter()
            .filter(|&&t| self.alive[t])
            .flat_map(|&t| self.welded.tris[t].corners)
            .map(VertexIndex::slot)
            .filter(|&w| w != v)
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    fn try_collapse(&mut self, c: &Candidate) {
        let Pair { kept, dropped } = c.pair;
        // The link condition: the corners the two share are the ones across their side, or the collapse pinches the
        // surface.
        let ring_kept = self.ring(kept);
        let ring_dropped = self.ring(dropped);
        let shared = ring_kept.iter().filter(|w| ring_dropped.binary_search(w).is_ok()).count();
        let both: Vec<usize> = self.around[kept]
            .iter()
            .copied()
            .filter(|&t| self.alive[t] && self.welded.tris[t].corners.iter().any(|w| w.slot() == dropped))
            .collect();
        if both.is_empty() || shared != both.len() || self.folds(c, &both) {
            return;
        }
        let carried = self.drift[kept].max(self.drift[dropped]) + self.drift_off_planes(c);
        if carried > self.within {
            return;
        }
        for &t in &both {
            self.alive[t] = false;
        }
        let from_dropped: Vec<usize> = self.around[dropped].iter().copied().filter(|&t| self.alive[t]).collect();
        let kept_index = VertexIndex::of_slot(kept).unwrap_or(VertexIndex::new(0));
        for &t in &from_dropped {
            for w in &mut self.welded.tris[t].corners {
                if w.slot() == dropped {
                    *w = kept_index;
                }
            }
        }
        let alive = &self.alive;
        self.around[kept].retain(|&t| alive[t]);
        self.around[kept].extend(from_dropped);
        self.around[dropped].clear();
        self.gone[dropped] = true;
        self.welded.pos[kept] = c.at;
        self.drift[kept] = carried;
        self.quadric[kept] = self.quadric[kept].plus(self.quadric[dropped]);
        self.stamp[kept] += 1;
        for w in self.ring(kept) {
            self.offer(Pair { kept, dropped: w });
        }
    }

    /// True when a triangle that stays turns past [`MOST_TURN_COS`] or loses its area.
    fn folds(&self, c: &Candidate, both: &[usize]) -> bool {
        let Pair { kept, dropped } = c.pair;
        [kept, dropped].iter().any(|&v| {
            self.around[v].iter().filter(|&&t| self.alive[t] && !both.contains(&t)).any(|&t| {
                let corners = self.welded.tris[t].corners;
                let before = corners.map(|w| self.welded.pos[w.slot()]);
                let moved = |w: VertexIndex| w.slot() == kept || w.slot() == dropped;
                let after = corners.map(|w| if moved(w) { c.at } else { self.welded.pos[w.slot()] });
                let old = Triangle3 { corners: before }.area_vector();
                let new = Triangle3 { corners: after }.area_vector();
                let old_length = old.length();
                let new_length = new.length();
                new_length <= f64::MIN_POSITIVE
                    || old_length <= f64::MIN_POSITIVE
                    || old.dot(new) < MOST_TURN_COS * old_length * new_length
            })
        })
    }

    /// The farthest the new corner stands from the planes of the triangles round the two. The mean the quadric keeps
    /// let one corner of a ball of radius 10 drift 0.094 mm off it at a deviation of 0.01; this bound, added to what
    /// each corner carried already, holds every corner within the deviation of the original surface.
    fn drift_off_planes(&self, c: &Candidate) -> f64 {
        [c.pair.kept, c.pair.dropped]
            .iter()
            .flat_map(|&v| self.around[v].iter().copied())
            .filter(|&t| self.alive[t])
            .map(|t| {
                let corners = self.welded.tris[t].corners.map(|w| self.welded.pos[w.slot()]);
                let [first, ..] = corners;
                let doubled = Triangle3 { corners }.area_vector();
                doubled.unit().map_or(0.0, |n| n.get().dot(c.at - first).abs())
            })
            .fold(0.0, f64::max)
    }
}

/// The two ends of a side.
struct Ends {
    start: Point3,
    end: Point3,
}

/// The best place for the corner of a collapsed side with quadric `q`: the quadric's own optimum when it has one,
/// the side's two ends and its middle, whichever costs least.
fn place(q: &Quadric, ends: &Ends) -> Placed {
    let middle = ends.start.lerp(ends.end, 0.5);
    let mut best = Placed { at: middle, cost: q.error(middle) };
    for at in q.optimum().into_iter().chain([ends.start, ends.end]) {
        let cost = q.error(at);
        if cost < best.cost {
            best = Placed { at, cost };
        }
    }
    best
}
