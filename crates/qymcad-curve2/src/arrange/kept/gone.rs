//! A GROUP OF CURVES GONE AS ONE, shifted and turned, LAID OUT AGAIN WITHOUT A CUT. Its curves meet where they met and
//! bound what they bounded, so its faces are the ones it had; where every edge of them is a curve run whole, the edge
//! of the cut now is that curve as it stands now, run the same way, and the contours of the faces are what cutting the
//! curves finds, bit for bit, whatever way the drawing went to where it stands; the area of a face is the one it had, and
//! its sample goes with it. What a cut decides by a distance within the rounding of
//! the turn from the weld or the touch distance it may decide otherwise.
//!
//! An edge cut out of a curve ends where the meeting is found, a number of the place it is found at: such a group is
//! cut. So is a group scaled: the weld is a length, two ends 0.0008 mm apart close a loop, and the same ends of the
//! drawing at twice the size do not.

use core::hash::Hash;

use rustc_hash::FxHashMap;

use qymcad_math::{Angle, Length, Point2, tol};

use super::super::walk::{Face, Faced, Found};
use super::super::{Curve, TaggedCurve};
use super::{DRIFT, one_number};
use crate::{Contour, Map2, Sweep, TaggedEdge};

/// The curves of a group as they stood where its faces were found, and as they stand now, in one order.
pub(super) struct Gone<'c, T> {
    /// As they stood.
    pub(super) was: &'c [TaggedCurve<T>],
    /// As they stand now.
    pub(super) now: &'c [TaggedCurve<T>],
    /// How far apart the ends of two edges at a node may stand (`walk::gap_at_nodes`).
    pub(super) gap: Length,
}

/// The way the edges of a face were taken from its walk.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Taken {
    /// As walked: a region.
    AsWalked,
    /// Turned round once: an outline, walked clockwise and told counter-clockwise.
    TurnedRound,
}

/// A place of a curve before and now.
#[derive(Clone, Copy)]
struct Stood {
    was: Point2,
    now: Point2,
}

impl<T: Copy + Eq + Hash> Gone<'_, T> {
    /// THE FACES `found` OF THE CURVES AS THEY STOOD, MADE OF THE CURVES AS THEY STAND NOW; `None` where the curves did
    /// more than go as one, or an edge is a piece cut out of a curve.
    pub(super) fn again(&self, found: &Found<T>) -> Option<Found<T>> {
        let map = self.map()?;
        let mut places: FxHashMap<T, Vec<usize>> = FxHashMap::default();
        for (place, curve) in self.was.iter().enumerate() {
            places.entry(curve.tag).or_default().push(place);
        }
        let face = |face: &Face<T>, taken: Taken| {
            Some(Face {
                contour: self.contour(&face.contour, taken, &places)?,
                start: face.start,
                component: face.component,
                area: face.area,
                sample: map.point(face.sample),
            })
        };
        Some(Found::of_groups(Faced {
            inner: found.inner.iter().map(|one| face(one, Taken::AsWalked)).collect::<Option<_>>()?,
            outer: found.outer.iter().map(|one| face(one, Taken::TurnedRound)).collect::<Option<_>>()?,
            refused: found.refused.clone(),
            alone: Vec::new(),
        }))
    }

    /// The shift and the turn every curve went by; `None` where they did more.
    fn map(&self) -> Option<Map2> {
        if self.was.len() != self.now.len() {
            return None;
        }
        let mut stood: Vec<Stood> = Vec::new();
        for (was, now) in self.was.iter().zip(self.now) {
            if !(Went { was: &was.curve, now: &now.curve }).of_one_make() {
                return None;
            }
            let places = places_of(&was.curve).into_iter().zip(places_of(&now.curve));
            stood.extend(places.map(|(was, now)| Stood { was, now }));
        }
        let first = *stood.first()?;
        let off = |one: &Stood| one.was.distance(first.was);
        let far = stood.iter().copied().max_by(|one, other| off(one).total_cmp(&off(other)))?;
        let turn = if off(&far) > tol::SAME_POINT.mm {
            (far.now - first.now).heading().to_radians() - (far.was - first.was).heading().to_radians()
        } else {
            0.0
        };
        let map = Map2::turn(first.was, Angle::radians(turn)).then(Map2::shift(first.now - first.was));
        stood.iter().all(|one| map.point(one.was).distance(one.now) <= DRIFT).then_some(map)
    }

    /// The contour `was` of whole curves made of them as they stand now, `places` the places of the curves by their
    /// tags; `None` where an edge is a piece cut out of its curve.
    fn contour(&self, was: &Contour<T>, taken: Taken, places: &FxHashMap<T, Vec<usize>>) -> Option<Contour<T>> {
        let again = |edge: &TaggedEdge<T>| {
            let curve = places.get(&edge.tag)?.iter().find_map(|place| self.edge(*place, &edge.curve, taken))?;
            Some(TaggedEdge { curve, tag: edge.tag })
        };
        let edges = was.edges().iter().map(again).collect::<Option<Vec<_>>>()?;
        Contour::joined(edges, self.gap).ok()
    }

    /// The curve at `place` as it stands now, run the way `edge` runs it as it stood; `None` where the edge is not that
    /// curve run whole.
    fn edge(&self, place: usize, edge: &Curve, taken: Taken) -> Option<Curve> {
        let was = run_whole(&self.was.get(place)?.curve, taken);
        let now = run_whole(&self.now.get(place)?.curve, taken);
        if *edge == was {
            Some(now)
        } else if *edge == was.reversed() {
            Some(now.reversed())
        } else {
            None
        }
    }
}

/// `curve` as a walk along the whole of it gives it for an edge: a closed one itself, an open one the piece over the
/// whole of its range, by the arithmetic every piece is made by.
fn run_whole(curve: &Curve, taken: Taken) -> Curve {
    let along = if curve.is_closed() { curve.clone() } else { curve.piece(curve.range()) };
    match taken {
        Taken::AsWalked => along,
        Taken::TurnedRound => along.reversed(),
    }
}

/// A curve as it stood and as it stands now.
struct Went<'a> {
    was: &'a Curve,
    now: &'a Curve,
}

impl Went<'_> {
    /// Whether two curves are of one kind and one size, each number of them to [`DRIFT`]: what tells them apart is where
    /// they stand and how they are turned ([`places_of`]).
    fn of_one_make(&self) -> bool {
        let sweeps = |one: Sweep, other: Sweep| match (one, other) {
            (Sweep::Whole, Sweep::Whole) => true,
            (Sweep::Part(one), Sweep::Part(other)) => one_number(one.to_radians() - other.to_radians()),
            (Sweep::Whole, Sweep::Part(_)) | (Sweep::Part(_), Sweep::Whole) => false,
        };
        match (self.was, self.now) {
            (Curve::Line(_), Curve::Line(_)) => true,
            (Curve::Round(one), Curve::Round(other)) => {
                one_number(one.radius - other.radius) && sweeps(one.sweep, other.sweep)
            }
            (Curve::Oval(one), Curve::Oval(other)) => {
                one_number(one.start.to_radians() - other.start.to_radians()) && sweeps(one.sweep, other.sweep)
            }
            (Curve::Spline(one), Curve::Spline(other)) => {
                one.closure() == other.closure()
                    && one.poles().len() == other.poles().len()
                    && one.knots().len() == other.knots().len()
                    && one.knots().iter().zip(other.knots()).all(|(one, other)| one_number(one - other))
            }
            (Curve::Line(_) | Curve::Round(_) | Curve::Oval(_) | Curve::Spline(_), _) => false,
        }
    }
}

/// The places that tell where a curve of a known make stands and how it is turned. A whole circle has its centre alone:
/// where round it its seam stands is no part of how it is drawn.
fn places_of(curve: &Curve) -> Vec<Point2> {
    match curve {
        Curve::Line(line) => vec![line.from, line.to],
        Curve::Round(arc) => {
            let ends = curve.ends().map(|ends| [ends.start, ends.end]);
            core::iter::once(arc.centre).chain(ends.into_iter().flatten()).collect()
        }
        Curve::Oval(oval) => vec![oval.centre, oval.centre + oval.major, oval.centre + oval.minor],
        Curve::Spline(spline) => spline.poles().to_vec(),
    }
}
