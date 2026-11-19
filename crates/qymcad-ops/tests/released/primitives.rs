//! The primitives hold their analytic volume across sizes; a size of zero or less, a torus whose tube is as thick as
//! its ring, a prism outside its range of sides are refused in words; a primitive added to a part that holds a body
//! leaves the part one body.

use std::f64::consts::PI;

use qymcad_doc::{Combine, FeatureKind, PrimitiveFeature, PrimitiveShape, Target, Value};
use qymcad_math::Placement;

use crate::bench::{Bench, Want};
use crate::kit::{Came, WITHIN, make, part_holds, written};

/// A literal value.
fn v(value: f64) -> Value {
    Value::literal(value)
}

/// A primitive of the table: what it is, its shape, its volume when it builds (none when it is refused), its faces.
struct Row {
    name: &'static str,
    shape: PrimitiveShape,
    volume: Option<f64>,
    faces: Option<usize>,
}

/// The rows: the released volumes, and every refusal the released matrix and probes asked.
fn rows() -> Vec<Row> {
    let cone = |radius, top_radius, height| PrimitiveShape::Cone {
        radius: v(radius),
        top_radius: v(top_radius),
        height: v(height),
    };
    let frustum = |r: f64, top: f64, h: f64| PI * h / 3.0 * (r * r + r * top + top * top);
    let prism = |sides| PrimitiveShape::Prism { radius: v(10.0), sides: v(sides), height: v(15.0) };
    let built = |name, shape, volume| Row { name, shape, volume: Some(volume), faces: None };
    let refused = |name, shape| Row { name, shape, volume: None, faces: None };
    vec![
        Row {
            name: "box 10 x 20 x 30",
            shape: PrimitiveShape::Box { width: v(10.0), depth: v(20.0), height: v(30.0) },
            volume: Some(6000.0),
            faces: Some(6),
        },
        built("cylinder r10 h20", PrimitiveShape::Cylinder { radius: v(10.0), height: v(20.0) }, PI * 100.0 * 20.0),
        built("cylinder r5 h12", PrimitiveShape::Cylinder { radius: v(5.0), height: v(12.0) }, PI * 25.0 * 12.0),
        built("sphere r10", PrimitiveShape::Sphere { radius: v(10.0) }, 4.0 / 3.0 * PI * 1000.0),
        built("sphere r8", PrimitiveShape::Sphere { radius: v(8.0) }, 4.0 / 3.0 * PI * 512.0),
        built("cone 10 -> 5 h12", cone(10.0, 5.0, 12.0), frustum(10.0, 5.0, 12.0)),
        built("cone 10 -> 4 h15", cone(10.0, 4.0, 15.0), frustum(10.0, 4.0, 15.0)),
        built("cone closed to a point", cone(10.0, 0.0, 12.0), frustum(10.0, 0.0, 12.0)),
        built("cone from 4 up to 10", cone(4.0, 10.0, 15.0), frustum(4.0, 10.0, 15.0)),
        built(
            "torus R20 r5",
            PrimitiveShape::Torus { radius: v(20.0), tube_radius: v(5.0) },
            2.0 * PI * PI * 20.0 * 25.0,
        ),
        built("torus R5 r4", PrimitiveShape::Torus { radius: v(5.0), tube_radius: v(4.0) }, 2.0 * PI * PI * 5.0 * 16.0),
        Row {
            name: "box of a tenth of a millimetre",
            shape: PrimitiveShape::Box { width: v(0.1), depth: v(0.1), height: v(0.1) },
            volume: Some(1e-3),
            faces: Some(6),
        },
        Row {
            name: "box of ten metres",
            shape: PrimitiveShape::Box { width: v(10_000.0), depth: v(10_000.0), height: v(10_000.0) },
            volume: Some(1e12),
            faces: Some(6),
        },
        Row { name: "prism of 6 sides", shape: prism(6.0), volume: Some(prism_volume(6)), faces: Some(8) },
        built("prism of 3 sides", prism(3.0), prism_volume(3)),
        built("prism of 64 sides", prism(64.0), prism_volume(64)),
        refused("box of no width", PrimitiveShape::Box { width: v(0.0), depth: v(20.0), height: v(30.0) }),
        refused("box of a negative depth", PrimitiveShape::Box { width: v(10.0), depth: v(-20.0), height: v(30.0) }),
        refused("box of no height", PrimitiveShape::Box { width: v(10.0), depth: v(20.0), height: v(0.0) }),
        refused("cylinder of no radius", PrimitiveShape::Cylinder { radius: v(0.0), height: v(20.0) }),
        refused("cylinder of a negative radius", PrimitiveShape::Cylinder { radius: v(-5.0), height: v(20.0) }),
        refused("sphere of no radius", PrimitiveShape::Sphere { radius: v(0.0) }),
        refused("cone of no height", cone(10.0, 5.0, 0.0)),
        refused("cone of no radius either end", cone(0.0, 0.0, 12.0)),
        refused("torus tube as thick as its ring", PrimitiveShape::Torus { radius: v(5.0), tube_radius: v(5.0) }),
        refused("torus tube thicker than its ring", PrimitiveShape::Torus { radius: v(5.0), tube_radius: v(8.0) }),
        refused("torus of no tube", PrimitiveShape::Torus { radius: v(20.0), tube_radius: v(0.0) }),
        refused("prism of 2 sides", prism(2.0)),
        refused("prism of 65 sides", prism(65.0)),
    ]
}

#[test]
fn every_primitive_holds_its_volume_and_a_size_it_cannot_hold_is_refused() {
    let mut faults = Vec::new();
    for row in rows() {
        let mut bench = Bench::new(&format!("ported-primitive-{}", row.name));
        let spec = FeatureKind::Primitive(PrimitiveFeature {
            shape: row.shape,
            placement: Placement::IDENTITY,
            combine: Combine::NewBody,
        });
        let came = make(&mut bench, spec);
        let Some(volume) = row.volume else {
            if let Came::Built(held) = came {
                faults.push(format!("{}: built {held:?}, not refused", row.name));
            }
            continue;
        };
        let Came::Built(held) = came else {
            faults.push(format!("{}: {came:?}, not {volume}", row.name));
            continue;
        };
        if !(Want { mm3: volume, within: WITHIN }).met_by(held.volume) || held.bodies != 1 {
            faults.push(format!("{}: {} bodies of {}, not one of {volume}", row.name, held.bodies, held.volume));
        }
        if row.faces.is_some_and(|faces| faces != held.faces) {
            faults.push(format!("{}: {} faces, not {:?}", row.name, held.faces, row.faces));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_primitive_added_where_the_part_holds_a_body_leaves_it_one_body() {
    let mut bench = Bench::new("ported-primitive-added");
    let block = |combine| {
        FeatureKind::Primitive(PrimitiveFeature {
            shape: PrimitiveShape::Box { width: v(20.0), depth: v(20.0), height: v(20.0) },
            placement: Placement::IDENTITY,
            combine,
        })
    };
    let Came::Built(first) = make(&mut bench, block(Combine::NewBody)) else { panic!("the first box") };
    let shaft = FeatureKind::Primitive(PrimitiveFeature {
        shape: PrimitiveShape::Cylinder { radius: v(5.0), height: v(40.0) },
        placement: Placement::IDENTITY,
        combine: Combine::Add(Target::PartBody),
    });
    let Came::Built(after) = make(&mut bench, shaft) else { panic!("the cylinder added") };
    assert_eq!(after.bodies, 1, "the part fell into {} bodies", after.bodies);
    assert!(after.volume > first.volume, "the cylinder added nothing: {} -> {}", first.volume, after.volume);
}

/// The volume of a prism of `sides` about a circle of 10, 15 high: `sides / 2 * r^2 * sin(2 pi / sides) * h`.
fn prism_volume(sides: u32) -> f64 {
    let n = f64::from(sides);
    n / 2.0 * 100.0 * (2.0 * PI / n).sin() * 15.0
}

/// A PRISM FOLLOWS ITS PARAMETER OF SIDES: sides given as `k` with k = 6 build a hexagonal prism of 8 faces; k set to
/// 8 rebuilds it octagonal, of 10 faces and the volume of eight sides.
#[test]
fn a_prism_of_sides_given_by_a_parameter_follows_it() {
    let mut bench = Bench::new("ported-primitive-prism-k");
    bench.param("k", 6.0);
    let sides = written("k");
    let spec = FeatureKind::Primitive(PrimitiveFeature {
        shape: PrimitiveShape::Prism { radius: v(10.0), sides, height: v(15.0) },
        placement: Placement::IDENTITY,
        combine: Combine::NewBody,
    });
    let Came::Built(six) = make(&mut bench, spec) else { panic!("the prism of k = 6 sides") };
    let mut faults = Vec::new();
    if six.faces != 8 || !(Want { mm3: prism_volume(6), within: WITHIN }).met_by(six.volume) {
        faults.push(format!("k = 6: {} faces of {}, not 8 of {}", six.faces, six.volume, prism_volume(6)));
    }
    bench.set_param("k", 8.0);
    let eight = part_holds(&bench);
    if eight.faces != 10 || !(Want { mm3: prism_volume(8), within: WITHIN }).met_by(eight.volume) {
        faults.push(format!("k = 8: {} faces of {}, not 10 of {}", eight.faces, eight.volume, prism_volume(8)));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
