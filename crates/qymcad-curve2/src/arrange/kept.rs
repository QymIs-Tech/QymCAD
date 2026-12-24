//! THE REGIONS OF A DRAWING FOUND AGAIN AND AGAIN, laid out group by group: the curves fall into the groups whose boxes
//! of reach meet ([`super::tied`] reads them alike), curves of different groups neither meet nor weld, so each group is
//! cut and walked by itself, and the faces of a group whose curves are as they were - every number by its bits, the
//! tags, the weld, the pieces and the touch distance of the whole drawing - are taken from the pass before. The faces
//! of the groups are put together in the order the walks of the whole graph begin in (the order of the curves), and the
//! outlines given to the regions as holes over all of them: what [`super::regions_laid`] answers, bit for bit. A curve
//! moved among 4 096 separate shapes cuts and walks its own group, not the 4 096.
//!
//! A group whose curves all went as one, shifted and turned, and none of which its cut had cut in two, is not cut
//! either: its faces are made again of its curves as they stand now ([`gone::Gone`]), which is what the cut would find.
//!
//! A frame of a drag asks less ([`KeptArrangement::regions_followed`]): a group that went whole since the pass before
//! has the faces it had, carried by as much. A drawing of 1 040 curves dragged whole was cut anew on every frame, 150
//! ms of the 155 its solve and its contours took. Where every curve of the drawing went by one shift the regions of the
//! whole drawing are carried at once, no curve boxed and no group looked for: on a drawing of 3 236 curves the groups
//! took 30 ms a frame for the answer the shift gives.

use rustc_hash::FxHashMap;

use std::hash::Hash;
use std::sync::Arc;

use qymcad_math::Length;
use qymcad_threads::ThreadBudget;

mod gone;
mod grouping;
mod numbers;
mod parts;

use gone::Gone;
use grouping::{Grouped, Grouping, Reach};
pub(super) use numbers::{Alike, same_curve};
use numbers::{DRIFT, Went, curve_bits, one_number};
use parts::{GroupOf, KeptPart, LaidGroup, LaidOut, PartsBefore, Whole};

use super::walk::{self, Found};
use super::{LeftReason, Pieces, Regions, TaggedCurve};
use crate::meet::within_reach;

/// The groups of the last drawing laid out, by the tags of their first curves.
#[derive(Clone, Debug)]
pub struct KeptArrangement<T: Copy> {
    groups: FxHashMap<T, Vec<KeptGroup<T>>>,
    grouping: Grouping<T>,
    /// The parts laid out by the memory this one was begun from ([`KeptArrangement::begin_from`]), for the next pass.
    ahead: Vec<Arc<KeptPart<T>>>,
    /// The drawing the next pass that follows may be, gone whole; `None` after an exact asking.
    drawn: Option<Drawn<T>>,
    /// Whether the last answer was a whole drawing carried.
    whole: FacesOf,
    /// The threads the groups are cut on; `None` for the calling thread alone.
    threads: Option<ThreadBudget>,
}

/// A whole drawing and its regions, for a pass that finds every curve of it gone by one shift. While the drawing only
/// goes, every frame carries it from here and not from the frame before, so the rounding of the frames does not add up.
#[derive(Clone, Debug)]
struct Drawn<T: Copy> {
    curves: Vec<TaggedCurve<T>>,
    tolerance: Length,
    pieces: Pieces,
    regions: Regions<T>,
}

impl<T: Copy> Drawn<T> {
    fn of(curves: &[TaggedCurve<T>], reading: Reading, regions: &Regions<T>) -> Drawn<T> {
        let Reading { tolerance, pieces, .. } = reading;
        Drawn { curves: curves.to_vec(), tolerance, pieces, regions: regions.clone() }
    }
}

/// How closely the regions asked are the regions of the curves as they stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Closeness {
    /// What cutting the curves themselves finds, bit for bit.
    Exact,
    /// A group gone whole since the pass before may keep its faces, carried by as much: off by the rounding of a sum.
    Followed,
}

/// Where the faces of a group come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FacesOf {
    /// The curves of the group cut and walked, or what that would find, bit for bit.
    Cut,
    /// The faces of the group before it went, carried.
    Carried,
}

impl<T: Copy> Default for KeptArrangement<T> {
    fn default() -> KeptArrangement<T> {
        KeptArrangement {
            groups: FxHashMap::default(),
            grouping: Grouping::default(),
            ahead: Vec::new(),
            drawn: None,
            whole: FacesOf::Cut,
            threads: None,
        }
    }
}

/// One group laid out: what it was laid out from, and what its cut and its walks found, by places in the group.
#[derive(Clone, Debug)]
struct KeptGroup<T: Copy> {
    curves: Vec<TaggedCurve<T>>,
    by: LaidBy,
    faces: FacesOf,
    out: LaidOut<T>,
    /// The parts it was laid out of; none for a group whose faces were not cut.
    parts: Vec<Arc<KeptPart<T>>>,
}

impl<T: Copy + Eq + Hash> KeptArrangement<T> {
    /// Cuts the groups on `threads` from now on: what is found does not depend on it.
    pub fn spread_on(&mut self, threads: &ThreadBudget) {
        self.threads = Some(threads.clone());
    }

    /// BEGINS ANEW FROM `known`, the memory of another reader: this one then knows its curves, what is worked out of
    /// them and the parts they were laid out in, so the next pass cuts what differs; it holds no drawing yet, so
    /// nothing is carried from one. A drag keeps a memory of its frames apart from that of the sketch: begun from
    /// nothing, it met and cut 3 236 curves on its first frame.
    pub fn begin_from(&mut self, known: &KeptArrangement<T>) {
        let parts = known.groups.values().flatten().flat_map(|group| &group.parts).chain(&known.ahead);
        *self = KeptArrangement {
            grouping: known.grouping.clone(),
            ahead: parts.cloned().collect(),
            threads: self.threads.take(),
            ..KeptArrangement::default()
        };
    }

    /// Nothing kept any more, the threads as they were.
    fn forget(&mut self) {
        *self = KeptArrangement { threads: self.threads.take(), ..KeptArrangement::default() };
    }

    /// THE PLACES OF THE CURVES TIED TO WHAT CHANGED since the drawing laid out before, ascending: the curves of every
    /// group a curve gone, changed or added stood in or reaches now, as the groups are taken to `curves` - what
    /// [`super::tied`] gives for the curves that changed, before and after, or more. `None` where it cannot tell
    /// by what it knows: the first drawing, a curve left out (nothing is kept then), more than half the curves
    /// changed. The pairs of boxes tried are
    /// those round what changed.
    pub fn changed_groups(&mut self, curves: &[TaggedCurve<T>], tolerance: Length) -> Option<Vec<usize>> {
        let Some(told) = self.grouping.told(curves, super::weld_of(tolerance)) else {
            self.forget();
            return None;
        };
        self.grouping.changed_groups(curves, &told)
    }

    /// THE REGIONS `curves` ENCLOSE, as [`super::regions_laid`] finds them, bit for bit: each group of the curves cut
    /// and walked again only where something it was laid out from differs. A drawing with a curve the arrangement
    /// leaves out (a number that is not finite, past the range) is laid out whole, and nothing is kept.
    pub fn regions_laid(&mut self, curves: &[TaggedCurve<T>], tolerance: Length, pieces: Pieces) -> Regions<T> {
        self.drawn = None;
        self.laid(curves, Reading { tolerance, pieces, closeness: Closeness::Exact })
    }

    /// THE REGIONS `curves` ENCLOSE WHERE THEY FOLLOW THE PASS BEFORE, a frame of a drag: a group of curves that went
    /// whole, every curve of it by one shift, has the faces it had, carried by as much and not cut again; every other
    /// group is laid out as [`KeptArrangement::regions_laid`] lays it. What is carried stands where the cut would lay
    /// it to the rounding of a sum, and is told apart ([`KeptArrangement::carried`]): it answers no exact asking.
    pub fn regions_followed(&mut self, curves: &[TaggedCurve<T>], tolerance: Length, pieces: Pieces) -> Regions<T> {
        let reading = Reading { tolerance, pieces, closeness: Closeness::Followed };
        if let Some(regions) = self.gone_with_all(curves, reading) {
            self.whole = FacesOf::Carried;
            return regions;
        }
        let regions = self.laid(curves, reading);
        self.drawn = Some(Drawn::of(curves, reading, &regions));
        regions
    }

    /// FOLLOWS FROM `regions`, THE REGIONS `curves` ENCLOSE: a pass that finds every curve of the drawing gone by one
    /// shift since carries them. What a drag begins from is known already, so its first frame cuts nothing either.
    pub fn follow_from(&mut self, curves: &[TaggedCurve<T>], regions: &Regions<T>, tolerance: Length, pieces: Pieces) {
        self.drawn = Some(Drawn::of(curves, Reading { tolerance, pieces, closeness: Closeness::Followed }, regions));
    }

    /// Whether there is a drawing the next pass may follow.
    #[must_use]
    pub fn follows(&self) -> bool {
        self.drawn.is_some()
    }

    /// The regions of the drawing before carried to `curves`, where every curve of it went by one shift.
    fn gone_with_all(&self, curves: &[TaggedCurve<T>], reading: Reading) -> Option<Regions<T>> {
        let drawn = self.drawn.as_ref()?;
        let same = drawn.tolerance.mm.to_bits() == reading.tolerance.mm.to_bits() && drawn.pieces == reading.pieces;
        let went = Went { was: &drawn.curves, now: curves };
        if !same || !went.of_one_name() {
            return None;
        }
        let by = went.shift()?;
        // a curve past the range is left out of the drawing where it stands now, not where it stood
        let past = drawn.regions.left.iter().any(|l| l.reason == LeftReason::OutOfRange)
            || !curves.iter().all(|c| within_reach(&c.curve));
        if past {
            return None;
        }
        Some(drawn.regions.carried(by))
    }

    /// Whether a group of the drawing laid out last has faces that were carried and not cut.
    #[must_use]
    pub fn carried(&self) -> bool {
        self.whole == FacesOf::Carried || self.groups.values().flatten().any(|group| group.faces == FacesOf::Carried)
    }

    /// The regions of `curves` read as `reading` says.
    fn laid(&mut self, curves: &[TaggedCurve<T>], reading: Reading) -> Regions<T> {
        let Reading { tolerance, pieces, closeness } = reading;
        self.whole = FacesOf::Cut;
        let Some(told) = self.grouping.told(curves, super::weld_of(tolerance)) else {
            self.forget();
            return super::regions_laid(curves, super::weld_of(tolerance), pieces);
        };
        let Reach { tolerance, touch } = told.reach;
        let Grouped { groups, numbers } = self.grouping.groups(curves, &told);
        let laid = Laying { tolerance, pieces, touch, closeness, threads: self.threads.as_ref() };
        let mut before = std::mem::take(&mut self.groups);
        // the parts of the groups before, gathered at the first group that has to be laid out
        let mut parts: Option<PartsBefore<T>> = None;
        let mut whole = Whole::default();
        for places in groups {
            let now: Vec<TaggedCurve<T>> = places.iter().filter_map(|&k| curves.get(k)).cloned().collect();
            let Some(first) = now.first().map(|curve| curve.tag) else { continue };
            let was = before.get_mut(&first).and_then(|bucket| taken(bucket, &now));
            let group = match was {
                Some(was) if was.answers(&now, laid) => was,
                was => {
                    if let Some(gone) = was.as_ref().and_then(|was| was.gone(&now, laid)) {
                        gone
                    } else {
                        let known = parts.get_or_insert_with(|| {
                            let groups = before.values().flatten().chain(&was);
                            PartsBefore::of(groups.flat_map(|group| &group.parts).chain(&self.ahead))
                        });
                        let own: Vec<u64> = places.iter().filter_map(|&k| numbers.get(k)).copied().collect();
                        let pairs = self.grouping.pairs_of(&own);
                        let group = GroupOf { curves: &now, numbers: &own, pairs: &pairs };
                        let LaidGroup { out, parts } = group.laid_out(laid, known, &mut self.grouping.worked);
                        KeptGroup { curves: now, by: laid.by(), faces: FacesOf::Cut, out, parts }
                    }
                }
            };
            whole.take(&group.out, &places);
            self.groups.entry(first).or_default().push(group);
        }
        self.ahead = Vec::new();
        whole.regions()
    }

    /// The same memory of the same curves told by the tags `name` gives for theirs: what was found of a drawing before
    /// its curves had the tags they are known by. A drawing followed is let go.
    #[must_use]
    pub fn tagged<U: Copy + Eq + Hash>(&self, name: &dyn Fn(T) -> U) -> KeptArrangement<U> {
        let mut groups: FxHashMap<U, Vec<KeptGroup<U>>> = FxHashMap::default();
        for group in self.groups.values().flatten().map(|group| group.tagged(name)) {
            if let Some(first) = group.curves.first() {
                groups.entry(first.tag).or_default().push(group);
            }
        }
        KeptArrangement {
            groups,
            grouping: self.grouping.tagged(name),
            ahead: Vec::new(),
            drawn: None,
            whole: self.whole,
            threads: self.threads.clone(),
        }
    }
}

/// How a drawing is read into regions.
#[derive(Clone, Copy)]
struct Reading {
    tolerance: Length,
    pieces: Pieces,
    closeness: Closeness,
}

impl<T: Copy> KeptGroup<T> {
    /// This group with every edge told by what `name` gives for its tag.
    fn tagged<U: Copy>(&self, name: &dyn Fn(T) -> U) -> KeptGroup<U> {
        let curve = |c: &TaggedCurve<T>| TaggedCurve { curve: c.curve.clone(), tag: name(c.tag) };
        KeptGroup {
            curves: self.curves.iter().map(curve).collect(),
            by: self.by,
            faces: self.faces,
            out: self.out.tagged(name),
            parts: self.parts.iter().map(|part| Arc::new(part.tagged(name))).collect(),
        }
    }
}

impl<T: Copy + Eq + Hash> KeptGroup<T> {
    /// Whether this group is that of the curves `now`, laid out as `laid` asks.
    fn answers(&self, now: &[TaggedCurve<T>], laid: Laying<'_>) -> bool {
        self.by == laid.by()
            && (laid.closeness == Closeness::Followed || self.faces == FacesOf::Cut)
            && Went { was: &self.curves, now }.nowhere()
    }

    /// The group of the curves `now` made of this one, every curve of it gone as one: its faces carried by the shift
    /// where a frame is asked, made of the curves as they stand ([`Gone::again`]) where the regions are asked bit for
    /// bit. `None` where they have to be cut.
    fn gone(&self, now: &[TaggedCurve<T>], laid: Laying<'_>) -> Option<KeptGroup<T>> {
        let went = Went { was: &self.curves, now };
        if !went.of_one_name() {
            return None;
        }
        let (faces, found) = match laid.closeness {
            Closeness::Followed => (FacesOf::Carried, self.carried(went, laid)?),
            Closeness::Exact => (FacesOf::Cut, self.again(went, laid)?),
        };
        Some(KeptGroup { curves: now.to_vec(), by: laid.by(), faces, out: self.out.with(found), parts: Vec::new() })
    }

    /// The faces of this group gone by the one shift its curves `went` by.
    fn carried(&self, went: Went<'_, T>, laid: Laying<'_>) -> Option<Found<T>> {
        if !self.by.nearly(laid.by()) {
            return None;
        }
        Some(self.out.found.shifted(went.shift()?))
    }

    /// The faces of this group made of its curves as they `went` ([`Gone::again`]); `None` where they have to be cut.
    /// Circles left alone ([`Pieces::AtMeetings`]) are read from the seam of each, which a turn leaves where it was:
    /// that way of laying the pieces is always cut.
    fn again(&self, went: Went<'_, T>, laid: Laying<'_>) -> Option<Found<T>> {
        if self.faces == FacesOf::Carried || laid.pieces == Pieces::AtMeetings || self.by != laid.by() {
            return None;
        }
        let gap = walk::gap_at_nodes(laid.tolerance, laid.touch);
        Gone { was: went.was, now: went.now, gap }.again(&self.out.found)
    }
}

/// The group of `bucket` the curves `now` are the curves of, as they stood or gone: the one of the same curves, else
/// one of the same tags.
fn taken<T: Copy + Eq + Hash>(bucket: &mut Vec<KeptGroup<T>>, now: &[TaggedCurve<T>]) -> Option<KeptGroup<T>> {
    let went = |group: &KeptGroup<T>| Went { was: &group.curves, now }.of_one_name();
    let stands = |group: &KeptGroup<T>| Went { was: &group.curves, now }.nowhere();
    let at = match bucket.as_slice() {
        [one] => went(one).then_some(0),
        several => several.iter().position(stands).or_else(|| several.iter().position(went)),
    };
    at.map(|at| bucket.swap_remove(at))
}

/// How the groups are laid out: the weld, the pieces and the touch distance of the whole drawing.
#[derive(Clone, Copy)]
struct Laying<'t> {
    tolerance: Length,
    pieces: Pieces,
    touch: f64,
    closeness: Closeness,
    threads: Option<&'t ThreadBudget>,
}

impl Laying<'_> {
    /// What a layout is told by beside its curves.
    fn by(self) -> LaidBy {
        LaidBy { weld: self.tolerance.mm.to_bits(), pieces: self.pieces, touch: self.touch.to_bits() }
    }
}

/// What a layout is told by beside its curves: the bits of the weld, the pieces, the bits of the touch distance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LaidBy {
    weld: u64,
    pieces: Pieces,
    touch: u64,
}

impl LaidBy {
    /// Whether two layouts are laid alike but for the rounding of the touch distance.
    fn nearly(self, other: LaidBy) -> bool {
        self.weld == other.weld
            && self.pieces == other.pieces
            && one_number(f64::from_bits(self.touch) - f64::from_bits(other.touch))
    }
}
