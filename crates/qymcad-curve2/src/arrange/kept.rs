//! THE REGIONS OF A DRAWING FOUND AGAIN AND AGAIN, laid out group by group: the curves fall into the groups whose boxes
//! of reach meet ([`super::tied`] reads them alike), curves of different groups neither meet nor weld, so each group is
//! cut and walked by itself, and the faces of a group whose curves are as they were - every number by its bits, the
//! tags, the weld, the pieces and the touch distance of the whole drawing - are taken from the pass before. The faces
//! of the groups are put together in the order the walks of the whole graph begin in (the order of the curves), and the
//! outlines given to the regions as holes over all of them: what [`super::regions_laid`] answers, bit for bit. A curve
//! moved among 4 096 separate shapes cuts and walks its own group, not the 4 096.

use rustc_hash::FxHashMap;

use qymcad_math::{Fnv64, Length};

mod grouping;

use grouping::{Grouping, Reach};

use super::cut::{self, Cutting, Touch};
use super::walk::{self, Alone, Face, Found, Refused};
use super::{Curve, LeftCurve, Pieces, Regions, TaggedCurve};
use crate::Sweep;

/// The groups of the last drawing laid out, by the hash of what each was laid out from.
#[derive(Clone, Debug)]
pub struct KeptArrangement<T: Copy> {
    groups: FxHashMap<u64, Vec<KeptGroup<T>>>,
    grouping: Grouping<T>,
}

impl<T: Copy> Default for KeptArrangement<T> {
    fn default() -> KeptArrangement<T> {
        KeptArrangement { groups: FxHashMap::default(), grouping: Grouping::default() }
    }
}

/// One group laid out: what it was laid out from, and what its cut and its walks found, by places in the group.
#[derive(Clone, Debug)]
struct KeptGroup<T: Copy> {
    bits: Vec<u64>,
    tags: Vec<T>,
    found: Found<T>,
    left: Vec<LeftCurve>,
    covered: Vec<usize>,
    nodes: usize,
}

impl<T: Copy + PartialEq> KeptArrangement<T> {
    /// THE PLACES OF THE CURVES TIED TO WHAT CHANGED since the drawing laid out before, ascending: the curves of every
    /// group a curve gone, changed or added stood in or reaches now, as the groups are taken to `curves` - what
    /// [`super::tied`] gives for the curves that changed, before and after, or more. `None` where it cannot tell
    /// without joining every group again: the first drawing, a curve left out (nothing is kept then), the weld or the
    /// touch distance of the whole drawing changed, more than half the curves changed. The pairs of boxes tried are
    /// those round what changed; the bits of every curve are read.
    pub fn changed_groups(&mut self, curves: &[TaggedCurve<T>], tolerance: Length) -> Option<Vec<usize>> {
        let Some(reach) = reach_of(curves, tolerance) else {
            *self = KeptArrangement::default();
            return None;
        };
        self.grouping.changed_groups(curves, reach)
    }

    /// THE REGIONS `curves` ENCLOSE, as [`super::regions_laid`] finds them, bit for bit: each group of the curves cut
    /// and walked again only where something it was laid out from differs. A drawing with a curve the arrangement
    /// leaves out (a number that is not finite, past the range) is laid out whole, and nothing is kept.
    pub fn regions_laid(&mut self, curves: &[TaggedCurve<T>], tolerance: Length, pieces: Pieces) -> Regions<T> {
        let Some(reach) = reach_of(curves, tolerance) else {
            *self = KeptArrangement::default();
            return super::regions_laid(curves, super::weld_of(tolerance), pieces);
        };
        let groups = self.grouping.groups(curves, reach);
        let Reach { tolerance, touch } = reach;
        let laid = Laying { tolerance, pieces, touch };
        let mut kept: FxHashMap<u64, Vec<KeptGroup<T>>> = FxHashMap::default();
        let mut whole = Whole::default();
        for places in groups {
            let bits = bits_of(&places, curves, laid);
            let hash = hash_of(&bits);
            let tags: Vec<T> = places.iter().filter_map(|&k| curves.get(k)).map(|c| c.tag).collect();
            let taken = self.groups.get_mut(&hash).and_then(|bucket| {
                let at = bucket.iter().position(|g| g.bits == bits && g.tags == tags)?;
                Some(bucket.swap_remove(at))
            });
            let group = taken.unwrap_or_else(|| laid_out(&places, curves, laid, Kept { bits, tags }));
            whole.take(&group, &places);
            kept.entry(hash).or_default().push(group);
        }
        self.groups = kept;
        whole.regions()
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
struct Laying {
    tolerance: Length,
    pieces: Pieces,
    touch: f64,
}

/// What a group is told by in the memory.
struct Kept<T> {
    bits: Vec<u64>,
    tags: Vec<T>,
}

/// The group of the curves at `places` cut and walked by itself, with the touch distance of the whole drawing.
fn laid_out<T: Copy>(places: &[usize], curves: &[TaggedCurve<T>], laid: Laying, kept: Kept<T>) -> KeptGroup<T> {
    let own: Vec<TaggedCurve<T>> = places.iter().filter_map(|&k| curves.get(k)).cloned().collect();
    let mut left = Vec::new();
    let asked = Cutting { tolerance: laid.tolerance, laid: laid.pieces, touch: Touch::Given(laid.touch) };
    let graph = cut::cut(&own, asked, &mut left);
    let found = walk::found(&graph, &own, laid.tolerance, laid.pieces, walk::Record::Regions);
    let Kept { bits, tags } = kept;
    KeptGroup { bits, tags, found, left, covered: graph.covered, nodes: graph.nodes.len() }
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
        Regions { list: faces.regions, outlines: faces.outlines, left, covered, refused: faces.refused }
    }
}

/// The bits of everything a group is laid out from but the tags: the weld, the pieces, the touch distance and every
/// number of every curve, each curve told apart from the next by its kind and its length.
fn bits_of<T: Copy>(places: &[usize], curves: &[TaggedCurve<T>], laid: Laying) -> Vec<u64> {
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

/// The numbers of `curve` by their bits, after a mark of its kind.
fn curve_bits(curve: &Curve, out: &mut Vec<u64>) {
    let sweep = |sweep: Sweep| match sweep {
        Sweep::Whole => [WHOLE_TURN, 0],
        Sweep::Part(angle) => [PART_TURN, angle.to_radians().to_bits()],
    };
    match curve {
        Curve::Line(s) => {
            out.extend([LINE, s.from.x.to_bits(), s.from.y.to_bits(), s.to.x.to_bits(), s.to.y.to_bits()]);
        }
        Curve::Round(a) => {
            out.extend([ROUND, a.centre.x.to_bits(), a.centre.y.to_bits(), a.radius.to_bits()]);
            out.push(a.start.to_radians().to_bits());
            out.extend(sweep(a.sweep));
        }
        Curve::Oval(e) => {
            out.extend([OVAL, e.centre.x.to_bits(), e.centre.y.to_bits(), e.major.x.to_bits(), e.major.y.to_bits()]);
            out.extend([e.minor.x.to_bits(), e.minor.y.to_bits(), e.start.to_radians().to_bits()]);
            out.extend(sweep(e.sweep));
        }
        Curve::Spline(b) => {
            let closed = match b.closure() {
                crate::Closure::Open => 0,
                crate::Closure::Closed => 1,
            };
            out.extend([
                SPLINE,
                closed,
                u64::try_from(b.knots().len()).unwrap_or(u64::MAX),
                u64::try_from(b.poles().len()).unwrap_or(u64::MAX),
            ]);
            out.extend(b.knots().iter().map(|k| k.to_bits()));
            out.extend(b.poles().iter().flat_map(|p| [p.x.to_bits(), p.y.to_bits()]));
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
