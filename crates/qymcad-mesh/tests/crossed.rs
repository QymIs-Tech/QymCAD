//! THE STRETCH OF A LINE INSIDE A MESH ([`Mesh::crossed`]): a line down through a box at any place of its top runs
//! from the top to the bottom whatever side of the box it starts on - above it, inside it or under it - and either way
//! along it; a line beside the box has no stretch.

use proptest::prelude::*;
use qymcad_math::{AxisLine, Point3, Span3, Unit3};
use qymcad_mesh::Mesh;

/// The box the lines go through: 40 x 30 x 10 from the origin.
fn block() -> Mesh {
    let span = Span3 { min: Point3 { x: 0.0, y: 0.0, z: 0.0 }, max: Point3 { x: 40.0, y: 30.0, z: 10.0 } };
    Mesh::cuboid(span).expect("a box")
}

/// How near two lengths are taken as one.
const NEAR: f64 = 1e-9;

proptest! {
    #[test]
    fn a_line_through_a_box_runs_from_its_top_to_its_bottom_from_wherever_it_starts(
        x in 0.5..39.5f64,
        y in 0.5..29.5f64,
        start in -20.0..30.0f64,
        down in any::<bool>(),
    ) {
        let mesh = block();
        let direction = if down { Unit3::Z.reversed() } else { Unit3::Z };
        let span = mesh.crossed(AxisLine { origin: Point3 { x, y, z: start }, direction });
        let span = span.expect("a line through the top of the box has a stretch inside it");
        prop_assert!((span.length().mm - 10.0).abs() < NEAR, "the stretch is {} long", span.length().mm);
        let [first, last] = if down { [10.0, 0.0] } else { [0.0, 10.0] };
        prop_assert!((span.from.z - first).abs() < NEAR && (span.to.z - last).abs() < NEAR, "{span:?}");
        prop_assert!((span.from.x - x).abs() < NEAR && (span.from.y - y).abs() < NEAR, "off the line: {span:?}");
    }

    #[test]
    fn a_line_beside_the_box_has_no_stretch(x in 41.0..100.0f64, y in -50.0..50.0f64) {
        let line = AxisLine { origin: Point3 { x, y, z: 5.0 }, direction: Unit3::Z.reversed() };
        prop_assert_eq!(block().crossed(line), None);
    }
}
