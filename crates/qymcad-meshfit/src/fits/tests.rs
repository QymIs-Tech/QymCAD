//! The derivatives the refine of a cylinder, a cone and a torus is written with agree with small steps of their
//! numbers: a slope written wrong walks the refine off its surface, or stops it short.

use qymcad_math::{Point3, Unit3, Vec3};

use super::{ConeMiss, CylinderMiss, TorusMiss, Turn};
use crate::refine::Miss;

/// The step the derivative is read over by central differences, and how far a written slope may stand from it.
const STEP: f64 = 1e-6;
const AGREE: f64 = 1e-5;

/// A surface of numbers to read the derivatives at, and the corners they are read at.
struct Case {
    name: &'static str,
    miss: Box<dyn Miss>,
    q: Vec<f64>,
}

fn axis() -> Unit3 {
    Vec3 { x: 0.1, y: -0.2, z: 1.0 }.unit().expect("a direction")
}

fn cases() -> Vec<Case> {
    vec![
        Case {
            name: "a cylinder",
            miss: Box::new(CylinderMiss { turn: Turn::of(axis()), foot: Point3 { x: 1.0, y: 2.0, z: 0.5 } }),
            // tilts, foot shifts, radius
            q: vec![0.03, -0.02, 0.4, -0.3, 7.5],
        },
        Case {
            name: "a cone",
            miss: Box::new(ConeMiss { turn: Turn::of(axis()) }),
            // apex, tilts, half angle
            q: vec![0.5, -1.0, 12.0, 0.02, 0.01, 0.35],
        },
        Case {
            name: "a torus",
            miss: Box::new(TorusMiss { turn: Turn::of(axis()) }),
            // centre, tilts, major, minor
            q: vec![0.3, 0.2, -0.1, -0.02, 0.03, 20.0, 4.0],
        },
    ]
}

/// Corners round about every surface, off it by a little either way, none on an axis.
fn corners() -> Vec<Point3> {
    let mut out = Vec::new();
    for k in 0..24 {
        let a = f64::from(k) * 0.37;
        out.push(Point3 {
            x: (8.0 + 0.3 * a.sin()) * a.cos(),
            y: (8.0 + 0.3 * a.cos()) * a.sin(),
            z: 2.0 + f64::from(k % 5),
        });
    }
    out
}

#[test]
fn the_written_out_derivatives_agree_with_small_steps() {
    let mut faults = Vec::new();
    for case in cases() {
        let n = case.miss.unknowns();
        assert_eq!(case.q.len(), n, "{}: the numbers of the case", case.name);
        for v in corners() {
            let mut written = vec![0.0; n];
            let _miss = case.miss.at(&case.q, v, &mut written);
            for (i, &slope) in written.iter().enumerate() {
                let mut up = case.q.clone();
                let mut down = case.q.clone();
                up[i] += STEP;
                down[i] -= STEP;
                let mut scratch = vec![0.0; n];
                let stepped =
                    (case.miss.at(&up, v, &mut scratch) - case.miss.at(&down, v, &mut scratch)) / (2.0 * STEP);
                if (stepped - slope).abs() > AGREE * (1.0 + stepped.abs()) {
                    faults.push(format!("{} at {v:?}: number {i} written {slope}, stepped {stepped}", case.name));
                }
            }
        }
    }
    assert!(faults.is_empty(), "{} slopes off:\n{}", faults.len(), faults.join("\n"));
}

/// A CYLINDER IS REFINED ONTO ITS CORNERS: 26 corners of an arc of a cylinder of radius 10 from 60 to 120 deg, every
/// second one at 0 and the others at 20 and a little more, their normals tilted 2e-4 off square to the axis - the start
/// a fit takes from them stands off - are fitted by a cylinder no corner stands 1e-5 mm off.
#[test]
fn a_cylinder_is_refined_onto_its_corners() {
    let points: Vec<Point3> = (0..26_u32)
        .map(|k| {
            let a = (60.0 + 60.0 * f64::from(k) / 25.0_f64).to_radians();
            let z = if k % 2 == 0 { 0.0 } else { 20.0 + 0.02 * f64::from(k) };
            Point3 { x: 10.0 * a.cos(), y: 10.0 * a.sin(), z }
        })
        .collect();
    let normals: Vec<Unit3> = points
        .iter()
        .map(|p| (Vec3 { x: p.x, y: p.y, z: 0.0 } * 0.1 + Vec3 { x: 0.0, y: 0.0, z: 2e-4 }).unit().expect("a normal"))
        .collect();
    let fitted = super::fit_cylinder(&points, &normals, 0.00035).expect("a cylinder");
    let worst = points.iter().map(|p| fitted.distance(*p)).fold(0.0, f64::max);
    assert!(worst < 1e-5, "the cylinder {fitted:?} leaves a corner {worst} off");
}
