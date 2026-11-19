//! The products and the distance of the plane taken one product at a time, as the rows of the solver are written: the
//! same sums in the same order on every machine, with no fused multiply-add the compiler may choose, so a solve gives
//! the same numbers wherever it runs. One door for the three, read by the rows and the curves.

use qymcad_math::{Point2, Vec2};

/// The plain products of two ways of the plane.
pub(super) trait PlainProducts {
    /// The dot product, the products taken one by one.
    fn plain_dot(self, w: Vec2) -> f64;
    /// The cross product `self x w`, the products taken one by one.
    fn plain_cross(self, w: Vec2) -> f64;
}

impl PlainProducts for Vec2 {
    fn plain_dot(self, w: Vec2) -> f64 {
        self.x * w.x + self.y * w.y
    }

    fn plain_cross(self, w: Vec2) -> f64 {
        self.x * w.y - self.y * w.x
    }
}

/// The plain distance between two points.
pub(super) trait PlainDistance {
    /// The distance to `other`, the root of the sum of the squares.
    fn plain_distance(self, other: Point2) -> f64;
}

impl PlainDistance for Point2 {
    fn plain_distance(self, other: Point2) -> f64 {
        let x = self.x - other.x;
        let y = self.y - other.y;
        (x * x + y * y).sqrt()
    }
}
