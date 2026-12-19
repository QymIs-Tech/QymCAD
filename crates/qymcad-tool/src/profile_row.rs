//! THE ROW OF A FIGURE TURNED ABOUT AN UPRIGHT AXIS - a cutter in its holder - declared as its parts, each a half
//! outline and how it is drawn. The one job owned here: this row as data; the interface mirrors each part about the
//! axis, scales the figure to the panel and fills it.

use qymcad_math::Point2;

/// A figure turned about an upright axis, its parts from the bottom up; drawn as wide as the panel gives.
#[derive(Clone, Debug, PartialEq)]
pub struct ProfileRow {
    /// Its parts.
    pub parts: Vec<ProfilePart>,
}

/// One part of a figure: its outline on one side of the axis - how far from the axis and how high over the bottom of
/// the figure, rising from its bottom to its top - and how it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct ProfilePart {
    /// Its outline, its height never falling from one point to the next.
    pub outline: Vec<Point2>,
    /// How it is drawn.
    pub look: ProfileLook,
}

/// How a part of a figure is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfileLook {
    /// What works: the flutes of a cutter, lit.
    Working,
    /// What carries it: a shank, plain.
    Plain,
    /// What holds it: a holder, a spindle, darker.
    Holding,
}
