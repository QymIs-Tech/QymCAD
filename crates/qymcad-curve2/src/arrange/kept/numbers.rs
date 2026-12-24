//! THE NUMBERS OF THE CURVES OF AN ARRANGEMENT: what tells a curve from another, bit for bit, and whether the curves of a
//! drawing went by one shift. A curve that shares its numbers with the one before it (a spline cloned) is told by that
//! alone, its numbers not read: of a drawing of 3 236 curves a frame of a drag reads those it moved.

use qymcad_math::{Point2, Vec2};

use super::super::{Curve, TaggedCurve};
use crate::Sweep;

#[cfg(test)]
mod tests;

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

/// Two things of one kind asked whether they are one, by their bits.
pub(in crate::arrange) struct Alike<'c, C: ?Sized> {
    pub(in crate::arrange) one: &'c C,
    pub(in crate::arrange) other: &'c C,
}

/// WHETHER TWO CURVES ARE ONE, number for number by their bits.
pub(in crate::arrange) fn same_curve(curves: &Alike<'_, Curve>) -> bool {
    match (curves.one, curves.other) {
        (Curve::Line(one), Curve::Line(other)) => one.from.same_bits(other.from) && one.to.same_bits(other.to),
        (Curve::Round(one), Curve::Round(other)) => {
            one.centre.same_bits(other.centre)
                && same_numbers(&Alike {
                    one: &[one.radius, one.start.to_radians()],
                    other: &[other.radius, other.start.to_radians()],
                })
                && same_sweep(&Alike { one: &one.sweep, other: &other.sweep })
        }
        (Curve::Oval(one), Curve::Oval(other)) => {
            let axes = |oval: &crate::EllipseArc2| {
                [oval.major.x, oval.major.y, oval.minor.x, oval.minor.y, oval.start.to_radians()]
            };
            one.centre.same_bits(other.centre)
                && same_numbers(&Alike { one: &axes(one), other: &axes(other) })
                && same_sweep(&Alike { one: &one.sweep, other: &other.sweep })
        }
        (Curve::Spline(one), Curve::Spline(other)) => {
            let knots = Alike { one: one.knots(), other: other.knots() };
            let poles = Alike { one: one.poles(), other: other.poles() };
            one.closure() == other.closure()
                && (core::ptr::eq(knots.one, knots.other) || same_numbers(&knots))
                && (core::ptr::eq(poles.one, poles.other) || same_points(&poles))
        }
        (Curve::Line(_) | Curve::Round(_) | Curve::Oval(_) | Curve::Spline(_), _) => false,
    }
}

/// Whether the numbers of one are those of the other, by their bits.
fn same_numbers(numbers: &Alike<'_, [f64]>) -> bool {
    let Alike { one, other } = *numbers;
    one.len() == other.len() && one.iter().zip(other).all(|(one, other)| one.to_bits() == other.to_bits())
}

/// Whether the places of one are those of the other, by the bits of their numbers.
fn same_points(points: &Alike<'_, [Point2]>) -> bool {
    let Alike { one, other } = *points;
    one.len() == other.len() && one.iter().zip(other).all(|(one, other)| one.same_bits(*other))
}

/// Whether two sweeps are one, by the bits of their turns.
fn same_sweep(sweeps: &Alike<'_, Sweep>) -> bool {
    match (sweeps.one, sweeps.other) {
        (Sweep::Whole, Sweep::Whole) => true,
        (Sweep::Part(one), Sweep::Part(other)) => one.to_radians().to_bits() == other.to_radians().to_bits(),
        (Sweep::Whole, Sweep::Part(_)) | (Sweep::Part(_), Sweep::Whole) => false,
    }
}

/// How far two numbers of a curve gone by one shift may stand apart: the rounding of the sums a drag moves its points
/// by, 1e-12 mm at 10 m, a thousand times over, and a hundred times under the weld.
pub(super) const DRIFT: f64 = 1e-9;

/// Whether two numbers of a curve gone by one shift, `off` apart, are one number ([`DRIFT`]).
pub(super) fn one_number(off: f64) -> bool {
    off.abs() <= DRIFT
}

/// Curves before and now, in one order.
#[derive(Clone, Copy)]
pub(super) struct Went<'c, T> {
    pub(super) was: &'c [TaggedCurve<T>],
    pub(super) now: &'c [TaggedCurve<T>],
}

impl<T: Copy + PartialEq> Went<'_, T> {
    /// Whether the curves have the tags they had, one for one.
    pub(super) fn of_one_name(&self) -> bool {
        self.was.len() == self.now.len() && self.was.iter().zip(self.now).all(|(was, now)| was.tag == now.tag)
    }

    /// Whether the curves are what they were, tag for tag and bit for bit.
    pub(super) fn nowhere(&self) -> bool {
        self.of_one_name()
            && self.was.iter().zip(self.now).all(|(was, now)| same_curve(&Alike { one: &was.curve, other: &now.curve }))
    }

    /// THE SHIFT THE CURVES WENT BY: every coordinate of every curve gone by one shift, every size and turn as it was.
    /// `None` where they did more than go.
    pub(super) fn shift(&self) -> Option<Vec2> {
        if self.was.len() != self.now.len() {
            return None;
        }
        let mut by = Shift { along_x: None, along_y: None };
        let mut bits = Vec::new();
        for (was, now) in self.was.iter().zip(self.now) {
            if same_curve(&Alike { one: &was.curve, other: &now.curve }) {
                if !(gone(0.0, &mut by.along_x) && gone(0.0, &mut by.along_y)) {
                    return None;
                }
                continue;
            }
            bits.clear();
            curve_bits(&was.curve, &mut bits);
            if !by.takes(&bits, &now.curve) {
                return None;
            }
        }
        Some(Vec2 { x: by.along_x?, y: by.along_y? })
    }
}

/// The shift curves went by as far as it is told yet.
struct Shift {
    along_x: Option<f64>,
    along_y: Option<f64>,
}

/// Whether a coordinate gone by `step` went by the one shift `by`, told by the first coordinate asked.
fn gone(step: f64, by: &mut Option<f64>) -> bool {
    one_number(*by.get_or_insert(step) - step)
}

impl Shift {
    /// Whether the curve whose numbers were `was` ([`curve_bits`]) stands as `now` by going by this shift alone.
    fn takes(&mut self, was: &[u64], now: &Curve) -> bool {
        let mut stood = was.iter().copied();
        let mut whole = true;
        each_number(now, &mut |number| {
            let Some(before) = stood.next() else {
                whole = false;
                return;
            };
            whole &= match number {
                Number::Mark(mark) => mark == before,
                Number::Size(value) => one_number(value - f64::from_bits(before)),
                Number::X(value) => gone(value - f64::from_bits(before), &mut self.along_x),
                Number::Y(value) => gone(value - f64::from_bits(before), &mut self.along_y),
            };
        });
        whole && stood.next().is_none()
    }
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
