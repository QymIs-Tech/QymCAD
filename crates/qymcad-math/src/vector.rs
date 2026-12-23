//! Points, displacements and unit directions in 2D and 3D, with the operators that keep their meanings apart.
//!
//! `Point - Point = Vec`, `Point + Vec = Point`, `Vec +- Vec = Vec`, `Vec * f64 = Vec`. There is no `Point + Point`:
//! the sum of two positions has no meaning, and its absence is what keeps placement code honest.

use core::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

use serde::{Deserialize, Serialize};

/// A displacement in the plane of a sketch or of the screen, in millimetres.
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Vec2 {
    /// Along the first axis.
    pub x: f64,
    /// Along the second axis.
    pub y: f64,
}

/// A position in the plane of a sketch, in millimetres.
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Point2 {
    /// First coordinate.
    pub x: f64,
    /// Second coordinate.
    pub y: f64,
}

/// An axis of a plane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaneAxis {
    /// The first axis.
    X,
    /// The second axis.
    Y,
}

impl PlaneAxis {
    /// How far along the axis `p` stands.
    #[must_use]
    pub const fn of(self, p: Point2) -> f64 {
        match self {
            PlaneAxis::X => p.x,
            PlaneAxis::Y => p.y,
        }
    }
}

/// A displacement in space, in millimetres.
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Vec3 {
    /// Along X.
    pub x: f64,
    /// Along Y.
    pub y: f64,
    /// Along Z.
    pub z: f64,
}

/// A position in space, in millimetres.
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Point3 {
    /// X coordinate.
    pub x: f64,
    /// Y coordinate.
    pub y: f64,
    /// Z coordinate.
    pub z: f64,
}

/// A direction in the plane, of length one by construction ([`Vec2::unit`]). Read from a file it goes through the same
/// check: a stored direction of no length reads as +X, any other is brought to length one.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "StoredUnit2")]
pub struct Unit2 {
    v: Vec2,
}

/// A direction in the plane as a file stores it, not yet checked.
#[derive(Deserialize)]
struct StoredUnit2 {
    v: Vec2,
}

impl From<StoredUnit2> for Unit2 {
    fn from(stored: StoredUnit2) -> Unit2 {
        // a direction this program wrote is of length one within rounding: kept bit for bit ([`tol::STORED_UNIT`])
        if (stored.v.length() - 1.0).abs() <= crate::tol::STORED_UNIT {
            return Unit2 { v: stored.v };
        }
        stored.v.unit().unwrap_or(Unit2::X)
    }
}

/// A direction in space, of length one by construction ([`Vec3::unit`]).
///
/// The field is private: every `Unit3` in the program went through the length check, so a rotation about it or a
/// frame built from it cannot meet a zero or non-finite axis. Read from a file it goes through the same check: a stored
/// axis of no length reads as +Z, as the released program turned about Z when an axis had no length; any other is
/// brought to length one.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "StoredUnit3")]
pub struct Unit3 {
    v: Vec3,
}

/// A direction in space as a file stores it, not yet checked.
#[derive(Deserialize)]
struct StoredUnit3 {
    v: Vec3,
}

impl From<StoredUnit3> for Unit3 {
    fn from(stored: StoredUnit3) -> Unit3 {
        // kept bit for bit when of length one within rounding, as a direction in the plane is
        if (stored.v.length() - 1.0).abs() <= crate::tol::STORED_UNIT {
            return Unit3 { v: stored.v };
        }
        stored.v.unit().unwrap_or(Unit3::Z)
    }
}

impl Vec2 {
    /// The zero displacement.
    pub const ZERO: Vec2 = Vec2 { x: 0.0, y: 0.0 };

    /// The direction of the displacement as an angle from +X, in (-pi, pi]; zero for the zero displacement.
    #[must_use]
    pub fn heading(self) -> crate::Angle {
        crate::Angle::radians(self.y.atan2(self.x))
    }

    /// The displacement of length one at `angle` from +X, turning counter-clockwise: the inverse of
    /// [`Vec2::heading`].
    #[must_use]
    pub fn at_heading(angle: crate::Angle) -> Vec2 {
        Vec2 { x: angle.cos(), y: angle.sin() }
    }

    /// The dot product.
    #[must_use]
    pub fn dot(self, other: Vec2) -> f64 {
        self.x.mul_add(other.x, self.y * other.y)
    }

    /// The z component of the 3D cross product: positive when `other` turns counter-clockwise from `self`.
    #[must_use]
    pub fn cross(self, other: Vec2) -> f64 {
        self.x.mul_add(other.y, -(self.y * other.x))
    }

    /// The turn from this displacement to `other`, counter-clockwise positive, in (-pi, pi]; zero when either has no
    /// length. Taken as `atan2(a x b, a . b)`, which keeps its precision near 0 and pi, where `acos` of the dot product
    /// of the two directions loses half the digits.
    #[must_use]
    pub fn turn_to(self, other: Vec2) -> crate::Angle {
        crate::Angle::radians(self.cross(other).atan2(self.dot(other)))
    }

    /// The angle between this displacement and `other`, in [0, pi]: [`Vec2::turn_to`] either way round.
    #[must_use]
    pub fn angle_to(self, other: Vec2) -> crate::Angle {
        crate::Angle::radians(self.turn_to(other).to_radians().abs())
    }

    /// The length.
    #[must_use]
    pub fn length(self) -> f64 {
        self.x.hypot(self.y)
    }

    /// The direction of this displacement, or `None` when it is shorter than [`crate::tol::DIRECTION`] or not
    /// finite.
    #[must_use]
    pub fn unit(self) -> Option<Unit2> {
        let length = self.length();
        (length.is_finite() && length > crate::tol::DIRECTION).then(|| Unit2 { v: self * (1.0 / length) })
    }

    /// The displacement turned a quarter turn counter-clockwise.
    #[must_use]
    pub fn left(self) -> Vec2 {
        Vec2 { x: -self.y, y: self.x }
    }
}

impl Point2 {
    /// The origin of the plane.
    pub const ORIGIN: Point2 = Point2 { x: 0.0, y: 0.0 };

    /// The displacement from the origin to this point.
    #[must_use]
    pub fn to_vec(self) -> Vec2 {
        Vec2 { x: self.x, y: self.y }
    }

    /// WHETHER TWO POINTS ARE ONE TO THE BIT, each coordinate by its bits: `-0.0` and `0.0` told apart, a number
    /// read again from where it was written the same. What tells a place the same as the one remembered, where a
    /// tolerance would let a small move pass unseen.
    #[must_use]
    pub fn same_bits(self, other: Point2) -> bool {
        self.x.to_bits() == other.x.to_bits() && self.y.to_bits() == other.y.to_bits()
    }

    /// The distance to another point.
    #[must_use]
    pub fn distance(self, other: Point2) -> f64 {
        (other - self).length()
    }

    /// The point a share `t` of the way to `other` (0 = here, 1 = there).
    #[must_use]
    pub fn lerp(self, other: Point2, t: f64) -> Point2 {
        self + (other - self) * t
    }

    /// True when both coordinates are finite.
    #[must_use]
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

impl Vec3 {
    /// The zero displacement.
    pub const ZERO: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 0.0 };

    /// The dot product.
    #[must_use]
    pub fn dot(self, other: Vec3) -> f64 {
        self.x.mul_add(other.x, self.y.mul_add(other.y, self.z * other.z))
    }

    /// The cross product.
    #[must_use]
    pub fn cross(self, other: Vec3) -> Vec3 {
        Vec3 {
            x: self.y.mul_add(other.z, -(self.z * other.y)),
            y: self.z.mul_add(other.x, -(self.x * other.z)),
            z: self.x.mul_add(other.y, -(self.y * other.x)),
        }
    }

    /// The angle between this displacement and `other`, in [0, pi]; zero when either has no length. Taken as
    /// `atan2(|a x b|, a . b)`, which keeps its precision near 0 and pi, where `acos` of the dot product loses half the
    /// digits.
    #[must_use]
    pub fn angle_to(self, other: Vec3) -> crate::Angle {
        crate::Angle::radians(self.cross(other).length().atan2(self.dot(other)))
    }

    /// The turn from this displacement to `other` about `axis` (right hand rule), in (-pi, pi]: their angle seen
    /// along the axis, signed by the side of `a x b` the axis lies on. Both are taken as they stand, not laid across
    /// the axis first.
    #[must_use]
    pub fn turn_about(self, other: Vec3, axis: Unit3) -> crate::Angle {
        crate::Angle::radians(self.cross(other).dot(axis.get()).atan2(self.dot(other)))
    }

    /// The length.
    #[must_use]
    pub fn length(self) -> f64 {
        self.dot(self).sqrt()
    }

    /// The direction of this displacement, or `None` when it is shorter than [`crate::tol::DIRECTION`] or not
    /// finite. This is the only way to make a [`Unit3`].
    #[must_use]
    pub fn unit(self) -> Option<Unit3> {
        let length = self.length();
        (length.is_finite() && length > crate::tol::DIRECTION).then(|| Unit3 { v: self * (1.0 / length) })
    }

    /// True when every component is finite.
    #[must_use]
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
}

impl Point3 {
    /// The origin of space.
    pub const ORIGIN: Point3 = Point3 { x: 0.0, y: 0.0, z: 0.0 };

    /// The point of the sketch plane `p` lifted to height `z` in the plane's own coordinates.
    #[must_use]
    pub fn at(p: Point2, z: f64) -> Point3 {
        Point3 { x: p.x, y: p.y, z }
    }

    /// THE POINT SEEN FROM ABOVE: its X and Y, the height let go.
    #[must_use]
    pub const fn flat(self) -> Point2 {
        Point2 { x: self.x, y: self.y }
    }

    /// The displacement from the origin to this point.
    #[must_use]
    pub fn to_vec(self) -> Vec3 {
        Vec3 { x: self.x, y: self.y, z: self.z }
    }

    /// The point at the end of a displacement from the origin.
    #[must_use]
    pub fn from_vec(v: Vec3) -> Point3 {
        Point3 { x: v.x, y: v.y, z: v.z }
    }

    /// The distance to another point.
    #[must_use]
    pub fn distance(self, other: Point3) -> f64 {
        (other - self).length()
    }

    /// The point a share `t` of the way to `other` (0 = here, 1 = there).
    #[must_use]
    pub fn lerp(self, other: Point3, t: f64) -> Point3 {
        self + (other - self) * t
    }

    /// True when every coordinate is finite.
    #[must_use]
    pub fn is_finite(self) -> bool {
        self.to_vec().is_finite()
    }
}

impl Unit2 {
    /// The first axis.
    pub const X: Unit2 = Unit2 { v: Vec2 { x: 1.0, y: 0.0 } };
    /// The second axis.
    pub const Y: Unit2 = Unit2 { v: Vec2 { x: 0.0, y: 1.0 } };

    /// The direction as a displacement of length one.
    #[must_use]
    pub fn get(self) -> Vec2 {
        self.v
    }

    /// The direction turned a quarter turn counter-clockwise.
    #[must_use]
    pub fn left(self) -> Unit2 {
        Unit2 { v: self.v.left() }
    }
}

impl Unit3 {
    /// The X axis.
    pub const X: Unit3 = Unit3 { v: Vec3 { x: 1.0, y: 0.0, z: 0.0 } };
    /// The Y axis.
    pub const Y: Unit3 = Unit3 { v: Vec3 { x: 0.0, y: 1.0, z: 0.0 } };
    /// The Z axis.
    pub const Z: Unit3 = Unit3 { v: Vec3 { x: 0.0, y: 0.0, z: 1.0 } };

    /// The direction as a displacement of length one.
    #[must_use]
    pub fn get(self) -> Vec3 {
        self.v
    }

    /// The opposite direction.
    #[must_use]
    pub fn reversed(self) -> Unit3 {
        Unit3 { v: -self.v }
    }

    /// A direction square to this one. The world axis least aligned with `self` is crossed with it, so the result is
    /// stable for small changes of `self` and never degenerate.
    #[must_use]
    pub fn any_perpendicular(self) -> Unit3 {
        let v = self.v;
        let helper = if v.x.abs() <= v.y.abs() && v.x.abs() <= v.z.abs() {
            Vec3 { x: 1.0, y: 0.0, z: 0.0 }
        } else if v.y.abs() <= v.z.abs() {
            Vec3 { x: 0.0, y: 1.0, z: 0.0 }
        } else {
            Vec3 { x: 0.0, y: 0.0, z: 1.0 }
        };
        let across = v.cross(helper);
        let length = across.length();
        // The helper is the axis with the smallest component of a unit vector, so |v x helper| >= sqrt(2/3).
        Unit3 { v: across * (1.0 / length) }
    }
}

impl Add for Vec2 {
    type Output = Vec2;
    fn add(self, o: Vec2) -> Vec2 {
        Vec2 { x: self.x + o.x, y: self.y + o.y }
    }
}
impl Sub for Vec2 {
    type Output = Vec2;
    fn sub(self, o: Vec2) -> Vec2 {
        Vec2 { x: self.x - o.x, y: self.y - o.y }
    }
}
impl Mul<f64> for Vec2 {
    type Output = Vec2;
    fn mul(self, k: f64) -> Vec2 {
        Vec2 { x: self.x * k, y: self.y * k }
    }
}
impl Neg for Vec2 {
    type Output = Vec2;
    fn neg(self) -> Vec2 {
        Vec2 { x: -self.x, y: -self.y }
    }
}
impl AddAssign for Vec2 {
    fn add_assign(&mut self, o: Vec2) {
        *self = *self + o;
    }
}
impl SubAssign for Vec2 {
    fn sub_assign(&mut self, o: Vec2) {
        *self = *self - o;
    }
}
impl Sub for Point2 {
    type Output = Vec2;
    fn sub(self, o: Point2) -> Vec2 {
        Vec2 { x: self.x - o.x, y: self.y - o.y }
    }
}
impl Add<Vec2> for Point2 {
    type Output = Point2;
    fn add(self, v: Vec2) -> Point2 {
        Point2 { x: self.x + v.x, y: self.y + v.y }
    }
}
impl Sub<Vec2> for Point2 {
    type Output = Point2;
    fn sub(self, v: Vec2) -> Point2 {
        Point2 { x: self.x - v.x, y: self.y - v.y }
    }
}
impl AddAssign<Vec2> for Point2 {
    fn add_assign(&mut self, v: Vec2) {
        *self = *self + v;
    }
}

impl Add for Vec3 {
    type Output = Vec3;
    fn add(self, o: Vec3) -> Vec3 {
        Vec3 { x: self.x + o.x, y: self.y + o.y, z: self.z + o.z }
    }
}
impl Sub for Vec3 {
    type Output = Vec3;
    fn sub(self, o: Vec3) -> Vec3 {
        Vec3 { x: self.x - o.x, y: self.y - o.y, z: self.z - o.z }
    }
}
impl Mul<f64> for Vec3 {
    type Output = Vec3;
    fn mul(self, k: f64) -> Vec3 {
        Vec3 { x: self.x * k, y: self.y * k, z: self.z * k }
    }
}
impl Neg for Vec3 {
    type Output = Vec3;
    fn neg(self) -> Vec3 {
        Vec3 { x: -self.x, y: -self.y, z: -self.z }
    }
}
impl AddAssign for Vec3 {
    fn add_assign(&mut self, o: Vec3) {
        *self = *self + o;
    }
}
impl SubAssign for Vec3 {
    fn sub_assign(&mut self, o: Vec3) {
        *self = *self - o;
    }
}
impl Sub for Point3 {
    type Output = Vec3;
    fn sub(self, o: Point3) -> Vec3 {
        Vec3 { x: self.x - o.x, y: self.y - o.y, z: self.z - o.z }
    }
}
impl Add<Vec3> for Point3 {
    type Output = Point3;
    fn add(self, v: Vec3) -> Point3 {
        Point3 { x: self.x + v.x, y: self.y + v.y, z: self.z + v.z }
    }
}
impl Sub<Vec3> for Point3 {
    type Output = Point3;
    fn sub(self, v: Vec3) -> Point3 {
        Point3 { x: self.x - v.x, y: self.y - v.y, z: self.z - v.z }
    }
}
impl AddAssign<Vec3> for Point3 {
    fn add_assign(&mut self, v: Vec3) {
        *self = *self + v;
    }
}
