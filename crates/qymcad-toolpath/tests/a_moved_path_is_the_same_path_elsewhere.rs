//! A TOOLPATH AND A DRILLING CYCLE MOVED IN THE PLANE OF THE SETUP are the same path elsewhere: over seeded shifts and
//! turns every move of the paths of the reference part keeps its kind, its feed, its Z and its way round, its end and
//! its centre carried by the map; moved by the identity it is itself, moved twice it is moved once by the two maps one
//! after the other; a mirror is refused for both; the paths joined are their moves one after another, and none joined
//! is none.

use proptest::prelude::*;
use qymcad_curve2::{Map2, Segment2};
use qymcad_math::{Angle, Point2, Vec2, tol};
use qymcad_toolpath::{DrillSpec, Motion, MovedRefusal, Toolpath};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the reference part")]
#[path = "common/reference.rs"]
mod reference;
use reference::{hole_path, outline_path, pilot};

/// Two points.
#[derive(Clone, Copy)]
struct Points {
    one: Point2,
    other: Point2,
}

/// Whether `points` stand at one place as the program tells places apart.
fn near(points: Points) -> bool {
    points.one.distance(points.other) <= tol::SAME_POINT.mm
}

/// Whether `moved` is `path` carried by `map`: as many moves and spans, each move of the same kind, feed and shape,
/// its Z kept to the bit, its end and an arc's centre where `map` puts them, an arc turning the same way.
fn is_carried(path: &Toolpath, map: Map2, moved: &Toolpath) -> Result<(), TestCaseError> {
    prop_assert_eq!(moved.moves().len(), path.moves().len());
    prop_assert_eq!(moved.spans().len(), path.spans().len());
    prop_assert_eq!(moved.feeds(), path.feeds());
    for (at, (step, carried)) in path.moves().iter().zip(moved.moves()).enumerate() {
        prop_assert_eq!(carried.kind(), step.kind(), "move {}", at);
        prop_assert_eq!(carried.motion().feed(), step.motion().feed(), "move {}", at);
        prop_assert_eq!(carried.motion().shape(), step.motion().shape(), "move {}", at);
        let z = carried.to().z;
        prop_assert!(z.to_bits() == step.to().z.to_bits(), "move {at}: Z {z} not {}", step.to().z);
        prop_assert!(
            near(Points { one: carried.to().flat(), other: map.point(step.to().flat()) }),
            "move {at}: at {:?}",
            carried.to()
        );
        if let Motion::Arc { arc, .. } = step.motion() {
            let Motion::Arc { arc: turned, .. } = carried.motion() else {
                return Err(TestCaseError::fail(format!("move {at}: an arc carried into another motion")));
            };
            prop_assert_eq!(turned.turn, arc.turn, "move {}: the way round", at);
            prop_assert!(near(Points { one: turned.centre, other: map.point(arc.centre) }), "move {at}: the centre");
        }
    }
    Ok(())
}

/// A rigid map that keeps the way round drawn: a turn about a centre, then a shift.
fn map_draw() -> impl Strategy<Value = Map2> {
    (-500.0..500.0f64, -500.0..500.0f64, 0.0..360.0f64, -100.0..100.0f64, -100.0..100.0f64).prop_map(
        |(dx, dy, degrees, cx, cy)| {
            Map2::turn(Point2 { x: cx, y: cy }, Angle::degrees(degrees)).then(Map2::shift(Vec2 { x: dx, y: dy }))
        },
    )
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn a_path_moved_by_a_turn_and_a_shift_is_every_move_carried_and_moved_twice_is_moved_once_by_both(
        first in map_draw(),
        second in map_draw(),
    ) {
        for path in [hole_path(), outline_path()] {
            let moved = path.moved(first).expect("a turn and a shift move a path");
            is_carried(&path, first, &moved)?;
            let twice = moved.moved(second).expect("moved again");
            let once = path.moved(first.then(second)).expect("moved by both");
            is_carried(&path, first.then(second), &twice)?;
            for (a, b) in twice.moves().iter().zip(once.moves()) {
                prop_assert!(near(Points { one: a.to().flat(), other: b.to().flat() }), "twice at {:?}, once at {:?}", a.to(), b.to());
            }
        }
        let cycle = pilot();
        let moved = cycle.moved(first).expect("a turn and a shift move a cycle");
        let spec = cycle.spec();
        let holes: Vec<Point2> = spec.holes.iter().map(|hole| first.point(*hole)).collect();
        prop_assert_eq!(moved.spec(), &DrillSpec { holes, ..spec.clone() });
    }
}

#[test]
fn a_path_moved_by_the_identity_is_itself_and_by_a_mirror_is_refused() {
    let mirror = Map2::mirror(Segment2 { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 1.0, y: 2.0 } })
        .expect("a mirror about a line");
    let mirrored_after_a_shift = Map2::shift(Vec2 { x: 5.0, y: 0.0 }).then(mirror);
    for path in [hole_path(), outline_path()] {
        assert_eq!(path.moved(Map2::IDENTITY), Ok(path.clone()));
        assert_eq!(path.moved(mirror), Err(MovedRefusal::Mirrored));
        assert_eq!(path.moved(mirrored_after_a_shift), Err(MovedRefusal::Mirrored));
        // a mirror twice keeps the way round: it is moved
        assert!(path.moved(mirror.then(mirror)).is_ok());
    }
    let cycle = pilot();
    assert_eq!(cycle.moved(Map2::IDENTITY), Ok(cycle.clone()));
    assert_eq!(cycle.moved(mirror), Err(MovedRefusal::Mirrored));
}

#[test]
fn paths_joined_are_their_moves_one_after_another_the_feeds_of_the_first_and_none_joined_is_none() {
    assert_eq!(Toolpath::joined(Vec::new()), None);
    let hole = hole_path();
    let outline = outline_path();
    assert_eq!(Toolpath::joined(vec![hole.clone()]), Some(hole.clone()));
    let joined = Toolpath::joined(vec![hole.clone(), outline.clone(), hole.clone()]).expect("three joined");
    let laid: Vec<_> = [&hole, &outline, &hole].into_iter().flat_map(|path| path.moves().iter().copied()).collect();
    assert_eq!(joined.moves(), laid.as_slice());
    assert_eq!(joined.feeds(), hole.feeds());
    assert_eq!(joined.spans().len(), 2 * hole.spans().len() + outline.spans().len());
}
