//! The reading of the walls and rims of generated tubes placed anywhere and turned any way: the radius of the wall's
//! corners, hole or shaft, the way along the axis from the rim, the span and the side of the body, as the tube was
//! made; and the volume of the placed tube is the ring's area times the height.

use proptest::prelude::{prop_assert, prop_assert_eq, proptest};
use qymcad_math::{Length, Unit3};
use qymcad_mesh::cylinders::{Around, CylinderReading, CylinderSide, analyse};

use crate::strategies::{axis_at, config, placed, placement, tube};

/// A face or rim of the tube and what its reading must say.
struct Row<'a> {
    around: Around<'a>,
    radius: f64,
    side: CylinderSide,
    way: Unit3,
}

/// Whether a direction read runs the way it should.
fn along(got: Unit3, row: &Row<'_>) -> bool {
    got.get().dot(row.way.get()) > 1.0 - 1e-9
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn every_wall_and_rim_of_a_placed_tube_reads_as_its_cylinder(t in tube(), at in placement()) {
        let mesh = placed(&t, at);
        let up = at.rotation.apply_unit(Unit3::Z);
        let down = up.reversed();
        let scale = 1.0_f64.max(at.shift.length()).max(t.outer).max(t.height);
        let near = 1e-9 * scale;
        let outer = t.outer_wall();
        let inner = t.inner_wall();
        let (shaft, hole) = (CylinderSide::Shaft, CylinderSide::Hole);
        let rows = [
            Row {
                around: Around::Face { triangles: &outer, axis: axis_at(at, 0.0) },
                radius: t.outer,
                side: shaft,
                way: up,
            },
            Row {
                around: Around::Face { triangles: &outer, axis: axis_at(at, t.height) },
                radius: t.outer,
                side: shaft,
                way: down,
            },
            Row {
                around: Around::Face { triangles: &inner, axis: axis_at(at, 0.0) },
                radius: t.inner,
                side: hole,
                way: up,
            },
            Row {
                around: Around::Rim { axis: axis_at(at, t.height), radius: Length::mm(t.inner) },
                radius: t.inner,
                side: hole,
                way: down,
            },
            Row {
                around: Around::Rim { axis: axis_at(at, 0.0), radius: Length::mm(t.outer) },
                radius: t.outer,
                side: shaft,
                way: up,
            },
        ];
        for row in rows {
            let got: Result<CylinderReading, _> = analyse(&mesh, row.around);
            prop_assert!(got.is_ok(), "{:?} gave {:?}", row.around, got);
            let Ok(reading) = got else { continue };
            let (got, want) = (reading.radius.mm, row.radius);
            prop_assert!((got - want).abs() <= near, "radius {got} against {want}");
            prop_assert!(reading.spread.share <= 1e-9, "a true cylinder spreads nothing");
            prop_assert_eq!(reading.side, row.side);
            prop_assert!(along(reading.along, &row), "the way along the axis");
            prop_assert!(along(reading.into_material, &row), "the side of the body");
            prop_assert!((reading.span.mm - t.height).abs() <= near, "span {} against {}", reading.span.mm, t.height);
        }
    }

    #[test]
    fn a_placed_tube_holds_the_volume_of_its_ring_times_its_height(t in tube(), at in placement()) {
        let mesh = placed(&t, at);
        let want = t.ring_area() * t.height;
        let scale = 1.0_f64.max(at.shift.length()).max(t.outer);
        // the volume sums tetrahedra from the origin: rounding grows with the distance of the tube from it
        prop_assert!((mesh.volume() - want).abs() <= 1e-9 * want.max(1.0) * scale, "{} against {want}", mesh.volume());
    }
}
