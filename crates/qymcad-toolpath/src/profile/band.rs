//! The check that the leads and the helix of a profile stay off the part: no place of them may stand nearer a chain of
//! the operation than the distance the cutter keeps from it.

use qymcad_curve2::{Arc2, Curve, MeetReach, Offset, OffsetRefusal, OffsetSide, Sweep};
use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Angle, Length, Point2, tol};

use super::{Keep, ProfileRefusal, SidedChain};
use crate::piece::Piece;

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
