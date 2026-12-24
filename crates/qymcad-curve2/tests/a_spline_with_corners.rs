//! A spline whose spans meet at corners, as a file of drawings writes an outline: laid as points and met by other
//! curves wherever it runs, however long and short spans follow each other, and taken apart at its corners.

use proptest::prelude::*;
use qymcad_curve2::{BSpline, Closure, Curve, MeetReach, NodeTangents, Segment2, SplineThrough};
use qymcad_math::{Length, Point2, Vec2, tol};

/// The sag the outlines are laid with.
const SAG: Length = Length::mm(0.01);

/// A side of a drawn outline: the way it goes on from the one before, how long it is, and how its cubic pulls.
#[derive(Clone, Copy, Debug)]
struct Side {
    turn: f64,
    length: f64,
    pull: Pull,
}

/// The pulls of a side: on its ends, as a straight side is written, or off them.
#[derive(Clone, Copy, Debug)]
enum Pull {
    None,
    Off { start: f64, end: f64, lean: f64 },
}

fn side() -> impl Strategy<Value = Side> {
    let pull = prop_oneof![
        Just(Pull::None),
        (0.02..0.5_f64, 0.02..0.5_f64, 0.05..0.6_f64).prop_map(|(start, end, lean)| Pull::Off { start, end, lean }),
    ];
    (0.2..1.4_f64, -1.0..1.5_f64, pull).prop_map(|(turn, scale, pull)| Side {
        turn,
        length: 10.0_f64.powf(scale),
        pull,
    })
}

/// The outline of `sides`, one after another from the origin.
fn outline(sides: &[Side]) -> SplineThrough {
    let mut nodes = vec![Point2::ORIGIN];
    let mut leaves = Vec::new();
    let mut arrives = Vec::new();
    let mut way: f64 = 0.0;
    for side in sides {
        way += side.turn;
        let along = Vec2 { x: way.cos(), y: way.sin() } * side.length;
        let across = Vec2 { x: -along.y, y: along.x };
        let (leave, arrive) = match side.pull {
            Pull::None => (Vec2::ZERO, Vec2::ZERO),
            Pull::Off { start, end, lean } => {
                ((along + across * lean) * (3.0 * start), (along - across * lean) * (3.0 * end))
            }
        };
        leaves.push(leave);
        arrives.push(arrive);
        nodes.push(*nodes.last().expect("a node") + along);
    }
    let handles = (0..nodes.len())
        .map(|k| {
            let arrive = k.checked_sub(1).map_or(Vec2::ZERO, |before| arrives[before]);
            Some(NodeTangents { arrive, leave: leaves.get(k).copied().unwrap_or(arrive) })
        })
        .collect();
    SplineThrough { nodes, handles, closure: Closure::Open }
}

/// How far a curve taken out of an outline may stand from the outline, mm.
const EVENED_WITHIN: f64 = 1e-3;

/// A bend of a chain: how far the way turns along the span to it, and by how much the span after leaves off the way the
/// span before arrives by, as ten to a power: from a rounding of a file to a corner.
#[derive(Clone, Copy, Debug)]
struct Bend {
    along: f64,
    crease: f64,
    length: f64,
}

fn bend() -> impl Strategy<Value = Bend> {
    (-0.8..0.8_f64, -8.0..-0.5_f64, prop::bool::ANY, 0.3..20.0_f64).prop_map(|(along, power, left, length)| Bend {
        along,
        crease: 10.0_f64.powf(power) * if left { 1.0 } else { -1.0 },
        length,
    })
}

/// The chain of `bends`: every span curved, its joints creased as each bend says.
fn chain(bends: &[Bend]) -> SplineThrough {
    let ray = |way: f64, length: f64| Vec2 { x: way.cos(), y: way.sin() } * length;
    let mut nodes = vec![Point2::ORIGIN];
    let mut handles = Vec::new();
    let mut way: f64 = 0.0;
    let mut arrive = ray(way, bends[0].length);
    for bend in bends {
        handles.push(Some(NodeTangents { arrive, leave: ray(way, bend.length) }));
        let ends = way + 0.1 + bend.along.abs();
        nodes.push(*nodes.last().expect("a node") + ray(f64::midpoint(way, ends), bend.length));
        arrive = ray(ends, bend.length);
        way = ends + bend.crease;
    }
    handles.push(Some(NodeTangents { arrive, leave: arrive }));
    SplineThrough { nodes, handles, closure: Closure::Open }
}

/// The largest turn of a joint within `spline`, radians.
fn sharpest(spline: &BSpline) -> f64 {
    let turn = |two: &[qymcad_curve2::CubicBezier]| {
        let (arrive, leave) = (two[0].end - two[0].end_pull, two[1].start_pull - two[1].start);
        arrive.turn_to(leave).to_radians().abs()
    };
    spline.beziers().windows(2).map(turn).fold(0.0, f64::max)
}

/// A CIRCLE WRITTEN AS A THOUSAND SHORT SIDES STAYS A CIRCLE: each side turns 0.0063 rad off the one before, under the
/// turn of a corner, and the lines it comes apart into run round the circle, not across it.
#[test]
fn sides_turning_a_little_each_are_not_one_line() {
    let sides = 1000_u32;
    let at = |k: u32| {
        let way = std::f64::consts::TAU * f64::from(k) / f64::from(sides);
        Point2 { x: 50.0 * way.cos(), y: 50.0 * way.sin() }
    };
    let nodes: Vec<Point2> = (0..=sides).map(at).collect();
    let still = NodeTangents { arrive: Vec2::ZERO, leave: Vec2::ZERO };
    let handles = nodes.iter().map(|_| Some(still)).collect();
    let round = BSpline::through(&SplineThrough { nodes, handles, closure: Closure::Open }).expect("a spline");
    let apart = round.without_corners();
    let laid: Vec<Point2> = apart.iter().filter_map(Curve::ends).flat_map(|ends| [ends.start, ends.end]).collect();
    let far = (0..sides).map(|k| off(&laid, at(k))).fold(0.0, f64::max);
    assert!(far <= 2.0 * EVENED_WITHIN, "{} lines stand {far} mm from the circle", apart.len());
}

/// The distance of `p` from the nearest of the straight pieces between `points`.
fn off(points: &[Point2], p: Point2) -> f64 {
    points
        .windows(2)
        .map(|w| Curve::Line(Segment2 { from: w[0], to: w[1] }).nearest(p).point.distance(p))
        .fold(f64::INFINITY, f64::min)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn an_outline_with_corners_is_laid_along_every_side(sides in prop::collection::vec(side(), 2..160)) {
        let spec = outline(&sides);
        let spline = BSpline::through(&spec).expect("a spline");
        let laid = Curve::Spline(spline.clone()).polyline(SAG);
        for piece in spline.beziers() {
            let piece = BSpline::bezier(piece);
            for k in 0..=8_u32 {
                let p = piece.at(f64::from(k) / 8.0);
                prop_assert!(off(&laid, p) <= 2.0 * SAG.mm, "{p:?} stands {} off the points laid", off(&laid, p));
            }
        }
    }

    #[test]
    fn a_line_across_any_side_of_an_outline_meets_it_there(
        sides in prop::collection::vec(side(), 2..120),
        pick in any::<prop::sample::Index>(),
    ) {
        let spline = BSpline::through(&outline(&sides)).expect("a spline");
        let pieces = spline.beziers();
        let piece = BSpline::bezier(*pick.get(&pieces));
        let middle = piece.at(0.5);
        let way = piece.velocity(0.5).unit().expect("a way").get();
        let across = Vec2 { x: -way.y, y: way.x } * 0.02;
        let line = Curve::Line(Segment2 { from: middle - across, to: middle + across });
        let met = Curve::Spline(spline).meet(&line, MeetReach::Stitch);
        prop_assert!(
            met.iter().any(|m| m.at.distance(middle) <= tol::SAME_POINT.mm),
            "no meeting at {middle:?} among {met:?}"
        );
    }

    #[test]
    fn a_curve_taken_out_of_a_chain_has_no_crease_and_stands_where_the_chain_ran(
        bends in prop::collection::vec(bend(), 2..60),
    ) {
        let spline = BSpline::through(&chain(&bends)).expect("a spline");
        let apart = spline.without_corners();
        let curved: Vec<&BSpline> =
            apart.iter().filter_map(|one| if let Curve::Spline(one) = one { Some(one) } else { None }).collect();
        prop_assert_eq!(curved.len(), apart.len(), "every span is curved");
        for one in curved {
            prop_assert!(sharpest(one) <= 1e-6, "a joint within a curve turns by {} rad", sharpest(one));
        }
        for piece in spline.beziers() {
            let piece = BSpline::bezier(piece);
            for k in 0..=4_u32 {
                let p = piece.at(f64::from(k) / 4.0);
                let far = apart.iter().map(|one| one.nearest(p).point.distance(p)).fold(f64::INFINITY, f64::min);
                prop_assert!(far <= EVENED_WITHIN, "{p:?} stands {far} mm off the curves");
            }
        }
    }

    #[test]
    fn an_outline_taken_apart_runs_where_it_ran_and_has_no_corner_inside(
        sides in prop::collection::vec(side(), 2..80),
    ) {
        let spline = BSpline::through(&outline(&sides)).expect("a spline");
        let apart = spline.without_corners();
        prop_assert_eq!(apart.len(), sides.len(), "every side turns off the one before");
        for (side, curve) in sides.iter().zip(&apart) {
            prop_assert_eq!(matches!(side.pull, Pull::None), matches!(curve, Curve::Line(_)));
        }
        for (piece, curve) in spline.beziers().into_iter().zip(&apart) {
            let ends = curve.ends().expect("ends");
            prop_assert!(ends.start.distance(piece.start) <= tol::SAME_POINT.mm);
            prop_assert!(ends.end.distance(piece.end) <= tol::SAME_POINT.mm);
            let middle = BSpline::bezier(piece).at(0.5);
            prop_assert!(curve.nearest(middle).point.distance(middle) <= tol::SAME_POINT.mm);
        }
    }
}
