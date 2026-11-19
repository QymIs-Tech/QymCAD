//! The fits of the five surfaces a seed grows: planes, cylinders, spheres, cones and tori. The first fit of each is
//! closed form, taken from the program's one set of fits ([`qymcad_math::fit`]); the cylinder, the cone and the torus
//! are then refined on the corners ([`crate::refine`]), with the derivatives of each miss written out by hand.

use qymcad_math::{AxisLine, Point3, Unit3, Vec3, fit, linalg, tol};

use crate::geometry::{Across, across, profile, span};
use crate::refine::{Miss, refined, rms};
use crate::surface::Surface;
use qymcad_value::real;

/// A first fit off by more than this share of what it spans is no fit to refine: it is some other surface. The first
/// fit of a torus band is off by 5 - 8 % of its span, so the share is wide; the early stop of the refine does the rest.
const NOT_EVEN_CLOSE: f64 = 0.1;

/// A cylinder's first fit is refined only on six corners or more: five numbers, and one corner to judge them by.
pub(crate) const CYLINDER_REFINE_FROM: usize = 6;

/// The corners must spread along a cone's axis by more than this (squared, summed) to show a slope.
const NO_HEIGHT: f64 = 1e-12;

/// A slope of the cone's line under this is a cylinder.
const LEAST_SLOPE: f64 = 1e-3;

/// A cone's half angle keeps this far from zero and from a right angle: past it the cone is a cylinder or a plane.
const HALF_ANGLE_MARGIN: f64 = 1e-4;

/// The numbers of a refined cylinder: the axis tilted along the two directions across it, its foot moved along the
/// same two, the radius.
const CYLINDER_TILT_X: usize = 0;
const CYLINDER_TILT_Y: usize = 1;
const CYLINDER_SHIFT_X: usize = 2;
const CYLINDER_SHIFT_Y: usize = 3;
const CYLINDER_RADIUS: usize = 4;
const CYLINDER_NUMBERS: usize = 5;

/// The numbers of a refined cone: the apex, the axis tilted along the two directions across it, the half angle.
const CONE_APEX: usize = 0;
const CONE_TILT_X: usize = 3;
const CONE_TILT_Y: usize = 4;
const CONE_HALF_ANGLE: usize = 5;
const CONE_NUMBERS: usize = 6;

/// The numbers of a refined torus: the centre, the axis tilted along the two directions across it, the radius of the
/// tube's centre line, the tube's.
const TORUS_CENTRE: usize = 0;
const TORUS_TILT_X: usize = 3;
const TORUS_TILT_Y: usize = 4;
const TORUS_MAJOR: usize = 5;
const TORUS_MINOR: usize = 6;
const TORUS_NUMBERS: usize = 7;

/// A distance from an axis under this has no direction away from it.
const ON_AXIS: f64 = 1e-15;

/// The plane nearest the corners.
pub(crate) fn fit_plane(points: &[Point3]) -> Option<Surface> {
    fit::plane(points).map(|found| Surface::Plane(found.plane()))
}

/// The sphere through the corners.
pub(crate) fn fit_sphere(points: &[Point3]) -> Option<Surface> {
    fit::sphere(points).map(|found| Surface::Sphere { centre: found.centre(), radius: found.radius().mm })
}

/// The axis an axis is turned about while a surface is refined: the direction the fit started from and two unit
/// directions across it. The axis is `base + s x + t y`, made unit.
struct Turn {
    base: Vec3,
    across: Across,
}

/// How far an axis tips toward each of the two directions across its base.
#[derive(Clone, Copy, Debug)]
struct Tilt {
    along_x: f64,
    along_y: f64,
}

/// The axis at a tilt, and how it moves with each of the two numbers.
struct Tilted {
    axis: Vec3,
    by_x: Vec3,
    by_y: Vec3,
}

impl Turn {
    fn of(base: Unit3) -> Turn {
        Turn { base: base.get(), across: across(base) }
    }

    fn tilted(&self, tilt: Tilt) -> Tilted {
        let Tilt { along_x, along_y } = tilt;
        let x = self.across.x.get();
        let y = self.across.y.get();
        let moved = self.base + x * along_x + y * along_y;
        let length = moved.length();
        let axis = moved * (1.0 / length);
        Tilted {
            axis,
            by_x: (x - axis * axis.dot(x)) * (1.0 / length),
            by_y: (y - axis * axis.dot(y)) * (1.0 / length),
        }
    }
}

/// A point of three numbers of `q` from `at`.
fn point_at(q: &[f64], at: usize) -> Point3 {
    Point3 { x: q[at], y: q[at + 1], z: q[at + 2] }
}

/// How far a point lies off a cylinder whose axis is tilted and moved from a first one.
struct CylinderMiss {
    turn: Turn,
    foot: Point3,
}

impl Miss for CylinderMiss {
    fn unknowns(&self) -> usize {
        CYLINDER_NUMBERS
    }

    fn at(&self, q: &[f64], v: Point3, slope: &mut [f64]) -> f64 {
        let tilt = self.turn.tilted(Tilt { along_x: q[CYLINDER_TILT_X], along_y: q[CYLINDER_TILT_Y] });
        let first = self.turn.across.x.get();
        let second = self.turn.across.y.get();
        let axis = tilt.axis;
        let from_foot = v - (self.foot + first * q[CYLINDER_SHIFT_X] + second * q[CYLINDER_SHIFT_Y]);
        let along = from_foot.dot(axis);
        let off_axis = from_foot - axis * along;
        let far = off_axis.length();
        slope.fill(0.0);
        slope[CYLINDER_RADIUS] = -1.0;
        if far < ON_AXIS {
            return -q[CYLINDER_RADIUS];
        }
        let out = off_axis * (1.0 / far);
        // the axis turns by the tilts as `by_x`, `by_y`; the distance moves against the along-axis part of that
        slope[CYLINDER_TILT_X] = -(out.dot(tilt.by_x) * along + out.dot(axis) * from_foot.dot(tilt.by_x));
        slope[CYLINDER_TILT_Y] = -(out.dot(tilt.by_y) * along + out.dot(axis) * from_foot.dot(tilt.by_y));
        slope[CYLINDER_SHIFT_X] = -(out.dot(first) - out.dot(axis) * axis.dot(first));
        slope[CYLINDER_SHIFT_Y] = -(out.dot(second) - out.dot(axis) * axis.dot(second));
        far - q[CYLINDER_RADIUS]
    }
}

/// The axis is the direction every normal of a cylinder is square to: the least eigenvector of the normals' scatter.
/// Normals that all point one way (a flat patch) give no axis. The circle is then fitted to the corners dropped onto
/// the plane across the axis ([`fit::circle_about`]).
///
/// THEN THE AXIS IS REFINED ON THE CORNERS. A triangle's normal is square to the axis only when the triangle stands
/// square on the wall; a long strip whose top corner sits at another angle than its foot - the wall under a curve two
/// surfaces meet along - tilts its normal, and over a strip 27 mm tall that tilt moves the corners dropped across the
/// axis as far as the sag of the arc itself. Measured on a cylinder of 10 under a sphere set 0.1 mm off its axis: the
/// corners lay on the wall exactly, and the wall still came in 70 cylinders of 12.1 to 150 over 105 regions.
pub(crate) fn fit_cylinder(points: &[Point3], normals: &[Unit3], accept: f64) -> Option<Surface> {
    if points.len() < 3 || normals.len() < 2 {
        return None;
    }
    let spread = linalg::symmetric_eigen(fit::scatter(normals.iter().map(|n| n.get()))).ok()?;
    if spread.values.middle < tol::RANK.share * spread.values.largest {
        return None;
    }
    let first = fit::circle_about(points, spread.vectors.smallest)?;
    let start = Surface::Cylinder { axis: first.axis_line(), radius: first.radius().mm };
    if points.len() < CYLINDER_REFINE_FROM {
        return Some(start);
    }
    let miss = CylinderMiss { turn: Turn::of(first.axis()), foot: first.centre() };
    let mut q = vec![0.0; CYLINDER_NUMBERS];
    q[CYLINDER_RADIUS] = first.radius().mm;
    if rms(&q, points, &miss) <= accept || !refined(&mut q, points, &miss, accept) {
        return Some(start);
    }
    let radius = q[CYLINDER_RADIUS];
    let direction = miss.turn.tilted(Tilt { along_x: q[CYLINDER_TILT_X], along_y: q[CYLINDER_TILT_Y] }).axis.unit();
    let x = miss.turn.across.x.get();
    let y = miss.turn.across.y.get();
    let origin = miss.foot + x * q[CYLINDER_SHIFT_X] + y * q[CYLINDER_SHIFT_Y];
    match direction {
        Some(direction) if radius > 0.0 && radius.is_finite() => {
            Some(Surface::Cylinder { axis: AxisLine { origin, direction }, radius })
        }
        Some(_) | None => Some(start),
    }
}

/// How far a point lies off a cone of numbers (apex, tilt, half angle), signed. In the axis's frame a corner is at
/// height `z` and distance `rho`; the miss is `rho cos - z sin`; moving the apex moves the corner the other way,
/// turning the axis moves `z` by `d` and `rho` by `-z` along the corner's own direction across it.
struct ConeMiss {
    turn: Turn,
}

impl Miss for ConeMiss {
    fn unknowns(&self) -> usize {
        CONE_NUMBERS
    }

    fn at(&self, q: &[f64], v: Point3, slope: &mut [f64]) -> f64 {
        let tilt = self.turn.tilted(Tilt { along_x: q[CONE_TILT_X], along_y: q[CONE_TILT_Y] });
        let a = tilt.axis;
        let d = v - point_at(q, CONE_APEX);
        let height = d.dot(a);
        let off_axis = d - a * height;
        let rho = off_axis.length();
        let out = if rho > ON_AXIS { off_axis * (1.0 / rho) } else { Vec3::ZERO };
        let (sin, cos) = q[CONE_HALF_ANGLE].sin_cos();
        let by_d = out * cos - a * sin;
        let by_axis = -(out * (height * cos)) - d * sin;
        slope[CONE_APEX] = -by_d.x;
        slope[CONE_APEX + 1] = -by_d.y;
        slope[CONE_APEX + 2] = -by_d.z;
        slope[CONE_TILT_X] = by_axis.dot(tilt.by_x);
        slope[CONE_TILT_Y] = by_axis.dot(tilt.by_y);
        slope[CONE_HALF_ANGLE] = -rho * sin - height * cos;
        rho * cos - height * sin
    }
}

/// How far a point lies off a torus of numbers (centre, tilt, major, minor), signed: the distance from the tube's
/// centre circle less the tube's radius.
struct TorusMiss {
    turn: Turn,
}

impl Miss for TorusMiss {
    fn unknowns(&self) -> usize {
        TORUS_NUMBERS
    }

    fn at(&self, q: &[f64], v: Point3, slope: &mut [f64]) -> f64 {
        let tilt = self.turn.tilted(Tilt { along_x: q[TORUS_TILT_X], along_y: q[TORUS_TILT_Y] });
        let a = tilt.axis;
        let d = v - point_at(q, TORUS_CENTRE);
        let height = d.dot(a);
        let off_axis = d - a * height;
        let rho = off_axis.length();
        let out = if rho > ON_AXIS { off_axis * (1.0 / rho) } else { Vec3::ZERO };
        let off = rho - q[TORUS_MAJOR];
        let from_circle = off.hypot(height).max(f64::MIN_POSITIVE);
        let by_d = out * (off / from_circle) + a * (height / from_circle);
        let by_axis = (d - out * off) * (height / from_circle);
        slope[TORUS_CENTRE] = -by_d.x;
        slope[TORUS_CENTRE + 1] = -by_d.y;
        slope[TORUS_CENTRE + 2] = -by_d.z;
        slope[TORUS_TILT_X] = by_axis.dot(tilt.by_x);
        slope[TORUS_TILT_Y] = by_axis.dot(tilt.by_y);
        slope[TORUS_MAJOR] = -off / from_circle;
        slope[TORUS_MINOR] = -1.0;
        from_circle - q[TORUS_MINOR]
    }
}

/// A cone: the axis is the line every corner normal meets ([`fit::line_met_by`]); in the axis's frame the corners lie
/// on a straight line of distance against height, which gives the half angle and the apex. Refined on the corners,
/// which lie on the surface.
pub(crate) fn fit_cone(points: &[Point3], lines: &[AxisLine], accept: f64) -> Option<Surface> {
    let axis = fit::line_met_by(lines)?.line();
    let cut = profile(points, axis);
    let count = real(cut.len());
    let mean_height = cut.iter().map(|c| c.height).sum::<f64>() / count;
    let mean_reach = cut.iter().map(|c| c.reach).sum::<f64>() / count;
    let spread = cut.iter().map(|c| (c.height - mean_height).powi(2)).sum::<f64>();
    if spread < NO_HEIGHT {
        return None; // no length along the axis to tell a slope from
    }
    let slope = cut.iter().map(|c| (c.height - mean_height) * (c.reach - mean_reach)).sum::<f64>() / spread;
    if slope.abs() < LEAST_SLOPE {
        return None; // a cylinder
    }
    let a = axis.direction.get();
    let apex = axis.origin + a * (mean_height - mean_reach / slope);
    let into = if slope > 0.0 { axis.direction } else { axis.direction.reversed() };
    let miss = ConeMiss { turn: Turn::of(into) };
    let mut q = vec![apex.x, apex.y, apex.z, 0.0, 0.0, slope.abs().atan()];
    if rms(&q, points, &miss) > NOT_EVEN_CLOSE * span(points) || !refined(&mut q, points, &miss, accept) {
        return None;
    }
    let half_angle = q[CONE_HALF_ANGLE];
    let direction = miss.turn.tilted(Tilt { along_x: q[CONE_TILT_X], along_y: q[CONE_TILT_Y] }).axis.unit()?;
    let open = half_angle > HALF_ANGLE_MARGIN && half_angle < core::f64::consts::FRAC_PI_2 - HALF_ANGLE_MARGIN;
    open.then(|| Surface::Cone { apex: point_at(&q, CONE_APEX), axis: direction, half_angle })
}

/// A torus: the axis as for a cone; in the axis's frame the corners lie on a circle of distance against height - the
/// tube's section - which gives both radii and the centre ([`fit::circle_about`] on the cut laid flat). Refined on
/// the corners.
pub(crate) fn fit_torus(points: &[Point3], lines: &[AxisLine], accept: f64) -> Option<Surface> {
    let axis = fit::line_met_by(lines)?.line();
    let cut = profile(points, axis);
    let count = real(cut.len());
    let mean_height = cut.iter().map(|c| c.height).sum::<f64>() / count;
    let mean_reach = cut.iter().map(|c| c.reach).sum::<f64>() / count;
    let flat: Vec<Point3> =
        cut.iter().map(|c| Point3 { x: c.reach - mean_reach, y: c.height - mean_height, z: 0.0 }).collect();
    let section = fit::circle_about(&flat, Unit3::Z)?;
    let major = mean_reach + section.centre().x;
    let middle = mean_height + section.centre().y;
    let sound = major > 0.0 && major.is_finite();
    if !sound {
        return None;
    }
    let centre = axis.origin + axis.direction.get() * middle;
    let miss = TorusMiss { turn: Turn::of(axis.direction) };
    let mut q = vec![centre.x, centre.y, centre.z, 0.0, 0.0, major, section.radius().mm];
    if rms(&q, points, &miss) > NOT_EVEN_CLOSE * span(points) || !refined(&mut q, points, &miss, accept) {
        return None;
    }
    let direction = miss.turn.tilted(Tilt { along_x: q[TORUS_TILT_X], along_y: q[TORUS_TILT_Y] }).axis.unit()?;
    let major = q[TORUS_MAJOR];
    let minor = q[TORUS_MINOR];
    (major > 0.0 && minor > 0.0 && major.is_finite() && minor.is_finite()).then(|| Surface::Torus {
        centre: point_at(&q, TORUS_CENTRE),
        axis: direction,
        major,
        minor,
    })
}

#[cfg(test)]
mod tests;
