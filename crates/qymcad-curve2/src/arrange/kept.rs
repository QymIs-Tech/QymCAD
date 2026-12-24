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

use qymcad_math::{Fnv64, Length, Vec2};
use qymcad_threads::ThreadBudget;

mod gone;
mod grouping;

use gone::Gone;
use grouping::{Grouped, Grouping, Reach};

use super::cut::{self, Cutting, Touch};
use super::walk::{self, Alone, Face, Found, Refused};
use super::worked::Worked;
use super::{BoxPair, Curve, LeftCurve, LeftReason, Pieces, Regions, TaggedCurve};
use crate::Sweep;
use crate::meet::within_reach;

/// The groups of the last drawing laid out, by the hash of what each was laid out from.
#[derive(Clone, Debug)]
pub struct KeptArrangement<T: Copy> {
    groups: FxHashMap<u64, Vec<KeptGroup<T>>>,
    grouping: Grouping<T>,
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
    /// The numbers of the curves by their bits ([`curve_bits`]).
    bits: Vec<u64>,
    tags: Vec<T>,
    tolerance: Length,
    pieces: Pieces,
    regions: Regions<T>,
}

impl<T: Copy> Drawn<T> {
    fn of(curves: &[TaggedCurve<T>], reading: Reading, regions: &Regions<T>) -> Drawn<T> {
        let mut bits = Vec::new();
        for curve in curves {
            curve_bits(&curve.curve, &mut bits);
        }
        let Reading { tolerance, pieces, .. } = reading;
        Drawn { bits, tags: curves.iter().map(|c| c.tag).collect(), tolerance, pieces, regions: regions.clone() }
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
            drawn: None,
            whole: FacesOf::Cut,
            threads: None,
        }
    }
}

/// One group laid out: what it was laid out from, and what its cut and its walks found, by places in the group.
#[derive(Clone, Debug)]
struct KeptGroup<T: Copy> {
    bits: Vec<u64>,
    tags: Vec<T>,
    /// The curves its faces were made of; none for a group carried, whose faces answer no exact asking.
    curves: Vec<TaggedCurve<T>>,
    faces: FacesOf,
    found: Found<T>,
    left: Vec<LeftCurve>,
    covered: Vec<usize>,
    nodes: usize,
}

impl<T: Copy + Eq + Hash> KeptArrangement<T> {
    /// Cuts the groups on `threads` from now on: what is found does not depend on it.
    pub fn spread_on(&mut self, threads: &ThreadBudget) {
        self.threads = Some(threads.clone());
    }

    /// Nothing kept any more, the threads as they were.
    fn forget(&mut self) {
        *self = KeptArrangement { threads: self.threads.take(), ..KeptArrangement::default() };
    }

    /// THE PLACES OF THE CURVES TIED TO WHAT CHANGED since the drawing laid out before, ascending: the curves of every
    /// group a curve gone, changed or added stood in or reaches now, as the groups are taken to `curves` - what
    /// [`super::tied`] gives for the curves that changed, before and after, or more. `None` where it cannot tell
    /// without joining every group again: the first drawing, a curve left out (nothing is kept then), the weld or the
    /// touch distance of the whole drawing changed, more than half the curves changed. The pairs of boxes tried are
    /// those round what changed; the bits of every curve are read.
    pub fn changed_groups(&mut self, curves: &[TaggedCurve<T>], tolerance: Length) -> Option<Vec<usize>> {
        let Some(reach) = reach_of(curves, tolerance) else {
            self.forget();
            return None;
        };
        self.grouping.changed_groups(curves, reach)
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
        let same = drawn.tolerance.mm.to_bits() == reading.tolerance.mm.to_bits()
            && drawn.pieces == reading.pieces
            && drawn.tags.iter().copied().eq(curves.iter().map(|c| c.tag));
        if !same {
            return None;
        }
        let by = shift_of(&drawn.bits, curves.iter())?;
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
        let Some(reach) = reach_of(curves, tolerance) else {
            self.forget();
            return super::regions_laid(curves, super::weld_of(tolerance), pieces);
        };
        let Grouped { groups, numbers } = self.grouping.groups(curves, reach);
        let Reach { tolerance, touch } = reach;
        let laid = Laying { tolerance, pieces, touch, closeness, threads: self.threads.as_ref() };
        let mut kept: FxHashMap<u64, Vec<KeptGroup<T>>> = FxHashMap::default();
        let mut whole = Whole::default();
        let mut stood = self.by_first_curve();
        for places in groups {
            let bits = bits_of(&places, curves, laid);
            let hash = hash_of(&bits);
            let tags: Vec<T> = places.iter().filter_map(|&k| curves.get(k)).map(|c| c.tag).collect();
            let taken = self.groups.get_mut(&hash).and_then(|bucket| {
                let answers = |g: &KeptGroup<T>| closeness == Closeness::Followed || g.faces == FacesOf::Cut;
                let at = bucket.iter().position(|g| g.bits == bits && g.tags == tags && answers(g))?;
                Some(bucket.swap_remove(at))
            });
            let kept_as = Kept { bits, tags };
            let group = match taken {
                Some(group) => group,
                None => {
                    if let Some(gone) = self.gone_whole(&places, &Asked { curves, laid }, &mut stood, &kept_as) {
                        gone
                    } else {
                        let own: Vec<u64> = places.iter().filter_map(|&k| numbers.get(k)).copied().collect();
                        let pairs = self.grouping.pairs_of(&own);
                        let group = GroupAt { places: &places, pairs: &pairs, numbers: &own };
                        laid_out(group, &Asked { curves, laid }, kept_as, &mut self.grouping.worked)
                    }
                }
            };
            whole.take(&group, &places);
            kept.entry(hash).or_default().push(group);
        }
        self.groups = kept;
        whole.regions()
    }

    /// The groups of the pass before, each by the tag of its first curve: the hash of its bits.
    fn by_first_curve(&self) -> FxHashMap<T, u64> {
        let groups = self.groups.iter().flat_map(|(hash, bucket)| bucket.iter().map(move |group| (group, *hash)));
        groups.filter_map(|(group, hash)| Some((*group.tags.first()?, hash))).collect()
    }

    /// The group of the curves at `places`, told by `now`, made of the group of the pass before they are, every one of
    /// them gone as one: its faces carried by the shift where a frame is asked, made of the curves as they stand
    /// ([`Gone::again`]) where the regions are asked bit for bit. `None` where none of `stood` is that group.
    fn gone_whole(
        &self,
        places: &[usize],
        asked: &Asked<'_, T>,
        stood: &mut FxHashMap<T, u64>,
        now: &Kept<T>,
    ) -> Option<KeptGroup<T>> {
        let Asked { curves, laid } = *asked;
        let hash = stood.remove(now.tags.first()?)?;
        let group = self.groups.get(&hash)?.iter().find(|group| group.tags == now.tags)?;
        let curves = places.iter().filter_map(|&k| curves.get(k));
        match laid.closeness {
            Closeness::Followed => {
                let by = shift_between(Bits { was: &group.bits, now: &now.bits }, curves)?;
                Some(group.carried(by, now))
            }
            Closeness::Exact => {
                let curves: Vec<TaggedCurve<T>> = curves.cloned().collect();
                group.again(curves, now, laid)
            }
        }
    }

    /// The same memory of the same curves told by the tags `name` gives for theirs: what was found of a drawing before
    /// its curves had the tags they are known by. A drawing followed is let go.
    #[must_use]
    pub fn tagged<U: Copy>(&self, name: &dyn Fn(T) -> U) -> KeptArrangement<U> {
        let bucket = |groups: &Vec<KeptGroup<T>>| -> Vec<KeptGroup<U>> {
            groups.iter().map(|group| group.tagged(name)).collect()
        };
        KeptArrangement {
            groups: self.groups.iter().map(|(hash, groups)| (*hash, bucket(groups))).collect(),
            grouping: self.grouping.tagged(name),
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
    /// This group gone by `by`, told by `kept` now.
    fn carried(&self, by: Vec2, kept: &Kept<T>) -> KeptGroup<T> {
        KeptGroup {
            bits: kept.bits.clone(),
            tags: kept.tags.clone(),
            curves: Vec::new(),
            faces: FacesOf::Carried,
            found: self.found.shifted(by),
            left: self.left.clone(),
            covered: self.covered.clone(),
            nodes: self.nodes,
        }
    }

    /// This group with every edge told by what `name` gives for its tag.
    fn tagged<U: Copy>(&self, name: &dyn Fn(T) -> U) -> KeptGroup<U> {
        let curve = |c: &TaggedCurve<T>| TaggedCurve { curve: c.curve.clone(), tag: name(c.tag) };
        KeptGroup {
            bits: self.bits.clone(),
            tags: self.tags.iter().map(|tag| name(*tag)).collect(),
            curves: self.curves.iter().map(curve).collect(),
            faces: self.faces,
            found: self.found.tagged(name),
            left: self.left.clone(),
            covered: self.covered.clone(),
            nodes: self.nodes,
        }
    }
}

impl<T: Copy + Eq + Hash> KeptGroup<T> {
    /// This group with its curves standing as `curves` now, told by `kept`, its faces made of them ([`Gone::again`]);
    /// `None` where they have to be cut. Circles left alone ([`Pieces::AtMeetings`]) are read from the seam of each,
    /// which a turn leaves where it was: that way of laying the pieces is always cut.
    fn again(&self, curves: Vec<TaggedCurve<T>>, kept: &Kept<T>, laid: Laying<'_>) -> Option<KeptGroup<T>> {
        let laid_alike = self.bits.get(..LAID_WITH) == kept.bits.get(..LAID_WITH);
        if self.faces == FacesOf::Carried || laid.pieces == Pieces::AtMeetings || !laid_alike {
            return None;
        }
        let gap = walk::gap_at_nodes(laid.tolerance, laid.touch);
        let found = Gone { was: &self.curves, now: &curves, gap }.again(&self.found)?;
        Some(KeptGroup {
            bits: kept.bits.clone(),
            tags: kept.tags.clone(),
            curves,
            faces: FacesOf::Cut,
            found,
            left: self.left.clone(),
            covered: self.covered.clone(),
            nodes: self.nodes,
        })
    }
}

/// The weld of `tolerance` and the touch distance of the whole drawing of `curves`; `None` where the arrangement leaves
/// a curve out (a number that is not finite, past the range).
fn reach_of<T: Copy>(curves: &[TaggedCurve<T>], tolerance: Length) -> Option<Reach> {
    let tolerance = super::weld_of(tolerance);
    let mut left_out = Vec::new();
    let _admitted = cut::admit(curves, &mut left_out);
    if !left_out.is_empty() {
        return None;
    }
    let all: Vec<&Curve> = curves.iter().map(|c| &c.curve).collect();
    Some(Reach { tolerance, touch: cut::greatest_touch(&all) })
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

/// What a group is told by in the memory.
struct Kept<T> {
    bits: Vec<u64>,
    tags: Vec<T>,
}

/// The curves of a group by their places in the drawing, and the pairs of them to meet by their places in the group.
#[derive(Clone, Copy)]
struct GroupAt<'g> {
    places: &'g [usize],
    pairs: &'g [BoxPair],
    /// The numbers the curves are known by.
    numbers: &'g [u64],
}

/// The curves of a drawing and how its groups are laid out.
struct Asked<'a, T> {
    curves: &'a [TaggedCurve<T>],
    laid: Laying<'a>,
}

/// The group of the curves `at` cut and walked by itself, with the touch distance of the whole drawing.
fn laid_out<T: Copy>(at: GroupAt<'_>, asked: &Asked<'_, T>, kept: Kept<T>, worked: &mut Worked) -> KeptGroup<T> {
    let Asked { curves, laid } = *asked;
    let own: Vec<TaggedCurve<T>> = at.places.iter().filter_map(|&k| curves.get(k)).cloned().collect();
    let mut left = Vec::new();
    let touch = Touch::Given(laid.touch);
    let asked = Cutting {
        tolerance: laid.tolerance,
        laid: laid.pieces,
        touch,
        threads: laid.threads,
        pairs: cut::Pairs::Given { pairs: at.pairs, numbers: at.numbers },
    };
    let graph = cut::cut(&own, asked, &mut left, worked);
    let found = walk::found(&graph, &own, laid.tolerance, laid.pieces, walk::Record::Regions);
    let Kept { bits, tags } = kept;
    let nodes = graph.nodes.len();
    KeptGroup { bits, tags, curves: own, faces: FacesOf::Cut, found, left, covered: graph.covered, nodes }
}

/// The faces of the groups put together, by places in the whole drawing.
struct Whole<T: Copy> {
    inner: Vec<Face<T>>,
    outer: Vec<Face<T>>,
    refused: Vec<Refused>,
    alone: Vec<Alone<T>>,
    left: Vec<LeftCurve>,
    covered: Vec<usize>,
    nodes: usize,
}

impl<T: Copy> Default for Whole<T> {
    fn default() -> Whole<T> {
        Whole {
            inner: Vec::new(),
            outer: Vec::new(),
            refused: Vec::new(),
            alone: Vec::new(),
            left: Vec::new(),
            covered: Vec::new(),
            nodes: 0,
        }
    }
}

impl<T: Copy> Whole<T> {
    /// The faces of `group`, whose curves stand at `places` of the whole drawing, put among the others: each place in
    /// the group read as its place in the drawing, the pieces of the drawing told apart from those of the other groups.
    fn take(&mut self, group: &KeptGroup<T>, places: &[usize]) {
        let place = |k: usize| places.get(k).copied().unwrap_or(k);
        let offset = self.nodes;
        let face = |f: &Face<T>| Face {
            contour: f.contour.clone(),
            start: place(f.start),
            component: f.component + offset,
            area: f.area,
            sample: f.sample,
        };
        self.inner.extend(group.found.inner.iter().map(face));
        self.outer.extend(group.found.outer.iter().map(face));
        self.refused.extend(group.found.refused.iter().map(|r| Refused { start: place(r.start), refusal: r.refusal }));
        self.alone.extend(group.found.alone.iter().map(|a| Alone { curve: place(a.curve), made: a.made.clone() }));
        self.left.extend(group.left.iter().map(|l| LeftCurve { index: place(l.index), reason: l.reason }));
        self.covered.extend(group.covered.iter().map(|&k| place(k)));
        self.nodes += group.nodes;
    }

    /// The regions of the whole drawing: the faces in the order the walks of the whole graph begin in, the outlines
    /// given to the regions as holes over every group.
    fn regions(mut self) -> Regions<T> {
        self.inner.sort_by_key(|f| f.start);
        self.outer.sort_by_key(|f| f.start);
        self.refused.sort_by_key(|r| r.start);
        self.alone.sort_by_key(|a| a.curve);
        self.left.sort_by_key(|l| l.index);
        self.covered.sort_unstable();
        let Whole { inner, outer, refused, alone, left, covered, .. } = self;
        let faces = walk::assembled(Found::of_groups(walk::Faced { inner, outer, refused, alone }));
        Regions {
            list: faces.regions,
            inside: faces.inside,
            outlines: faces.outlines,
            left,
            covered,
            refused: faces.refused,
        }
    }
}

/// How many of the bits of a group come before those of its curves: the weld, the pieces and the touch distance.
const LAID_WITH: usize = 3;

/// The bits of everything a group is laid out from but the tags: the weld, the pieces, the touch distance and every
/// number of every curve, each curve told apart from the next by its kind and its length.
fn bits_of<T: Copy>(places: &[usize], curves: &[TaggedCurve<T>], laid: Laying<'_>) -> Vec<u64> {
    let mut out = vec![
        laid.tolerance.mm.to_bits(),
        match laid.pieces {
            Pieces::Joined => 0,
            Pieces::AtMeetings => 1,
        },
        laid.touch.to_bits(),
    ];
    for curve in places.iter().filter_map(|&k| curves.get(k)) {
        curve_bits(&curve.curve, &mut out);
    }
    out
}

/// The marks the bits of a curve start with, one for each kind, and of a whole turn and a part of one.
const LINE: u64 = 10;
const ROUND: u64 = 11;
const OVAL: u64 = 12;
const SPLINE: u64 = 13;
const WHOLE_TURN: u64 = 20;
const PART_TURN: u64 = 21;

/// One number of a curve, by what a shift of the curve does to it.
#[derive(Clone, Copy, Debug)]
enum Number {
    /// A kind or a count: the same for every place of the curve.
    Mark(u64),
    /// A size or a turn, which a shift leaves as it was.
    Size(f64),
    /// A coordinate along the first axis, which goes by the shift.
    X(f64),
    /// A coordinate along the second axis.
    Y(f64),
}

/// The numbers of `curve` by their bits, after a mark of its kind.
pub(super) fn curve_bits(curve: &Curve, out: &mut Vec<u64>) {
    each_number(curve, &mut |number| {
        out.push(match number {
            Number::Mark(mark) => mark,
            Number::Size(value) | Number::X(value) | Number::Y(value) => value.to_bits(),
        });
    });
}

/// How far two numbers of a curve gone by one shift may stand apart: the rounding of the sums a drag moves its points
/// by, 1e-12 mm at 10 m, a thousand times over, and a hundred times under the weld.
const DRIFT: f64 = 1e-9;

/// The bits of a group before and now.
#[derive(Clone, Copy)]
struct Bits<'b> {
    was: &'b [u64],
    now: &'b [u64],
}

/// THE SHIFT A GROUP WENT BY, told by the `bits` of the group before and now, `curves` its curves now:
/// every coordinate of every curve gone by one shift, every size and turn as it was. `None` where the group did more
/// than go.
fn shift_between<'c, T: Copy + 'c>(bits: Bits<'_>, curves: impl Iterator<Item = &'c TaggedCurve<T>>) -> Option<Vec2> {
    let Bits { was, now } = bits;
    let ([weld, pieces, touch, was @ ..], [weld_now, pieces_now, touch_now, ..]) = (was, now) else { return None };
    if weld != weld_now || pieces != pieces_now || !one_number(f64::from_bits(*touch) - f64::from_bits(*touch_now)) {
        return None;
    }
    shift_of(was, curves)
}

/// Whether two numbers of a curve gone by one shift, `off` apart, are one number ([`DRIFT`]).
fn one_number(off: f64) -> bool {
    off.abs() <= DRIFT
}

/// The one shift `curves` went by since their numbers were `was` ([`curve_bits`]); `None` where they did more than go.
fn shift_of<'c, T: Copy + 'c>(was: &[u64], curves: impl Iterator<Item = &'c TaggedCurve<T>>) -> Option<Vec2> {
    let mut stood = was.iter().copied();
    let mut along_x: Option<f64> = None;
    let mut along_y: Option<f64> = None;
    let mut whole = true;
    for curve in curves {
        each_number(&curve.curve, &mut |number| {
            let Some(before) = stood.next() else {
                whole = false;
                return;
            };
            let gone = |value: f64, by: &mut Option<f64>| {
                let step = value - f64::from_bits(before);
                one_number(*by.get_or_insert(step) - step)
            };
            whole &= match number {
                Number::Mark(mark) => mark == before,
                Number::Size(value) => one_number(value - f64::from_bits(before)),
                Number::X(value) => gone(value, &mut along_x),
                Number::Y(value) => gone(value, &mut along_y),
            };
        });
        if !whole {
            return None;
        }
    }
    if stood.next().is_some() {
        return None;
    }
    Some(Vec2 { x: along_x?, y: along_y? })
}

/// Gives `each` the numbers of `curve` one after another, a mark of its kind first.
fn each_number(curve: &Curve, each: &mut impl FnMut(Number)) {
    use Number::{Mark, Size, X, Y};
    let sweep = |sweep: Sweep| match sweep {
        Sweep::Whole => [Mark(WHOLE_TURN), Mark(0)],
        Sweep::Part(angle) => [Mark(PART_TURN), Size(angle.to_radians())],
    };
    match curve {
        Curve::Line(s) => [Mark(LINE), X(s.from.x), Y(s.from.y), X(s.to.x), Y(s.to.y)].into_iter().for_each(each),
        Curve::Round(a) => {
            let stands = [Mark(ROUND), X(a.centre.x), Y(a.centre.y), Size(a.radius), Size(a.start.to_radians())];
            stands.into_iter().chain(sweep(a.sweep)).for_each(each);
        }
        Curve::Oval(e) => {
            let axes = [Size(e.major.x), Size(e.major.y), Size(e.minor.x), Size(e.minor.y), Size(e.start.to_radians())];
            let stands = [Mark(OVAL), X(e.centre.x), Y(e.centre.y)];
            stands.into_iter().chain(axes).chain(sweep(e.sweep)).for_each(each);
        }
        Curve::Spline(b) => {
            let closed = match b.closure() {
                crate::Closure::Open => 0,
                crate::Closure::Closed => 1,
            };
            let count = |n: usize| Mark(u64::try_from(n).unwrap_or(u64::MAX));
            [Mark(SPLINE), Mark(closed), count(b.knots().len()), count(b.poles().len())]
                .into_iter()
                .for_each(&mut *each);
            b.knots().iter().map(|k| Size(*k)).for_each(&mut *each);
            b.poles().iter().flat_map(|p| [X(p.x), Y(p.y)]).for_each(each);
        }
    }
}

/// The hash of the bits of a group.
fn hash_of(bits: &[u64]) -> u64 {
    let mut hash = Fnv64::new();
    for b in bits {
        hash.bytes(&b.to_le_bytes());
    }
    hash.value()
}
