//! Sections of generated tubes placed anywhere by planes tilted off their axis but crossing only the walls: the cap
//! closes, nothing is refused, it faces along the plane's normal, and its area is the ring's area over the cosine of
//! the tilt, laid out as one outline with one hole.

use proptest::prelude::{prop_assert, prop_assert_eq, proptest};
use qymcad_math::{Plane, Point3, Unit3, Vec3};

use crate::strategies::{config, placed, placement, tube};

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn a_tilted_section_of_a_placed_tube_is_its_ring_stretched_by_the_tilt(
        t in tube(),
        at in placement(),
        share in 0.1..0.9_f64,
        tilt_share in 0.0..0.8_f64,
        turn in 0.0..core::f64::consts::TAU,
    ) {
        // The steepest tilt that keeps the plane off both ends: its rise across the outer radius stays within the
        // part of the height on either side of the point it passes through.
        let room = (share.min(1.0 - share) * t.height) / t.outer;
        let tilt = (tilt_share * room).atan();
        let lean = Vec3 { x: turn.cos(), y: turn.sin(), z: 0.0 };
        let normal_local = Unit3::Z.get() * tilt.cos() + lean * tilt.sin();
        let normal = at.rotation.apply(normal_local).unit().expect("a normal");
        let origin = at.point(Point3 { x: 0.0, y: 0.0, z: share * t.height });
        let cap = placed(&t, at).section(Plane { origin, normal });
        prop_assert_eq!(cap.open_chains, 0, "a closed tube gives closed loops");
        prop_assert!(cap.refused.is_empty(), "{:?}", cap.refused);
        prop_assert_eq!(cap.regions.len(), 1, "one ring");
        prop_assert_eq!(cap.regions.first().map_or(0, |r| r.holes.len()), 1, "with its hole");
        let area: f64 = cap.triangles.iter().map(|tri| tri.area_vector().dot(normal.get()) / 2.0).sum();
        let want = t.ring_area() / tilt.cos();
        let scale = 1.0_f64.max(at.shift.length()).max(t.outer).max(t.height);
        prop_assert!((area - want).abs() <= 1e-8 * want.max(1.0) * scale, "{area} against {want}");
        for tri in &cap.triangles {
            let facing = tri.area_vector().dot(normal.get());
            prop_assert!(facing >= -1e-12 * scale * scale, "every triangle faces along the normal");
        }
    }
}
