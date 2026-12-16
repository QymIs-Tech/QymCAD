//! A body turned about Z from its outline: closed, facing out, and of the volume of its flats.

use proptest::prelude::{Strategy, prop, prop_assert, proptest};
use qymcad_math::{Box3, Point2};
use qymcad_mesh::Mesh;

#[path = "common/leaning.rs"]
mod leaning;
use leaning::leaning;

/// An outline from the axis to the axis, its heights going up, some of its points on the axis.
fn outline() -> impl Strategy<Value = Vec<Point2>> {
    let step = (prop::sample::select(vec![0.0, 1.0, 2.5, 4.0]), 0.0..3.0_f64);
    prop::collection::vec(step, 1..6).prop_map(|steps| {
        let mut height = -2.0;
        let mut outline = vec![Point2 { x: 0.0, y: height }];
        for (off, rise) in steps {
            height += rise;
            outline.push(Point2 { x: off, y: height });
        }
        outline.push(Point2 { x: 0.0, y: height });
        outline
    })
}

/// The volume under the flats: a band is a frustum over a regular polygon.
fn volume(outline: &[Point2], sides: u32) -> f64 {
    let sides = f64::from(sides);
    let share = sides / 2.0 * (std::f64::consts::TAU / sides).sin();
    let band = |low: Point2, high: Point2| (low.x * low.x + low.x * high.x + high.x * high.x) / 3.0 * (high.y - low.y);
    share * outline.windows(2).map(|ends| band(ends[0], ends[1])).sum::<f64>()
}

proptest! {
    #[test]
    fn a_turned_body_is_closed_and_holds_the_volume_of_its_flats(outline in outline(), sides in 3..64_u32) {
        let mesh = Mesh::turned(&outline, sides).unwrap();
        prop_assert!(leaning(&mesh).length() < 1e-9, "the surface is open by {:?}", leaning(&mesh));
        let wanted = volume(&outline, sides);
        prop_assert!((mesh.volume() - wanted).abs() < 1e-9 * (1.0 + wanted), "{} of {wanted}", mesh.volume());
        prop_assert!(mesh.placed_triangles().all(|triangle| triangle.area() > 0.0 || outline.windows(2).any(|ends| ends[0] == ends[1])));
    }
}

#[test]
fn a_cylinder_of_forty_eight_sides_takes_its_height_and_no_triangle_on_the_axis() {
    let at = |x: f64, y: f64| Point2 { x, y };
    let mesh = Mesh::turned(&[at(0.0, 1.0), at(3.0, 1.0), at(3.0, 6.0), at(0.0, 6.0)], 48).unwrap();
    assert_eq!(mesh.triangles().len(), 48 * 4);
    let Box3::Spanned(span) = mesh.bounds() else { panic!("the mesh is empty") };
    assert!((span.min.z - 1.0).abs() < 1e-12 && (span.max.z - 6.0).abs() < 1e-12, "{span:?}");
    assert!((span.max.x - 3.0).abs() < 1e-12, "{span:?}");
}
