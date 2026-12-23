//! How steep the places a finishing pass takes are, and the ridge it leaves between two courses. The one job owned
//! here: the two values the finishing of a surface is asked with - the waterline and the rows alike - and how far apart
//! two courses stand for a ridge on a slope.

use qymcad_math::{Angle, Length, tol};

use crate::{CutterSwept, InputRefusal};

/// THE SLOPES A PASS TAKES, from the level: 0 deg a floor, 90 deg an upright wall. Made only by [`SlopeRange::new`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlopeRange {
    from: Angle,
    to: Angle,
}

/// The gentlest slope a course at a level is stepped down for, deg: on one of 5 deg a step down of 0.1 mm moves the
/// course 1.1 mm over the part, and a gentler one is the work of rows, not of levels.
const GENTLEST: f64 = 5.0;

impl SlopeRange {
    /// Every slope there is.
    pub const EVERY: SlopeRange = SlopeRange { from: Angle::ZERO, to: Angle::radians(core::f64::consts::FRAC_PI_2) };

    /// The slopes between the two ends of `asked`.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::SlopesOutOfRange`] for an end not finite, under 0 or past 90 deg, or for a range of nothing.
    pub fn new(asked: SlopeEnds) -> Result<SlopeRange, InputRefusal> {
        let SlopeEnds { from, to } = asked;
        let ends = 0.0..=90.0 + tol::VALUE;
        if ends.contains(&from.to_degrees()) && ends.contains(&to.to_degrees()) && from.to_radians() < to.to_radians() {
            Ok(SlopeRange { from, to })
        } else {
            Err(InputRefusal::SlopesOutOfRange { from, to })
        }
    }

    /// The gentlest.
    #[must_use]
    pub fn from(self) -> Angle {
        self.from
    }

    /// The steepest.
    #[must_use]
    pub fn to(self) -> Angle {
        self.to
    }

    /// Whether a place of the slope `slope` is taken; the ends are.
    #[must_use]
    pub fn takes(self, slope: Angle) -> bool {
        let slope = slope.to_radians();
        // an upright wall is read off two places a little apart, so it reads a hair short of upright
        let upright = self.to.to_degrees() >= 90.0 - tol::VALUE;
        slope >= self.from.to_radians() - tol::TANGENT.to_radians()
            && (upright || slope <= self.to.to_radians() + tol::TANGENT.to_radians())
    }

    /// The gentlest slope a step down is worked out for.
    pub(crate) fn gentlest(self) -> Angle {
        Angle::degrees(self.from.to_degrees().max(GENTLEST))
    }
}

/// The two ends of a range of slopes, as they are asked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlopeEnds {
    /// The gentlest.
    pub from: Angle,
    /// The steepest.
    pub to: Angle,
}

/// THE RIDGE LEFT BETWEEN TWO COURSES, its height square to the part. Made only by [`Scallop::new`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scallop {
    height: Length,
}

impl Scallop {
    /// The lowest ridge taken: under it the rows of a small part number tens of thousands.
    pub const LOWEST: Length = tol::HELD;

    /// The highest: past it the pass is no finishing.
    pub const HIGHEST: Length = Length::mm(1.0);

    /// The ridge `height` high.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::ScallopOutOfRange`] for a height not finite, under [`Scallop::LOWEST`] or past
    /// [`Scallop::HIGHEST`].
    pub fn new(height: Length) -> Result<Scallop, InputRefusal> {
        if (Scallop::LOWEST.mm..=Scallop::HIGHEST.mm).contains(&height.mm) {
            Ok(Scallop { height })
        } else {
            Err(InputRefusal::ScallopOutOfRange { height, least: Scallop::LOWEST, most: Scallop::HIGHEST })
        }
    }

    /// The height.
    #[must_use]
    pub fn height(self) -> Length {
        self.height
    }

    /// HOW FAR APART ALONG THE PART TWO COURSES of `form` leave the ridge: the chord of its corner that high,
    /// `2 sqrt(2 r h - h^2)` - the cutter holds a ball of its corner at every touch, so no ridge is higher. `None` for
    /// a sharp corner, which leaves a step and no ridge.
    fn along(self, form: CutterSwept) -> Option<Length> {
        let corner = form.corner().mm;
        let height = self.height.mm.min(corner);
        (corner > tol::SAME_POINT.mm).then(|| Length::mm(2.0 * (2.0 * corner * height - height * height).sqrt()))
    }

    /// HOW FAR DOWN the next course stands from the one above on a wall of the slope `slope`: what it is along the wall
    /// seen from the side; for a sharp corner the step whose height square to the wall is the ridge.
    #[must_use]
    pub fn down(self, form: CutterSwept, slope: Angle) -> Length {
        match self.along(form) {
            Some(along) => Length::mm(along.mm * slope.sin()),
            // the cosine of an upright wall is no zero but 6e-17: the step is past any depth, and held by the most
            // asked
            None => Length::mm(self.height.mm / slope.cos().max(f64::EPSILON)),
        }
    }
}
