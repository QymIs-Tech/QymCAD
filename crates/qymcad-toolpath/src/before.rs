//! The way cleared before a finishing pass: whether a cutter sent along the walls at their full depth meets no more
//! than the layer left for it, and where it can be let down beside them. The one job owned here: the courses cut
//! weighed against the one to come.

use qymcad_math::Point2;
use qymcad_value::{CountRange, Stride, steps_of};

use crate::EndMill;
use crate::laid::WayNear;
use crate::piece::Piece;

/// The courses cut before a finishing pass and the leads onto them and off, their pieces on a grid: an outline laid in
/// thousands of chords is weighed against those beside each place of the wall, not against every one.
pub(crate) struct CutBefore {
    way: WayNear,
    /// The cutter they were cut with.
    tool: EndMill,
}

impl CutBefore {
    /// `pieces` cut with `tool`.
    pub(crate) fn of(pieces: Vec<Piece>, tool: EndMill) -> CutBefore {
        CutBefore { way: WayNear::of(pieces, tool.radius()), tool }
    }

    /// Whether a cutter run along `pieces` takes no more than half of itself beside what is cut: every place of them as
    /// near to it as the radius. A nook that was not entered, and every place with nothing cut, is solid.
    pub(crate) fn leaves_light(&self, mut pieces: impl Iterator<Item = Piece>) -> bool {
        pieces.all(|piece| {
            let stride = Stride { span: piece.length(), step: self.tool.radius().mm / 2.0 };
            let places = |parts| (0..=parts).map(move |k| f64::from(k) / f64::from(parts));
            let cleared = |t| self.beside(piece.curve().at(t)).is_some();
            steps_of(stride, EVERY_PLACE).is_some_and(|parts| places(parts).all(cleared))
        })
    }

    /// The place of them nearest `p`, no farther from it than the radius of the cutter.
    pub(crate) fn beside(&self, p: Point2) -> Option<Point2> {
        self.way.beside(p)
    }
}

/// How many stretches a piece is weighed in at most; one longer than that is taken for solid.
const EVERY_PLACE: CountRange = CountRange { min: 1, max: 100_000 };
