//! THE PRISM BY ITS WAY OF MEETING THE BODY AND ITS REACH: a square of 10 about the origin of XY, on the block of
//! 40 x 30 x 10 standing on XY about the origin, cut through everything up takes its 1000 mm^3 out, and from a plane
//! 5 up the half above one way and the whole both ways;
//! added 20 up, two-sided 15 up and 5 down, and symmetric 20 (10 of it under the block), the body grows by what stands
//! outside it, 1000 mm^3 each; intersected 10 up, only the column of the square inside the block is left.

use qymcad_doc::{BasePlane, Combine, Extent, OffsetBase, Sides, Target, Value};
use qymcad_math::{Vec2, Vec3};

use crate::bench::{Bench, Rect, datum, plane_from, plane_made};

/// How near a volume must stand to the one meant, mm^3: a prism of planes holds its volume exactly.
const NEAR: f64 = 1e-6;

/// Where the square is sketched: on XY, the floor of the block, or on a plane 5 up, its middle.
#[derive(Clone, Copy)]
enum Seat {
    Floor,
    Middle,
}

/// A row of the matrix: what the prism is, from where, and the volume of the part after it.
struct Row {
    name: &'static str,
    seat: Seat,
    extent: Extent,
    combine: Combine,
    volume: f64,
}

/// A length of `value` mm as a value.
fn mm(value: f64) -> Value {
    Value::literal(value)
}

#[test]
fn every_way_of_meeting_the_body_by_every_reach_lands_the_volume_it_should() {
    let body = Target::PartBody;
    let rows = [
        Row {
            name: "cut through all up",
            seat: Seat::Floor,
            extent: Extent::ThroughAll { side: Sides::AlongNormal },
            combine: Combine::Cut(body),
            volume: 11_000.0,
        },
        // from the middle, one side cuts the half above and both ways the whole column: a cut both ways from the floor
        // would cut what one side cuts, nothing of the block standing under it
        Row {
            name: "cut through all up from the middle",
            seat: Seat::Middle,
            extent: Extent::ThroughAll { side: Sides::AlongNormal },
            combine: Combine::Cut(body),
            volume: 11_500.0,
        },
        Row {
            name: "cut through all both ways from the middle",
            seat: Seat::Middle,
            extent: Extent::ThroughAllBothSides,
            combine: Combine::Cut(body),
            volume: 11_000.0,
        },
        Row {
            name: "added 20 up",
            seat: Seat::Floor,
            extent: Extent::Length { value: mm(20.0) },
            combine: Combine::Add(body),
            volume: 13_000.0,
        },
        Row {
            name: "added 15 up and 5 down",
            seat: Seat::Floor,
            extent: Extent::TwoSides { first: mm(15.0), second: mm(5.0) },
            combine: Combine::Add(body),
            volume: 13_000.0,
        },
        Row {
            name: "added symmetric 20",
            seat: Seat::Floor,
            extent: Extent::Symmetric { value: mm(20.0) },
            combine: Combine::Add(body),
            volume: 13_000.0,
        },
        Row {
            name: "intersected 10 up",
            seat: Seat::Floor,
            extent: Extent::Length { value: mm(10.0) },
            combine: Combine::Intersect(body),
            volume: 1_000.0,
        },
    ];
    let mut faults = Vec::new();
    for Row { name, seat, extent, combine, volume } in rows {
        let mut bench = Bench::new("prism-matrix");
        let _block = bench.block(Vec3 { x: 40.0, y: 30.0, z: 10.0 });
        let sketch = match seat {
            Seat::Floor => bench.sketch(),
            Seat::Middle => {
                let middle = plane_from(OffsetBase::World(BasePlane::Xy), 5.0);
                let made = bench.run(&datum(&bench, middle));
                let plane = plane_made(&made).expect("the plane 5 up");
                bench.sketch_on(qymcad_ops::SketchSeat::Datum(plane))
            }
        };
        bench.rect(sketch, Rect { centre: qymcad_math::Point2::ORIGIN, half: Vec2 { x: 5.0, y: 5.0 } });
        let _prism = bench.prism(sketch, extent, combine);
        bench.settle();
        let part = bench.part();
        let got = bench.part_volume(part);
        if (got - volume).abs() > NEAR {
            faults.push(format!("{name}: the part holds {got} mm^3, not {volume}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
