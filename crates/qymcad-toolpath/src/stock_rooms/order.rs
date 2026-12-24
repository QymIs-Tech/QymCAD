//! The order the rooms are cut in: a room after every one over it. The one job owned here: which rooms
//! stand over which, and the next one by the order asked.

use std::collections::HashMap;

use qymcad_math::{Box2, Length, Point2, Point3, Span3};

use super::{Node, RoomsRefusal};
use crate::adaptive::swept_at;
use crate::left::{BlockAsk, TILE};
use crate::{BlockLeft, Bottom, CutterSwept, PocketRefusal, RoughOrder, Sweep3, TilePlace};

/// Where a room stands: the place of its level in the order cut from the top, its box and where the cutter comes to it.
#[derive(Clone, Copy)]
pub(super) struct NodeAt {
    pub(super) level: usize,
    /// Its turn among the rooms near it ([`super::RoomAt`]).
    pub(super) turn: usize,
    pub(super) bounds: Box2,
    pub(super) begins: Option<Point2>,
}

/// Cells of the ground across the way two rooms are near each other by: those further apart by up to a fifth of it are
/// taken for near, which only orders more.
const CELLS_NEAR: f64 = 8.0;

/// The height of the ground no room is painted on; a painted cell is at zero.
const UNPAINTED: f64 = 1.0;

/// FOR EVERY ROOM, THOSE CUT RIGHT BEFORE IT whatever the order asked: of the rooms of an earlier turn whose cutter
/// passes within `near` of it, the last ones over each place. The ones before those are cut before them, so they are
/// not told. A room read off the stock as those left it meets no other material.
///
/// Every room is painted on one ground, half of `near` wider than it is, and finds there the rooms painted last: the
/// work is the sum of the rooms, where weighed pair by pair a thousand rooms of a relief are half a million pairs.
///
/// # Errors
///
/// [`RoomsRefusal::Stopped`] once `stopped`, asked at every room, says so.
pub(super) fn after(nodes: &[Node], near: Length, stopped: &dyn Fn() -> bool) -> Result<Vec<Vec<usize>>, RoomsRefusal> {
    let mut rows: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    let all = nodes.iter().fold(Box2::Empty, |all, node| all.union(node.at.bounds)).grown(near);
    let Box2::Spanned(all) = all else { return Ok(rows) };
    let span = Span3 { min: Point3::at(all.min, 0.0), max: Point3::at(all.max, UNPAINTED) };
    let ground = BlockLeft::whole(BlockAsk { span, cell: Length::mm(near.mm / CELLS_NEAR) })
        .map_err(|_| RoomsRefusal::Pocket(PocketRefusal::PieceNotLaid))?;
    // what is painted on every cell of the ground, by the place of its group; the first group is nothing
    let mut on: Vec<usize> = vec![0; ground.tiles().len() * TILE * TILE];
    let mut groups = vec![Group::default()];
    let mut turns: Vec<usize> = (0..nodes.len()).collect();
    turns.sort_by_key(|index| nodes.get(*index).map(|node| node.at.turn));
    for index in turns {
        if stopped() {
            return Err(RoomsRefusal::Stopped);
        }
        let Some(node) = nodes.get(index) else { continue };
        // the group a cell of each group it finds is painted with
        let mut over: HashMap<usize, usize> = HashMap::new();
        for TilePlace { number, place } in painted(&ground, node, near).lowered_from(&ground) {
            let Some(cell) = on.get_mut(number * TILE * TILE + place) else { continue };
            *cell = *over.entry(*cell).or_insert_with(|| {
                let next = groups.get(*cell).map(|under| under.painted_over(RoomPainted { index, turn: node.at.turn }));
                groups.extend(next);
                groups.len() - 1
            });
        }
        let mut before: Vec<usize> =
            over.values().filter_map(|group| groups.get(*group)).flat_map(|group| &group.before).copied().collect();
        before.sort_unstable();
        before.dedup();
        if let Some(row) = rows.get_mut(index) {
            *row = before;
        }
    }
    Ok(rows)
}

/// The rooms painted last on some cells of the ground.
#[derive(Default)]
struct Group {
    /// Their turn; `None` for no room.
    turn: Option<usize>,
    rooms: Vec<usize>,
    /// Those of the turn painted there before theirs.
    before: Vec<usize>,
}

/// A room painted over the ground.
#[derive(Clone, Copy)]
struct RoomPainted {
    /// Its place among the rooms.
    index: usize,
    turn: usize,
}

impl Group {
    /// The group of a cell of this one once `room` is painted over it: the rooms of one turn stand side by side.
    fn painted_over(&self, room: RoomPainted) -> Group {
        let RoomPainted { index, turn } = room;
        if self.turn == Some(turn) {
            let rooms = self.rooms.iter().copied().chain([index]).collect();
            return Group { turn: self.turn, rooms, before: self.before.clone() };
        }
        Group { turn: Some(turn), rooms: vec![index], before: self.rooms.clone() }
    }
}

/// `ground` with every cell that holds a place within half of `near` of the room of `node` at zero: the brush is wider
/// by half the diagonal of a cell, so two rooms `near` each other share the cell half way between them, however large
/// the cells of a wide ground are.
fn painted(ground: &BlockLeft, node: &Node, near: Length) -> BlockLeft {
    let mut painted = ground.clone();
    if let Box2::Spanned(over) = node.at.bounds {
        let _top = painted.sink(over, 0.0, |y| node.walls.region.runs_at(y));
    }
    let half_cell = ground.grid().cell().size() * std::f64::consts::FRAC_1_SQRT_2;
    let brush = CutterSwept { radius: Length::mm(near.mm / 2.0 + half_cell), bottom: Bottom::Flat };
    let strokes = node.walls.loops.iter().flatten().filter_map(|piece| swept_at(*piece, 0.0, brush));
    painted.cut_by_all(&strokes.collect::<Vec<Sweep3>>());
    painted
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
