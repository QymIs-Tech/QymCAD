//! A ROUNDING IN AN INNER CORNER FILLS THE CORNER: a plate 40 x 30 x 5 with a wall 40 x 5 x 15 on its back edge, the
//! inner edge where the wall meets the plate rounded R2, adds material in the corner - (1 - pi/4) 2^2 40 mm^3 - and
//! never takes any away.
//!
//! Reported behaviour: on a frame with bosses in its corners, the arcs of the preview lay on the far side of the edge,
//! inside the part, while the fillet itself built outwards.

use std::f64::consts::FRAC_PI_4;

use qymcad_doc::{Combine, FeatureKind, FilletFeature, Target, TopoRef, Value};
use qymcad_math::Vec3;

use crate::bench::{Bench, Block};
use crate::kit::{made_node, part_exact_volume};

#[test]
fn a_rounding_of_an_inner_corner_fills_the_corner() {
    let mut bench = Bench::new("ported-inner-corner");
    let _plate = bench.box_primitive(Block {
        size: Vec3 { x: 40.0, y: 30.0, z: 5.0 },
        at: Vec3::ZERO,
        combine: Combine::NewBody,
    });
    let wall = bench.box_primitive(Block {
        size: Vec3 { x: 40.0, y: 5.0, z: 15.0 },
        // a box stands on its base about `at`: the wall's back face on the back edge of the plate, y 15
        at: Vec3 { x: 0.0, y: 12.5, z: 5.0 },
        combine: Combine::Add(Target::PartBody),
    });
    bench.settle();
    // the exact solids: a concave quarter of R2 laid in chords adds 0.43 mm^3 to the mesh
    let before = part_exact_volume(&mut bench);
    let inner = bench
        .body(wall)
        .lines
        .iter()
        .find(|line| line.points.iter().all(|p| (p.y - 10.0).abs() < 1e-6 && (p.z - 5.0).abs() < 1e-6))
        .map(|line| line.name)
        .expect("the inner edge where the wall meets the plate");
    let spec = FeatureKind::Fillet(FilletFeature {
        legs: qymcad_doc::FilletLegs::Equal,
        counted_from: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        source: Bench::body_ref(wall),
        edges: TopoRef::picks(vec![bench.pick(wall, inner)]),
        radius: Value::literal(2.0),
        at_vertices: Vec::new(),
        edge_radii: Vec::new(),
        along: Vec::new(),
        transition: qymcad_doc::FilletTransition::Smooth,
        reach: qymcad_doc::EdgeReach::TangentChain,
        corner: qymcad_doc::FilletCorner::Ball,
        by: qymcad_doc::FilletBy::Radius,
        section: qymcad_doc::FilletSection::Circular,
        tangency: Value::literal(1.0),
        overflow: qymcad_doc::BlendOverflow::KeepEdge,
    });
    let rounding = made_node(&mut bench, spec);
    bench.settle();
    let added = part_exact_volume(&mut bench) - before;
    let want = (1.0 - FRAC_PI_4) * 4.0 * 40.0;
    assert!(
        (added - want).abs() < 1e-3,
        "the rounding of the inner corner added {added:.4} mm^3, not the {want:.4} that fills the corner ({:?})",
        bench.state(rounding)
    );
}
