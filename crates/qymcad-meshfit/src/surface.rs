//! The surfaces a region is fitted to, and THE one measure of how far a point lies off one ([`Surface::signed`]):
//! the growing of regions, the placing of corners and the tracing of edges all read it.
//!
//! A free form has no distance: nothing lies on it by being near it, it is whatever its own triangles are. So
//! [`Surface::signed`] is `None` there, and every reader says what that means for it, instead of one reader taking
//! an infinite distance and another a zero.

use core::f64::consts::TAU;

use qymcad_math::{AxisLine, Plane, Point3, Unit3, Vec3};

use crate::SurfaceKind;
use crate::bspline::SurfaceSpline;
use crate::geometry::radial;

/// A rise under this, mm per radian, does not screw: the turns of a coil stand on one another.
const FLAT_RISE: f64 = 1e-12;

/// Newton's steps that bring a point's angle on a coil to the nearest point of the wire's middle. The first angle is
/// taken from the point's own angle and height, within a few degrees of the answer; six steps settle it to rounding.
const COIL_NEWTON_STEPS: usize = 6;

/// A screw motion about an axis: a point at angle `t` from `reference`, turning right-handed about `axis`, rises
/// `rise * t` along it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Screw {
    /// A point of the axis.
    pub(crate) on: Point3,
    pub(crate) axis: Unit3,
    /// Square to `axis`: where the angle is counted from.
    pub(crate) reference: Unit3,
    /// The height gained per radian, negative for a left-hand screw.
    pub(crate) rise: f64,
}

/// A point seen about a screw's axis.
struct AboutAxis {
    height: f64,
    far: f64,
    out: Vec3,
    seen: f64,
}

impl Screw {
    /// The way square to the axis and the reference.
    fn side(self) -> Vec3 {
        self.axis.get().cross(self.reference.get())
    }

    /// Where `v` stands about the axis; `None` on the axis itself.
    fn about(self, v: Point3) -> Option<AboutAxis> {
        let a = self.axis.get();
        let d = v - self.on;
        let height = d.dot(a);
        let off_axis = d - a * height;
        let out = off_axis.unit()?.get();
        let seen = out.dot(self.side()).atan2(out.dot(self.reference.get()));
        Some(AboutAxis { height, far: off_axis.length(), out, seen })
    }
}

/// A straight profile screwed about an axis: the flank of a thread, an auger's flight. A point at distance `r` from
/// the axis, height `z` and angle `t` lies on it where `radial * r + axial * (z - rise * t) = offset`, with `t` taken
/// some whole number of turns on; (`radial`, `axial`) is the unit normal of the profile's line in the cut through the
/// axis, `axial` positive. Its own normal points the way (`radial`, `axial`) does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Helix {
    pub(crate) screw: Screw,
    pub(crate) radial: f64,
    pub(crate) axial: f64,
    pub(crate) offset: f64,
}

/// A circle screwed about an axis: a rounded edge of an auger's flight. A point lies on it where, taken the whole
/// turns that bring `z - rise * t` nearest `height`, its distance from the axis and `z - rise * t` lie `round` from
/// (`middle`, `height`). Its own normal points away from the circle's middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RoundHelix {
    pub(crate) screw: Screw,
    pub(crate) middle: f64,
    pub(crate) height: f64,
    pub(crate) round: f64,
}

/// A round wire wound about an axis: a spring's coil. The wire's middle runs `radius` from the axis at angle `t`,
/// `lift + rise * t` along it; the surface is every point `wire` from that line, its normal pointing away from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Coil {
    pub(crate) screw: Screw,
    pub(crate) radius: f64,
    pub(crate) lift: f64,
    pub(crate) wire: f64,
}

/// Where a point stands about a helix or a round helix.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct OnScrew {
    /// The angle round the axis, with the whole turns that bring the point onto the surface.
    pub(crate) turn: f64,
    /// Its distance from the axis, or on a round helix its angle round the profile's circle from the way out.
    pub(crate) across: f64,
    /// The surface's own normal there, not of unit length.
    pub(crate) normal: Vec3,
    /// How far off the surface the point is, the side the normal points positive.
    pub(crate) off: f64,
}

/// Where a point stands about a coil.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct OnCoil {
    /// The angle round the axis of the nearest point of the wire's middle, with its whole turns.
    pub(crate) turn: f64,
    /// The way from that point out to the point, not of unit length.
    pub(crate) out: Vec3,
    /// How far off the coil the point is, outside positive.
    pub(crate) off: f64,
}

impl Helix {
    /// Where `v` stands about the helix; `None` on its axis.
    pub(crate) fn at(&self, v: Point3) -> Option<OnScrew> {
        let at = self.screw.about(v)?;
        let a = self.screw.axis.get();
        let round = a.cross(at.out);
        let period = TAU * self.axial * self.screw.rise;
        let raw = self.radial * at.far + self.axial * (at.height - self.screw.rise * at.seen) - self.offset;
        let turns = if period.abs() > f64::MIN_POSITIVE { (raw / period).round() } else { 0.0 };
        let normal = at.out * self.radial + (a - round * (self.screw.rise / at.far)) * self.axial;
        Some(OnScrew {
            turn: at.seen + TAU * turns,
            across: at.far,
            off: (raw - period * turns) / normal.length(),
            normal,
        })
    }
}

impl RoundHelix {
    /// Where `v` stands about the round helix; `None` on its axis.
    pub(crate) fn at(&self, v: Point3) -> Option<OnScrew> {
        let at = self.screw.about(v)?;
        let a = self.screw.axis.get();
        let rise = self.screw.rise;
        let pitch = TAU * rise;
        let lifted = at.height - rise * at.seen;
        let turns = if pitch.abs() > f64::MIN_POSITIVE { ((lifted - self.height) / pitch).round() } else { 0.0 };
        let out_by = at.far - self.middle;
        let up_by = lifted - pitch * turns - self.height;
        let apart = out_by.hypot(up_by).max(f64::MIN_POSITIVE);
        let normal = at.out * (out_by / apart) + (a - a.cross(at.out) * (rise / at.far)) * (up_by / apart);
        Some(OnScrew {
            turn: at.seen + TAU * turns,
            across: up_by.atan2(out_by),
            off: (apart - self.round) / normal.length(),
            normal,
        })
    }
}

impl Coil {
    /// The point of the wire's middle at angle `turn`.
    fn middle_at(&self, turn: f64) -> Point3 {
        let screw = self.screw;
        let (sin, cos) = turn.sin_cos();
        screw.on
            + (screw.reference.get() * cos + screw.side() * sin) * self.radius
            + screw.axis.get() * (self.lift + screw.rise * turn)
    }

    /// Where `v` stands about the coil: the nearest point of the wire's middle, found from the angle `v` stands at -
    /// with the whole turns its height gives - by Newton's steps on `(v - H(t)) . H'(t) = 0`.
    pub(crate) fn at(&self, v: Point3) -> OnCoil {
        let screw = self.screw;
        let along = screw.axis.get();
        let first = screw.reference.get();
        let second = screw.side();
        let from_axis = v - screw.on;
        let seen = from_axis.dot(second).atan2(from_axis.dot(first));
        let mut turn = if screw.rise.abs() > FLAT_RISE {
            seen + TAU * (((from_axis.dot(along) - self.lift) / screw.rise - seen) / TAU).round()
        } else {
            seen
        };
        for _ in 0..COIL_NEWTON_STEPS {
            let (sin, cos) = turn.sin_cos();
            let miss = v - self.middle_at(turn);
            let ahead = (second * cos - first * sin) * self.radius + along * screw.rise;
            let bend = -((first * cos + second * sin) * self.radius);
            let slope = miss.dot(bend) - ahead.dot(ahead);
            if slope.abs() < f64::MIN_POSITIVE {
                break;
            }
            turn -= miss.dot(ahead) / slope;
        }
        let out = v - self.middle_at(turn);
        OnCoil { turn, off: out.length() - self.wire, out }
    }
}

/// A surface a region lies on.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Surface {
    Plane(Plane),
    Cylinder {
        axis: AxisLine,
        radius: f64,
    },
    Sphere {
        centre: Point3,
        radius: f64,
    },
    /// `axis` runs from the tip into the cone; `half_angle` in radians.
    Cone {
        apex: Point3,
        axis: Unit3,
        half_angle: f64,
    },
    /// `axis` is square to the torus's middle plane through `centre`; `major` is the radius of the tube's centre line,
    /// `minor` the tube's.
    Torus {
        centre: Point3,
        axis: Unit3,
        major: f64,
        minor: f64,
    },
    Helix(Helix),
    RoundHelix(RoundHelix),
    Coil(Coil),
    /// A smooth wall fitted by one B-spline surface through the corners of the whole region.
    Spline(Box<SurfaceSpline>),
    /// A smooth free form no surface above was fitted to, its triangles all facing within a right angle of `normal`,
    /// the mean of them, which points out. The kernel fills the face's own border.
    Free {
        normal: Unit3,
    },
}

/// A kind of surface a region is fitted to by a seed and refitted to by a join.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Plane,
    Cylinder,
    Cone,
    Sphere,
    Torus,
}

/// How a surface bends: by a radius, or (a cone) by the slope of its line, `1 / tan(half angle)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Bend {
    Radius(f64),
    Slope(f64),
}

impl Bend {
    /// The number bends are sorted and compared by.
    pub(crate) fn value(self) -> f64 {
        match self {
            Bend::Radius(value) | Bend::Slope(value) => value,
        }
    }
}

/// Where a point stands along a screw surface: its angle round the axis with whole turns, and across - the distance
/// from the axis on a helix, the angle round the profile's circle on a round helix, zero on a coil.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ScrewPlace {
    pub(crate) turn: f64,
    pub(crate) across: f64,
}

/// The least share a cone's slope is told apart by when it is given as a bend: a half angle under 1e-9 rad is a
/// cylinder.
const FLAT_CONE: f64 = 1e-9;

/// How a point stands to the surface near it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Near {
    /// How far off it, the side its normal points to positive.
    pub(crate) off: f64,
    /// Its normal there.
    pub(crate) normal: Unit3,
}

/// How far past the square a wall was fitted over a point is still told by it, as a share of the square: past it the
/// spline runs off wild.
const WALL_REACH: f64 = 0.02;

impl Surface {
    /// How `v` stands to the surface, a fitted wall told by the place it was laid flat to; `None` on a free form, past
    /// the edge of a wall, and where the surface has no normal.
    pub(crate) fn near(&self, v: Point3) -> Option<Near> {
        if let Surface::Spline(wall) = self {
            let at = wall.param_of(v);
            let inside = -WALL_REACH..=1.0 + WALL_REACH;
            let normal = wall.normal_at(at).filter(|_| inside.contains(&at.u) && inside.contains(&at.v))?;
            return Some(Near { off: (v - wall.at(at)).dot(normal.get()), normal });
        }
        Some(Near { off: self.signed(v)?, normal: self.normal_at(v)? })
    }

    /// How far `v` lies off the surface, the side its own normal points to positive; `None` on a free form, and on a
    /// screw surface's axis.
    pub(crate) fn signed(&self, v: Point3) -> Option<f64> {
        match self {
            Surface::Plane(plane) => Some(plane.depth(v)),
            Surface::Cylinder { axis, radius } => Some(axis.distance(v) - radius),
            Surface::Sphere { centre, radius } => Some(v.distance(*centre) - radius),
            Surface::Cone { apex, axis, half_angle } => {
                let d = v - *apex;
                Some(radial(d, *axis).length() * half_angle.cos() - d.dot(axis.get()) * half_angle.sin())
            }
            Surface::Torus { centre, axis, major, minor } => {
                let d = v - *centre;
                Some((radial(d, *axis).length() - major).hypot(d.dot(axis.get())) - minor)
            }
            Surface::Helix(helix) => helix.at(v).map(|on| on.off),
            Surface::RoundHelix(helix) => helix.at(v).map(|on| on.off),
            Surface::Coil(coil) => Some(coil.at(v).off),
            Surface::Spline(_) | Surface::Free { .. } => None,
        }
    }

    /// How far `v` lies off the surface; infinite where [`Surface::signed`] has no answer, so nothing lies on a free
    /// form by being near it.
    pub(crate) fn distance(&self, v: Point3) -> f64 {
        self.signed(v).map_or(f64::INFINITY, f64::abs)
    }

    /// The unit normal at the point of the surface nearest `v`; `None` on an axis, at a centre, and on a free form.
    pub(crate) fn normal_at(&self, v: Point3) -> Option<Unit3> {
        let n = match self {
            Surface::Plane(plane) => plane.normal.get(),
            Surface::Cylinder { axis, .. } => radial(v - axis.origin, axis.direction),
            Surface::Sphere { centre, .. } => v - *centre,
            Surface::Cone { apex, axis, half_angle } => {
                let out = radial(v - *apex, *axis).unit()?.get();
                out * half_angle.cos() - axis.get() * half_angle.sin()
            }
            Surface::Torus { centre, axis, major, .. } => {
                let d = v - *centre;
                let out = radial(d, *axis).unit()?.get();
                d - out * *major
            }
            Surface::Helix(helix) => helix.at(v)?.normal,
            Surface::RoundHelix(helix) => helix.at(v)?.normal,
            Surface::Coil(coil) => coil.at(v).out,
            Surface::Spline(_) | Surface::Free { .. } => return None,
        };
        n.unit()
    }

    /// The kind of the surface as the person sees it.
    pub(crate) fn kind(&self) -> SurfaceKind {
        match self {
            Surface::Plane(_) => SurfaceKind::Plane,
            Surface::Cylinder { .. } => SurfaceKind::Cylinder,
            Surface::Cone { .. } => SurfaceKind::Cone,
            Surface::Sphere { .. } => SurfaceKind::Sphere,
            Surface::Torus { .. } => SurfaceKind::Torus,
            Surface::Helix(_) | Surface::RoundHelix(_) => SurfaceKind::Helix,
            Surface::Coil(_) => SurfaceKind::Coil,
            Surface::Spline(_) | Surface::Free { .. } => SurfaceKind::Free,
        }
    }

    /// The kind a join refits this surface as; `None` for a free form and a screw surface, which are never refitted by
    /// kind.
    pub(crate) fn refit_kind(&self) -> Option<Kind> {
        match self {
            Surface::Plane(_) => Some(Kind::Plane),
            Surface::Cylinder { .. } => Some(Kind::Cylinder),
            Surface::Cone { .. } => Some(Kind::Cone),
            Surface::Sphere { .. } => Some(Kind::Sphere),
            Surface::Torus { .. } => Some(Kind::Torus),
            Surface::Helix(_)
            | Surface::RoundHelix(_)
            | Surface::Coil(_)
            | Surface::Spline(_)
            | Surface::Free { .. } => None,
        }
    }

    /// The axis a surface of revolution turns about: a cylinder's, a cone's from its apex, a torus's through its
    /// centre.
    pub(crate) fn axis(&self) -> Option<AxisLine> {
        match self {
            Surface::Cylinder { axis, .. } => Some(*axis),
            Surface::Cone { apex, axis, .. } => Some(AxisLine { origin: *apex, direction: *axis }),
            Surface::Torus { centre, axis, .. } => Some(AxisLine { origin: *centre, direction: *axis }),
            Surface::Plane(_)
            | Surface::Sphere { .. }
            | Surface::Helix(_)
            | Surface::RoundHelix(_)
            | Surface::Coil(_)
            | Surface::Spline(_)
            | Surface::Free { .. } => None,
        }
    }

    /// How the surface bends: a cylinder and a sphere by their radius, a torus by its tube, a cone by its slope.
    pub(crate) fn bend(&self) -> Option<Bend> {
        match self {
            Surface::Cylinder { radius, .. } | Surface::Sphere { radius, .. } => Some(Bend::Radius(*radius)),
            Surface::Torus { minor, .. } => Some(Bend::Radius(*minor)),
            Surface::Cone { half_angle, .. } => Some(Bend::Slope(1.0 / half_angle.tan().abs().max(FLAT_CONE))),
            Surface::Plane(_)
            | Surface::Helix(_)
            | Surface::RoundHelix(_)
            | Surface::Coil(_)
            | Surface::Spline(_)
            | Surface::Free { .. } => None,
        }
    }

    /// Whether the surface is what a straight line turned about an axis gives: a cone, a cylinder or a plane.
    pub(crate) fn is_straight_about(&self) -> bool {
        matches!(self, Surface::Cone { .. } | Surface::Cylinder { .. } | Surface::Plane(_))
    }

    /// Where `v` stands along a screw surface; `None` on any other surface and on the axis.
    pub(crate) fn screw_place(&self, v: Point3) -> Option<ScrewPlace> {
        match self {
            Surface::Helix(helix) => helix.at(v).map(|on| ScrewPlace { turn: on.turn, across: on.across }),
            Surface::RoundHelix(helix) => helix.at(v).map(|on| ScrewPlace { turn: on.turn, across: on.across }),
            Surface::Coil(coil) => Some(ScrewPlace { turn: coil.at(v).turn, across: 0.0 }),
            Surface::Plane(_)
            | Surface::Cylinder { .. }
            | Surface::Sphere { .. }
            | Surface::Cone { .. }
            | Surface::Torus { .. }
            | Surface::Spline(_)
            | Surface::Free { .. } => None,
        }
    }
}
