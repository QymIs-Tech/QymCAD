//! THE GROUPS OF THE CURVES OF A DRAWING FOUND AGAIN AND AGAIN: the boxes of reach of the curves kept on a grid from
//! pass to pass, each curve known by its tag and the bits of its numbers. A curve gone, changed or added changes the
//! groups it stood in and those its new box meets; those are joined again from the neighbours of their curves, and
//! every other group stands as it was - the boxes of its curves met nothing new, so it is the group a pass over every
//! pair of boxes finds. The neighbours of a curve are kept with it, so a group joined again, and the cut of it, try no
//! pair twice. A change of the weld or the touch distance of the whole drawing lays every box again.

use rustc_hash::{FxHashMap, FxHashSet};

use qymcad_math::{Box2, Groups, Joined, Length};

use super::super::TaggedCurve;
use super::super::boxes::{BoxGrid, BoxPair, Boxes, boxes_meet, typical_side};
use super::super::cut::reach_box;
use super::super::worked::{Numbers, Worked};
use super::{curve_bits, hash_of};

/// The boxes and the groups of the curves of the last pass.
#[derive(Clone, Debug)]
pub(super) struct Grouping<T> {
    /// What the boxes were laid with: the bits of the weld and of the touch distance.
    laid: Option<LaidWith>,
    grid: BoxGrid<u64>,
    /// Every curve known, by the hash of its bits.
    known: FxHashMap<u64, Vec<Known<T>>>,
    /// The box and the group of every curve known, by its number.
    held: FxHashMap<u64, Held>,
    /// The curves whose boxes of reach meet the box of each curve known, told both ways. A line moved in a grid of 128
    /// by 128 tried the 64 770 pairs of its group again, twice over.
    beside: FxHashMap<u64, FxHashSet<u64>>,
    /// The curves of every group, by the group's number.
    members: FxHashMap<u64, Vec<u64>>,
    next: u64,
    /// What is worked out of the curves known: it goes with them.
    pub(super) worked: Worked,
    /// The curves whose groups the last pass joined again, where it kept the others; `None` where it joined every
    /// group again.
    rejoined: Option<FxHashSet<u64>>,
}

impl<T> Default for Grouping<T> {
    fn default() -> Grouping<T> {
        Grouping {
            laid: None,
            grid: BoxGrid::new(Length::mm(1.0)),
            known: FxHashMap::default(),
            held: FxHashMap::default(),
            beside: FxHashMap::default(),
            members: FxHashMap::default(),
            next: 0,
            worked: Worked::default(),
            rejoined: None,
        }
    }
}

/// The bits of the weld and of the touch distance the boxes were laid with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LaidWith {
    tolerance: u64,
    touch: u64,
}

/// A curve of this pass not known before: its place, the bits of its numbers and their hash.
struct Added {
    place: usize,
    bits: Vec<u64>,
    hash: u64,
}

/// The curves of a pass against those known.
struct Recognised {
    /// The number of the curve known at each place; `None` for one not known before.
    numbers: Vec<Option<u64>>,
    added: Vec<Added>,
    /// The numbers of the curves known that the pass does not hold.
    gone: Vec<u64>,
}

/// A curve known: its tag, the bits of its numbers and its number.
#[derive(Clone, Debug)]
struct Known<T> {
    tag: T,
    bits: Vec<u64>,
    number: u64,
}

/// The box of reach of a curve known and the number of its group.
#[derive(Clone, Copy, Debug)]
struct Held {
    reach: Box2,
    group: u64,
}

/// The weld and the touch distance the boxes of a pass are laid with.
#[derive(Clone, Copy)]
pub(super) struct Reach {
    pub(super) tolerance: Length,
    pub(super) touch: f64,
}

/// The groups of a drawing, and what each of its curves is known by.
pub(super) struct Grouped {
    /// The groups, each its places ascending, the groups by their first place.
    pub(super) groups: Vec<Vec<usize>>,
    /// The number of the curve at each place of the drawing.
    pub(super) numbers: Vec<u64>,
}

impl<T: Copy> Grouping<T> {
    /// The same groups of the same curves told by the tags `name` gives for theirs.
    pub(super) fn tagged<U>(&self, name: &dyn Fn(T) -> U) -> Grouping<U> {
        let known = |k: &Known<T>| Known { tag: name(k.tag), bits: k.bits.clone(), number: k.number };
        Grouping {
            laid: self.laid,
            grid: self.grid.clone(),
            known: self.known.iter().map(|(hash, bucket)| (*hash, bucket.iter().map(known).collect())).collect(),
            held: self.held.clone(),
            beside: self.beside.clone(),
            members: self.members.clone(),
            next: self.next,
            worked: self.worked.clone(),
            rejoined: self.rejoined.clone(),
        }
    }
}

impl<T: Copy + PartialEq> Grouping<T> {
    /// THE GROUPS OF `curves`, each its places ascending, the groups by their first place: the groups of the curves
    /// whose boxes of reach meet, closed over that, as [`super::super::cut::groups_of`] finds them.
    pub(super) fn groups(&mut self, curves: &[TaggedCurve<T>], reach: Reach) -> Grouped {
        let numbers = self.numbered(curves, reach);
        let mut by_group: FxHashMap<u64, Vec<usize>> = FxHashMap::default();
        for (place, number) in numbers.iter().enumerate() {
            if let Some(held) = self.held.get(number) {
                by_group.entry(held.group).or_default().push(place);
            }
        }
        let mut groups: Vec<Vec<usize>> = by_group.into_values().collect();
        groups.sort_unstable_by_key(|g| g.first().copied());
        Grouped { groups, numbers }
    }

    /// THE PAIRS OF THE CURVES `numbers`, one group in the order of its places, whose boxes of reach meet, by places in
    /// the group: what [`super::super::meeting_boxes`] finds among those boxes, in its order, with no pair tried.
    pub(super) fn pairs_of(&self, numbers: &[u64]) -> Vec<BoxPair> {
        let place: FxHashMap<u64, usize> = numbers.iter().enumerate().map(|(k, number)| (*number, k)).collect();
        let mut pairs: Vec<BoxPair> = Vec::new();
        for (first, number) in numbers.iter().enumerate() {
            let beside = self.beside.get(number).into_iter().flatten().filter_map(|other| place.get(other));
            pairs.extend(beside.filter(|k| **k > first).map(|k| BoxPair { first, second: *k }));
        }
        pairs.sort_unstable();
        pairs
    }

    /// THE PLACES OF THE CURVES WHOSE GROUPS CHANGED since the pass before, its groups taken to `curves`: the groups a
    /// curve gone, changed or added stood in or reaches, joined again - every curve tied to a curve that changed, and
    /// to what it was tied to before. `None` where every group was joined again (the first pass, the weld or the
    /// touch distance changed, more than half the curves changed).
    pub(super) fn changed_groups(&mut self, curves: &[TaggedCurve<T>], reach: Reach) -> Option<Vec<usize>> {
        let numbers = self.numbered(curves, reach);
        let rejoined = self.rejoined.as_ref()?;
        Some(numbers.iter().enumerate().filter(|(_, n)| rejoined.contains(n)).map(|(place, _)| place).collect())
    }

    /// The groups taken to `curves`: the number of the curve at each place.
    fn numbered(&mut self, curves: &[TaggedCurve<T>], reach: Reach) -> Vec<u64> {
        let laid = LaidWith { tolerance: reach.tolerance.mm.to_bits(), touch: reach.touch.to_bits() };
        let margin = Length::mm(reach.tolerance.mm + reach.touch);
        let numbers = if self.laid == Some(laid) { self.again(curves, margin) } else { None };
        let numbers = numbers.unwrap_or_else(|| {
            let numbers = self.afresh(curves, margin);
            self.rejoined = None;
            numbers
        });
        self.laid = Some(laid);
        numbers
    }

    /// Every box laid again and every group joined again: the number of the curve at each place.
    fn afresh(&mut self, curves: &[TaggedCurve<T>], margin: Length) -> Vec<u64> {
        let boxes: Vec<Box2> = curves.iter().map(|c| reach_box(&c.curve, margin)).collect();
        *self = Grouping { next: self.next, ..Grouping::default() };
        self.grid = BoxGrid::new(typical_side(&boxes));
        let numbers: Vec<u64> = curves.iter().zip(&boxes).map(|(c, b)| self.add(c, *b)).collect();
        let tried = numbers.iter().zip(&boxes).map(|(number, reach)| self.meet_beside(*number, *reach)).sum();
        qymcad_math::work::did(qymcad_math::work::WorkKind::PairTried, tried);
        self.join(&numbers);
        numbers
    }

    /// The groups the curves gone, changed or added touch joined again, the others kept; `None` where the curves gone
    /// or those added are more than half the curves (a curve changed is one gone and one added), and every group is
    /// joined again.
    fn again(&mut self, curves: &[TaggedCurve<T>], margin: Length) -> Option<Vec<u64>> {
        let Recognised { mut numbers, added, gone } = self.recognised(curves);
        if 2 * added.len().max(gone.len()) > curves.len() {
            return None;
        }
        let mut touched = self.taken_out(&gone);
        let gone_set: FxHashSet<u64> = gone.into_iter().collect();
        let mut tried = 0;
        self.known.values_mut().for_each(|bucket| bucket.retain(|known| !gone_set.contains(&known.number)));
        let mut joined_anew = Vec::with_capacity(added.len());
        for Added { place, bits, hash } in added {
            let curve = curves.get(place)?;
            let reach = reach_box(&curve.curve, margin);
            let number = self.add_known(Known { tag: curve.tag, bits, number: 0 }, hash, reach);
            if let Some(slot) = numbers.get_mut(place) {
                *slot = Some(number);
            }
            joined_anew.push(number);
            tried += self.meet_beside(number, reach);
            let beside = self.beside.get(&number).into_iter().flatten().chain([&number]);
            touched.extend(beside.filter_map(|n| self.held.get(n)).map(|held| held.group));
        }
        touched.sort_unstable();
        touched.dedup();
        qymcad_math::work::did(qymcad_math::work::WorkKind::PairTried, tried);
        let mut again: Vec<u64> = touched.iter().filter_map(|g| self.members.remove(g)).flatten().collect();
        again.extend(joined_anew);
        again.retain(|n| self.held.contains_key(n));
        again.sort_unstable();
        again.dedup();
        self.join(&again);
        self.rejoined = Some(again.iter().copied().collect());
        numbers.into_iter().collect()
    }

    /// Which curves of the pass are known, each known curve taken once: two of the same numbers are two curves.
    fn recognised(&self, curves: &[TaggedCurve<T>]) -> Recognised {
        let mut claimed: FxHashMap<u64, Vec<bool>> = FxHashMap::default();
        let mut numbers: Vec<Option<u64>> = Vec::with_capacity(curves.len());
        let mut added: Vec<Added> = Vec::new();
        for curve in curves {
            let mut bits = Vec::new();
            curve_bits(&curve.curve, &mut bits);
            let hash = hash_of(&bits);
            let found = self.known.get(&hash).and_then(|bucket| {
                let taken = claimed.entry(hash).or_insert_with(|| vec![false; bucket.len()]);
                let at = bucket.iter().enumerate().position(|(k, known)| {
                    !taken.get(k).copied().unwrap_or(true) && known.tag == curve.tag && known.bits == bits
                })?;
                if let Some(slot) = taken.get_mut(at) {
                    *slot = true;
                }
                bucket.get(at).map(|known| known.number)
            });
            if found.is_none() {
                added.push(Added { place: numbers.len(), bits, hash });
            }
            numbers.push(found);
        }
        let gone: Vec<u64> = self
            .known
            .iter()
            .flat_map(|(hash, bucket)| {
                let taken = claimed.get(hash);
                bucket
                    .iter()
                    .enumerate()
                    .filter(move |(k, _)| !taken.and_then(|t| t.get(*k)).copied().unwrap_or(false))
                    .map(|(_, known)| known.number)
            })
            .collect();
        Recognised { numbers, added, gone }
    }

    /// The boxes of the curves `gone` off the grid and the curves from beside the others: the groups they stood in.
    fn taken_out(&mut self, gone: &[u64]) -> Vec<u64> {
        let mut touched = Vec::with_capacity(gone.len());
        for number in gone {
            if let Some(held) = self.held.remove(number) {
                self.grid.take(*number, held.reach);
                self.part(*number);
                touched.push(held.group);
            }
        }
        touched
    }

    /// A curve known anew, its box put on the grid in a group of its own: its number.
    fn add(&mut self, curve: &TaggedCurve<T>, reach: Box2) -> u64 {
        let mut bits = Vec::new();
        curve_bits(&curve.curve, &mut bits);
        let hash = hash_of(&bits);
        self.add_known(Known { tag: curve.tag, bits, number: 0 }, hash, reach)
    }

    /// The curve `known` (its number given here), of the hash `hash`, put on the grid in a group of its own.
    fn add_known(&mut self, known: Known<T>, hash: u64, reach: Box2) -> u64 {
        let number = self.next;
        self.next += 1;
        self.known.entry(hash).or_default().push(Known { number, ..known });
        self.grid.put(number, reach);
        let _was = self.held.insert(number, Held { reach, group: number });
        number
    }

    /// The curves on the grid whose boxes meet `reach`, the box of the curve `number`, kept as those beside it and it as
    /// beside them: how many were tried. The grid offers by whole cells: a box offered is beside the curve only where
    /// the two boxes meet, or a group near it is joined and cut again for nothing.
    fn meet_beside(&mut self, number: u64, reach: Box2) -> usize {
        let offered = self.grid.near(reach);
        let tried = offered.len();
        let held = &self.held;
        let meets = |other: &u64| held.get(other).is_some_and(|h| boxes_meet(Boxes { one: reach, other: h.reach }));
        let met: FxHashSet<u64> = offered.into_iter().filter(|other| *other != number && meets(other)).collect();
        for other in &met {
            let _new = self.beside.entry(*other).or_default().insert(number);
        }
        let _was = self.beside.insert(number, met);
        tried
    }

    /// The curve `number` gone from beside every curve, and what is worked out of it.
    fn part(&mut self, number: u64) {
        self.worked.gone(number);
        for other in self.beside.remove(&number).into_iter().flatten() {
            if let Some(beside) = self.beside.get_mut(&other) {
                let _gone = beside.remove(&number);
            }
            self.worked.parted(Numbers { first: number, second: other });
        }
    }

    /// The curves `numbers` joined into the groups those beside one another make; a curve is beside only curves of its
    /// own group, so the curves joined hold all of them.
    fn join(&mut self, numbers: &[u64]) {
        let place: FxHashMap<u64, usize> = numbers.iter().enumerate().map(|(k, number)| (*number, k)).collect();
        let mut union = Groups::new(numbers.len());
        for (k, number) in numbers.iter().enumerate() {
            for j in self.beside.get(number).into_iter().flatten().filter_map(|other| place.get(other)) {
                union.join(Joined { one: k, other: *j });
            }
        }
        let mut members: FxHashMap<usize, Vec<u64>> = FxHashMap::default();
        for (k, number) in numbers.iter().enumerate() {
            members.entry(union.group(k)).or_default().push(*number);
        }
        for group in members.into_values() {
            let Some(&label) = group.first() else { continue };
            for number in &group {
                if let Some(held) = self.held.get_mut(number) {
                    held.group = label;
                }
            }
            let _was = self.members.insert(label, group);
        }
    }
}
