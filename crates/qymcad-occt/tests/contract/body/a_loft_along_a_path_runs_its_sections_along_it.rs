//! A LOFT ALONG A PATH RUNS ITS SECTIONS ALONG IT: a circle of 5 at each end of a quarter of a circle of 50 - the first
//! on XY at the origin, the second square to the path at its end - lofted along the arc is a bent tube, its volume by
//! Pappus the disc times the length the path runs, 25 pi x 25 pi = 6168.50 mm^3; through the sections alone the same
//! two circles make another body. A ring at the start and a disc at the end close the ring's hole on the way, as a loft
//! through sections closes it, and a disc onto a ring opens it.
//!
//! Reported behaviour: there was no loft along a path, of two contours and a path.

use std::f64::consts::PI;

use qymcad_curve2::wire::encode_curves;
use qymcad_curve2::{Arc2, Curve, Sweep};
use qymcad_kernel_port::{Combine, LoftAsk, LoftResult, LoftWalls, PlacedWire, SweepPath, Work};
use qymcad_math::{Angle, Frame3, Point2, Point3, Unit3};

use crate::contract::fixture::{Ask, Kernel};
use crate::contract::kit::{circle, wire};

/// The body the loft lands as.
const LOFT: u64 = 1;

/// The quarter of a circle of 50 on XZ from the origin up and over to (50, 0, 50), leaving the origin along +Z and
/// reaching its end along +X.
fn quarter() -> SweepPath {
    let plane = Frame3 { origin: Point3::ORIGIN, x: Unit3::X, y: Unit3::Z };
    let arc = Curve::Round(Arc2 {
        centre: Point2 { x: 50.0, y: 0.0 },
        radius: 50.0,
        start: Angle::radians(PI),
        sweep: Sweep::Part(Angle::radians(-PI / 2.0)),
    });
    SweepPath::Sketch { path: PlacedWire { plane, wire: encode_curves(&[arc]) } }
}

/// A loft case: the outline and holes of the first and the last section, along the quarter or not, and its volume.
struct Case {
    name: &'static str,
    first: Vec<Vec<Curve>>,
    last: Vec<Vec<Curve>>,
    along: bool,
    volume: Option<f64>,
}

#[test]
fn a_loft_along_a_path_runs_its_sections_along_it() {
    let end = Frame3 { origin: Point3 { x: 50.0, y: 0.0, z: 50.0 }, x: Unit3::Y, y: Unit3::Z };
    let disc = || vec![vec![circle(Point2::ORIGIN, 5.0)]];
    let length = PI / 2.0 * 50.0;
    let cases = [
        Case {
            name: "a tube along the quarter",
            first: disc(),
            last: disc(),
            along: true,
            volume: Some(25.0 * PI * length),
        },
        Case {
            name: "the same circles through the sections alone",
            first: disc(),
            last: disc(),
            along: false,
            volume: None,
        },
        Case {
            name: "a disc onto a ring along the quarter",
            first: disc(),
            last: vec![vec![circle(Point2::ORIGIN, 5.0)], vec![circle(Point2::ORIGIN, 2.0)]],
            along: true,
            volume: None,
        },
        Case {
            name: "a ring onto a disc along the quarter",
            first: vec![vec![circle(Point2::ORIGIN, 5.0)], vec![circle(Point2::ORIGIN, 2.0)]],
            last: disc(),
            along: true,
            volume: None,
        },
    ];
    let mut faults = Vec::new();
    let mut tube = None;
    for case in cases {
        let mut k = Kernel::new();
        let section = |plane: Frame3, loops: &[Vec<Curve>]| PlacedWire { plane, wire: wire(&loops[0], &loops[1..]) };
        let sections = vec![section(Frame3::WORLD, &case.first), section(end, &case.last)];
        let result = LoftResult::Solid { combine: Combine::NewBody };
        let path = case.along.then(quarter);
        let work = Work::Loft(LoftAsk { sections, walls: LoftWalls::Smooth, result, path });
        if let Err(refused) = k.apply(Ask::new_body(LOFT, work)) {
            faults.push(format!("{}: refused {refused:?}", case.name));
            continue;
        }
        let volume = k.volume(LOFT);
        match case.volume {
            Some(wanted) => {
                tube = Some(volume);
                if ((volume - wanted) / wanted).abs() > 1e-3 {
                    faults.push(format!("{}: {volume:.2} mm^3, not {wanted:.2}", case.name));
                }
            }
            // through the sections alone the body is another; with the ring's hole closed on the way, less than the tube
            None if !case.along => {
                if tube.is_some_and(|t| ((volume - t) / t).abs() < 1e-2) {
                    faults.push(format!("{}: {volume:.2} mm^3, the same as along the path", case.name));
                }
            }
            None => {
                if tube.is_none_or(|t| volume >= t || volume <= 0.5 * t) {
                    faults.push(format!("{}: {volume:.2} mm^3, against the tube {tube:?}", case.name));
                }
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
