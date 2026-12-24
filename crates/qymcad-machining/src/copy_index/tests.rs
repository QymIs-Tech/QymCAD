//! THE INDEX OF A COPY ANSWERS AS A WALK OVER ALL OF IT DOES, and tries a small share of its triangles: the farthest
//! corner, the outline from a side, the box where the copy is carried and what stands near a place, over seeded ways
//! and turns.

use proptest::prelude::*;
use qymcad_kernel_port::NodeKey;
use qymcad_math::Rotation3;
use qymcad_math::work::counted;

use super::*;

#[path = "../../../qymcad-mesh/tests/common/cube.rs"]
mod cube;

/// The squares along a side of the box: 24 576 triangles, a heavy copy.
const CELLS: u32 = 64;

/// One copy asked by its hierarchy and by a walk.
struct Both {
    walked: CopyIndex,
    grown: CopyIndex,
}

/// What one asking of the hierarchy gave.
struct Asked {
    high: Option<f64>,
    box_in: Option<Span3>,
    ring: Vec<Point2>,
}

/// The box of side 10 asked both ways.
fn both() -> Both {
    let drawn = qymcad_rebuild::drawn_mesh(cube::cube(CELLS), NodeKey::from_bits(7)).expect("a box drawn");
    let walked = CopyIndex::walked(&drawn);
    let tree = Arc::new(qymcad_scene::tree_of(&walked.mesh, None));
    Both { grown: CopyIndex { mesh: walked.mesh.clone(), tree: Some(tree) }, walked }
}

/// Some way of length one.
fn way() -> impl Strategy<Value = Unit3> {
    let part = -1.0_f64..1.0;
    (part.clone(), part.clone(), part).prop_filter_map("no way", |(x, y, z)| Vec3 { x, y, z }.unit())
}

/// Whether a point stands inside the ring `ring` run counter-clockwise, or within a millionth of it.
fn inside(ring: &[Point2]) -> impl Fn(&Point2) -> bool {
    let sides = || ring.iter().zip(ring.iter().cycle().skip(1));
    move |at| sides().all(|(from, to)| (*to - *from).unit().is_none_or(|way| way.get().cross(*at - *from) > -1e-6))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn the_index_answers_as_the_walk_and_tries_a_small_share_of_the_triangles(way in way(), turn in 0.0_f64..360.0) {
        let Both { walked, grown } = both();
        let whole = u64::from(12 * CELLS * CELLS);
        let height = |index: &CopyIndex| index.corner_along(way.get()).map(|corner| corner.to_vec().dot(way.get()));
        let frame = Frame3::from_normal(
            qymcad_math::Plane { origin: Point3::ORIGIN, normal: way },
            qymcad_math::Angle::degrees(turn),
        );
        let into = Placement {
            rotation: Rotation3::about(way, qymcad_math::Angle::degrees(turn)),
            shift: Vec3 { x: 3.0, y: -2.0, z: 1.0 },
        };
        let asked = counted(|| {
            let (high, box_in) = (height(&grown), grown.box_in(into));
            let ring = grown.outline_in(frame);
            Asked { high, box_in, ring }
        });
        prop_assert!(asked.work.of(WorkKind::TriangleSought) < whole / 4, "{:?}", asked.work);
        let Asked { high, box_in, ring } = asked.answer;
        let (high, wanted) = (high.expect("a corner"), height(&walked).expect("a corner"));
        prop_assert!((high - wanted).abs() < 1e-9, "{high} against {wanted}");
        let (box_in, wanted) = (box_in.expect("a box"), walked.box_in(into).expect("a box"));
        prop_assert!((box_in.min - wanted.min).length() + (box_in.max - wanted.max).length() < 1e-6);
        let wanted = walked.outline_in(frame);
        prop_assert!(ring.len() >= 3, "no outline: {ring:?}");
        let alike = wanted.iter().all(inside(&ring)) && ring.iter().all(inside(&wanted));
        prop_assert!(alike, "{ring:?} against {wanted:?}");
    }

    #[test]
    fn what_stands_near_a_place_is_found_as_the_walk_finds_it(x in -2.0_f64..12.0, y in -2.0_f64..12.0) {
        let Both { walked, grown } = both();
        // a corner of the top within a millimetre of the place
        let stands = |at: Point3| at.z > 9.9 && (at.x - x).abs() < 1.0 && (at.y - y).abs() < 1.0;
        let near = |span: &Span3| {
            span.max.z > 9.9
                && span.min.x < x + 1.0
                && span.max.x > x - 1.0
                && span.min.y < y + 1.0
                && span.max.y > y - 1.0
        };
        let meets = |triangle: Triangle3| triangle.corners.into_iter().any(stands);
        prop_assert_eq!(grown.any_near(&near, &meets), walked.any_near(&near, &meets));
        let found = |index: &CopyIndex| {
            let mut count = 0;
            index.near(&near, &mut |triangle| count += u32::from(meets(triangle)));
            count
        };
        prop_assert_eq!(found(&grown), found(&walked));
    }
}
