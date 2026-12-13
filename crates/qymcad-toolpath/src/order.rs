//! The order a cutter visits points in: the nearest point first from where it stands, then passes of 2-opt until no
//! exchange of two legs shortens the way. The one job owned here: places -> the order of the shortest way found. Ties
//! go to the lower X, then the lower Y, so the order is the same whatever order the places came in.

use std::cmp::Ordering;

use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Point2, tol};

/// The most passes of 2-opt: each pass weighs every exchange of two legs once (n^2 / 2) and makes every one that
/// shortens the way as it meets it. 200 holes scattered on a plate settle in 4 passes and 2000 in 7 (14 million
/// exchanges weighed, measured by the probe of the drilling); the cap holds the work of a pathological input to 64
/// passes.
const MOST_PASSES: usize = 64;

/// THE ORDER OF `places` by the shortest way found from `from`: the places of the slice, each once, in the order
/// visited. The way is open: it ends at the last place.
#[must_use]
pub fn shortest_order(places: &[Point2], from: Point2) -> Vec<usize> {
    let mut order = nearest_first(places, from);
    for _ in 0..MOST_PASSES {
        if !two_opt_pass(places, from, &mut order) {
            break;
        }
    }
    order
}

/// The way of `order` from `from` through `places`: the sum of its legs.
#[must_use]
pub fn way_length(places: &[Point2], from: Point2, order: &[usize]) -> f64 {
    let mut here = from;
    let mut length = 0.0;
    for place in order {
        if let Some(next) = places.get(*place) {
            length += here.distance(*next);
            here = *next;
        }
    }
    length
}

/// Two places of a slice weighed against each other.
#[derive(Clone, Copy, Debug)]
struct Pair {
    first: usize,
    second: usize,
}

/// Which place of `pair` goes first when they stand as far: the lower X, then Y, then the lower place.
fn before(places: &[Point2], pair: Pair) -> Ordering {
    let Pair { first, second } = pair;
    match (places.get(first), places.get(second)) {
        (Some(a), Some(b)) => a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)).then(first.cmp(&second)),
        _ => first.cmp(&second),
    }
}

/// The places visited nearest first from `from`.
fn nearest_first(places: &[Point2], from: Point2) -> Vec<usize> {
    let mut left: Vec<usize> = (0..places.len()).collect();
    let mut order = Vec::with_capacity(places.len());
    let mut here = from;
    while !left.is_empty() {
        let distance = |place: usize| places.get(place).map_or(f64::INFINITY, |p| p.distance(here));
        let nearest = left.iter().enumerate().min_by(|a, b| {
            let first = *a.1;
            let second = *b.1;
            distance(first).total_cmp(&distance(second)).then(before(places, Pair { first, second }))
        });
        let Some(slot) = nearest.map(|(slot, _)| slot) else { break };
        let next = left.swap_remove(slot);
        here = places.get(next).copied().unwrap_or(here);
        order.push(next);
    }
    order
}

/// One pass of 2-opt over the open way from `from`: every exchange of two legs weighed once, each that shortens the way
/// by more than [`tol::HELD`] made as it is met - the stretch between them turned round; whether one was made.
fn two_opt_pass(places: &[Point2], from: Point2, order: &mut [usize]) -> bool {
    let count = order.len();
    let mut shortened = false;
    for first in 0..count {
        for last in (first + 1)..count {
            if shortens(Legs { places, from, order, first, last }) {
                if let Some(stretch) = order.get_mut(first..=last) {
                    stretch.reverse();
                }
                shortened = true;
            }
        }
        did(WorkKind::LegsWeighed, count.saturating_sub(first + 1));
    }
    shortened
}

/// Two legs of a way weighed for an exchange: the leg into the slot `first` and the leg out of the slot `last`.
#[derive(Clone, Copy)]
struct Legs<'a> {
    places: &'a [Point2],
    from: Point2,
    order: &'a [usize],
    first: usize,
    last: usize,
}

/// Whether turning the stretch `first..=last` round shortens the way by more than [`tol::HELD`].
fn shortens(legs: Legs<'_>) -> bool {
    let Legs { places, from, order, first, last } = legs;
    let at = |slot: usize| order.get(slot).and_then(|place| places.get(*place)).copied();
    // the leg into the slot `first`: from the place before it, or from where the cutter stands
    let into = if first == 0 { Some(from) } else { at(first - 1) };
    let (Some(a), Some(b), Some(c)) = (into, at(first), at(last)) else { return false };
    // the way is open: no leg leaves the last place
    let after = at(last + 1);
    let old = a.distance(b) + after.map_or(0.0, |d| c.distance(d));
    let new = a.distance(c) + after.map_or(0.0, |d| b.distance(d));
    new + tol::HELD.mm < old
}
