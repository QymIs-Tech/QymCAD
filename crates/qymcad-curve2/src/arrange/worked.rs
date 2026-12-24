//! WHAT IS WORKED OUT ONCE FOR CURVES THAT STAND: where a curve crosses itself, where two curves meet, and the pieces a
//! free-form curve is cut into, each kept by the number its curve is known by. A group of curves cut again for one of
//! them moved meets and cuts that one alone; the pieces of the others come back with what they remember of themselves
//! (their points laid, length and area). The numbers name curves by their bits, so what is kept is what would be worked
//! out again, bit for bit. Reported behaviour: the end of one line dragged over an imported drawing had some hundred
//! splines it stood by met with each other, cut and measured on every frame, 38 ms of it.

use rustc_hash::FxHashMap;

use qymcad_threads::{ThreadBudget, map_on};

use super::{BoxPair, Curve};
use crate::meet::{Asked, Part, Partner};
use crate::{MeetReach, Meeting, Span};

/// The fewest curves or pairs of curves a thread is started for: two splines following on are met in some 0.1 ms.
const LEAST_RUN: usize = 16;

/// The numbers of two curves, the one earlier in the drawing first: their meetings tell the parameters in that order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Numbers {
    pub(super) first: u64,
    pub(super) second: u64,
}

/// What is known of the curves met and cut so far.
#[derive(Clone, Debug, Default)]
pub(super) struct Worked {
    /// Where each curve crosses itself.
    own: FxHashMap<u64, Vec<Meeting>>,
    /// Where two curves meet by the touch distance; none for most pairs whose boxes meet.
    met: FxHashMap<Numbers, Vec<Meeting>>,
    /// The pieces each free-form curve was cut into last.
    pieces: FxHashMap<u64, FxHashMap<SpanBits, BothWays>>,
}

/// The ends of a piece by their bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct SpanBits {
    from: u64,
    to: u64,
}

/// A piece of a curve as it runs along it, and run the other way.
#[derive(Clone, Debug)]
pub(super) struct BothWays {
    pub(super) along: Curve,
    pub(super) back: Curve,
}

impl BothWays {
    /// The piece of `curve` over `span`. The length of a spline is measured before it is turned round, so both ways
    /// keep one; another curve remembers none.
    fn of(curve: &Curve, span: Span) -> BothWays {
        let along = curve.piece(span);
        if let Curve::Spline(_) = along {
            let _remembered = along.length();
        }
        BothWays { back: along.reversed(), along }
    }
}

/// The curves of a cut with the number each is known by.
#[derive(Clone, Copy)]
pub(super) struct Numbered<'c> {
    pub(super) curves: &'c [&'c Curve],
    pub(super) numbers: &'c [u64],
}

impl Worked {
    /// Every curve at `places` of `among` and every one of `pairs` worked out where it is not known, on `threads`.
    pub(super) fn meet(
        &mut self,
        among: Numbered<'_>,
        places: &[usize],
        pairs: &[BoxPair],
        threads: Option<&ThreadBudget>,
    ) {
        let partners: Vec<Partner<'_>> = among.curves.iter().map(|curve| Partner::of(curve)).collect();
        let number = |place: &usize| among.numbers.get(*place).copied();
        let alone: Vec<usize> =
            places.iter().copied().filter(|k| number(k).is_some_and(|n| !self.own.contains_key(&n))).collect();
        let crossed =
            map_on(threads, &alone, LEAST_RUN, |k| partners.get(*k).map_or_else(Vec::new, Partner::meet_itself));
        self.own.extend(alone.iter().filter_map(number).zip(crossed));
        let apart: Vec<BoxPair> = pairs
            .iter()
            .copied()
            .filter(|pair| among.pair(*pair).is_some_and(|numbers| !self.met.contains_key(&numbers)))
            .collect();
        let met =
            map_on(threads, &apart, LEAST_RUN, |pair| match (partners.get(pair.first), partners.get(pair.second)) {
                (Some(one), Some(other)) => one.meet(other, Asked { reach: MeetReach::Touch, part: Part::Whole }),
                (None, _) | (_, None) => Vec::new(),
            });
        self.met.extend(apart.iter().filter_map(|pair| among.pair(*pair)).zip(met));
    }

    /// Where the curve `number` crosses itself, as [`Worked::meet`] found it.
    pub(super) fn own(&self, number: u64) -> &[Meeting] {
        self.own.get(&number).map_or(&[], Vec::as_slice)
    }

    /// Where the two curves of `numbers` meet, as [`Worked::meet`] found it.
    pub(super) fn met(&self, numbers: Numbers) -> &[Meeting] {
        self.met.get(&numbers).map_or(&[], Vec::as_slice)
    }

    /// The pieces of `curve`, known by `number`, for one cut of it: given back by [`Worked::cut`].
    pub(super) fn pieces<'c>(&mut self, curve: &'c Curve, number: u64) -> PiecesOf<'c> {
        PiecesOf { curve, number, was: self.pieces.remove(&number).unwrap_or_default(), now: FxHashMap::default() }
    }

    /// The pieces a cut asked for, kept for the next; those it did not ask for go.
    pub(super) fn cut(&mut self, pieces: PiecesOf<'_>) {
        if !pieces.now.is_empty() {
            let _was = self.pieces.insert(pieces.number, pieces.now);
        }
    }

    /// The curve `number` is gone: nothing of it is kept but its meetings, which go pair by pair ([`Worked::parted`]).
    pub(super) fn gone(&mut self, number: u64) {
        let _own = self.own.remove(&number);
        let _pieces = self.pieces.remove(&number);
    }

    /// Only the meetings of the curves that stand by each other are kept, as `stand` says of the numbers of two.
    pub(super) fn stand(&mut self, stand: impl Fn(Numbers) -> bool) {
        self.met.retain(|numbers, _| stand(*numbers));
    }

    /// The two curves of `numbers` stand by each other no more.
    pub(super) fn parted(&mut self, numbers: Numbers) {
        let Numbers { first, second } = numbers;
        let _met = self.met.remove(&numbers);
        let _met = self.met.remove(&Numbers { first: second, second: first });
    }
}

impl Numbered<'_> {
    /// The numbers of the curves of `pair`.
    pub(super) fn pair(&self, pair: BoxPair) -> Option<Numbers> {
        Some(Numbers { first: *self.numbers.get(pair.first)?, second: *self.numbers.get(pair.second)? })
    }
}

/// A curve being cut, and the pieces of it known.
pub(super) struct PiecesOf<'c> {
    pub(super) curve: &'c Curve,
    number: u64,
    was: FxHashMap<SpanBits, BothWays>,
    now: FxHashMap<SpanBits, BothWays>,
}

impl PiecesOf<'_> {
    /// The piece of the curve over `span`, both ways along it. A segment and an arc are cut in closed form and are not
    /// kept.
    pub(super) fn over(&mut self, span: Span) -> BothWays {
        match self.curve {
            Curve::Line(_) | Curve::Round(_) => BothWays::of(self.curve, span),
            Curve::Oval(_) | Curve::Spline(_) => {
                let bits = SpanBits { from: span.from.to_bits(), to: span.to.to_bits() };
                let PiecesOf { curve, was, now, .. } = self;
                now.entry(bits)
                    .or_insert_with(|| was.remove(&bits).unwrap_or_else(|| BothWays::of(curve, span)))
                    .clone()
            }
        }
    }

    /// The length of the piece of the curve over `span`, mm.
    pub(super) fn length(&mut self, span: Span) -> f64 {
        match self.curve {
            Curve::Line(_) | Curve::Round(_) => self.curve.piece(span).length(),
            Curve::Oval(_) | Curve::Spline(_) => self.over(span).along.length(),
        }
    }
}
