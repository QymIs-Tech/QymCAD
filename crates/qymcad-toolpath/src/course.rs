//! The way a move goes through space: a straight run or a turn about a centre with its Z run evenly. The one job owned
//! here: where the cutter stands a share along a move and how long the move is, read one way by the picture, the time,
//! the simulation and a post that spells an arc out.

use qymcad_curve2::{Arc2, Curve};
use qymcad_math::Point3;

use crate::{ArcTo, Leg, Motion, Start};

/// A turn through space: the arc seen from above and its ends, Z running evenly with the share of the sweep. Made by
/// [`Helix::new`]; its end is the one the move names, which stands off the arc by what the move was rounded by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Helix {
    from: Point3,
    to: Point3,
    round: Arc2,
}

impl Helix {
    /// The turn `arc` makes from `from`; `None` where the start stands on the centre ([`ArcTo::curve`]).
    #[must_use]
    pub fn new(from: Point3, arc: &ArcTo) -> Option<Helix> {
        arc.curve(from).map(|round| Helix { from, to: arc.to, round })
    }

    /// Where it starts.
    #[must_use]
    pub fn from(self) -> Point3 {
        self.from
    }

    /// Where it ends.
    #[must_use]
    pub fn to(self) -> Point3 {
        self.to
    }

    /// The arc seen from above.
    #[must_use]
    pub fn round(self) -> Arc2 {
        self.round
    }

    /// The place at `share` of the sweep, 0 at the start and 1 at the end ([`Curve::at`]).
    #[must_use]
    pub fn at(self, share: f64) -> Point3 {
        Point3::at(Curve::Round(self.round).at(share), self.height(share))
    }

    /// The Z at `share` of the sweep.
    #[must_use]
    pub fn height(self, share: f64) -> f64 {
        self.from.z + (self.to.z - self.from.z) * share
    }
}

/// The way a move goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Course {
    /// Straight: a feed along a line, a rapid, a plunge.
    Straight {
        /// Where it starts.
        from: Point3,
        /// Where it ends.
        to: Point3,
    },
    /// About a centre.
    Round(Helix),
}

impl Course {
    /// Where it starts.
    #[must_use]
    pub fn from(self) -> Point3 {
        match self {
            Course::Straight { from, .. } | Course::Round(Helix { from, .. }) => from,
        }
    }

    /// Where it ends.
    #[must_use]
    pub fn to(self) -> Point3 {
        match self {
            Course::Straight { to, .. } | Course::Round(Helix { to, .. }) => to,
        }
    }

    /// WHERE THE CUTTER STANDS `share` of the way along, 0 at the start and 1 at the end.
    #[must_use]
    pub fn at(self, share: f64) -> Point3 {
        match self {
            Course::Straight { from, to } => from.lerp(to, share),
            Course::Round(helix) => helix.at(share),
        }
    }

    /// The Z `share` of the way along: it runs evenly.
    #[must_use]
    pub fn height(self, share: f64) -> f64 {
        match self {
            Course::Straight { from, to } => from.z + (to.z - from.z) * share,
            Course::Round(helix) => helix.height(share),
        }
    }

    /// THE SAME WAY `by` mm higher: the way a band of the tool `by` over its tip goes.
    #[must_use]
    pub fn raised(self, by: f64) -> Course {
        let up = |at: Point3| Point3 { z: at.z + by, ..at };
        match self {
            Course::Straight { from, to } => Course::Straight { from: up(from), to: up(to) },
            Course::Round(helix) => Course::Round(Helix { from: up(helix.from), to: up(helix.to), round: helix.round }),
        }
    }

    /// How long the way is, mm: a helix by its true length, its rise counted.
    #[must_use]
    pub fn length(self) -> f64 {
        match self {
            Course::Straight { from, to } => from.distance(to),
            Course::Round(helix) => Curve::Round(helix.round).length().hypot(helix.to.z - helix.from.z),
        }
    }
}

impl Leg<'_> {
    /// THE WAY THE MOVE GOES; `None` for a move from where nobody knows: the first of a path. An arc whose start stands
    /// on its centre, which no writer makes, goes straight.
    #[must_use]
    pub fn course(&self) -> Option<Course> {
        let Start::At(from) = self.start else { return None };
        let to = self.step.to();
        let turn = match self.step.motion() {
            Motion::Arc { arc, .. } => Helix::new(from, arc),
            Motion::Rapid { .. } | Motion::Line { .. } => None,
        };
        Some(turn.map_or(Course::Straight { from, to }, Course::Round))
    }
}
