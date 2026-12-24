//! The rows of a surface finishing seen from themselves: along them and across them. The one job owned here: a place of
//! the setup read as a place of the rows and back.

use qymcad_curve2::{Segment2, Span};
use qymcad_math::{Angle, Point2, Vec2};

use crate::plain::Plain;

/// Which way rows run: their length along `along`, their offsets to its left.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RowFrame {
    along: Vec2,
}

/// A place seen from the rows.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RowPlace {
    /// Along the rows, mm from the zero.
    pub(crate) station: f64,
    /// Across them, to their left, mm from the zero.
    pub(crate) offset: f64,
}

/// A box seen from the rows.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RowBox {
    /// The stations it covers.
    pub(crate) stations: Span,
    /// The offsets it covers.
    pub(crate) offsets: Span,
}

impl RowFrame {
    /// Rows at `angle` from +X.
    pub(crate) fn at_angle(angle: Angle) -> RowFrame {
        RowFrame { along: Vec2::at_heading(angle) }
    }

    /// The step `step` seen from the rows.
    pub(crate) fn seen(self, step: Vec2) -> RowPlace {
        RowPlace { station: step.by(self.along), offset: step.by(self.along.left()) }
    }

    /// The place `at` seen from the rows.
    pub(crate) fn of(self, at: Point2) -> RowPlace {
        self.seen(at - Point2::ORIGIN)
    }

    /// Where `place` stands in the setup.
    pub(crate) fn at(self, place: RowPlace) -> Point2 {
        Point2::ORIGIN + self.step(place)
    }

    /// The step `by`, along the rows and across them, in the setup.
    pub(crate) fn step(self, by: RowPlace) -> Vec2 {
        self.along * by.station + self.along.left() * by.offset
    }

    /// The stretch `stations` of the row at `offset`.
    pub(crate) fn row(self, offset: f64, stations: Span) -> Segment2 {
        let at = |station| self.at(RowPlace { station, offset });
        Segment2 { from: at(stations.from), to: at(stations.to) }
    }

    /// The box round `corners` seen from the rows; `None` for no corner.
    pub(crate) fn round(self, corners: impl IntoIterator<Item = Point2>) -> Option<RowBox> {
        let one = |at: Point2| {
            let RowPlace { station, offset } = self.of(at);
            RowBox { stations: Span { from: station, to: station }, offsets: Span { from: offset, to: offset } }
        };
        let joined = |a: Span, b: Span| Span { from: a.from.min(b.from), to: a.to.max(b.to) };
        corners.into_iter().map(one).reduce(|all, next| RowBox {
            stations: joined(all.stations, next.stations),
            offsets: joined(all.offsets, next.offsets),
        })
    }
}
