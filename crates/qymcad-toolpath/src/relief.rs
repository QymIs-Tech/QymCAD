//! The relief of inner corners: a round cutter leaves a fillet of its radius in an inner corner, so a square part does
//! not go into the window; a short cut out of the corner towards its vertex and back takes the fillet off. The one job
//! owned here: which corners of a course are relieved and how far each cut goes.

use qymcad_curve2::{Contour, Curve, MeetReach, OffsetSide, Segment2};
use qymcad_math::{Angle, Point2, Vec2, tol};

use crate::piece::Piece;

/// What is done at the inner corners of the walls. Kept by the record of an operation in the document.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum InnerCorners {
    /// The fillet the cutter leaves there stays.
    #[default]
    Rounded,
    /// The cutter runs out of the corner until its edge touches the vertex, and back.
    Relieved,
}

/// The shortest cut laid, mm: what the cutter leaves in a corner duller than that is under the play of a joint, and a
/// smooth curve laid in chords has no corner at all.
const LEAST: f64 = 0.05;

/// The sharpest corner relieved, deg between its walls: 30. The cut towards its vertex is 2.9 radii of the cutter
/// long there and takes more off the walls than it opens.
const SHARPEST: f64 = 30.0;

/// The cut out of one corner of a course.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Spur {
    /// The corner of the course.
    corner: Point2,
    /// Where the cut turns back.
    tip: Point2,
}

/// The walls a course runs beside.
pub(crate) struct Walls<'a> {
    /// Their curves.
    curves: Vec<&'a Curve>,
    /// How far from them the centre of the cutter keeps, mm.
    keep: f64,
}

impl<'a> Walls<'a> {
    /// The walls `chains`, kept `keep` off.
    pub(crate) fn of<T: Copy + 'a>(chains: impl IntoIterator<Item = &'a Contour<T>>, keep: f64) -> Walls<'a> {
        let curves = chains.into_iter().flat_map(|chain| chain.edges().iter().map(|edge| &edge.curve)).collect();
        Walls { curves, keep }
    }

    /// THE CUTS OUT OF THE INNER CORNERS of the closed or open course `pieces`, the air on the side `air` of its
    /// motion: at every corner it turns at towards the air, along the line half way between its two pieces until the
    /// cutter stands as near the walls there as it runs beside them.
    pub(crate) fn spurs(&self, pieces: &[Piece], air: OffsetSide) -> Vec<Spur> {
        let next = pieces.iter().cycle().skip(1);
        pieces.iter().zip(next).filter_map(|(piece, next)| self.spur(Joint { piece, next, air })).collect()
    }

    /// The cut out of the corner at `joint`: towards the vertex until the cutter touches a wall; `None` where no corner
    /// is relieved, or no wall stands past it.
    fn spur(&self, joint: Joint<'_>) -> Option<Spur> {
        let Opening { corner, out, vertex } = self.opening(joint)?;
        // a wall filleted in the corner stands nearer than the vertex, one bowed out a little past it
        let ray = Curve::Line(Segment2 { from: corner, to: corner + out * (vertex + self.keep) });
        let met = self.curves.iter().flat_map(|wall| ray.meet(wall, MeetReach::Touch));
        let wall = met.map(|met| met.at.distance(corner)).min_by(f64::total_cmp)?;
        let long = wall - self.keep;
        (long >= LEAST).then(|| Spur { corner, tip: corner + out * long })
    }

    /// The corner at `joint` as it is opened; `None` for pieces that do not join, a joint that is no inner corner, and
    /// one too dull or too sharp.
    fn opening(&self, joint: Joint<'_>) -> Option<Opening> {
        let corner = joint.piece.end();
        if corner.distance(joint.next.start()) > tol::SAME_POINT.mm {
            return None;
        }
        let into = joint.piece.way_at_end()?.get();
        let on = joint.next.way_at_start()?.get();
        let towards_air = match joint.air {
            OffsetSide::Left => into.cross(on),
            OffsetSide::Right => -into.cross(on),
        };
        if towards_air <= 0.0 {
            return None;
        }
        // half the angle between the walls, the course turning by the rest of it
        let half = Angle::degrees(90.0).to_radians() - into.angle_to(on).to_radians() / 2.0;
        let vertex = self.keep / half.sin();
        if half < Angle::degrees(SHARPEST).to_radians() / 2.0 || vertex - self.keep < LEAST {
            return None;
        }
        Some(Opening { corner, out: (into - on).unit()?.get(), vertex })
    }
}

/// An inner corner of a course to be opened.
struct Opening {
    /// The corner.
    corner: Point2,
    /// The way to the vertex of the walls, of length one.
    out: Vec2,
    /// How far from the corner the vertex stands, mm, between straight walls.
    vertex: f64,
}

/// Where one piece of a course meets the next.
#[derive(Clone, Copy)]
struct Joint<'a> {
    /// The piece.
    piece: &'a Piece,
    /// The next.
    next: &'a Piece,
    /// The side of the motion the air is on.
    air: OffsetSide,
}

/// The course `pieces` with the cuts `spurs` run at its corners: out of each and back, where the piece before ends.
pub(crate) fn relieved(pieces: &[Piece], spurs: &[Spur]) -> Vec<Piece> {
    let mut out = Vec::with_capacity(pieces.len() + 2 * spurs.len());
    for piece in pieces {
        out.push(*piece);
        let at = piece.end();
        if let Some(Spur { corner, tip }) = spurs.iter().find(|spur| spur.corner.distance(at) <= tol::SAME_POINT.mm) {
            out.push(Piece::Line(Segment2 { from: *corner, to: *tip }));
            out.push(Piece::Line(Segment2 { from: *tip, to: *corner }));
        }
    }
    out
}
