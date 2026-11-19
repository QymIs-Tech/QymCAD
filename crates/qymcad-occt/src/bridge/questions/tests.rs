//! THE VOLUME READ IS EXACT AND THE VOLUME CHECKED IS TO A PERCENT: of a ball of R10 and a torus of 20 by 5 the exact
//! measure is the volume of the solid to a millionth, the rough one within the share `tol::ROUGH_VOLUME` of it, and the
//! rough one of a shape whose exact volume was read first is the number of a fresh shape read rough alone - two bodies
//! compared by a check are read to one precision.

use std::f64::consts::PI;

use qymcad_kernel_port::PrimitiveShape;
use qymcad_math::{Length, Placement, tol};

use super::{Precision, volume};
use crate::bridge::{Context, Lanes, primitive};

/// A solid of the kernel and the volume it holds.
struct Solid {
    name: &'static str,
    shape: PrimitiveShape,
    volume: f64,
}

#[test]
fn the_volume_read_is_exact_and_the_volume_checked_is_to_a_percent() {
    let cx = Context::new(Lanes::OneThread);
    let solids = [
        Solid {
            name: "a ball of R10",
            shape: PrimitiveShape::Sphere { radius: Length::mm(10.0) },
            volume: 4.0 / 3.0 * PI * 1000.0,
        },
        Solid {
            name: "a torus of 20 by 5",
            shape: PrimitiveShape::Torus { ring: Length::mm(20.0), tube: Length::mm(5.0) },
            volume: 2.0 * PI * PI * 20.0 * 25.0,
        },
    ];
    let mut faults = Vec::new();
    for solid in solids {
        let fresh = || primitive(&cx, solid.shape, Placement::IDENTITY).expect("a primitive");
        let read = |shape, precision| volume(&cx, shape, precision).expect("a volume").mm3;
        let known = fresh();
        let exact = read(&known, Precision::Exact);
        let after_exact = read(&known, Precision::Rough);
        let rough = read(&fresh(), Precision::Rough);
        let want = solid.volume;
        if (rough - want).abs() > tol::ROUGH_VOLUME.share * want {
            faults.push(format!("{}: the volume checked is {rough}, further than a percent off {want}", solid.name));
        }
        if (exact - want).abs() > 1e-6 * want {
            faults.push(format!("{}: the volume read is {exact}, not the exact {want}", solid.name));
        }
        if (after_exact - rough).abs() > 1e-12 * want {
            faults.push(format!(
                "{}: the volume checked is {after_exact} once the exact one is known, {rough} on a fresh shape",
                solid.name
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
