//! An arrow of a constant size on the screen at a point of the world: the handles of a tool, the axes of the zero of a
//! machining. The one job owned here: the scale of the screen at the depth of a point, and an arrow laid from it along
//! a direction, foreshortened as the direction turns to the eye and not laid when it points at the eye.

use qymcad_math::{Point3, Unit3};

use crate::{Camera, ScreenPoint, ScreenVec};

/// A direction is seen end on when a millimetre along it spans less than this share of a millimetre across the sight:
/// dragged across the screen it would move its value by thousands for a point of travel, so its arrow is not laid.
const END_ON_SHARE: f64 = 0.05;
/// A length on the screen under this many points is none: a degenerate camera.
const NO_LENGTH: f64 = 1e-9;

/// An arrow laid on the screen from a point of the world along a direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenArrow {
    /// Its foot: the point projected.
    pub from: ScreenPoint,
    /// Its tip.
    pub tip: ScreenPoint,
    /// How far a millimetre along the direction moves on the screen there: what a drag along it is read by.
    pub per_mm: ScreenVec,
}

/// Where an arrow stands in the world and how long it is laid on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArrowAt {
    /// Its foot.
    pub at: Point3,
    /// The way it points.
    pub dir: Unit3,
    /// Its length where the direction lies across the sight, points.
    pub points: f64,
}

impl Camera {
    /// THE POINTS OF THE SCREEN A MILLIMETRE ACROSS THE SIGHT SPANS at `at`: the scale at its depth.
    #[must_use]
    pub fn points_per_mm(&self, at: Point3) -> f64 {
        let right = self.basis().right.get();
        self.project(at + right).screen.distance(self.project(at).screen).max(NO_LENGTH)
    }

    /// THE ARROW `arrow` laid on the screen: as long as its points where its direction lies across the sight,
    /// shorter as it turns to the eye; `None` when it points at the eye.
    #[must_use]
    pub fn screen_arrow(&self, arrow: ArrowAt) -> Option<ScreenArrow> {
        let ArrowAt { at, dir, points } = arrow;
        let from = self.project(at).screen;
        let per_mm = self.project(at + dir.get()).screen.since(from);
        let across = self.points_per_mm(at);
        if per_mm.length() < END_ON_SHARE * across {
            return None;
        }
        let reach = points / across;
        let tip = from.moved(ScreenVec { x: per_mm.x * reach, y: per_mm.y * reach });
        Some(ScreenArrow { from, tip, per_mm })
    }
}
