//! THE GROUPS OF THE CURVES OF A DRAWING FOUND AGAIN AND AGAIN: the boxes of reach of the curves kept on a grid from
//! pass to pass, each curve known by its tag and the bits of its numbers. A curve is told first against the one that
//! stood at its place in the pass before, and only those that differ are looked for by what they are: a frame of a
//! drag reads the numbers of the curves it moves. A curve gone, changed or added changes the
//! groups it stood in and those its new box meets; those are joined again from the neighbours of their curves, and
//! every other group stands as it was - the boxes of its curves met nothing new, so it is the group a pass over every
//! pair of boxes finds. The neighbours of a curve are kept with it, so a group joined again, and the cut of it, try no
//! pair twice. A change of the weld or the touch distance of the whole drawing lays every box again; what is worked out
//! of two curves reads their own touch distance and stays.

use rustc_hash::{FxHashMap, FxHashSet};

use qymcad_math::{Box2, Groups, Joined, Length};

use super::super::boxes::{BoxGrid, BoxPair, Boxes, boxes_meet, typical_side};
use super::super::cut::{left_out, reach_box, touch_of};
use super::super::worked::{Numbers, Worked};
use super::super::{Curve, TaggedCurve};
use super::{Alike, curve_bits, same_curve};
use crate::meet::bend_radius;

/// The boxes and the groups of the curves of the last pass.
#[derive(Clone, Debug)]
pub(super) struct Grouping<T> {
    /// What the boxes were laid with: the bits of the weld and of the touch distance.
    laid: Option<LaidWith>,
    grid: BoxGrid<u64>,
    /// The curves of the last pass, in their order.
    known: Vec<Known<T>>,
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
    /// The curves whose groups the last pass changed; `None` where it had nothing to tell them by.
    rejoined: Option<FxHashSet<u64>>,
}

impl<T> Default for Grouping<T> {
    fn default() -> Grouping<T> {
        Grouping {
            laid: None,
            grid: BoxGrid::new(Length::mm(1.0)),
            known: Vec::new(),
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

/// THE CURVES OF A PASS AGAINST THOSE KNOWN ([`Grouping::told`]).
pub(super) struct Told {
    /// The number of the curve known at each place; `None` for one not known before.
    numbers: Vec<Option<u64>>,
    /// The places whose curve is not the one that stood there in the pass before.
    unlike: Vec<usize>,
    /// The numbers of the curves known that the pass does not hold.
    gone: Vec<u64>,
    /// What the boxes of the pass are laid with.
    pub(super) reach: Reach,
}

impl Told {
    /// The places of the curves not known before.
    fn added(&self) -> Vec<usize> {
        self.unlike.iter().copied().filter(|place| self.numbers.get(*place).copied().flatten().is_none()).collect()
    }
}

/// A curve known: its tag, itself, its number and the radius its touch distance is read for.
#[derive(Clone, Debug)]
struct Known<T> {
    tag: T,
    curve: Curve,
    number: u64,
    bend: f64,
}

impl<T: Copy + PartialEq> Known<T> {
    /// Whether `other` is this curve, number for number.
    fn is(&self, other: &TaggedCurve<T>) -> bool {
        self.tag == other.tag && same_curve(&Alike { one: &self.curve, other: &other.curve })
    }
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

/// The curves of a pass, the number each is known by, and the margin their boxes are grown by.
#[derive(Clone, Copy)]
struct Pass<'p, T> {
    curves: &'p [TaggedCurve<T>],
    numbers: &'p [u64],
    margin: Length,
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
        let known = |k: &Known<T>| Known { tag: name(k.tag), curve: k.curve.clone(), number: k.number, bend: k.bend };
        Grouping {
            laid: self.laid,
            grid: self.grid.clone(),
            known: self.known.iter().map(known).collect(),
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
    /// `curves` told against those known, with the weld `tolerance` and the touch distance of all of them; `None` where
    /// the arrangement leaves a curve out (a number that is not finite, past the range). A curve at the place it stood
    /// at is told without its numbers read where it shares them, and one known was let in when it came.
    pub(super) fn told(&self, curves: &[TaggedCurve<T>], tolerance: Length) -> Option<Told> {
        let mut numbers: Vec<Option<u64>> = Vec::with_capacity(curves.len());
        let mut unlike: Vec<usize> = Vec::new();
        let mut greatest = 0.0_f64;
        for (place, curve) in curves.iter().enumerate() {
            let stands = self.known.get(place).filter(|known| known.is(curve));
            let bend = if let Some(known) = stands {
                known.bend
            } else if left_out(&curve.curve).is_some() {
                return None;
            } else {
                unlike.push(place);
                bend_radius(&curve.curve)
            };
            greatest = greatest.max(bend);
            numbers.push(stands.map(|known| known.number));
        }
        qymcad_math::work::did(qymcad_math::work::WorkKind::CurveTold, unlike.len());
        // the curves known no place of the pass holds yet, by the bits of their numbers
        let mut free: FxHashMap<Vec<u64>, Vec<&Known<T>>> = FxHashMap::default();
        let bits_of = |curve: &Curve| {
            let mut bits = Vec::new();
            curve_bits(curve, &mut bits);
            bits
        };
        for known in unlike.iter().copied().chain(curves.len()..self.known.len()).filter_map(|k| self.known.get(k)) {
            free.entry(bits_of(&known.curve)).or_default().push(known);
        }
        if !free.is_empty() {
            for &place in &unlike {
                let Some(curve) = curves.get(place) else { continue };
                let Some(list) = free.get_mut(&bits_of(&curve.curve)) else { continue };
                let Some(at) = list.iter().position(|known| known.tag == curve.tag) else { continue };
                if let Some(slot) = numbers.get_mut(place) {
                    *slot = Some(list.remove(at).number);
                }
            }
        }
        let mut gone: Vec<u64> = free.into_values().flatten().map(|known| known.number).collect();
        gone.sort_unstable();
        Some(Told { numbers, unlike, gone, reach: Reach { tolerance, touch: touch_of(greatest) } })
    }

    /// THE GROUPS OF `curves`, each its places ascending, the groups by their first place: the groups of the curves
    /// whose boxes of reach meet, closed over that, as [`super::super::cut::groups_of`] finds them. `told` is what
    /// [`Grouping::told`] says of them.
    pub(super) fn groups(&mut self, curves: &[TaggedCurve<T>], told: &Told) -> Grouped {
        let numbers = self.numbered(curves, told);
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
    /// to what it was tied to before. `None` where nothing was known before to tell it by (the first pass,
    /// more than half the curves changed).
    pub(super) fn changed_groups(&mut self, curves: &[TaggedCurve<T>], told: &Told) -> Option<Vec<usize>> {
        let numbers = self.numbered(curves, told);
        let rejoined = self.rejoined.as_ref()?;
        Some(numbers.iter().enumerate().filter(|(_, n)| rejoined.contains(n)).map(|(place, _)| place).collect())
    }

    /// The groups taken to `curves`: the number of the curve at each place.
    fn numbered(&mut self, curves: &[TaggedCurve<T>], told: &Told) -> Vec<u64> {
        let reach = told.reach;
        let laid = LaidWith { tolerance: reach.tolerance.mm.to_bits(), touch: reach.touch.to_bits() };
        let margin = Length::mm(reach.tolerance.mm + reach.touch);
        let added = told.added();
        // a curve changed is one gone and one added
        let most = 2 * added.len().max(told.gone.len()) > curves.len();
        let numbers = self.known_as(curves, told);
        let pass = Pass { curves, numbers: &numbers, margin };
        if self.laid == Some(laid) && !most {
            self.again(pass, &added, &told.gone);
        } else if self.laid.is_none() || most {
            self.afresh(pass, &told.gone);
            self.rejoined = None;
        } else {
            self.laid_wider(pass, &added, &told.gone);
        }
        self.laid = Some(laid);
        numbers
    }

    /// The curves known made those of the pass, one not known before given a number: the number at each place.
    fn known_as(&mut self, curves: &[TaggedCurve<T>], told: &Told) -> Vec<u64> {
        self.known.truncate(curves.len());
        for &place in &told.unlike {
            let Some(TaggedCurve { curve, tag }) = curves.get(place) else { continue };
            let number = told.numbers.get(place).copied().flatten().unwrap_or_else(|| {
                self.next += 1;
                self.next
            });
            let known = Known { tag: *tag, curve: curve.clone(), number, bend: bend_radius(curve) };
            match self.known.get_mut(place) {
                Some(slot) => *slot = known,
                None => self.known.push(known),
            }
        }
        self.known.iter().map(|known| known.number).collect()
    }

    /// The boxes laid by another margin, every group joined again: the groups changed are those the curves `gone` stood
    /// in and those `added` (by their places) stand in, as the boxes before and now tell them.
    fn laid_wider(&mut self, pass: Pass<'_, T>, added: &[usize], gone: &[u64]) {
        let stood: FxHashSet<u64> = gone.iter().filter_map(|n| self.held.get(n)).map(|held| held.group).collect();
        let mut seeds: Vec<u64> = stood.iter().filter_map(|group| self.members.get(group)).flatten().copied().collect();
        seeds.extend(added.iter().filter_map(|place| pass.numbers.get(*place)));
        self.afresh(pass, gone);
        let changed: FxHashSet<u64> = seeds.iter().filter_map(|n| self.held.get(n)).map(|held| held.group).collect();
        let of_them = changed.iter().filter_map(|group| self.members.get(group)).flatten();
        self.rejoined = Some(of_them.copied().collect());
    }

    /// Every box laid again and every group joined again, what is worked out of the curves but those `gone` kept.
    fn afresh(&mut self, pass: Pass<'_, T>, gone: &[u64]) {
        let Pass { curves, numbers, margin } = pass;
        let boxes: Vec<Box2> = curves.iter().map(|c| reach_box(&c.curve, margin)).collect();
        for number in gone {
            self.worked.gone(*number);
        }
        *self = Grouping {
            next: self.next,
            known: std::mem::take(&mut self.known),
            worked: std::mem::take(&mut self.worked),
            ..Grouping::default()
        };
        self.grid = BoxGrid::new(typical_side(&boxes));
        numbers.iter().zip(&boxes).for_each(|(number, reach)| self.put(*number, *reach));
        let tried = numbers.iter().zip(&boxes).map(|(number, reach)| self.meet_beside(*number, *reach)).sum();
        qymcad_math::work::did(qymcad_math::work::WorkKind::PairTried, tried);
        let beside = &self.beside;
        self.worked.stand(|two| beside.get(&two.first).is_some_and(|others| others.contains(&two.second)));
        self.join(numbers);
    }

    /// The groups the curves `gone` or `added` (by their places) touch joined again, the others kept.
    fn again(&mut self, pass: Pass<'_, T>, added: &[usize], gone: &[u64]) {
        let Pass { curves, numbers, margin } = pass;
        let mut touched = self.taken_out(gone);
        let mut tried = 0;
        let mut joined_anew = Vec::with_capacity(added.len());
        for &place in added {
            let (Some(curve), Some(&number)) = (curves.get(place), numbers.get(place)) else { continue };
            let reach = reach_box(&curve.curve, margin);
            self.put(number, reach);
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

    /// The box of the curve `number` put on the grid, the curve in a group of its own.
    fn put(&mut self, number: u64, reach: Box2) {
        self.grid.put(number, reach);
        let _was = self.held.insert(number, Held { reach, group: number });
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
