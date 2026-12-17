//! The offset of a region bounded by an outer loop and holes: every loop laid toward the inside of the region, the
//! holes taken out of the outers. The one job owned here: loops told apart as regions with their holes - the answer
//! of a boolean, and loops given in any order by how deep each stands in the others - and a region shrunk by a
//! distance, as the regions it leaves: the rings a pocket is cleared along; and a contour made as wide as a stroke.

use std::cmp::Reverse;

use qymcad_math::{Length, tol};

use crate::arrange::Region;
use crate::boolean2::{Op, Operands, apply};
use crate::{Closure, Contour, Curve, LineJoints, MeetReach, Offset, OffsetRefusal, OffsetSide, TaggedEdge, Winding};

impl<T: Copy> Region<T> {
    /// THE REGION SHRUNK BY `distance`: every place of it standing at least `distance` from its outer loop and from its
    /// holes, as regions - the outer loop offset inwards and every hole outwards ([`Contour::offset_joined`], convex
    /// joints rounded, so the shrunk boundary keeps its distance round a corner), the holes taken out of the outers
    /// ([`apply`]), each hole of the answer given to the smallest outer that holds it whole. Empty where nothing is
    /// left. Every edge is a piece of an exact offset curve and carries the tag of the edge it is the offset of.
    ///
    /// # Errors
    ///
    /// [`OffsetRefusal::NotFinite`] for a distance below zero or not finite, or a curve not finite.
    pub fn shrunk(&self, distance: Length) -> Result<Vec<Region<T>>, OffsetRefusal> {
        // counter-clockwise, the inside of a loop is its left: the outer shrinks to its left, a hole grows to its right
        self.walls_moved(Offset { distance, side: OffsetSide::Left })
    }

    /// THE REGION GROWN BY `distance`: every place in it and every place no farther than that from it, as regions - the
    /// outer loop offset outwards and every hole inwards, a hole the growth fills gone; built as [`Region::shrunk`] is.
    ///
    /// # Errors
    ///
    /// [`OffsetRefusal::NotFinite`] for a distance below zero or not finite, or a curve not finite.
    pub fn grown(&self, distance: Length) -> Result<Vec<Region<T>>, OffsetRefusal> {
        self.walls_moved(Offset { distance, side: OffsetSide::Right })
    }

    /// The region with its outer loop, run counter-clockwise, offset `by` and its holes, run so too, to the other side.
    fn walls_moved(&self, by: Offset) -> Result<Vec<Region<T>>, OffsetRefusal> {
        let Offset { distance, side } = by;
        if !distance.mm.is_finite() || distance.mm < 0.0 {
            return Err(OffsetRefusal::NotFinite);
        }
        if distance.mm <= tol::SAME_POINT.mm {
            return Ok(vec![self.clone()]);
        }
        let Walls { outers, mut holes } = walls(&self.outer, by)?;
        for hole in &self.holes {
            holes.extend(laid(&hole.canonical(Winding::CounterClockwise), Offset { distance, side: side.other() })?);
        }
        Ok(cleared(Operands { first: &outers, second: &holes }))
    }

    /// WHAT THE REGION AND `other` BOTH COVER, as regions: the places inside both outer loops and in no hole of either.
    /// Every edge carries the tag of the edge it is a piece of.
    #[must_use]
    pub fn common(&self, other: &Region<T>) -> Vec<Region<T>> {
        let one = |region: &Region<T>| vec![region.outer.canonical(Winding::CounterClockwise)];
        let shared = apply(Operands { first: &one(self), second: &one(other) }, Op::Intersect);
        let holes: Vec<Contour<T>> = self.holes.iter().chain(&other.holes).cloned().collect();
        cleared(Operands { first: &shared, second: &holes })
    }
}

impl<T: Copy> Contour<T> {
    /// THE CONTOUR MADE AS WIDE AS A STROKE: every place within `half` of it, as the regions that covers - round at
    /// the ends of an open one and about its corners; a closed one is a band with what stands farther inside left
    /// out, and is to run round without crossing itself: one that does has no side that is its outside all the way,
    /// and what it covers is not all in the answer. Every edge of the answer carries the tag of the edge it runs
    /// beside.
    ///
    /// # Errors
    ///
    /// [`OffsetRefusal::NotFinite`] for a width below zero or not finite, or a curve not finite.
    pub fn widened(&self, half: Length) -> Result<Vec<Region<T>>, OffsetRefusal> {
        if !half.mm.is_finite() || half.mm <= tol::SAME_POINT.mm {
            return Err(OffsetRefusal::NotFinite);
        }
        let by = |side| Offset { distance: half, side };
        match self.closure() {
            Closure::Closed => {
                let Walls { outers, mut holes } = walls(self, by(OffsetSide::Right))?;
                holes.extend(laid(&self.canonical(Winding::CounterClockwise), by(OffsetSide::Left))?);
                Ok(cleared(Operands { first: &outers, second: &holes }))
            }
            // there and back it is a loop with nothing inside, and the side outside it runs along both its sides
            Closure::Open => {
                let back =
                    self.edges().iter().rev().map(|edge| TaggedEdge { curve: edge.curve.reversed(), tag: edge.tag });
                let there = self.edges().iter().cloned();
                let Ok(round) = Contour::new(there.chain(back).collect()) else { return Err(OffsetRefusal::NotFinite) };
                Ok(regions_of(laid(&round, by(OffsetSide::Right))?))
            }
        }
    }
}

/// The walls of what a loop moved bounds.
struct Walls<T: Copy> {
    /// Those round it.
    outers: Vec<Contour<T>>,
    /// Those of the places it closes round and does not reach.
    holes: Vec<Contour<T>>,
}

/// The walls of the closed `contour`, run counter-clockwise, offset `by`: grown round a place it does not reach, it
/// gives the wall of that place too, run clockwise.
fn walls<T: Copy>(contour: &Contour<T>, by: Offset) -> Result<Walls<T>, OffsetRefusal> {
    let round = laid(&contour.canonical(Winding::CounterClockwise), by)?;
    let (outers, holes) = round.into_iter().partition(|one| one.signed_area() > 0.0);
    Ok(Walls { outers, holes })
}

/// The loops of `contour` offset `by`; none where it collapses.
fn laid<T: Copy>(contour: &Contour<T>, by: Offset) -> Result<Vec<Contour<T>>, OffsetRefusal> {
    match contour.offset_joined(by, LineJoints::Rounded) {
        Ok(loops) => Ok(loops),
        Err(OffsetRefusal::CollapsesToNothing | OffsetRefusal::PastRadius { .. }) => Ok(Vec::new()),
        Err(cause @ OffsetRefusal::NotFinite) => Err(cause),
    }
}

/// What the loops `second` of `sides`, free to overlap each other, leave of its outlines `first`, as regions.
///
/// They are joined first: overlapping ones taken out one by one left a piece of one inside the other on the answer (two
/// islands 1 mm round, 29 mm apart, grown by 15.9). Joined, they may close round a place none of them covers - the
/// middle of four islands at the corners of a square - and a boolean takes each loop as covered whole, so such a place
/// is cleared by itself, of the loops that reach into it: a loop joined after the place was closed round may.
fn cleared<T: Copy>(sides: Operands<'_, T>) -> Vec<Region<T>> {
    let Operands { first: outers, second: grown } = sides;
    let joined = apply(Operands { first: grown, second: &[] }, Op::Union);
    let covered: Vec<Contour<T>> = joined.iter().filter(|one| one.signed_area() > 0.0).cloned().collect();
    let mut regions = regions_of(apply(Operands { first: outers, second: &covered }, Op::Subtract));
    for place in joined.iter().filter(|one| one.signed_area() <= 0.0) {
        let place = std::slice::from_ref(place);
        // a loop the place is bounded by runs along it and covers none of it: less than a strip as wide as two points
        // that are one
        let nothing = tol::WELD.mm * place.iter().map(Contour::length).sum::<f64>();
        let reaches = |one: &&Contour<T>| {
            let sides = Operands { first: std::slice::from_ref(*one), second: place };
            place.iter().any(|place| one.bounds().meets(place.bounds())) && shared_area(sides) > nothing
        };
        let reaching: Vec<Contour<T>> = grown.iter().filter(reaches).cloned().collect();
        // the loops that close round the place do not reach into it, so fewer are left every time
        if reaching.len() < grown.len() {
            let within = apply(Operands { first: outers, second: place }, Op::Intersect);
            regions.extend(cleared(Operands { first: &within, second: &reaching }));
        }
    }
    regions
}

/// The area the two sides of `sides` both cover.
fn shared_area<T: Copy>(sides: Operands<'_, T>) -> f64 {
    apply(sides, Op::Intersect).iter().map(Contour::signed_area).sum()
}

/// The loops of a boolean's answer - its outers counter-clockwise, its holes clockwise - as regions: each hole turned
/// counter-clockwise, as a [`Region`] keeps it, and given to the smallest outer holding it whole.
fn regions_of<T: Copy>(loops: Vec<Contour<T>>) -> Vec<Region<T>> {
    let mut outers: Vec<Contour<T>> = Vec::new();
    let mut holes: Vec<Contour<T>> = Vec::new();
    for found in loops {
        if found.signed_area() > 0.0 {
            outers.push(found);
        } else {
            holes.push(found.canonical(Winding::CounterClockwise));
        }
    }
    let owners: Vec<Option<usize>> = holes.iter().map(|hole| hole.smallest_holder(&outers)).collect();
    let mut regions: Vec<Region<T>> = outers.into_iter().map(|outer| Region { outer, holes: Vec::new() }).collect();
    for (hole, owner) in holes.into_iter().zip(owners) {
        // a hole no outer holds would be a fault of the boolean: the probe of this door finds it
        if let Some(region) = owner.and_then(|at| regions.get_mut(at)) {
            region.holes.push(hole);
        }
    }
    regions
}

/// Why loops bound no regions by how deep they stand in each other ([`regions_by_depth`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoopsRefusal {
    /// A loop is not closed.
    Open,
    /// Two loops cross: each covers a piece the other does not and a piece they share.
    Crossing,
}

/// How two loops stand to each other.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Standing {
    /// They share no area, though they may touch.
    Apart,
    /// The smaller lies in the larger.
    Holds,
    /// The larger lies in the smaller, as two of nearly one area may.
    Held,
    /// They bound the same area.
    Same,
    /// They share a piece of each.
    Crossing,
}

/// Two loops asked how they stand to each other.
#[derive(Clone, Copy)]
struct LoopPair<'a, T: Copy> {
    /// The larger by area, or as large.
    larger: &'a Contour<T>,
    /// The other.
    smaller: &'a Contour<T>,
}

impl<T: Copy> LoopPair<'_, T> {
    /// How the smaller stands to the larger where their edges nowhere meet: in it or apart. `None` where they meet,
    /// bound nearly one area - a circle on top of itself meets itself nowhere - or stand neither way for certain.
    fn standing_clear(self) -> Option<Standing> {
        let LoopPair { larger, smaller } = self;
        let alike = (larger.signed_area().abs() - smaller.signed_area().abs()).abs() <= tol::WELD.mm * smaller.length();
        let touching = |a: &Curve, b: &Curve| a.bounds().meets(b.bounds()) && !a.meet(b, MeetReach::Touch).is_empty();
        let touched = || larger.edges().iter().any(|a| smaller.edges().iter().any(|b| touching(&a.curve, &b.curve)));
        if alike || touched() {
            return None;
        }
        if larger.holds_whole(smaller) {
            return Some(Standing::Holds);
        }
        let first = smaller.edges().first().map(|edge| edge.curve.at(0.0))?;
        (!larger.contains(first)).then_some(Standing::Apart)
    }

    /// How the larger stands to the smaller: by the edges where they nowhere meet ([`LoopPair::standing_clear`]), else
    /// by the area they share - a loop touching the one round it from inside is held by it, two side by side with a
    /// common side are apart. The boolean is kept for the pairs that touch: the letters of a phrase stand clear of each
    /// other.
    fn standing(self) -> Standing {
        let LoopPair { larger, smaller } = self;
        if !larger.bounds().meets(smaller.bounds()) {
            return Standing::Apart;
        }
        if let Some(clear) = self.standing_clear() {
            return clear;
        }
        let operands = Operands { first: std::slice::from_ref(larger), second: std::slice::from_ref(smaller) };
        let shared = shared_area(operands);
        // a strip as wide as two points that are one, along the shorter of the two loops
        let nothing = tol::WELD.mm * larger.length().min(smaller.length());
        let whole = |of: &Contour<T>| (of.signed_area().abs() - shared).abs() <= nothing;
        match (shared <= nothing, whole(larger), whole(smaller)) {
            (true, _, _) => Standing::Apart,
            (false, true, true) => Standing::Same,
            (false, false, true) => Standing::Holds,
            (false, true, false) => Standing::Held,
            (false, false, false) => Standing::Crossing,
        }
    }
}

/// THE REGIONS LOOPS BOUND BY HOW DEEP EACH STANDS IN THE OTHERS, whatever order and way round they come in: a loop
/// in none or in an even count of the others is the outline of a region, one in an odd count a hole of the loop right
/// round it - the letters of a text with their holes, an island and a pocket in that island alike. A region standing
/// in the hole of another comes before it, the deepest first - cut in that order a piece is cut while what it stands
/// in holds it - and those as deep in the order of their outlines; each loop turned counter-clockwise as a [`Region`]
/// keeps it. Two loops that touch are told apart by the area they share; the same loop given twice bounds one region.
///
/// # Errors
///
/// [`LoopsRefusal::Open`] for a loop not closed, [`LoopsRefusal::Crossing`] for two that cross: neither is a hole of
/// the other, and which piece is material nothing says.
pub fn regions_by_depth<T: Copy>(loops: &[Contour<T>]) -> Result<Vec<Region<T>>, LoopsRefusal> {
    if loops.iter().any(|one| one.closure() == Closure::Open) {
        return Err(LoopsRefusal::Open);
    }
    // the larger first: whatever holds a loop stands before it
    let mut order: Vec<usize> = (0..loops.len()).collect();
    let size = |at: usize| loops.get(at).map_or(0.0, |one| one.signed_area().abs());
    order.sort_by(|a, b| size(*b).total_cmp(&size(*a)));
    let mut placed: Vec<Placed<'_, T>> = Vec::with_capacity(loops.len());
    for at in order {
        let Some(own) = loops.get(at) else { continue };
        let mut holders: Vec<usize> = Vec::new();
        let mut twice = false;
        for (place, larger) in placed.iter().enumerate() {
            match (LoopPair { larger: larger.own, smaller: own }).standing() {
                Standing::Apart => {}
                Standing::Crossing => return Err(LoopsRefusal::Crossing),
                Standing::Same | Standing::Held => twice = true,
                Standing::Holds => holders.push(place),
            }
        }
        if !twice {
            // of those round it the last placed is the smallest
            placed.push(Placed { at, own, depth: holders.len(), holder: holders.last().copied() });
        }
    }
    Ok(regions_placed(&placed))
}

/// The regions the loops `placed` bound, the deepest first, those as deep in the order they were given.
fn regions_placed<T: Copy>(placed: &[Placed<'_, T>]) -> Vec<Region<T>> {
    let outline = |one: &Placed<'_, T>| one.depth.is_multiple_of(2);
    let turned = |one: &Placed<'_, T>| one.own.canonical(Winding::CounterClockwise);
    let mut regions: Vec<RegionPlaced<T>> = Vec::new();
    for (place, one) in placed.iter().enumerate().filter(|(_, one)| outline(one)) {
        let inner = placed.iter().filter(|hole| !outline(hole) && hole.holder == Some(place));
        let region = Region { outer: turned(one), holes: inner.map(turned).collect() };
        regions.push(RegionPlaced { order: RegionOrder { depth: Reverse(one.depth), at: one.at }, region });
    }
    regions.sort_by_key(|one| one.order);
    regions.into_iter().map(|one| one.region).collect()
}

/// A loop told how it stands in those larger.
struct Placed<'a, T: Copy> {
    /// Its place in the list given.
    at: usize,
    own: &'a Contour<T>,
    /// How many loops it stands in.
    depth: usize,
    /// The smallest of them, by its place among those placed.
    holder: Option<usize>,
}

/// Where a region comes among the others: the deeper first, then by the place of its outline in the list given.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct RegionOrder {
    depth: Reverse<usize>,
    at: usize,
}

/// A region and where it comes.
struct RegionPlaced<T: Copy> {
    order: RegionOrder,
    region: Region<T>,
}
