//! THE HULL OF POINTS OF A PLANE holds every one of them, turns one way round, stands on points given and is the hull
//! of itself - for any points, those on one line and those given twice among them.

use proptest::prelude::*;
use qymcad_math::{Point2, hull, tol};

/// Twice the area of the triangle `from`, `to`, `at`: above zero for a point to the left of the way from one to other.
fn left(way: [Point2; 2], at: Point2) -> f64 {
    let [from, to] = way;
    (to - from).cross(at - from)
}

/// Points anywhere, on a coarse grid so that many stand on one line or twice.
fn points() -> impl Strategy<Value = Vec<Point2>> {
    let at = prop_oneof![
        (-9_i32..9, -9_i32..9).prop_map(|(x, y)| Point2 { x: f64::from(x), y: f64::from(y) }),
        (-9.0_f64..9.0, -9.0_f64..9.0).prop_map(|(x, y)| Point2 { x, y }),
    ];
    prop::collection::vec(at, 0..40)
}

/// So many points of a whole grid that those inside are left out first; the grid keeps every turn exact.
fn many_points() -> impl Strategy<Value = Vec<Point2>> {
    let at = (-200_i32..200, -200_i32..200).prop_map(|(x, y)| Point2 { x: f64::from(x), y: f64::from(y) });
    prop::collection::vec(at, 1001..3000)
}

proptest! {
    #[test]
    fn the_hull_of_many_points_is_the_hull_of_the_hulls_of_their_parts(given in many_points()) {
        let parts = given.chunks(500).flat_map(|part| hull(part.iter().copied()));
        prop_assert_eq!(hull(given.iter().copied()), hull(parts));
    }

    #[test]
    fn it_holds_every_point_turns_left_at_every_corner_and_is_its_own_hull(given in points()) {
        let round = hull(given.iter().copied());
        prop_assert!(round.iter().all(|corner| given.contains(corner)), "a corner is no point given");
        prop_assert_eq!(hull(round.iter().copied()), round.clone());
        prop_assert_eq!(given.is_empty(), round.is_empty());
        if round.len() >= 3 {
            for (at, from) in round.iter().enumerate() {
                let to = round[(at + 1) % round.len()];
                let next = round[(at + 2) % round.len()];
                prop_assert!(left([*from, to], next) > 0.0, "the corner {to:?} does not turn left");
                for point in &given {
                    prop_assert!(left([*from, to], *point) >= -tol::SAME_POINT.mm, "{point:?} stands outside");
                }
            }
        }
    }
}
