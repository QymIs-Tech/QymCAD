//! THE SHORTEST BORDER BETWEEN TWO SIDES over places either side may hold: the least cut of a graph, by the greatest
//! flow through it (Dinic's algorithm: the shortest ways from the first side to the second filled level by level).

use std::collections::VecDeque;

use crate::{Stop, Stopped, heard, heard_at};

/// Two places side by side, and how long the border between them is where they fall on different sides.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Link {
    pub(crate) one: usize,
    pub(crate) other: usize,
    pub(crate) length: f64,
}

/// How long a border a place has with what each side holds for good.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Held {
    pub(crate) by_first: f64,
    pub(crate) by_second: f64,
}

/// The side a place falls on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    First,
    Second,
}

/// What is left of a flow under this share of the longest link is none: the rounding of the sums.
const NONE_LEFT: f64 = 1e-12;

/// A way from a place to another and the room left in it; the way back is the next odd or even one.
struct Way {
    to: usize,
    room: f64,
}

/// The graph of the ways: the places, then the first side, then the second.
struct Flow {
    ways: Vec<Way>,
    from: Vec<Vec<usize>>,
    first: usize,
    second: usize,
    none: f64,
}

/// The side of every one of the places `held`, the border between the sides - over `links` and the borders `held` -
/// as short as it can be. Of borders of one length the one nearest what the first side holds. `Err(Stopped)` when
/// `stop` said so, asked at every level filled and within it.
pub(crate) fn sides(held: &[Held], links: &[Link], stop: &dyn Stop) -> Result<Vec<Side>, Stopped> {
    let mut flow = Flow::of(held, links);
    loop {
        heard(stop)?;
        let level = flow.reached();
        if level.get(flow.second).copied().flatten().is_none() {
            let side = |at: &Option<usize>| if at.is_some() { Side::First } else { Side::Second };
            return Ok(level.iter().take(held.len()).map(side).collect());
        }
        flow.fill(&level, stop)?;
    }
}

impl Flow {
    fn of(held: &[Held], links: &[Link]) -> Flow {
        let first = held.len();
        let second = first + 1;
        let longest = links.iter().map(|l| l.length).chain(held.iter().map(|h| h.by_first.max(h.by_second)));
        let none = longest.fold(0.0, f64::max) * NONE_LEFT;
        let mut flow = Flow { ways: Vec::new(), from: vec![Vec::new(); held.len() + 2], first, second, none };
        for (place, held) in held.iter().enumerate() {
            flow.join(Link { one: first, other: place, length: held.by_first });
            flow.join(Link { one: place, other: second, length: held.by_second });
        }
        for link in links {
            flow.join(*link);
        }
        flow
    }

    /// The two ways of a link, each the way back of the other.
    fn join(&mut self, link: Link) {
        let Link { one, other, length } = link;
        if length <= self.none {
            return;
        }
        for way in [Link { one, other, length }, Link { one: other, other: one, length }] {
            if let Some(ways) = self.from.get_mut(way.one) {
                ways.push(self.ways.len());
            }
            self.ways.push(Way { to: way.other, room: length });
        }
    }

    /// The ways out of `place` with room left, by their numbers.
    fn open(&self, place: usize) -> impl Iterator<Item = usize> + '_ {
        let ways = self.from.get(place).map_or(&[][..], Vec::as_slice);
        ways.iter().copied().filter(|&w| self.ways.get(w).is_some_and(|way| way.room > self.none))
    }

    /// How far every place stands from the first side by ways with room; none for a place not reached.
    fn reached(&self) -> Vec<Option<usize>> {
        let mut level: Vec<Option<usize>> = vec![None; self.from.len()];
        let mut ahead = VecDeque::from([self.first]);
        if let Some(slot) = level.get_mut(self.first) {
            *slot = Some(0);
        }
        while let Some(place) = ahead.pop_front() {
            let next = level.get(place).copied().flatten().map(|at| at + 1);
            for way in self.open(place) {
                let Some(to) = self.ways.get(way).map(|way| way.to) else { continue };
                if let Some(slot @ None) = level.get_mut(to) {
                    *slot = next;
                    ahead.push_back(to);
                }
            }
        }
        level
    }

    /// The greatest flow over the ways going one level up at a time: a way is walked from the first side as far as it
    /// goes, filled when it comes to the second, stepped back from a place with no way on.
    fn fill(&mut self, level: &[Option<usize>], stop: &dyn Stop) -> Result<(), Stopped> {
        let mut tried = vec![0_usize; self.from.len()];
        let mut walked: Vec<usize> = Vec::new();
        let mut steps = 0;
        loop {
            heard_at(stop, steps)?;
            steps += 1;
            let here = walked.last().and_then(|&w| self.ways.get(w)).map_or(self.first, |way| way.to);
            if here == self.second {
                let room = |w: &usize| self.ways.get(*w).map_or(0.0, |way| way.room);
                let least = walked.iter().map(room).fold(f64::INFINITY, f64::min);
                for &w in &walked {
                    if let Some(way) = self.ways.get_mut(w) {
                        way.room -= least;
                    }
                    if let Some(back) = self.ways.get_mut(w ^ 1) {
                        back.room += least;
                    }
                }
                // back to the start of the first way filled
                let full = walked.iter().position(|w| self.ways.get(*w).is_none_or(|way| way.room <= self.none));
                walked.truncate(full.unwrap_or(0));
                continue;
            }
            let up = level.get(here).copied().flatten().map(|at| at + 1);
            let goes = |w: usize| {
                self.ways.get(w).is_some_and(|way| way.room > self.none && level.get(way.to).copied().flatten() == up)
            };
            let ways = self.from.get(here).map_or(&[][..], Vec::as_slice);
            let from = tried.get(here).copied().unwrap_or(ways.len());
            let on = (from..ways.len()).find(|&k| ways.get(k).is_some_and(|&w| goes(w)));
            if let Some(slot) = tried.get_mut(here) {
                *slot = on.unwrap_or(ways.len());
            }
            if let Some(&way) = on.and_then(|k| ways.get(k)) {
                walked.push(way);
                continue;
            }
            // no way on from here: the way that came is not tried again
            let Some(came) = walked.pop() else { return Ok(()) };
            let before = self.ways.get(came ^ 1).map_or(self.first, |back| back.to);
            if let Some(slot) = tried.get_mut(before) {
                *slot += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests;
