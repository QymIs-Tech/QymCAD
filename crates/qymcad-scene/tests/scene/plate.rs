//! THE PLATE UNDER THE BODIES LAID: its top at their bottom, or its bottom at their top on the other side of them, its
//! depth its own; around the bodies it reaches a share of
//! their size past them on every side, of a size of its own it stands with its middle under theirs - for boxes of any
//! place and size.

use proptest::prelude::*;
use qymcad_doc::LaidRef;
use qymcad_math::{Length, Point3, Relative, Span3, tol};
use qymcad_scene::{LaidPlate, PlateReach, PlateSide, PlateUnder};

/// A box of bodies anywhere within a metre, of any size up to half of one.
fn bodies() -> impl Strategy<Value = Span3> {
    let corner = (-1000.0_f64..1000.0, -1000.0_f64..1000.0, -1000.0_f64..1000.0);
    let size = (0.1_f64..500.0, 0.1_f64..500.0, 0.1_f64..500.0);
    (corner, size).prop_map(|((x, y, z), (dx, dy, dz))| Span3 {
        min: Point3 { x, y, z },
        max: Point3 { x: x + dx, y: y + dy, z: z + dz },
    })
}

proptest! {
    #[test]
    fn a_plate_stands_against_the_bodies_on_its_side_of_them_reaching_as_it_is_asked(
        over in bodies(),
        share in 0.0_f64..1.0,
        width in 1.0_f64..3000.0,
        depth in 1.0_f64..3000.0,
        thickness in 1.0_f64..100.0,
        side in prop_oneof![Just(PlateSide::Below), Just(PlateSide::Above)],
    ) {
        // whether two numbers are one, to the precision of the box
        let near = |a: f64, b: f64| (a - b).abs() <= tol::WELD.mm;
        let thick = Length::mm(thickness);
        let item = LaidRef::new("table", 0);
        let plate = |reach| LaidPlate { item, reach, thickness: thick, under: PlateUnder::Bodies, side };
        let around = plate(PlateReach::AroundBodies { margin: Relative::of(share) }).span_under(over);
        let x = share * (over.max.x - over.min.x);
        let y = share * (over.max.y - over.min.y);
        prop_assert!(near(around.min.x, over.min.x - x) && near(around.max.x, over.max.x + x), "{:?}", around);
        prop_assert!(near(around.min.y, over.min.y - y) && near(around.max.y, over.max.y + y), "{:?}", around);
        let fixed = plate(PlateReach::Fixed { width: Length::mm(width), depth: Length::mm(depth) }).span_under(over);
        prop_assert!(near(fixed.max.x - fixed.min.x, width) && near(fixed.max.y - fixed.min.y, depth), "{:?}", fixed);
        prop_assert!(near(fixed.min.x + fixed.max.x, over.min.x + over.max.x), "{:?} off the middle", fixed);
        prop_assert!(near(fixed.min.y + fixed.max.y, over.min.y + over.max.y), "{:?} off the middle", fixed);
        for span in [around, fixed] {
            let against = match side {
                PlateSide::Below => near(span.max.z, over.min.z),
                PlateSide::Above => near(span.min.z, over.max.z),
            };
            prop_assert!(against && near(span.max.z - span.min.z, thickness), "{:?}", span);
        }
    }
}
