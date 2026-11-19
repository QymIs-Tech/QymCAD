//! The corners a set of picked curves makes ([`corner_pairs`]): the pairing a corner tool shows before Apply and the
//! request of several corners cuts ([`crate::CornerSet::Curves`]), one rule for both.
//!
//! The curves are taken in the order they were picked, a curve picked twice once, a construction curve not at all (the
//! diagonal of a rectangle ends at its corners and is no side of one). At each point a picked curve ends at, the picked
//! curves ending there are paired two at a time in that order: where two meet there is one corner, three lines of a
//! triangle make its three corners, and at a point where four meet (a cross of lines) the first is paired with the
//! second and the third with the fourth, so one place is never rounded twice; a curve left over waits for another one
//! picked beside it. A pair that leaves its point along one straight (a joint of 180 deg) makes no corner: it is passed
//! over and named, so the person sees which joint was left sharp and why.

use qymcad_doc::{EntityRec, EntityUse, Id, SketchPointRec, SketchRec};
use qymcad_phrase::{Arg, Phrase, key};

use super::corner::{Corner, turned};
use super::geometry::ends_of;

/// One corner a pair of picked curves makes: the point both end at and the two curves, in the order picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CornerPair {
    /// The point both curves end at.
    pub point: Id<SketchPointRec>,
    /// The curve picked first.
    pub first: Id<EntityRec>,
    /// The curve picked second.
    pub second: Id<EntityRec>,
}

/// The corners a set of picked curves makes, and the joints passed over.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CornerPairs {
    /// The corners, in the order their first curve was picked.
    pub corners: Vec<CornerPair>,
    /// The points where a pair joins along one straight: no corner, passed over.
    pub straight: Vec<Id<SketchPointRec>>,
}

impl CornerPairs {
    /// What is said of the joints passed over, when there are any: how many were left sharp because their two curves
    /// run on along one straight.
    #[must_use]
    pub fn passed_over(&self) -> Option<Phrase> {
        (!self.straight.is_empty())
            .then(|| Phrase::new(key!("sketch-corner-straight-passed")).with("count", Arg::count(self.straight.len())))
    }
}

/// The corners the curves `picked` of `sketch` make, paired in the order they were picked (see the module
/// documentation). THE door for the pairing: the tool's preview and the request read it alike.
#[must_use]
pub fn corner_pairs(sketch: &SketchRec, picked: &[Id<EntityRec>]) -> CornerPairs {
    let mut set: Vec<Id<EntityRec>> = Vec::new();
    for curve in picked {
        let drawn = sketch.entities.get(*curve).is_some_and(|e| e.usage == EntityUse::Geometry);
        if drawn && !set.contains(curve) {
            set.push(*curve);
        }
    }
    let ends_at = |curve: Id<EntityRec>, point: Id<SketchPointRec>| {
        sketch.entities.get(curve).and_then(|e| ends_of(&e.kind)).is_some_and(|e| e.start == point || e.end == point)
    };
    let mut out = CornerPairs::default();
    let mut seen: Vec<Id<SketchPointRec>> = Vec::new();
    for curve in &set {
        let Some(ends) = sketch.entities.get(*curve).and_then(|e| ends_of(&e.kind)) else {
            continue;
        };
        for point in [ends.start, ends.end] {
            if seen.contains(&point) {
                continue;
            }
            seen.push(point);
            let here: Vec<Id<EntityRec>> = set.iter().copied().filter(|c| ends_at(*c, point)).collect();
            for [first, second] in here.as_chunks::<2>().0 {
                let corner = Corner { point, first: *first, second: *second };
                match turned(sketch, corner) {
                    Some(_) => out.corners.push(CornerPair { point, first: *first, second: *second }),
                    None => out.straight.push(point),
                }
            }
        }
    }
    out
}
