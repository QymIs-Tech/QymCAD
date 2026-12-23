//! The pieces a profile pass runs along: the lines and arcs a controller moves by, laid from the exact curves of a
//! chain, and the course the cutter runs round one offset loop or along one offset chain.
//!
//! A line and an arc of a circle are kept exact. A whole circle is laid as two halves, since a move never turns a
//! whole turn. An ellipse and a spline, which no controller moves along, are laid as straight pieces within
//! [`tol::SAG_MIN`]; their offsets already stand within [`tol::OFFSET`] of the true offset, so a pass along them
//! stands within the sum of the two.

use qymcad_curve2::{Arc2, Closure, Contour, Curve, Segment2, Span, Sweep, Winding};
use qymcad_math::{Length, Point2, Unit2, tol};

/// A line or an arc of less than a whole turn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Piece {
    /// A straight piece.
    Line(Segment2),
    /// An arc; its sweep is [`Sweep::Part`].
    Arc(Arc2),
}

/// A piece cut in two.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Halves {
    /// From the start to the cut.
    pub(crate) first: Piece,
    /// From the cut to the end.
    pub(crate) second: Piece,
}

impl Piece {
    /// The piece as the exact plane curve it is.
    pub(crate) fn curve(self) -> Curve {
        match self {
            Piece::Line(line) => Curve::Line(line),
            Piece::Arc(arc) => Curve::Round(arc),
        }
    }

    /// Where it starts.
    pub(crate) fn start(self) -> Point2 {
        self.curve().at(0.0)
    }

    /// Where it ends.
    pub(crate) fn end(self) -> Point2 {
        self.curve().at(1.0)
    }

    /// The length.
    pub(crate) fn length(self) -> f64 {
        self.curve().length()
    }

    /// The way it runs at its start; `None` for a piece of no length.
    pub(crate) fn way_at_start(self) -> Option<Unit2> {
        self.curve().velocity(0.0).unit()
    }

    /// The way it runs at its end; `None` for a piece of no length.
    pub(crate) fn way_at_end(self) -> Option<Unit2> {
        self.curve().velocity(1.0).unit()
    }

    /// The same piece run the other way ([`Curve::reversed`]); `None` never for a line or an arc.
    pub(crate) fn reversed(self) -> Option<Piece> {
        Piece::of(&self.curve().reversed())
    }

    /// The piece cut at the middle of its length ([`Curve::piece`] over each half of its parameter, which runs
    /// evenly along a line and an arc); `None` never for a line or an arc.
    pub(crate) fn halves(self) -> Option<Halves> {
        let curve = self.curve();
        Some(Halves { first: halved(&curve, Half::First)?, second: halved(&curve, Half::Second)? })
    }

    /// THE PIECE CUT INTO `parts` EVEN PARTS, one at least, in the way it runs; empty never for a line or an arc.
    pub(crate) fn divided(self, parts: u32) -> Vec<Piece> {
        let curve = self.curve();
        let share = |at: u32| f64::from(at) / f64::from(parts.max(1));
        (0..parts.max(1))
            .filter_map(|at| Piece::of(&curve.piece(Span { from: share(at), to: share(at + 1) })))
            .collect()
    }

    /// The piece cut at the parameter `t`, from 0 at its start to 1 at its end; `None` never for a line or an arc.
    pub(crate) fn parted(self, t: f64) -> Option<Halves> {
        let curve = self.curve();
        let part = |from, to| Piece::of(&curve.piece(Span { from, to }));
        Some(Halves { first: part(0.0, t)?, second: part(t, 1.0)? })
    }

    /// The piece a curve is: a line, or an arc of less than a whole turn; `None` for any other curve.
    fn of(curve: &Curve) -> Option<Piece> {
        match curve {
            Curve::Line(line) => Some(Piece::Line(*line)),
            Curve::Round(arc) => match arc.sweep {
                Sweep::Part(_) => Some(Piece::Arc(*arc)),
                Sweep::Whole => None,
            },
            Curve::Oval(_) | Curve::Spline(_) => None,
        }
    }
}

/// A half of the parameter of a curve.
#[derive(Clone, Copy, Debug)]
enum Half {
    /// From the start to the middle.
    First,
    /// From the middle to the end.
    Second,
}

/// The piece of `curve` over `half` of its parameter: a whole circle gives its two half circles from its start angle
/// counter-clockwise.
fn halved(curve: &Curve, half: Half) -> Option<Piece> {
    let range = curve.range();
    let middle = f64::midpoint(range.from, range.to);
    let span = match half {
        Half::First => Span { from: range.from, to: middle },
        Half::Second => Span { from: middle, to: range.to },
    };
    Piece::of(&curve.piece(span))
}

/// The way an arc turns seen from +Z, by the sign of its sweep.
pub(crate) fn turn_of(arc: Arc2) -> Winding {
    if arc.sweep.radians() > 0.0 { Winding::CounterClockwise } else { Winding::Clockwise }
}

/// The pieces of a contour in its running order: lines and arcs as they are, a whole circle as two halves from its
/// start angle counter-clockwise (the way [`Sweep::Whole`] runs), an ellipse or a spline as straight pieces within
/// [`tol::SAG_MIN`]. Pieces shorter than [`tol::SAME_POINT`] are left out. `None` never for the curves of a contour.
pub(crate) fn pieces_of<T: Copy>(contour: &Contour<T>) -> Option<Vec<Piece>> {
    let mut out: Vec<Piece> = Vec::new();
    for edge in contour.edges() {
        match &edge.curve {
            Curve::Line(line) => out.push(Piece::Line(*line)),
            Curve::Round(arc) => match arc.sweep {
                Sweep::Part(_) => out.push(Piece::Arc(*arc)),
                Sweep::Whole => {
                    out.push(halved(&edge.curve, Half::First)?);
                    out.push(halved(&edge.curve, Half::Second)?);
                }
            },
            Curve::Oval(_) | Curve::Spline(_) => {
                let laid = edge.curve.polyline(tol::SAG_MIN);
                out.extend(laid.windows(2).filter_map(|pair| match pair {
                    [from, to] => Some(Piece::Line(Segment2 { from: *from, to: *to })),
                    _ => None,
                }));
            }
        }
    }
    out.retain(|piece| piece.length() > tol::SAME_POINT.mm);
    Some(out)
}

/// The pieces run the other way: their order reversed, each run backwards.
pub(crate) fn reversed(pieces: &[Piece]) -> Option<Vec<Piece>> {
    pieces.iter().rev().map(|piece| piece.reversed()).collect()
}

/// A closed loop of pieces begun at the middle of its longest piece: a lead there meets the wall along a whole piece,
/// away from the corners. Where several are as long (within [`tol::WELD`]) the one whose middle stands lowest, then
/// leftmost, is taken: the place hangs on the shape alone, so one outline is begun alike wherever it stands and
/// wherever the list of its edges begins. An open run, or an empty one, is returned as it is. `None` never for a line
/// or an arc.
pub(crate) fn begun_mid_longest(pieces: Vec<Piece>, closure: Closure) -> Option<Vec<Piece>> {
    if closure == Closure::Open {
        return Some(pieces);
    }
    let most = pieces.iter().map(|piece| piece.length()).fold(0.0, f64::max);
    let mut chosen: Option<Chosen> = None;
    for (index, piece) in pieces.iter().enumerate() {
        if piece.length() < most - tol::WELD.mm {
            continue;
        }
        let halves = piece.halves()?;
        let middle = halves.first.end();
        if chosen.as_ref().is_none_or(|best| best.stands_after(middle)) {
            chosen = Some(Chosen { index, halves, middle });
        }
    }
    let Some(chosen) = chosen else {
        return Some(pieces);
    };
    Some(begun_in(&pieces, chosen.index, chosen.halves))
}

/// The longest piece a loop is begun in, as far as it is found.
struct Chosen {
    /// Its place in the loop.
    index: usize,
    /// It cut at its middle.
    halves: Halves,
    /// Its middle.
    middle: Point2,
}

impl Chosen {
    /// Whether a loop is begun at `middle` rather than here: the lower first, the more to the left of two as low.
    fn stands_after(&self, middle: Point2) -> bool {
        if (middle.y - self.middle.y).abs() > tol::WELD.mm {
            return middle.y < self.middle.y;
        }
        middle.x < self.middle.x - tol::WELD.mm
    }
}

/// The closed loop of `pieces` begun inside the piece at `index`, where `halves` cut it.
fn begun_in(pieces: &[Piece], index: usize, halves: Halves) -> Vec<Piece> {
    let mut out = Vec::with_capacity(pieces.len() + 1);
    out.push(halves.second);
    out.extend(pieces.iter().skip(index + 1).copied());
    out.extend(pieces.iter().take(index).copied());
    out.push(halves.first);
    out.retain(|piece| piece.length() > tol::SAME_POINT.mm);
    out
}

/// A place of a course of pieces.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Place {
    /// The place of its piece in the loop.
    index: usize,
    /// The parameter on the piece.
    t: f64,
    /// Where it stands.
    pub(crate) point: Point2,
}

impl Place {
    /// The place of its piece in the course.
    pub(crate) fn index(self) -> usize {
        self.index
    }

    /// The parameter on that piece, from 0 to 1.
    pub(crate) fn share(self) -> f64 {
        self.t
    }
}

/// The place of a loop of pieces nearest a point.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Nearest {
    /// The place.
    pub(crate) place: Place,
    /// How far from the point asked.
    pub(crate) distance: f64,
}

/// The place of the loop of `pieces` nearest `p` ([`Curve::nearest`] on every piece), with its
/// piece and its parameter there: a [`qymcad_curve2::Contour`] answers the distance alone, and the loop is begun at the
/// place. `None` for no piece.
pub(crate) fn nearest(pieces: &[Piece], p: Point2) -> Option<Nearest> {
    let places = pieces.iter().enumerate().map(|(index, piece)| {
        let at = piece.curve().nearest(p);
        Nearest { place: Place { index, t: at.t, point: at.point }, distance: at.point.distance(p) }
    });
    places.min_by(|a, b| a.distance.total_cmp(&b.distance))
}

/// The closed loop of `pieces` begun at the place `at` of it; `None` never for a line or an arc.
pub(crate) fn begun_at(pieces: &[Piece], at: Place) -> Option<Vec<Piece>> {
    Some(begun_in(pieces, at.index, pieces.get(at.index)?.parted(at.t)?))
}

/// The shorter way along the closed loop of `pieces` from the place `from` of it to the place nearest `to`, run either
/// way round; `None` never for a line or an arc.
pub(crate) fn along_between(pieces: &[Piece], from: Place, to: Point2) -> Option<Vec<Piece>> {
    let round = begun_at(pieces, from)?;
    let far = far_along(&round, nearest(&round, to)?.place);
    let back = length_of(&round) - far;
    let round = if back < far { reversed(&round)? } else { round };
    upto(&round, Length::mm(far.min(back)))
}

/// The course `pieces` from its start to the place `far` along it; `None` never for a line or an arc.
pub(crate) fn upto(pieces: &[Piece], far: Length) -> Option<Vec<Piece>> {
    let end = place_at(pieces, far.mm)?;
    let mut out = pieces.get(..end.index)?.to_vec();
    out.push(pieces.get(end.index)?.parted(end.t)?.first);
    out.retain(|piece| piece.length() > tol::SAME_POINT.mm);
    Some(out)
}

/// The closed loop of `pieces` begun where it begins, then in the middle of each of its pieces, the longest first.
pub(crate) fn begun_in_turn(pieces: &[Piece]) -> impl Iterator<Item = Vec<Piece>> + '_ {
    let mut order: Vec<usize> = (0..pieces.len()).collect();
    let long = |index: &usize| pieces.get(*index).map_or(0.0, |piece| piece.length());
    order.sort_by(|one, other| long(other).total_cmp(&long(one)));
    let middles = order.into_iter().filter_map(|index| Some(begun_in(pieces, index, pieces.get(index)?.halves()?)));
    std::iter::once(pieces.to_vec()).chain(middles)
}

/// How long the course `pieces` is.
pub(crate) fn length_of(pieces: &[Piece]) -> f64 {
    pieces.iter().map(|piece| piece.length()).sum()
}

/// The place `far` along the course `pieces`, its end for one past it; `None` for no piece.
pub(crate) fn place_at(pieces: &[Piece], far: f64) -> Option<Place> {
    let mut left = far;
    for (index, piece) in pieces.iter().enumerate() {
        let long = piece.length();
        if left <= long {
            let t = (left / long).clamp(0.0, 1.0);
            return Some(Place { index, t, point: piece.curve().at(t) });
        }
        left -= long;
    }
    let index = pieces.len().checked_sub(1)?;
    Some(Place { index, t: 1.0, point: pieces.last()?.end() })
}

/// How far along the course `pieces` its place `at` stands: [`place_at`] the other way.
pub(crate) fn far_along(pieces: &[Piece], at: Place) -> f64 {
    let on = pieces.get(at.index).map_or(0.0, |piece| piece.length() * at.t);
    length_of(pieces.get(..at.index).unwrap_or(pieces)) + on
}
