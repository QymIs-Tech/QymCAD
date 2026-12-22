//! THE LOOPS OF A CARVED REGION JOINED INTO ONE WALK A WALL: every pass over the floor hangs on one loop of the round
//! it stands in - gone to across the floor from the place of that loop nearest it, run round and come back from to the
//! same place - so the cutter goes down once for every wall of the region at a level, not once for every ring and
//! every middle line. The one job owned here: which place of which loop a pass hangs on, and the walk through them
//! all.

use qymcad_curve2::Segment2;
use qymcad_curve2::arrange::Region;
use qymcad_math::{Point2, tol};

use super::{Carved, SAG};

/// How much farther than the walls of its floor a pass may stand from the loop it hangs on, mm: the ball about its
/// place that reaches those walls holds no other wall, so a way within it stays over the floor; three times the sag
/// the loops are laid with - one of the walls of the floor, one of the loop, one of the pass.
const LOOSE: f64 = 3.0 * SAG;

/// How a place of a walk is come to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Come {
    /// Along a loop, cutting.
    Along,
    /// Across the floor, from a loop to a pass hung on it or back.
    Across,
}

/// A place of a walk and how it is come to.
#[derive(Clone, Copy, Debug)]
pub(super) struct Step {
    /// Where.
    pub(super) to: Carved,
    /// How.
    pub(super) come: Come,
}

/// The place of a loop a pass hangs on.
#[derive(Clone, Copy, Debug)]
struct Hook {
    /// The loop.
    parent: usize,
    /// Which side of it: the one from the place of this number to the next.
    side: usize,
    /// The share of the side.
    share: f64,
    /// Where.
    at: Point2,
}

/// A closed loop, its places in the order run, and what it hangs on; `None` for one gone down into.
#[derive(Clone, Debug)]
struct Loop {
    places: Vec<Carved>,
    hook: Option<Hook>,
}

/// A pass over a floor to hang.
pub(super) struct Hanging<'a, T: Copy> {
    /// Its places, closed; of one place for a dot. It is gone to and come back from at the first.
    pub(super) places: Vec<Carved>,
    /// The floor it stands in: every place of it is one the cone at the bottom may stand at.
    pub(super) floor: &'a Region<T>,
    /// The loops round that floor, by their numbers.
    pub(super) round: &'a [usize],
}

/// THE LOOPS OF A REGION, each by its number: the walls first, then the passes over its floor as they are hung.
pub(super) struct Loops {
    all: Vec<Loop>,
    bottom: f64,
}

/// Where a walk stands: on which loop, at which side, how many of the passes hung on the loop it has run.
struct Standing {
    on: usize,
    side: usize,
    run: usize,
}

impl Loops {
    /// The loops round the walls of a region alone, the floor `bottom` mm under the top.
    pub(super) fn of_walls(walls: Vec<Vec<Carved>>, bottom: f64) -> Loops {
        Loops { all: walls.into_iter().map(|places| Loop { places, hook: None }).collect(), bottom }
    }

    /// The numbers of the loops held.
    pub(super) fn numbers(&self) -> Vec<usize> {
        (0..self.all.len()).collect()
    }

    /// THE PASS `hanging` PUT IN, hung on the place of the loops round it nearest its first place, or left to be gone
    /// down into by itself where they all stand farther from it than the walls of its floor; its number, `None` for a
    /// pass of no place.
    pub(super) fn hang<T: Copy>(&mut self, hanging: Hanging<'_, T>) -> Option<usize> {
        let Hanging { places, floor, round } = hanging;
        let first = places.first()?.at;
        let clear = floor.distance_to(first).unwrap_or(0.0);
        let hook = self.nearest(round, first).filter(|hook| hook.at.distance(first) <= clear + LOOSE);
        self.all.push(Loop { places, hook });
        self.all.len().checked_sub(1)
    }

    /// The place at the bottom nearest `p` on the loops `round`: only a side with both its ends at the bottom, for on
    /// any other the cone stands over the floor.
    fn nearest(&self, round: &[usize], p: Point2) -> Option<Hook> {
        let deep = |carved: &Carved| carved.depth >= self.bottom - tol::WELD.mm;
        let mut best: Option<Hook> = None;
        for &parent in round {
            let Some(held) = self.all.get(parent) else { continue };
            let next = held.places.iter().cycle().skip(1);
            for (side, (from, to)) in held.places.iter().zip(next).enumerate() {
                if !(deep(from) && deep(to)) {
                    continue;
                }
                let share = Segment2 { from: from.at, to: to.at }.nearest_share(p);
                let at = from.at.lerp(to.at, share);
                if best.is_none_or(|best| at.distance(p) < best.at.distance(p)) {
                    best = Some(Hook { parent, side, share, at });
                }
            }
        }
        best
    }

    /// The passes hung on every loop, by its number, in the order the loop comes to them.
    fn hung(&self) -> Vec<Vec<usize>> {
        let mut hung: Vec<Vec<usize>> = vec![Vec::new(); self.all.len()];
        for (number, held) in self.all.iter().enumerate() {
            let Some(hook) = held.hook else { continue };
            if let Some(on) = hung.get_mut(hook.parent) {
                on.push(number);
            }
        }
        let along = |number: &usize| self.all.get(*number).and_then(|held| held.hook);
        for on in &mut hung {
            on.sort_by(|one, other| {
                let (Some(one), Some(other)) = (along(one), along(other)) else { return std::cmp::Ordering::Equal };
                one.side.cmp(&other.side).then(one.share.total_cmp(&other.share))
            });
        }
        hung
    }

    /// THE WALKS, one for every loop gone down into: round it and, where a pass hangs on it, across the floor to the
    /// pass, round that one the same way and back; each ends where it began.
    pub(super) fn walks(&self) -> Vec<Vec<Step>> {
        let hung = self.hung();
        let gone_into = self.all.iter().enumerate().filter(|(_, held)| held.hook.is_none());
        gone_into.map(|(number, _)| self.walk(number, &hung)).collect()
    }

    /// The walk from the loop `number` through all that hangs on it. The way back is kept on a list, not by a call
    /// within a call: the rings of a wide floor hang ten thousand deep.
    fn walk(&self, number: usize, hung: &[Vec<usize>]) -> Vec<Step> {
        let mut steps = Vec::new();
        let first = |on: usize| self.all.get(on).and_then(|held| held.places.first()).copied();
        steps.extend(first(number).map(|to| Step { to, come: Come::Along }));
        let mut way = vec![Standing { on: number, side: 0, run: 0 }];
        while let Some(here) = way.last_mut() {
            let Some(held) = self.all.get(here.on) else { break };
            let next = hung.get(here.on).and_then(|on| on.get(here.run)).copied();
            let hook = next.and_then(|next| self.all.get(next)).and_then(|held| held.hook);
            if let (Some(next), Some(hook)) = (next, hook.filter(|hook| hook.side == here.side)) {
                here.run += 1;
                steps.push(Step { to: self.at_bottom(hook.at), come: Come::Along });
                steps.extend(first(next).map(|to| Step { to, come: Come::Across }));
                way.push(Standing { on: next, side: 0, run: 0 });
            } else if here.side < held.places.len() {
                here.side += 1;
                let to = held.places.get(here.side).or(held.places.first());
                steps.extend(to.map(|to| Step { to: *to, come: Come::Along }));
            } else {
                steps.extend(held.hook.map(|hook| Step { to: self.at_bottom(hook.at), come: Come::Across }));
                way.pop();
            }
        }
        steps
    }

    /// The point of the cone at `at`, on the floor.
    fn at_bottom(&self, at: Point2) -> Carved {
        Carved { at, depth: self.bottom }
    }
}
