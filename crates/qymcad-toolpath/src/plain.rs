//! Products of displacements by plain multiplying, for the innermost work of a path: a cutter dropped onto a relief, a
//! move read over a cell. The one job owned here: those products and lengths.
//!
//! [`Vec2::dot`] and its like multiply and add in one step for the last digit, and call the library for it where the
//! processor aimed at has no such command: 22 s of the 336 s of work of a finishing of 500 x 500 mm in rows. What is
//! read here stands far from where a square overflows, and differs from those by the last digit alone.

use qymcad_math::{Vec2, Vec3};

/// Products of displacements by plain multiplying.
pub(crate) trait Plain: Copy {
    /// What the cross product of two of them is.
    type Turned;

    /// The dot product with `other`.
    fn by(self, other: Self) -> f64;

    /// The cross product with `other`.
    fn turned(self, other: Self) -> Self::Turned;

    /// How long it is.
    fn long(self) -> f64 {
        self.by(self).sqrt()
    }
}

impl Plain for Vec2 {
    type Turned = f64;

    fn by(self, other: Vec2) -> f64 {
        self.x * other.x + self.y * other.y
    }

    fn turned(self, other: Vec2) -> f64 {
        self.x * other.y - self.y * other.x
    }
}

impl Plain for Vec3 {
    type Turned = Vec3;

    fn by(self, other: Vec3) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    fn turned(self, other: Vec3) -> Vec3 {
        Vec3 {
            x: self.y * other.z - self.z * other.y,
            y: self.z * other.x - self.x * other.z,
            z: self.x * other.y - self.y * other.x,
        }
    }
}
