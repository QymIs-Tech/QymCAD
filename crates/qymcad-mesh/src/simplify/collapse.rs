//! The collapse of the sides of a mesh, cheapest first: the state of the mesh while its sides are taken out, and the
//! heap of the sides that wait.

use core::cmp::Ordering;
use std::collections::BinaryHeap;

use qymcad_math::Point3;

use super::quadric::{Ends, Placed, Quadric, place};
use super::{Simplifying, Welded};
use crate::mesh::{Triangle, Triangle3, VertexIndex};
use crate::topology::EdgeKey;

/// How far a triangle next to a collapse may turn: when the cosine of its turn falls under this (about 78 deg) it is
/// taken for folding over, and the collapse is not made.
const MOST_TURN_COS: f64 = 0.2;

/// A mesh between two passes: its corners and triangles, the planes every corner stood on and how far it has drifted
/// off them.
pub(super) struct Standing {
    pub(super) pos: Vec<Point3>,
    pub(super) tris: Vec<Triangle>,
    pub(super) quadric: Vec<Quadric>,
    pub(super) drift: Vec<f64>,
    /// The places of the corners that stay where they are, whatever stands round them.
    pub(super) kept: Vec<usize>,
}

impl Standing {
    /// The mesh `welded` as it came: every corner on the planes of its triangles; `None` when the work was
    /// stopped.
    pub(super) fn of(welded: Welded, how: Simplifying<'_>) -> Option<Standing> {
        let Welded { pos, tris } = welded;
        let mut quadric = vec![Quadric::default(); pos.len()];
        for (at, tri) in tris.iter().enumerate() {
            how.goes_on(at)?;
            let corners = tri.corners.map(|c| pos[c.slot()]);
            let [first, ..] = corners;
            let doubled = Triangle3 { corners }.area_vector();
            let Some(normal) = doubled.unit() else { continue };
            let plane = Quadric::of_plane(normal, first, doubled.length() * 0.5);
            for corner in tri.corners {
                quadric[corner.slot()] = quadric[corner.slot()].plus(plane);
            }
        }
        let drift = vec![0.0; pos.len()];
        Some(Standing { pos, tris, quadric, drift, kept: Vec::new() })
    }
}

/// The two corners of a collapse: `dropped` goes into `kept`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Pair {
    kept: VertexIndex,
    dropped: VertexIndex,
}

/// A collapse waiting in the heap. Stale once either corner has changed since it was reckoned; where the corners meet
/// is reckoned again when its turn comes, so a side waits in 24 bytes.
#[derive(Clone, Copy)]
struct Candidate {
    cost: f64,
    pair: Pair,
    stamp: Stamp,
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
        other.cost.total_cmp(&self.cost).then_with(|| other.pair.cmp(&self.pair))
    }
}

/// The corners round a corner, each once, and the marks that tell a corner already taken.
#[derive(Default)]
struct Rings {
    kept: Vec<VertexIndex>,
    mark: Vec<u32>,
    turn: u32,
}

impl Rings {
    /// A mark no corner bears yet.
    fn fresh(&mut self) -> u32 {
        self.turn = self.turn.wrapping_add(1);
        if self.turn == 0 {
            self.mark.fill(0);
            self.turn = 1;
        }
        self.turn
    }
}

/// The state of a simplification.
pub(super) struct Collapsing {
    standing: Standing,
    within: f64,
    alive: Vec<bool>,
    around: Vec<Vec<usize>>,
    fixed: Vec<bool>,
    gone: Vec<bool>,
    stamp: Vec<u32>,
    heap: BinaryHeap<Candidate>,
    rings: Rings,
}

impl Collapsing {
    /// The collapse of `standing` within `within`, every side worth it waiting; `None` when the work was
    /// stopped, asked between the sorts and within every loop.
    pub(super) fn new(standing: Standing, within: f64, how: Simplifying<'_>) -> Option<Collapsing> {
        let corners = standing.pos.len();
        let mut around: Vec<Vec<usize>> = vec![Vec::new(); corners];
        let mut sides: Vec<EdgeKey> = Vec::with_capacity(standing.tris.len().saturating_mul(3));
        for (t, tri) in standing.tris.iter().enumerate() {
            how.goes_on(t)?;
            for corner in tri.corners {
                around[corner.slot()].push(t);
            }
            sides.extend(tri.sides().map(crate::topology::Side::key));
        }
        how.waited_for()?;
        sides.sort_unstable();
        how.waited_for()?;
        let mut fixed = vec![false; corners];
        for at in &standing.kept {
            fixed[*at] = true;
        }
        for side in sides.chunk_by(|a, b| a == b).filter(|side| side.len() != 2) {
            for key in side.iter().take(1) {
                fixed[key.low.slot()] = true;
                fixed[key.high.slot()] = true;
            }
        }
        sides.dedup();
        let mut work = Collapsing {
            within,
            alive: vec![true; standing.tris.len()],
            around,
            fixed,
            gone: vec![false; corners],
            stamp: vec![0; corners],
            heap: BinaryHeap::new(),
            rings: Rings { mark: vec![0; corners], ..Rings::default() },
            standing,
        };
        let mut waiting: Vec<Candidate> = Vec::new();
        for (at, key) in sides.iter().enumerate() {
            how.goes_on(at)?;
            waiting.extend(work.candidate(Pair { kept: key.low, dropped: key.high }));
        }
        work.heap = BinaryHeap::from(waiting);
        Some(work)
    }

    /// The planes both corners of `pair` stood on, and the best place for the corner left of them.
    fn meeting(&self, pair: Pair) -> Placed {
        let Pair { kept, dropped } = pair;
        let planes = self.standing.quadric[kept.slot()].plus(self.standing.quadric[dropped.slot()]);
        place(&planes, &Ends { start: self.standing.pos[kept.slot()], end: self.standing.pos[dropped.slot()] })
    }

    /// The collapse of `pair` as it stands; `None` past the deviation, or of a corner that keeps its place.
    fn candidate(&self, pair: Pair) -> Option<Candidate> {
        if self.fixed[pair.kept.slot()] || self.fixed[pair.dropped.slot()] {
            return None;
        }
        let cost = self.meeting(pair).cost;
        (cost <= self.within * self.within).then(|| Candidate { cost, pair, stamp: self.stamp_of(pair) })
    }

    fn stamp_of(&self, pair: Pair) -> Stamp {
        Stamp { kept: self.stamp[pair.kept.slot()], dropped: self.stamp[pair.dropped.slot()] }
    }

    /// Every collapse made that may be, cheapest first; the mesh they leave, its corners where they were numbered.
    /// `None` when the work was stopped. Reported behaviour: the triangles every collapse took out were written back
    /// with the rest, and a box of 1200 triangles came back as 1200.
    pub(super) fn run(mut self, how: Simplifying<'_>) -> Option<Standing> {
        let mut looked: usize = 0;
        while let Some(c) = self.heap.pop() {
            how.goes_on(looked)?;
            looked = looked.wrapping_add(1);
            let gone = self.gone[c.pair.kept.slot()] || self.gone[c.pair.dropped.slot()];
            if !gone && self.stamp_of(c.pair) == c.stamp {
                self.try_collapse(c.pair);
            }
        }
        let Collapsing { mut standing, alive, .. } = self;
        let mut alive = alive.into_iter();
        standing.tris.retain(|_| alive.next().unwrap_or(false));
        Some(standing)
    }

    /// The corners joined to `kept` by a living triangle gathered, each once; how many of them are joined to `dropped`.
    fn gather(&mut self, pair: Pair) -> usize {
        let Pair { kept, dropped } = pair;
        let ours = self.rings.fresh();
        self.rings.kept.clear();
        for &t in &self.around[kept.slot()] {
            for corner in self.standing.tris[t].corners {
                if self.alive[t] && corner != kept && self.rings.mark[corner.slot()] != ours {
                    self.rings.mark[corner.slot()] = ours;
                    self.rings.kept.push(corner);
                }
            }
        }
        let counted = self.rings.fresh();
        let mut shared = 0;
        for &t in &self.around[dropped.slot()] {
            for corner in self.standing.tris[t].corners {
                if self.alive[t] && corner != dropped && self.rings.mark[corner.slot()] == ours {
                    self.rings.mark[corner.slot()] = counted;
                    shared += 1;
                }
            }
        }
        shared
    }

    fn try_collapse(&mut self, pair: Pair) {
        let Pair { kept, dropped } = pair;
        // The link condition: the corners the two share are the ones across their side, or the collapse pinches the
        // surface.
        let shared = self.gather(pair);
        let on_side = |t: usize| self.alive[t] && self.standing.tris[t].corners.contains(&dropped);
        let both: Vec<usize> = self.around[kept.slot()].iter().copied().filter(|&t| on_side(t)).collect();
        if both.is_empty() || shared != both.len() {
            return;
        }
        let at = self.meeting(pair).at;
        let landing = Landing { pair, at, both: &both };
        if self.folds(&landing) {
            return;
        }
        let drift = &self.standing.drift;
        let carried = drift[kept.slot()].max(drift[dropped.slot()]) + self.drift_off_planes(&landing);
        if carried > self.within {
            return;
        }
        for &t in &both {
            self.alive[t] = false;
        }
        let mut from_dropped = core::mem::take(&mut self.around[dropped.slot()]);
        from_dropped.retain(|&t| self.alive[t]);
        for &t in &from_dropped {
            for w in &mut self.standing.tris[t].corners {
                if *w == dropped {
                    *w = kept;
                }
            }
        }
        let alive = &self.alive;
        self.around[kept.slot()].retain(|&t| alive[t]);
        self.around[kept.slot()].extend(from_dropped);
        self.gone[dropped.slot()] = true;
        self.standing.pos[kept.slot()] = at;
        self.standing.drift[kept.slot()] = carried;
        self.standing.quadric[kept.slot()] =
            self.standing.quadric[kept.slot()].plus(self.standing.quadric[dropped.slot()]);
        self.stamp[kept.slot()] += 1;
        self.offer_round(kept);
    }

    /// Every side at `kept` reckoned anew and queued.
    fn offer_round(&mut self, kept: VertexIndex) {
        // no corner is dropped into itself: the ring alone is read
        self.gather(Pair { kept, dropped: kept });
        let ring = core::mem::take(&mut self.rings.kept);
        for &dropped in &ring {
            if let Some(candidate) = self.candidate(Pair { kept, dropped }) {
                self.heap.push(candidate);
            }
        }
        self.rings.kept = ring;
    }

    /// True when a triangle that stays turns past [`MOST_TURN_COS`] or loses its area.
    fn folds(&self, landing: &Landing<'_>) -> bool {
        let Landing { pair: Pair { kept, dropped }, at, both } = *landing;
        let pos = &self.standing.pos;
        [kept, dropped].iter().any(|&v| {
            self.around[v.slot()].iter().filter(|&&t| self.alive[t] && !both.contains(&t)).any(|&t| {
                let corners = self.standing.tris[t].corners;
                let before = corners.map(|w| pos[w.slot()]);
                let after = corners.map(|w| if w == kept || w == dropped { at } else { pos[w.slot()] });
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
    fn drift_off_planes(&self, landing: &Landing<'_>) -> f64 {
        [landing.pair.kept, landing.pair.dropped]
            .iter()
            .flat_map(|&v| self.around[v.slot()].iter().copied())
            .filter(|&t| self.alive[t])
            .map(|t| {
                let corners = self.standing.tris[t].corners.map(|w| self.standing.pos[w.slot()]);
                let [first, ..] = corners;
                let doubled = Triangle3 { corners }.area_vector();
                doubled.unit().map_or(0.0, |n| n.get().dot(landing.at - first).abs())
            })
            .fold(0.0, f64::max)
    }
}

/// A collapse about to be made: its corners, where they meet, and the triangles on the side between them.
struct Landing<'a> {
    pair: Pair,
    at: Point3,
    both: &'a [usize],
}
