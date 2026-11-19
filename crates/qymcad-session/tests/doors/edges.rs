//! What the session says of an edge of a body: where it runs and how long it is.

use qymcad_doc::{BodyRef, Picked, TopoRef};
use qymcad_mesh::EdgeShape;
use qymcad_ops::DerivedFacts;

use qymcad_math::Point2;

use crate::bench::{Bench, Circle};

/// A ROUND EDGE IS AS LONG AS ITS CIRCLE: each rim of a cylinder of radius 16 mm extruded from a circle is 2 pi x 16 =
/// 100.531 mm to the third decimal the properties write, not the 100.244 mm its points laid with a sag of 0.05 mm add
/// up to; a straight edge (none here) keeps the length of its points.
#[test]
fn a_round_edge_is_as_long_as_its_circle() {
    let mut bench = Bench::new("edge-length");
    let sketch = bench.sketch();
    bench.circle(sketch, Circle { centre: Point2::ORIGIN, radius: 16.0 });
    let _node = bench.extrude(sketch, 10.0);
    bench.settle();
    let read = bench.session.read();
    let derived = read.derived();
    let key = derived.part_body(bench.part()).expect("the cylinder");
    let lines = &derived.body(key).expect("its derived body").lines;
    let facts = read.facts();
    let mut rims = Vec::new();
    for line in lines.iter() {
        let reference = TopoRef::one(Picked { name: line.name, seen: None });
        let edge = facts.edge_facts(BodyRef::from(key), &reference).expect("the facts of an edge");
        if let EdgeShape::Circular(_) = edge.edge.shape {
            rims.push(edge.length.mm);
        }
    }
    assert_eq!(rims.len(), 2, "two rims: {rims:?}");
    for rim in rims {
        assert!(
            (rim - std::f64::consts::TAU * 16.0).abs() < 1e-6,
            "a rim is {rim} mm long, its circle {} mm",
            std::f64::consts::TAU * 16.0
        );
    }
}
