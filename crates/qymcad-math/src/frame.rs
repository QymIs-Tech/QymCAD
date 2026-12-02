//! Planes, axis lines and frames: where a sketch lies in space and how its 2D coordinates map to 3D.
//!
//! [`Frame3::from_normal`] is the one rule for the in-plane axes of a plane given by its normal. The old tree had
//! seven such rules; this one is the rule of the old `PlaneFrame::from_origin_normal`, kept exactly, so sketches
//! stored by the old program keep their orientation.

use serde::{Deserialize, Serialize};

use crate::{Angle, Length, Placement, Point2, Point3, Rotation3, Unit3, Vec3, tol};

/// An infinite plane through a point.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plane {
    /// A point of the plane.
    pub origin: Point3,
    /// The normal.
    pub normal: Unit3,
}

/// An infinite line in space with a direction.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AxisLine {
    /// A point of the line.
    pub origin: Point3,
    /// The direction.
    pub direction: Unit3,
}

/// A stretch of an axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisSpan {
    /// Where it begins.
    pub from: Point3,
    /// Where it ends.
    pub to: Point3,
}

impl AxisSpan {
    /// Its length.
    #[must_use]
    pub fn length(self) -> Length {
        Length::mm((self.to - self.from).length())
    }
}

/// What a frame is built from when its X axis is not left to the default rule.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FrameAxes {
    /// The frame's Z axis.
    pub normal: Unit3,
    /// A direction whose part square to the normal becomes the frame's X axis.
    pub x_hint: Unit3,
}

/// A right-handed frame in space: an origin and two in-plane axes; the third axis is `x cross y`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame3 {
    /// The origin.
    pub origin: Point3,
    /// The first in-plane axis.
    pub x: Unit3,
    /// The second in-plane axis.
    pub y: Unit3,
}

impl Plane {
    /// The signed distance of a point from the plane, positive on the side the normal points to.
    #[must_use]
    pub fn depth(self, p: Point3) -> f64 {
        (p - self.origin).dot(self.normal.get())
    }

    /// The point of the plane nearest to `p`.
    #[must_use]
    pub fn project(self, p: Point3) -> Point3 {
        p - self.normal.get() * self.depth(p)
    }

    /// Whether `other` is this plane, faced either way: their normals parallel within [`crate::tol::PARALLEL`] and
    /// the origin of `other` no farther from this plane than `weld`.
    #[must_use]
    pub fn holds(self, other: Plane, weld: Length) -> bool {
        self.normal.get().cross(other.normal.get()).length() <= tol::PARALLEL.sin()
            && self.depth(other.origin).abs() <= weld.mm
    }

    /// The plane moved by a placement.
    #[must_use]
    pub fn moved(self, by: Placement) -> Plane {
        Plane { origin: by.point(self.origin), normal: by.rotation.apply_unit(self.normal) }
    }
}

impl AxisLine {
    /// The point of the line nearest to `p`.
    #[must_use]
    pub fn nearest(self, p: Point3) -> Point3 {
        self.origin + self.direction.get() * (p - self.origin).dot(self.direction.get())
    }

    /// The distance from `p` to the line.
    #[must_use]
    pub fn distance(self, p: Point3) -> f64 {
        p.distance(self.nearest(p))
    }

    /// THE STRETCH OF THE LINE `points` FALL ON: from the lowest place along its direction any of them falls on to the
    /// highest - where a round face begins and ends along its axis. `None` for no point.
    #[must_use]
    pub fn span_of(self, points: impl IntoIterator<Item = Point3>) -> Option<AxisSpan> {
        let way = self.direction.get();
        let along: Vec<f64> = points.into_iter().map(|p| (p - self.origin).dot(way)).collect();
        let low = along.iter().copied().reduce(f64::min)?;
        let high = along.iter().copied().reduce(f64::max)?;
        Some(AxisSpan { from: self.origin + way * low, to: self.origin + way * high })
    }

    /// The line moved by a placement: its point placed, its direction turned (an axis read in the frame of a body seen
    /// in the world).
    #[must_use]
    pub fn moved(self, by: Placement) -> AxisLine {
        AxisLine { origin: by.point(self.origin), direction: by.rotation.apply_unit(self.direction) }
    }
}

/// Two positive world axes in the plane of a normal along the third, in the order whose cross product is that axis,
/// and the sign of the normal along it: positive keeps the order, negative swaps it.
#[derive(Clone, Copy)]
struct AxisPair {
    first: Unit3,
    second: Unit3,
    sign: f64,
}

/// THE RULE A SKETCH IS SEATED ON A FACE OR A DATUM PLANE BY: which way its X and Y lie in the plane. Held by the
/// sketch, so a sketch keeps the axes it was drawn in whatever rule a newer sketch takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum SeatRule {
    /// On a face along a world axis, the two other positive world axes ([`Frame3::world_aligned`]): the rule of a file
    /// that holds none, so its 2D coordinates stand as they were drawn.
    #[default]
    PositiveAxes,
    /// As the face is seen from outside ([`Frame3::from_normal`]): X = Z x normal, level and to the right on an upright
    /// face; world X on a level face, Y towards +Y on a face looking up and towards -Y on one looking down. Looking at
    /// any face of a box, the sketch on it stands upright, X to the right.
    FromOutside,
    /// X the way it ran when the sketch was made, laid on the plane as it stands now: `x` in the frame the plane is
    /// given in, taken from [`SeatRule::FromOutside`] once ([`SeatRule::held_on`]). A face that turns keeps its sketch
    /// turned with it, with no jump where [`Frame3::from_normal`] changes its choice of X (within
    /// [`tol::FRAME_NEAR_Z`] of world Z); an `x` along the normal falls back to [`SeatRule::FromOutside`].
    HeldX {
        /// The way X ran, in the frame of the plane's body.
        x: Unit3,
    },
}

impl SeatRule {
    /// THE RULE A NEW SKETCH ON A FACE OF NORMAL `normal` IS HELD BY: X as [`SeatRule::FromOutside`] lays it now, held
    /// from then on ([`SeatRule::HeldX`]); `normal` in the frame of the face's body.
    #[must_use]
    pub fn held_on(normal: Unit3) -> SeatRule {
        let made = Frame3::from_normal(Plane { origin: Point3::ORIGIN, normal }, Angle::ZERO);
        SeatRule::HeldX { x: made.x }
    }
}

impl Frame3 {
    /// The world frame.
    pub const WORLD: Frame3 = Frame3 { origin: Point3::ORIGIN, x: Unit3::X, y: Unit3::Y };

    /// The frame of a plane by the default rule, then turned by `turn` about the normal.
    ///
    /// The default rule: when the normal is within [`tol::FRAME_NEAR_Z`] of world Z (either way), X is world X;
    /// otherwise X = Z x normal, which lies in the plane. Y = normal x X. Datum planes are laid by it, and a sketch
    /// seated [`SeatRule::FromOutside`] takes its axes.
    #[must_use]
    pub fn from_normal(plane: Plane, turn: Angle) -> Frame3 {
        let n = plane.normal;
        let x0 = if n.get().z.abs() > tol::FRAME_NEAR_Z {
            Unit3::X
        } else {
            Unit3::Z.get().cross(n.get()).unit().unwrap_or(Unit3::X)
        };
        let base = Rotation3::from_axes(FrameAxes { normal: n, x_hint: x0 }).unwrap_or(Rotation3::IDENTITY);
        let turned = Rotation3::about(n, turn).after(base);
        Frame3::of_rotation(plane.origin, turned)
    }

    /// THE FRAME OF THE RULE [`SeatRule::PositiveAxes`], turned by `turn` about the normal; a seat is taken through
    /// [`Frame3::seated`]. Its origin the foot of the world origin on the plane; for a normal within
    /// [`tol::FRAME_NEAR_Z`] of a world axis either way, the two other positive world axes, the one of them first that
    /// makes X x Y the normal; otherwise X = Z x normal, as [`Frame3::from_normal`]. Every face of a box has its 2D
    /// origin in the same corner and its curves grow towards the positive world axes; a sketch held to this rule and
    /// read by another lies turned or mirrored in its plane (measured on a sample: the triangle of a sweep, drawn on a
    /// face looking along -X at the start of an arc, read by [`Frame3::from_normal`] lay off the arc and swept into
    /// 11.19 mm^3; read by its own rule it stands at the start of the arc and sweeps 20.77 mm^3).
    #[must_use]
    pub fn world_aligned(plane: Plane, turn: Angle) -> Frame3 {
        let n = plane.normal;
        let v = n.get();
        let near = |c: f64| c.abs() > tol::FRAME_NEAR_Z;
        let pair = if near(v.x) {
            Some(AxisPair { first: Unit3::Y, second: Unit3::Z, sign: v.x })
        } else if near(v.y) {
            Some(AxisPair { first: Unit3::X, second: Unit3::Z, sign: -v.y })
        } else if near(v.z) {
            Some(AxisPair { first: Unit3::X, second: Unit3::Y, sign: v.z })
        } else {
            None
        };
        let x_hint = match pair {
            Some(p) if p.sign > 0.0 => p.first,
            Some(p) => p.second,
            None => Unit3::Z.get().cross(v).unit().unwrap_or(Unit3::X),
        };
        let base = Rotation3::from_axes(FrameAxes { normal: n, x_hint }).unwrap_or(Rotation3::IDENTITY);
        let turned = Rotation3::about(n, turn).after(base);
        Frame3::of_rotation(plane.project(Point3::ORIGIN), turned)
    }

    /// THE FRAME A SKETCH IS SEATED ON `plane` BY, by `rule`, turned by `turn` about the normal: its origin the foot of
    /// the world origin on the plane, so a plane along the world axes keeps the world's 2D coordinates. THE door of a
    /// seat: the rebuild that places a sketch, the tool that shows where its origin goes, and the copy of a sketch onto
    /// a datum plane read it.
    #[must_use]
    pub fn seated(plane: Plane, turn: Angle, rule: SeatRule) -> Frame3 {
        match rule {
            SeatRule::PositiveAxes => Frame3::world_aligned(plane, turn),
            SeatRule::FromOutside => {
                Frame3 { origin: plane.project(Point3::ORIGIN), ..Frame3::from_normal(plane, turn) }
            }
            SeatRule::HeldX { x } => {
                let n = plane.normal;
                // the hint is laid on the plane by the axes themselves; one along the normal lays nothing
                let held = Rotation3::from_axes(FrameAxes { normal: n, x_hint: x }).map(|base| {
                    Frame3::of_rotation(plane.project(Point3::ORIGIN), Rotation3::about(n, turn).after(base))
                });
                held.unwrap_or_else(|| Frame3::seated(plane, turn, SeatRule::FromOutside))
            }
        }
    }

    /// The turn about its normal from the X axis [`Frame3::from_normal`] gives a plane of that normal to this frame's
    /// X axis: what a frame laid by that rule was turned by.
    #[must_use]
    pub fn turn_from_default(self) -> Angle {
        let normal = self.normal();
        let default = Frame3::from_normal(Plane { origin: self.origin, normal }, Angle::ZERO);
        default.x.get().turn_about(self.x.get(), normal)
    }

    /// The frame with the given normal and an X axis taken from a hint. `None` when the hint is parallel to the
    /// normal.
    #[must_use]
    pub fn from_axes(origin: Point3, axes: FrameAxes) -> Option<Frame3> {
        Rotation3::from_axes(axes).map(|r| Frame3::of_rotation(origin, r))
    }

    fn of_rotation(origin: Point3, rotation: Rotation3) -> Frame3 {
        let m = rotation.matrix();
        match (m.x.unit(), m.y.unit()) {
            (Some(x), Some(y)) => Frame3 { origin, x, y },
            (None, _) | (_, None) => Frame3 { origin, x: Unit3::X, y: Unit3::Y },
        }
    }

    /// The frame's third axis.
    #[must_use]
    pub fn normal(self) -> Unit3 {
        self.x.get().cross(self.y.get()).unit().unwrap_or(Unit3::Z)
    }

    /// The plane of the frame.
    #[must_use]
    pub fn plane(self) -> Plane {
        Plane { origin: self.origin, normal: self.normal() }
    }

    /// A point of the frame's plane given in its 2D coordinates, as a point in space.
    #[must_use]
    pub fn lift(self, p: Point2) -> Point3 {
        self.origin + self.x.get() * p.x + self.y.get() * p.y
    }

    /// A point in space as 2D coordinates of the frame's plane (its depth is dropped; see [`Frame3::depth`]).
    #[must_use]
    pub fn project(self, p: Point3) -> Point2 {
        let d = p - self.origin;
        Point2 { x: d.dot(self.x.get()), y: d.dot(self.y.get()) }
    }

    /// The signed distance of a point from the frame's plane.
    #[must_use]
    pub fn depth(self, p: Point3) -> f64 {
        (p - self.origin).dot(self.normal().get())
    }

    /// The placement that takes world coordinates into this frame (world origin to the frame's origin, world axes to
    /// the frame's axes).
    #[must_use]
    pub fn placement(self) -> Placement {
        let rotation =
            Rotation3::from_axes(FrameAxes { normal: self.normal(), x_hint: self.x }).unwrap_or(Rotation3::IDENTITY);
        Placement { rotation, shift: self.origin.to_vec() }
    }

    /// THE SEAT ON THIS FRAME'S PLANE by `rule` ([`Frame3::seated`]), turned as this frame is turned from the default.
    /// THE door for a sketch laid on a datum plane, by the rebuild that places it and the tool that shows where its
    /// origin goes alike; seated [`SeatRule::FromOutside`], the sketch's axes are the datum's own.
    #[must_use]
    pub fn seat_turned(self, rule: SeatRule) -> Frame3 {
        Frame3::seated(self.plane(), self.turn_from_default(), rule)
    }

    /// The frame moved by a placement.
    #[must_use]
    pub fn moved(self, by: Placement) -> Frame3 {
        Frame3 { origin: by.point(self.origin), x: by.rotation.apply_unit(self.x), y: by.rotation.apply_unit(self.y) }
    }
}

impl From<Frame3> for Vec3 {
    /// The frame's normal as a displacement of length one.
    fn from(frame: Frame3) -> Vec3 {
        frame.normal().get()
    }
}
