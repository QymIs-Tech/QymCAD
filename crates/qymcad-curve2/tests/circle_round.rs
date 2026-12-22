//! THE LEAST CIRCLE ROUND POINTS: it holds every one of them, and none of the circles two or three of them name holds
//! them all and is smaller - over clouds, points of one line, points repeated and points of a circle.

use proptest::prelude::*;
use qymcad_curve2::{Circle2, ThreePoints, circle_round, circle_through};
use qymcad_math::{Angle, Point2, Vec2, tol};

/// How far a radius may be off by rounding, mm.
const NEAR: f64 = 1e-6;

/// Whether `circle` holds every one of `points`.
fn holds(circle: Circle2, points: &[Point2]) -> bool {
    points.iter().all(|at| at.distance(circle.centre) <= circle.radius + NEAR)
}

/// The least radius of the circles across every two of `points` and through every three that hold them all.
fn least_radius(points: &[Point2]) -> f64 {
    let mut least = f64::INFINITY;
    for a in points {
        for b in points {
            let across = Circle2 { centre: a.lerp(*b, 0.5), radius: a.distance(*b) / 2.0 };
            let through =
                points.iter().filter_map(|c| circle_through(ThreePoints { first: *a, second: *b, third: *c }));
            for circle in through.chain(std::iter::once(across)).filter(|circle| holds(*circle, points)) {
                least = least.min(circle.radius);
            }
        }
    }
    least
}

/// A cloud of points: anywhere, on a grid of whole millimetres (many repeated and on one line), or on a circle.
fn clouds() -> impl Strategy<Value = Vec<Point2>> {
    let free = (-50.0..50.0_f64, -50.0..50.0_f64).prop_map(|(x, y)| Point2 { x, y });
    let grid = (-3..=3_i32, -3..=3_i32).prop_map(|(x, y)| Point2 { x: f64::from(x), y: f64::from(y) });
    let line = (-9..=9_i32).prop_map(|x| Point2 { x: f64::from(x), y: 4.0 });
    let round = (0..360_u32)
        .prop_map(|deg| Point2 { x: 5.0, y: -7.0 } + Vec2::at_heading(Angle::degrees(f64::from(deg))) * 7.0);
    prop_oneof![
        prop::collection::vec(free, 1..9),
        prop::collection::vec(grid, 1..9),
        prop::collection::vec(line, 1..9),
        prop::collection::vec(round, 1..9),
    ]
}

proptest! {
    #[test]
    fn the_circle_round_points_holds_them_and_no_smaller_one_does(points in clouds()) {
        let circle = circle_round(&points).expect("points");
        prop_assert!(holds(circle, &points), "{circle:?} leaves a point of {points:?} outside");
        let least = least_radius(&points);
        prop_assert!((circle.radius - least).abs() <= NEAR, "{} for {least} round {points:?}", circle.radius);
    }
}

/// A circle of 14 mm laid as points is held by a circle of 14 mm, not by the one round its box (19.8 mm); a square by
/// the one round its corners; no point by none.
#[test]
fn a_disc_is_held_by_its_own_circle_and_a_square_by_the_one_round_its_corners() {
    let disc: Vec<Point2> = (0..96_u32)
        .map(|step| Point2::ORIGIN + Vec2::at_heading(Angle::degrees(f64::from(step) * 3.75)) * 7.0)
        .collect();
    let round = circle_round(&disc).expect("a disc");
    assert!((round.radius - 7.0).abs() <= tol::SAME_POINT.mm, "{round:?}");
    let square = [[0.0, 0.0], [14.0, 0.0], [14.0, 14.0], [0.0, 14.0]].map(|[x, y]| Point2 { x, y });
    let round = circle_round(&square).expect("a square");
    assert!((round.radius - 7.0 * core::f64::consts::SQRT_2).abs() <= tol::SAME_POINT.mm, "{round:?}");
    assert_eq!(circle_round(&[]), None);
}
