//! A GROUP OF CURVES LAID OUT PART BY PART. The boxes of a group meet, its curves mostly do not: a line led across a
//! drawing stands by every outline its box covers and meets the few it runs over. The curves of a group that meet one
//! another, or lie one on top of another, closed over that, are a part of it; a part is cut and walked by itself, kept
//! by the numbers of its curves, and taken as it is while they stand. The faces of the parts put together
//! ([`Whole`]) are those of the cut of the whole group, bit for bit: two curves that never meet share no node but where
//! their nodes weld, and parts whose nodes stand that near are cut as one ([`near_parts`]).

use std::sync::Arc;

use rustc_hash::FxHashMap;

use qymcad_math::{Groups, Joined, Length, Point2};

use super::super::cut::{self, Cutting, Repeat, Touch};
use super::super::walk::{self, Alone, Face, Found, Refused};
use super::super::worked::{Numbered, Worked};
use super::super::{BoxPair, Curve, LeftCurve, Regions, TaggedCurve};
use super::{LaidBy, Laying};
use crate::ContourRefusal;

/// What the cut and the walks of some curves found, by the places of the curves among them.
#[derive(Clone, Debug)]
pub(super) struct LaidOut<T: Copy> {
    pub(super) found: Found<T>,
    pub(super) left: Vec<LeftCurve>,
    pub(super) covered: Vec<usize>,
    /// How many nodes the graph has: its pieces are told by nodes below that.
    pub(super) nodes: usize,
}

/// A part of a group laid out, by the numbers of its curves in their order.
#[derive(Clone, Debug)]
pub(super) struct KeptPart<T: Copy> {
    numbers: Vec<u64>,
    by: LaidBy,
    out: LaidOut<T>,
    /// The nodes of its graph.
    nodes: Vec<Point2>,
}

/// How much of the distance the ends at a node may stand apart they stand by at most to be joined whatever the rounding.
const CLEAR: f64 = 0.99;

impl<T: Copy> KeptPart<T> {
    /// This part with every edge told by what `name` gives for its tag.
    pub(super) fn tagged<U: Copy>(&self, name: &dyn Fn(T) -> U) -> KeptPart<U> {
        KeptPart { numbers: self.numbers.clone(), by: self.by, out: self.out.tagged(name), nodes: self.nodes.clone() }
    }

    /// This part as `laid` finds it, the drawing's touch distance alone another: a cut meets two curves by their own, and
    /// that of the drawing says only how far apart the ends at a node may stand. `None` where a contour is refused or
    /// open, or its ends stand so far apart that the other distance may tell otherwise of them.
    fn touching_at(&self, laid: Laying<'_>) -> Option<KeptPart<T>> {
        let by = laid.by();
        if (LaidBy { touch: by.touch, ..self.by }) != by || !self.out.found.refused.is_empty() {
            return None;
        }
        let gap = |touch: u64| walk::gap_at_nodes(laid.tolerance, f64::from_bits(touch)).mm;
        let clear = CLEAR * gap(self.by.touch).min(gap(by.touch));
        let faces = self.out.found.inner.iter().chain(&self.out.found.outer);
        let joined = faces.map(|face| face.contour.loosest()).all(|loosest| loosest.is_some_and(|off| off <= clear));
        joined.then(|| KeptPart { by, ..self.clone() })
    }
}

impl<T: Copy> LaidOut<T> {
    /// The same, every edge told by what `name` gives for its tag.
    pub(super) fn tagged<U: Copy>(&self, name: &dyn Fn(T) -> U) -> LaidOut<U> {
        self.with(self.found.tagged(name))
    }

    /// The faces `found` in the place of these, of the same curves cut alike.
    pub(super) fn with<U: Copy>(&self, found: Found<U>) -> LaidOut<U> {
        LaidOut { found, left: self.left.clone(), covered: self.covered.clone(), nodes: self.nodes }
    }
}

/// The parts of the pass before, each by the number of its first curve.
pub(super) struct PartsBefore<T: Copy> {
    parts: FxHashMap<u64, Arc<KeptPart<T>>>,
}

impl<T: Copy> PartsBefore<T> {
    /// `parts` to be taken by their numbers.
    pub(super) fn of<'p>(parts: impl Iterator<Item = &'p Arc<KeptPart<T>>>) -> PartsBefore<T>
    where
        T: 'p,
    {
        PartsBefore { parts: parts.filter_map(|part| Some((*part.numbers.first()?, part.clone()))).collect() }
    }

    /// The part of the curves `numbers`, laid out as `laid` or found alike by it.
    fn part(&self, numbers: &[u64], laid: Laying<'_>) -> Option<Arc<KeptPart<T>>> {
        let part = self.parts.get(numbers.first()?).filter(|part| part.numbers == numbers)?;
        if part.by == laid.by() { Some(part.clone()) } else { part.touching_at(laid).map(Arc::new) }
    }
}

/// The curves of a group in the order of the drawing, the number each is known by, and the pairs of them whose boxes
/// meet, by their places in the group.
#[derive(Clone, Copy)]
pub(super) struct GroupOf<'g, T> {
    pub(super) curves: &'g [TaggedCurve<T>],
    pub(super) numbers: &'g [u64],
    pub(super) pairs: &'g [BoxPair],
}

/// A group laid out, and the parts it was laid out of.
pub(super) struct LaidGroup<T: Copy> {
    pub(super) out: LaidOut<T>,
    pub(super) parts: Vec<Arc<KeptPart<T>>>,
}

impl<T: Copy> GroupOf<'_, T> {
    /// THE GROUP LAID OUT AS `laid`, only the parts of it cut that are none of `before`.
    pub(super) fn laid_out(self, laid: Laying<'_>, before: &PartsBefore<T>, worked: &mut Worked) -> LaidGroup<T> {
        let Met { pairs, mut union } = self.met(laid, worked);
        loop {
            let places = places_of(&mut union, self.curves.len());
            let known: Vec<Vec<u64>> = places.iter().map(|part| part_of(part, self.numbers)).collect();
            let of = PartPairs::of(&places, &pairs, self.curves.len());
            let mut parts: Vec<Arc<KeptPart<T>>> = Vec::with_capacity(places.len());
            for ((part, numbers), pairs) in places.iter().zip(known).zip(of.lists) {
                parts.push(before.part(&numbers, laid).unwrap_or_else(|| {
                    let curves = part_of(part, self.curves);
                    Arc::new(GroupOf { curves: &curves, numbers: &numbers, pairs: &pairs }.cut(laid, worked))
                }));
            }
            let near = near_parts(&parts, laid.tolerance);
            if near.is_empty() {
                let mut whole = Whole::default();
                parts.iter().zip(&places).for_each(|(part, places)| whole.take(&part.out, places));
                return LaidGroup { out: whole.laid_out(), parts };
            }
            for pair in near {
                let first = |part: usize| places.get(part).and_then(|part| part.first()).copied();
                if let (Some(one), Some(other)) = (first(pair.first), first(pair.second)) {
                    union.join(Joined { one, other });
                }
            }
        }
    }

    /// The pairs of the curves that meet, in the order of the pairs given, and the curves joined over them and over the
    /// curves that repeat an earlier one, those not known to `worked` worked out.
    fn met(&self, laid: Laying<'_>, worked: &mut Worked) -> Met {
        let curves: Vec<&Curve> = self.curves.iter().map(|c| &c.curve).collect();
        let repeats = cut::repeats(&curves, laid.tolerance);
        let mut union = Groups::new(curves.len());
        for (place, repeat) in repeats.iter().enumerate() {
            if let Repeat::Of { earlier } = repeat {
                union.join(Joined { one: *earlier, other: place });
            }
        }
        // a curve that repeats an earlier one is met with nothing, as in a cut
        let first = |place: usize| repeats.get(place) == Some(&Repeat::First);
        let places: Vec<usize> = (0..curves.len()).filter(|place| first(*place)).collect();
        let asked: Vec<BoxPair> =
            self.pairs.iter().copied().filter(|pair| first(pair.first) && first(pair.second)).collect();
        let among = Numbered { curves: &curves, numbers: self.numbers };
        worked.meet(among, &places, &asked, laid.threads);
        let meet = |pair: &BoxPair| among.pair(*pair).is_some_and(|numbers| !worked.met(numbers).is_empty());
        let pairs: Vec<BoxPair> = asked.into_iter().filter(meet).collect();
        for BoxPair { first, second } in &pairs {
            union.join(Joined { one: *first, other: *second });
        }
        Met { pairs, union }
    }

    /// The curves cut and walked by themselves, with the touch distance of the whole drawing.
    fn cut(self, laid: Laying<'_>, worked: &mut Worked) -> KeptPart<T> {
        let mut left = Vec::new();
        let asked = Cutting {
            tolerance: laid.tolerance,
            laid: laid.pieces,
            touch: Touch::Given(laid.touch),
            threads: laid.threads,
            pairs: cut::Pairs::Given { pairs: self.pairs, numbers: self.numbers },
        };
        let graph = cut::cut(self.curves, asked, &mut left, worked);
        let found = walk::found(&graph, self.curves, laid.tolerance, laid.pieces, walk::Record::Regions);
        let cut::Graph { nodes, covered, .. } = graph;
        let out = LaidOut { found, left, covered, nodes: nodes.len() };
        KeptPart { numbers: self.numbers.to_vec(), by: laid.by(), out, nodes }
    }
}

/// The curves of a group that meet: their pairs, and the curves joined over them.
struct Met {
    pairs: Vec<BoxPair>,
    union: Groups,
}

/// The items of `all` at `places`.
fn part_of<A: Clone>(places: &[usize], all: &[A]) -> Vec<A> {
    places.iter().filter_map(|&k| all.get(k)).cloned().collect()
}

/// The parts `union` joins the first `count` places into, each its places ascending, the parts by their first place.
fn places_of(union: &mut Groups, count: usize) -> Vec<Vec<usize>> {
    let mut at: FxHashMap<usize, usize> = FxHashMap::default();
    let mut parts: Vec<Vec<usize>> = Vec::new();
    for place in 0..count {
        let part = *at.entry(union.group(place)).or_insert_with(|| {
            parts.push(Vec::new());
            parts.len() - 1
        });
        if let Some(part) = parts.get_mut(part) {
            part.push(place);
        }
    }
    parts
}

/// Where a curve of a group stands among its parts.
#[derive(Clone, Copy, Default)]
struct Seat {
    part: usize,
    place: usize,
}

/// The pairs of the curves that meet given to the parts, by the places of the curves in their part.
struct PartPairs {
    lists: Vec<Vec<BoxPair>>,
}

impl PartPairs {
    /// The pairs `met` of `count` curves, by the `parts` they are in: both curves of a pair are in one.
    fn of(parts: &[Vec<usize>], met: &[BoxPair], count: usize) -> PartPairs {
        let mut seats = vec![Seat::default(); count];
        for (part, places) in parts.iter().enumerate() {
            for (place, &k) in places.iter().enumerate() {
                if let Some(seat) = seats.get_mut(k) {
                    *seat = Seat { part, place };
                }
            }
        }
        let mut lists: Vec<Vec<BoxPair>> = vec![Vec::new(); parts.len()];
        for pair in met {
            if let (Some(one), Some(other)) = (seats.get(pair.first), seats.get(pair.second))
                && let Some(list) = lists.get_mut(one.part)
            {
                list.push(BoxPair { first: one.place, second: other.place });
            }
        }
        PartPairs { lists }
    }
}

/// How many times the weld the nodes of two parts stand apart at least for the parts to weld nothing of each other: a
/// point is welded to a node nearer than the weld, and the node of its own part it stands at is as near it.
const APART: f64 = 2.0;

/// A node of a part.
struct NodeOf {
    at: Point2,
    part: usize,
}

/// THE PAIRS OF `parts` THAT MAY SHARE A NODE: a node of one stands within twice the weld of a node of the other. The
/// cut of both together may take the two for one, which the cut of each alone does not know.
fn near_parts<T: Copy>(parts: &[Arc<KeptPart<T>>], tolerance: Length) -> Vec<BoxPair> {
    if parts.len() < 2 {
        return Vec::new();
    }
    let mut all: Vec<NodeOf> = Vec::new();
    for (part, kept) in parts.iter().enumerate() {
        all.extend(kept.nodes.iter().map(|at| NodeOf { at: *at, part }));
    }
    all.sort_unstable_by(|one, other| one.at.x.total_cmp(&other.at.x));
    let reach = APART * tolerance.mm;
    let mut near = Vec::new();
    for (k, one) in all.iter().enumerate() {
        for other in all.iter().skip(k + 1).take_while(|other| other.at.x - one.at.x <= reach) {
            if other.part != one.part && one.at.distance(other.at) <= reach {
                near.push(BoxPair { first: one.part.min(other.part), second: one.part.max(other.part) });
            }
        }
    }
    near
}

/// THE FACES OF SEVERAL LAYOUTS PUT TOGETHER, by the places of their curves in the whole they are of.
pub(super) struct Whole<T: Copy> {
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
    /// The faces of `out`, whose curves stand at `places` of the whole, put among the others: each place in it read as
    /// its place in the whole, its pieces told apart from those of the others.
    pub(super) fn take(&mut self, out: &LaidOut<T>, places: &[usize]) {
        let place = |k: usize| places.get(k).copied().unwrap_or(k);
        let offset = self.nodes;
        let face = |f: &Face<T>| Face {
            contour: f.contour.clone(),
            start: place(f.start),
            component: f.component + offset,
            area: f.area,
            sample: f.sample,
        };
        let refused = |r: &Refused| Refused {
            start: place(r.start),
            refusal: match r.refusal {
                ContourRefusal::NotClosed { edge } => ContourRefusal::NotClosed { edge: place(edge) },
                refusal @ (ContourRefusal::NoEdges
                | ContourRefusal::NotFinite { .. }
                | ContourRefusal::WholeAmongOthers { .. }
                | ContourRefusal::Gap { .. }) => refusal,
            },
        };
        let LaidOut { found, left, covered, nodes } = out;
        self.inner.extend(found.inner.iter().map(face));
        self.outer.extend(found.outer.iter().map(face));
        self.refused.extend(found.refused.iter().map(refused));
        self.alone.extend(found.alone.iter().map(|a| Alone { curve: place(a.curve), made: a.made.clone() }));
        self.left.extend(left.iter().map(|l| LeftCurve { index: place(l.index), reason: l.reason }));
        self.covered.extend(covered.iter().map(|&k| place(k)));
        self.nodes += nodes;
    }

    /// The faces put together in the order the walks of the whole graph begin in.
    pub(super) fn laid_out(mut self) -> LaidOut<T> {
        self.inner.sort_by_key(|f| f.start);
        self.outer.sort_by_key(|f| f.start);
        self.refused.sort_by_key(|r| r.start);
        self.alone.sort_by_key(|a| a.curve);
        self.left.sort_by_key(|l| l.index);
        self.covered.sort_unstable();
        let Whole { inner, outer, refused, alone, left, covered, nodes } = self;
        LaidOut { found: Found::of_groups(walk::Faced { inner, outer, refused, alone }), left, covered, nodes }
    }

    /// The regions of the whole drawing: the faces in their order, the outlines given to the regions as holes over all
    /// of them.
    pub(super) fn regions(self) -> Regions<T> {
        let LaidOut { found, left, covered, .. } = self.laid_out();
        let faces = walk::assembled(found);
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
