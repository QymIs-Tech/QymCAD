//! THE ARROW OF A CONSTANT SIZE: on every projection and turn of the eye, at points before the eye, an arrow laid
//! across the sight is as long on the screen as asked, one turned towards the eye is shorter and points the way its
//! direction projects, and one along the sight is not laid.

use qymcad_math::Point3;
use qymcad_view::ArrowAt;

use crate::camera::{camera, orbits, projections};

/// The length asked of every arrow, points.
const POINTS: f64 = 48.0;
/// How far a length on the screen may stand from the one wanted, points: a thousandth of the arrow.
const NEAR: f64 = 0.048;

/// Points in front of the eye on every camera the checks run under: the target and points about it.
fn feet() -> Vec<Point3> {
    vec![
        Point3 { x: 12.0, y: -40.0, z: 7.0 },
        Point3 { x: 40.0, y: -20.0, z: 0.0 },
        Point3 { x: -10.0, y: -60.0, z: 20.0 },
    ]
}

#[test]
fn an_arrow_across_the_sight_is_as_long_as_asked_one_turned_to_the_eye_is_shorter_and_one_along_it_is_not_laid() {
    for projection in projections() {
        for orbit in orbits() {
            let camera = camera(projection, orbit);
            let basis = camera.basis();
            for at in feet() {
                let across = camera.screen_arrow(ArrowAt { at, dir: basis.right, points: POINTS }).expect("laid");
                let long = across.tip.distance(across.from);
                assert!((long - POINTS).abs() < NEAR, "{projection:?} {orbit:?} at {at:?}: {long} points");
                assert!(across.from.distance(camera.project(at).screen) < NEAR, "its foot is the point projected");
                let slant = (basis.right.get() + basis.forward.get()).unit().expect("a direction");
                let turned = camera.screen_arrow(ArrowAt { at, dir: slant, points: POINTS }).expect("laid");
                let short = turned.tip.distance(turned.from);
                assert!(short < POINTS - NEAR, "{projection:?} {orbit:?}: a slanted arrow of {short} points");
                let way = turned.tip.since(turned.from);
                assert!(way.x * turned.per_mm.x + way.y * turned.per_mm.y > 0.0, "it points the way it projects");
                // the sight at the point: from the eye in perspective, along the view in an orthographic one
                let sight = camera.eye().and_then(|eye| (at - eye).unit()).unwrap_or(basis.forward);
                let end_on = camera.screen_arrow(ArrowAt { at, dir: sight, points: POINTS });
                assert_eq!(end_on, None, "{projection:?} {orbit:?}: an arrow at the eye is laid");
            }
        }
    }
}
