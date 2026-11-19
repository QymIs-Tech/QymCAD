//! Points, displacements and rectangles of the screen, and the two numbers that tie the screen to the model: the scale
//! and the depth. The one job owned here: name what a screen number means.
//!
//! Screen numbers are `f64` logical points (the window's points before the display's pixel ratio), with y growing
//! downwards. `f64` and not `f32`: the projection is computed in `f64` like the model, a round trip screen -> ray ->
//! screen holds to 1e-4 px only at that precision, and the window converts to its own `f32` once, at its edge.

/// A point of the screen, in logical points, y down.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ScreenPoint {
    /// Rightwards.
    pub x: f64,
    /// Downwards.
    pub y: f64,
}

/// A displacement on the screen, in logical points, y down: a pointer movement.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct ScreenVec {
    /// Rightwards.
    pub x: f64,
    /// Downwards.
    pub y: f64,
}

/// A rectangle of the screen: the viewport of a view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenRect {
    /// The top-left corner.
    pub min: ScreenPoint,
    /// The bottom-right corner.
    pub max: ScreenPoint,
}

/// How many logical points one millimetre of the model takes on screen, in the plane of the centre of the view.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Scale {
    /// Points per millimetre.
    pub px_per_mm: f64,
}

/// How deep a point lies: millimetres along the line of sight from the plane of the centre of the view, positive away
/// from the eye.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Depth {
    /// Millimetres.
    pub mm: f64,
}

impl ScreenPoint {
    /// The point displaced by `by`.
    #[must_use]
    pub fn moved(self, by: ScreenVec) -> ScreenPoint {
        ScreenPoint { x: self.x + by.x, y: self.y + by.y }
    }

    /// The displacement from `from` to this point.
    #[must_use]
    pub fn since(self, from: ScreenPoint) -> ScreenVec {
        ScreenVec { x: self.x - from.x, y: self.y - from.y }
    }

    /// The distance to another point.
    #[must_use]
    pub fn distance(self, other: ScreenPoint) -> f64 {
        self.since(other).length()
    }
}

impl ScreenVec {
    /// No movement.
    pub const ZERO: ScreenVec = ScreenVec { x: 0.0, y: 0.0 };

    /// The length.
    #[must_use]
    pub fn length(self) -> f64 {
        self.x.hypot(self.y)
    }
}

impl ScreenRect {
    /// The rectangle of `width` x `height` with its top-left corner at `min`.
    #[must_use]
    pub fn at(min: ScreenPoint, size: ScreenVec) -> ScreenRect {
        ScreenRect { min, max: min.moved(size) }
    }

    /// The centre.
    #[must_use]
    pub fn centre(self) -> ScreenPoint {
        ScreenPoint { x: f64::midpoint(self.min.x, self.max.x), y: f64::midpoint(self.min.y, self.max.y) }
    }

    /// The width; never negative.
    #[must_use]
    pub fn width(self) -> f64 {
        (self.max.x - self.min.x).max(0.0)
    }

    /// The height; never negative.
    #[must_use]
    pub fn height(self) -> f64 {
        (self.max.y - self.min.y).max(0.0)
    }

    /// Whether `p` lies inside, edges included.
    #[must_use]
    pub fn contains(self, p: ScreenPoint) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y
    }

    /// Whether the two rectangles meet, edges included: a box crossing a drawn thing takes it when an edge touches,
    /// and a number of a point gives way to one whose room it touches, as the released rectangles met
    /// (`Rect::intersects`).
    #[must_use]
    pub fn overlaps(self, other: ScreenRect) -> bool {
        self.min.x <= other.max.x && other.min.x <= self.max.x && self.min.y <= other.max.y && other.min.y <= self.max.y
    }
}

impl Scale {
    /// `px_per_mm` points per millimetre.
    #[must_use]
    pub const fn px_per_mm(px_per_mm: f64) -> Scale {
        Scale { px_per_mm }
    }
}

impl Depth {
    /// The plane of the centre of the view.
    pub const CENTRE: Depth = Depth { mm: 0.0 };
}
