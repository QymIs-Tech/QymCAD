//! The curves of a drawing drawn again on top of an earlier one, told before anything is cut.

use rustc_hash::FxHashMap;

use qymcad_math::{Box2, Length, Span2, tol};

use super::super::Curve;
use super::super::kept::{Alike, same_curve};
use crate::contour::default_sag;

/// Whether a curve of a drawing is drawn in it before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::arrange) enum Repeat {
    /// It is the first on its place.
    First,
    /// An earlier curve runs over the same place: its pieces lie on the pieces of that one.
    Of {
        /// The place of the earlier curve.
        earlier: usize,
    },
}

/// WHICH OF `curves` REPEAT AN EARLIER ONE: a spline number for number (its meetings are searched for, and a drawing
/// holding each outline several times asks for the square of the copies), and a closed curve by the way it runs, within
/// `tolerance`, wherever it begins and whichever way round it goes. Two closed curves on one place have no single place
/// they meet at, so nothing else of the arrangement tells them for one. Reported behaviour: a drawing held each inner
/// outline twice, the second begun at another point; the two bounded two regions on one place, one a hole of the
/// other, and the shape could not be extruded.
pub(in crate::arrange) fn repeats(curves: &[&Curve], tolerance: Length) -> Vec<Repeat> {
    // a spline is asked against those that begin and end where it does: a drawing holds few such
    let mut seen: FxHashMap<EndBits, Vec<usize>> = FxHashMap::default();
    let mut is: Vec<Repeat> = Vec::with_capacity(curves.len());
    for (place, curve) in curves.iter().enumerate() {
        let Curve::Spline(spline) = curve else {
            is.push(Repeat::First);
            continue;
        };
        let (Some(from), Some(to)) = (spline.poles().first(), spline.poles().last()) else {
            is.push(Repeat::First);
            continue;
        };
        let bits = EndBits {
            from: PointBits { x: from.x.to_bits(), y: from.y.to_bits() },
            to: PointBits { x: to.x.to_bits(), y: to.y.to_bits() },
        };
        let alike = seen.entry(bits).or_default();
        let one = |earlier: &&usize| {
            curves.get(**earlier).is_some_and(|other| same_curve(&Alike { one: other, other: curve }))
        };
        if let Some(earlier) = alike.iter().find(one) {
            is.push(Repeat::Of { earlier: *earlier });
        } else {
            alike.push(place);
            is.push(Repeat::First);
        }
    }
    // two curves on one place have one box: each is asked against those whose box begins where its own does alone
    let mut loops: Vec<ClosedLoop<'_>> = curves
        .iter()
        .enumerate()
        .filter(|(place, curve)| is.get(*place) == Some(&Repeat::First) && curve.is_closed())
        .filter_map(|(place, curve)| match curve.bounds() {
            Box2::Spanned(span) => Some(ClosedLoop { place, curve, span }),
            Box2::Empty => None,
        })
        .collect();
    loops.sort_by(|a, b| a.span.min.x.total_cmp(&b.span.min.x).then(a.place.cmp(&b.place)));
    for (k, one) in loops.iter().enumerate() {
        for other in loops.iter().skip(k + 1).take_while(|other| other.span.min.x - one.span.min.x <= BOX_OFF.mm) {
            let later = one.place.max(other.place);
            if is.get(later) == Some(&Repeat::First)
                && one.runs_over(other, tolerance)
                && let Some(slot) = is.get_mut(later)
            {
                *slot = Repeat::Of { earlier: one.place.min(other.place) };
            }
        }
    }
    is
}

/// The bits of the first and the last pole of a spline.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct EndBits {
    from: PointBits,
    to: PointBits,
}

/// The bits of a place.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct PointBits {
    x: u64,
    y: u64,
}

/// A closed curve of a drawing: its place in the list and its box.
struct ClosedLoop<'a> {
    place: usize,
    curve: &'a Curve,
    span: Span2,
}

impl ClosedLoop<'_> {
    /// Whether this loop and `other` run over one place: their boxes are one, they are as long as each other to
    /// [`AS_LONG`], and every place `other` is laid at stands on this one.
    fn runs_over(&self, other: &ClosedLoop<'_>, tolerance: Length) -> bool {
        if self.span.min.distance(other.span.min) > BOX_OFF.mm || self.span.max.distance(other.span.max) > BOX_OFF.mm {
            return false;
        }
        let long = self.curve.length();
        (other.curve.length() - long).abs() <= AS_LONG * long
            && other
                .curve
                .places(default_sag(other.curve))
                .into_iter()
                .all(|t| self.curve.nearest_within(other.curve.at(t), tolerance).is_some())
    }
}

/// How far apart the boxes of two loops on one place may stand: the box of an ellipse or a spline is read off the
/// points it is laid at, which stand elsewhere from another start.
const BOX_OFF: Length = Length::mm(2.0 * tol::SAG_MAX.mm);

/// How far apart, as a share, the lengths of two loops on one place may stand: a loop that runs twice over the way of
/// another is twice as long, and the length of one ellipse is summed a little otherwise from another start.
const AS_LONG: f64 = 0.01;
