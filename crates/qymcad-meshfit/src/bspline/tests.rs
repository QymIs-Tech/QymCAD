//! A wall whose normals turn more than 75 deg from their mean does not lie flat enough on one plane and is refused by
//! the fit: it has to be cut first. A saddle and a wave are each held by one surface within the tolerance.

use qymcad_kernel_port::NeverStop;
use qymcad_math::{Point3, Vec3};

use super::{Samples, Within, fit_held};

#[test]
fn a_wall_turning_far_from_its_mean_is_refused() {
    // a half ball: its rim faces sideways, square to its top
    let mut points = Vec::new();
    let mut normals = Vec::new();
    for i in 0..=20 {
        for j in 0..40 {
            let t = core::f64::consts::FRAC_PI_2 * f64::from(i) / 20.0;
            let a = core::f64::consts::TAU * f64::from(j) / 40.0;
            let n = Vec3 { x: t.sin() * a.cos(), y: t.sin() * a.sin(), z: t.cos() };
            points.push(Point3::from_vec(n * 10.0));
            normals.push(n.unit().expect("a normal"));
        }
    }
    let samples = Samples { points: &points, normals: &normals, firm: points.len() };
    let fitted = fit_held(&samples, Within { firm: 1e-3, loose: 1e-3 }, &NeverStop);
    assert!(fitted.is_none(), "a half ball was laid flat on one plane - its rim stands 90 deg from its mean");
}

/// The points of a wall and its normals there.
struct Wall {
    points: Vec<Point3>,
    normals: Vec<qymcad_math::Unit3>,
}

/// A wall sampled over the square of half side `half` on a net of `cells`: its points at the height `height` gives
/// over them and the normals there.
fn sampled(half: f64, cells: u32, height: &dyn Fn(qymcad_math::Point2) -> f64) -> Wall {
    let mut wall = Wall { points: Vec::new(), normals: Vec::new() };
    let step = 1e-6;
    let at = |k: u32| -half + 2.0 * half * f64::from(k) / f64::from(cells);
    for i in 0..=cells {
        for j in 0..=cells {
            let here = qymcad_math::Point2 { x: at(i), y: at(j) };
            let slope = |by: qymcad_math::Vec2| (height(here + by) - height(here - by)) / (2.0 * step);
            let dx = slope(qymcad_math::Vec2 { x: step, y: 0.0 });
            let dy = slope(qymcad_math::Vec2 { x: 0.0, y: step });
            wall.points.push(Point3 { x: here.x, y: here.y, z: height(here) });
            wall.normals.push(Vec3 { x: -dx, y: -dy, z: 1.0 }.unit().expect("a normal"));
        }
    }
    wall
}

/// A smooth wall sampled, and its name.
struct Row {
    name: &'static str,
    wall: Wall,
}

/// A SMOOTH WALL IS FITTED BY ONE SURFACE WITHIN THE TOLERANCE: a saddle 0.01 (x^2 - y^2) over a square of 40 and a
/// wave 2 sin(x / 8) cos(y / 10) over one of 60, sampled on nets of 60 and 70, fitted within 1e-3: every point lies
/// within 1e-3 of the surface, which has at most 441 poles - one smooth wall, not a mosaic of spans.
#[test]
fn a_smooth_wall_is_fitted_by_one_surface_within_the_tolerance() {
    let tolerance = 1e-3;
    let rows = [
        Row { name: "a saddle", wall: sampled(20.0, 60, &|p| 0.01 * (p.x * p.x - p.y * p.y)) },
        Row { name: "a wave", wall: sampled(30.0, 70, &|p| 2.0 * (p.x / 8.0).sin() * (p.y / 10.0).cos()) },
    ];
    for row in rows {
        let samples = Samples { points: &row.wall.points, normals: &row.wall.normals, firm: row.wall.points.len() };
        let fitted = fit_held(&samples, Within { firm: tolerance, loose: tolerance }, &NeverStop)
            .unwrap_or_else(|| panic!("{}: no free form holds its points within {tolerance}", row.name));
        let worst = row.wall.points.iter().map(|p| fitted.at(fitted.param_of(*p)).distance(*p)).fold(0.0, f64::max);
        assert!(worst <= tolerance, "{}: a point stands {worst} off the surface", row.name);
        let poles = fitted.poles().len();
        assert!(poles <= 441, "{}: {poles} poles - not one smooth wall but a mosaic of spans", row.name);
    }
}
