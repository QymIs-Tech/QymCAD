//! A UNION OF COPIES GLUES ONLY BODIES THAT MERELY TOUCH, and lands the volume of its bodies either way: a pattern of
//! 51 cubes of 5 laid side by side along X, each touching the next - the union glued - is one body of 51 x 125 mm^3;
//! a pattern of 10 cylinders of R5 and 10 high stepped 3 along X, each cutting the next - no glue, the long way - is
//! one body of the volume the cylinders hold together: each after the first adds its disc less the lens it shares with
//! the one before (the lens with the one two back lies inside that one), 10 (pi 25 + 9 (pi 25 - 50 acos 0.3 + 1.5
//! sqrt 91)) = 3444.333028 mm^3 (glued it came to 785, sound and wrong). The volume guard of the glue keeps the second
//! as the first.

use qymcad_kernel_port::{Combine, Intent, PatternAsk, Work};
use qymcad_math::{Placement, Point3, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, Rod, block_work, rod_at};

/// The body copied.
const BODY: u64 = 1;
/// The pattern.
const OUT: u64 = 2;
/// How near a volume stands to the one worked out, as a share of it.
const WITHIN: f64 = 1e-6;

/// A row: the body copied, the step between copies, how many, and the volume of the union.
struct Row {
    what: &'static str,
    body: Work,
    step: f64,
    copies: u32,
    volume: f64,
}

#[test]
fn a_union_of_copies_glues_only_bodies_that_merely_touch_and_lands_the_volume_of_its_bodies() {
    let rows = [
        Row {
            what: "51 cubes of 5 touching",
            body: block_work(5.0, Point3::ORIGIN, Combine::NewBody),
            step: 5.0,
            copies: 51,
            volume: 51.0 * 125.0,
        },
        Row {
            what: "10 cylinders of R5 overlapping",
            body: rod_at(Rod { radius: 5.0, height: 10.0 }, Point3::ORIGIN, Combine::NewBody),
            step: 3.0,
            copies: 10,
            volume: 3_444.333_028,
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut k = Kernel::new();
        k.apply(Ask::new_body(BODY, row.body)).expect("the body");
        let copies =
            (0..row.copies).map(|n| Placement::shift(Vec3 { x: f64::from(n) * row.step, y: 0.0, z: 0.0 })).collect();
        let pattern = Work::Pattern(PatternAsk { joins: qymcad_kernel_port::PatternJoins::United, copies });
        if let Err(refused) = k.apply(Ask::on(Lands { body: OUT, from: BODY }, pattern, Intent::AddsVolume)) {
            faults.push(format!("{}: refused {:?}", row.what, refused.reason));
            continue;
        }
        let volume = k.volume(OUT);
        if (volume - row.volume).abs() > WITHIN.max(1e-4 / row.volume) * row.volume {
            faults.push(format!("{}: {volume} mm^3, not {}", row.what, row.volume));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
