//! The leads of a profile pass: the pieces that bring the cutter from the air onto the wall and take it off again,
//! laid on the side of the path away from the material, and the check that they stay off the part.
//!
//! A straight lead runs square to the path; an arc lead is a quarter circle tangent to the path where it meets it,
//! so the cutter joins the wall moving along it. A lead is checked against every chain of the operation: no place of
//! it may stand nearer a chain than the distance the cutter keeps from it.

use qymcad_curve2::{Arc2, Curve, Ends2, MeetReach, Offset, OffsetRefusal, OffsetSide, Segment2, Sweep, Winding};
use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Angle, Length, Point2, Unit2, Vec2, tol};

use super::{Keep, ProfileRefusal, SidedChain};
use crate::Lead;
use crate::piece::Piece;

/// Where a lead meets the path, the way the path runs there and the side of it the air is on.
#[derive(Clone, Copy, Debug)]
pub(super) struct Meet {
    /// The place on the path.
    pub(super) at: Point2,
    /// The way the cutter moves along the path there.
    pub(super) way: Unit2,
    /// The side of the path, looking along `way`, that the air is on.
    pub(super) air: OffsetSide,
}

impl Meet {
    /// The direction square to the path towards the air, of length one.
    fn to_air(self) -> Vec2 {
        match self.air {
            OffsetSide::Left => self.way.left().get(),
            OffsetSide::Right => -self.way.left().get(),
        }
    }

    /// The way an arc lead turns: counter-clockwise where the air is on the left, so its tangent where it meets the
    /// path is the way of the path.
    fn turn(self) -> Winding {
        match self.air {
            OffsetSide::Left => Winding::CounterClockwise,
            OffsetSide::Right => Winding::Clockwise,
        }
    }
}

/// The pieces of the lead into the path at `meet`, ending there; none for [`Lead::Direct`];
/// `None` where the arc of the lead is not laid.
pub(super) fn lead_in(lead: Lead, meet: Meet) -> Option<Vec<Piece>> {
    match lead {
        Lead::Direct => Some(Vec::new()),
        Lead::Straight(size) => {
            let from = meet.at + meet.to_air() * size.length().mm;
            Some(vec![Piece::Line(Segment2 { from, to: meet.at })])
        }
        Lead::Arc(size) => {
            let r = size.length().mm;
            let centre = meet.at + meet.to_air() * r;
            let from = centre - meet.way.get() * r;
            Arc2::from_ends(centre, Ends2 { start: from, end: meet.at }, meet.turn()).map(|arc| vec![Piece::Arc(arc)])
        }
    }
}

/// The pieces of the lead out of the path at `meet`, starting there; none for [`Lead::Direct`];
/// `None` where the arc of the lead is not laid.
pub(super) fn lead_out(lead: Lead, meet: Meet) -> Option<Vec<Piece>> {
    match lead {
        Lead::Direct => Some(Vec::new()),
        Lead::Straight(size) => {
            let to = meet.at + meet.to_air() * size.length().mm;
            Some(vec![Piece::Line(Segment2 { from: meet.at, to })])
        }
        Lead::Arc(size) => {
            let r = size.length().mm;
            let centre = meet.at + meet.to_air() * r;
            let to = centre + meet.way.get() * r;
            Arc2::from_ends(centre, Ends2 { start: meet.at, end: to }, meet.turn()).map(|arc| vec![Piece::Arc(arc)])
        }
    }
}

/// The edge of the band within `keep` of the chains: every edge of every chain offset by `keep` to both sides, and
/// a circle of radius `keep` about every end of every edge. The edge of the band lies on these curves, and every
/// place of them stands no farther than `keep` from a chain, so a span of a lead between two places it meets them
/// stands wholly on one side of the edge.
pub(super) struct Band<'a, T: Copy> {
    /// The chains of the operation.
    chains: &'a [SidedChain<T>],
    /// The distance the cutter keeps from them.
    keep: Keep,
    /// The curves the edge of the band lies on.
    edge: Vec<Curve>,
}

impl<'a, T: Copy> Band<'a, T> {
    /// The band `keep` about `chains`. An edge offset past its radius on its inner side has no offset there: every
    /// place on that side within `keep` of it is within `keep` of its ends or its other side, whose curves are kept.
    ///
    /// # Errors
    ///
    /// [`ProfileRefusal::Offset`] for a chain whose edge is not a finite curve, which the chains of a sketch never
    /// are: a fault of the strategy.
    pub(super) fn of(chains: &'a [SidedChain<T>], keep: Keep) -> Result<Band<'a, T>, ProfileRefusal> {
        let mut edge: Vec<Curve> = Vec::new();
        for (index, sided) in chains.iter().enumerate() {
            let keep = keep.of(sided.side);
            for tagged in sided.chain.edges() {
                for side in [OffsetSide::Left, OffsetSide::Right] {
                    match tagged.curve.offset(Offset { distance: Length::mm(keep), side }) {
                        Ok(laid) => edge.extend(laid),
                        Err(OffsetRefusal::PastRadius { .. } | OffsetRefusal::CollapsesToNothing) => {}
                        Err(cause @ OffsetRefusal::NotFinite) => {
                            return Err(ProfileRefusal::Offset { chain: index, cause });
                        }
                    }
                }
                if let Some(ends) = tagged.curve.ends() {
                    edge.extend([ends.start, ends.end].map(|centre| round(centre, keep)));
                }
            }
        }
        Ok(Band { chains, keep, edge })
    }

    /// Whether the lead `pieces` keeps `keep` from every chain. Each piece is cut at every place it meets a curve of
    /// the edge of the band, so each span between two cuts stands wholly in the air or wholly in the band, and the
    /// middle of each span must stand at least `keep` less [`tol::OFFSET`] from the chains. Exact for a lead that
    /// joins its course at a chord of an ellipse or a spline laid within [`tol::SAG_MIN`], inside the band by the
    /// sag: the span past the place it climbs out is in the air.
    pub(super) fn clears(&self, pieces: &[Piece]) -> bool {
        pieces.iter().all(|piece| {
            let curve = piece.curve();
            let range = curve.range();
            let mut cuts: Vec<f64> = vec![range.from, range.to];
            for edge in &self.edge {
                cuts.extend(curve.meet(edge, MeetReach::Touch).iter().map(|meeting| meeting.on_first));
            }
            did(WorkKind::PairTried, self.edge.len());
            cuts.sort_by(f64::total_cmp);
            cuts.windows(2).all(|pair| match pair {
                [from, to] => self.clear(curve.at(f64::midpoint(*from, *to))),
                _ => true,
            })
        })
    }

    /// Whether `p` stands its distance from every chain.
    fn clear(&self, p: Point2) -> bool {
        self.chains.iter().all(|sided| {
            let off = sided.chain.distance_to(p).unwrap_or(f64::INFINITY);
            off >= self.keep.of(sided.side) - tol::OFFSET.mm
        })
    }
}

/// The whole circle of `radius` about `centre`.
fn round(centre: Point2, radius: f64) -> Curve {
    Curve::Round(Arc2 { centre, radius, start: Angle::radians(0.0), sweep: Sweep::Whole })
}
