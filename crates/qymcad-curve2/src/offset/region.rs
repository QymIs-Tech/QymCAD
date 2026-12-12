//! The offset of a region bounded by an outer loop and holes: every loop laid toward the inside of the region, the
//! holes taken out of the outers. The one job owned here: a region shrunk by a distance, as the regions it leaves - the
//! rings a pocket is cleared along.

use qymcad_math::{Length, tol};

use crate::arrange::Region;
use crate::boolean2::{Op, Operands, apply};
use crate::{Contour, LineJoints, Offset, OffsetRefusal, OffsetSide, Winding};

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
        if !distance.mm.is_finite() || distance.mm < 0.0 {
            return Err(OffsetRefusal::NotFinite);
        }
        if distance.mm <= tol::SAME_POINT.mm {
            return Ok(vec![self.clone()]);
        }
        let by = |side| Offset { distance, side };
        // counter-clockwise, the inside of a loop is its left: the outer shrinks to its left, a hole grows to its right
        let outers = laid(&self.outer.canonical(Winding::CounterClockwise), by(OffsetSide::Left))?;
        let mut grown = Vec::new();
        for hole in &self.holes {
            grown.extend(laid(&hole.canonical(Winding::CounterClockwise), by(OffsetSide::Right))?);
        }
        // the holes grown are joined first: grown holes that overlap, taken out as they were, left a piece of one
        // inside the other on the answer (two islands 1 mm round, 29 mm apart, grown by 15.9); and a subtraction takes
        // every loop of its first side as a region of its own, so the holes cannot be taken out one by one either
        let holes = apply(Operands { first: &grown, second: &[] }, Op::Union);
        let answer = apply(Operands { first: &outers, second: &holes }, Op::Subtract);
        Ok(regions_of(answer))
    }
}

/// The loops of `contour` offset `by`; none where it collapses.
fn laid<T: Copy>(contour: &Contour<T>, by: Offset) -> Result<Vec<Contour<T>>, OffsetRefusal> {
    match contour.offset_joined(by, LineJoints::Rounded) {
        Ok(loops) => Ok(loops),
        Err(OffsetRefusal::CollapsesToNothing | OffsetRefusal::PastRadius { .. }) => Ok(Vec::new()),
        Err(cause @ OffsetRefusal::NotFinite) => Err(cause),
    }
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
