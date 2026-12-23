//! The order the rooms are cut in: a room after every one over it. The one job owned here: which rooms
//! stand over which, and the next one by the order asked.

use qymcad_curve2::Contour;
use qymcad_curve2::arrange::Region;
use qymcad_math::{Box2, Length, Point2};

use super::{Node, RoomsRefusal};
use crate::RoughOrder;
use crate::flats::{CoverAsk, covered_from};

/// Where a room stands: the place of its level in the order cut from the top, its box and where the cutter comes to it.
#[derive(Clone, Copy)]
pub(super) struct NodeAt {
    pub(super) level: usize,
    /// Its turn among the rooms near it ([`super::RoomAt`]).
    pub(super) turn: usize,
    pub(super) bounds: Box2,
    pub(super) begins: Option<Point2>,
}

/// FOR EVERY ROOM, THOSE CUT BEFORE IT whatever the order asked: the rooms of a turn before its own whose cutter
/// passes within `near` of it. A room read off the stock as those left it meets no other material.
///
/// # Errors
///
/// [`RoomsRefusal::Stopped`] once `stopped`, asked at every room, says so: a thousand rooms are half a million pairs.
pub(super) fn after(nodes: &[Node], near: Length, stopped: &dyn Fn() -> bool) -> Result<Vec<Vec<usize>>, RoomsRefusal> {
    let beside = |pair: Pair<'_>| pair.one.at.bounds.grown(near).meets(pair.other.at.bounds) && pair.meets(near);
    let row = |node: &Node| {
        if stopped() {
            return Err(RoomsRefusal::Stopped);
        }
        let before = nodes.iter().enumerate().filter(|(_, other)| other.at.turn < node.at.turn);
        Ok(before.filter(|(_, other)| beside(Pair { one: node, other })).map(|(index, _)| index).collect())
    };
    nodes.iter().map(row).collect()
}

/// Two rooms weighed against each other.
#[derive(Clone, Copy)]
struct Pair<'a> {
    one: &'a Node,
    other: &'a Node,
}

impl Pair<'_> {
    /// Whether they stand within `near` of each other: a corner of one as near the other, or a piece they share.
    fn meets(self, near: Length) -> bool {
        let regions = [&self.one.walls.region, &self.other.walls.region];
        let corner = |[of, to]: [&Region<()>; 2]| {
            let walls = std::iter::once(&of.outer).chain(&of.holes);
            let mut corners = walls.flat_map(Contour::edges).map(|edge| edge.curve.at(0.0));
            corners.any(|p| covered_from(std::slice::from_ref(to), CoverAsk { p, reach: near.mm }))
        };
        let [one, other] = regions;
        corner([one, other]) || corner([other, one]) || !one.common(other).is_empty()
    }
}

/// THE ROOMS GIVEN OUT ONE BY ONE, each once every room before it is out: of those that may go, by region the deepest,
/// by depth the highest, and of one level the nearest.
pub(super) struct InOrder<'a> {
    places: &'a [NodeAt],
    after: Vec<Vec<usize>>,
    order: RoughOrder,
    out: Vec<bool>,
}

impl<'a> InOrder<'a> {
    /// The rooms `places`, each after those of its row of `after`.
    pub(super) fn new(places: &'a [NodeAt], after: Vec<Vec<usize>>, order: RoughOrder) -> InOrder<'a> {
        InOrder { places, after, order, out: vec![false; places.len()] }
    }

    /// The next room for a cutter standing at `from`; `None` once all are out.
    pub(super) fn next(&mut self, from: Option<Point2>) -> Option<usize> {
        let is_out = |index: &usize| self.out.get(*index).copied().unwrap_or(true);
        let ready = |index: &usize| !is_out(index) && self.after.get(*index).is_some_and(|row| row.iter().all(is_out));
        let off = |place: &NodeAt| match (from, place.begins) {
            (Some(from), Some(to)) => from.distance(to),
            (Some(_), None) | (None, _) => 0.0,
        };
        let next = (0..self.places.len()).filter(ready).min_by(|one, other| {
            let (Some(first), Some(second)) = (self.places.get(*one), self.places.get(*other)) else {
                return one.cmp(other);
            };
            let level = match self.order {
                RoughOrder::ByRegion => second.level.cmp(&first.level),
                RoughOrder::ByDepth => first.level.cmp(&second.level),
            };
            level.then(off(first).total_cmp(&off(second)))
        })?;
        if let Some(out) = self.out.get_mut(next) {
            *out = true;
        }
        Some(next)
    }
}
