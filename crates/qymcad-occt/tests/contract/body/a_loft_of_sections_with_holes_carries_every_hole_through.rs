//! A LOFT OF SECTIONS WITH HOLES CARRIES EVERY HOLE THROUGH, as an extrusion of a region with holes does: a ring, a
//! square with a round hole, a square with two holes, and a ring narrowing to a smaller ring, each lofted 30 up with
//! ruled walls, hold the volume of the outline's loft less the loft of each hole, and a wall for every hole. Sections
//! of different counts of holes are lofted too: a hole with no hole of the next section to run to closes to a point on
//! it, the centre of the hole dropped onto that section's plane - a ring onto a disc holds a cone of a hole.
//!
//! Reported behaviour: two rings lofted built a full cylinder, not a tube; a disc and a ring were refused as sections
//! of different holes.

use std::f64::consts::PI;

use qymcad_curve2::Curve;
use qymcad_kernel_port::{Combine, LoftAsk, LoftResult, LoftWalls, PlacedWire, Work};
use qymcad_math::{Frame3, Point2, Point3, Unit3};

use crate::contract::fixture::{Ask, Kernel};
use crate::contract::kit::{self, circle, wire};

/// The body the loft lands as.
const LOFT: u64 = 1;

/// How high the second section stands, mm.
const HIGH: f64 = 30.0;

/// How far a volume may stand off, in parts of it: the kernel's loft of circles is exact to 1e-6.
const WITHIN: f64 = 1e-5;

/// The four sides of the square of `half` about the origin.
fn square(half: f64) -> Vec<Curve> {
    kit::square(Point2 { x: -half, y: -half }, 2.0 * half)
}

/// One section: its outline and its holes.
struct Section {
    outer: Vec<Curve>,
    holes: Vec<Vec<Curve>>,
}

/// A case: its name, its two sections (the first on XY, the second `HIGH` above), what the loft holds.
struct Case {
    name: &'static str,
    low: Section,
    high: Section,
    volume: f64,
    faces: usize,
}

/// The radii of the end circles of a frustum.
struct Radii {
    low: f64,
    high: f64,
}

/// The volume of the frustum between circles of radii `radii`, `HIGH` apart.
fn frustum(radii: &Radii) -> f64 {
    let Radii { low, high } = *radii;
    PI * HIGH / 3.0 * (low * low + low * high + high * high)
}

/// The cases of the table.
fn cases() -> Vec<Case> {
    let ring = |outer: f64, inner: f64| Section {
        outer: vec![circle(Point2::ORIGIN, outer)],
        holes: vec![vec![circle(Point2::ORIGIN, inner)]],
    };
    let holed_square = || Section { outer: square(10.0), holes: vec![vec![circle(Point2::ORIGIN, 4.0)]] };
    let two_holes = || Section {
        outer: square(15.0),
        holes: vec![vec![circle(Point2 { x: -8.0, y: 0.0 }, 3.0)], vec![circle(Point2 { x: 8.0, y: 0.0 }, 3.0)]],
    };
    vec![
        Case {
            name: "a ring",
            low: ring(10.0, 5.0),
            high: ring(10.0, 5.0),
            volume: PI * (100.0 - 25.0) * HIGH,
            faces: 4,
        },
        Case {
            name: "a square with a round hole",
            low: holed_square(),
            high: holed_square(),
            volume: (400.0 - PI * 16.0) * HIGH,
            faces: 7,
        },
        Case {
            name: "a square with two holes",
            low: two_holes(),
            high: two_holes(),
            volume: (900.0 - 2.0 * PI * 9.0) * HIGH,
            faces: 8,
        },
        // the hole a cone 30 high on a circle of 5, closing at the middle of the disc: 3000 pi - 250 pi
        Case {
            name: "a ring onto a disc",
            low: ring(10.0, 5.0),
            high: Section { outer: vec![circle(Point2::ORIGIN, 10.0)], holes: Vec::new() },
            volume: PI * 100.0 * HIGH - PI * 25.0 * HIGH / 3.0,
            faces: 4,
        },
        Case {
            name: "a disc onto a ring",
            low: Section { outer: vec![circle(Point2::ORIGIN, 10.0)], holes: Vec::new() },
            high: ring(10.0, 5.0),
            volume: PI * 100.0 * HIGH - PI * 25.0 * HIGH / 3.0,
            faces: 4,
        },
        // the square of 30 narrowing to the square of 20, a pyramid frustum of 30 / 3 x (900 + 400 + 600) = 19000; the
        // hole at x = -8 pairs with the round hole of 4 at the middle (an oblique frustum, 10 pi (9 + 12 + 16) = 370 pi),
        // the hole at x = 8 closes to a point 30 above its centre (a cone of 90 pi)
        Case {
            name: "a square with two holes onto a square with one",
            low: two_holes(),
            high: holed_square(),
            volume: 19000.0 - 460.0 * PI,
            faces: 8,
        },
        Case {
            name: "a ring narrowing to a smaller ring",
            low: ring(10.0, 5.0),
            high: ring(6.0, 2.0),
            volume: frustum(&Radii { low: 10.0, high: 6.0 }) - frustum(&Radii { low: 5.0, high: 2.0 }),
            faces: 4,
        },
    ]
}

#[test]
fn a_loft_of_sections_with_holes_carries_every_hole_through() {
    let high = Frame3 { origin: Point3 { x: 0.0, y: 0.0, z: HIGH }, x: Unit3::X, y: Unit3::Y };
    let mut faults = Vec::new();
    for case in cases() {
        let mut k = Kernel::new();
        let sections = vec![
            PlacedWire { plane: Frame3::WORLD, wire: wire(&case.low.outer, &case.low.holes) },
            PlacedWire { plane: high, wire: wire(&case.high.outer, &case.high.holes) },
        ];
        let result = LoftResult::Solid { combine: Combine::NewBody };
        let work = Work::Loft(LoftAsk { sections, walls: LoftWalls::Ruled, result, path: None });
        if let Err(refused) = k.apply(Ask::new_body(LOFT, work)) {
            faults.push(format!("{}: refused {refused:?}", case.name));
            continue;
        }
        let volume = k.volume(LOFT);
        if ((volume - case.volume) / case.volume).abs() > WITHIN {
            faults.push(format!("{}: {volume} mm^3, not {}", case.name, case.volume));
        }
        let faces = k.faces(LOFT).len();
        if faces != case.faces {
            faults.push(format!("{}: {faces} faces, not {}", case.name, case.faces));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
