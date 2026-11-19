//! The rigid map of the plane: every map keeps distances, a chain applies in order, a map and its inverse undo each
//! other, a mirror turns the plane over, and a curve through a mirror runs the other way round.

use qymcad_curve2::{Arc2, Curve, Map2, Segment2, Sweep};
use qymcad_math::{Angle, Handedness, Point2, Vec2, tol};

/// A row of the table: a map and what it is called in a failure.
struct Row {
    name: &'static str,
    map: Map2,
    handedness: Handedness,
}

fn rows() -> Vec<Row> {
    let turn = Map2::turn(Point2 { x: 3.0, y: -2.0 }, Angle::degrees(72.0));
    let mirror =
        Map2::mirror(Segment2 { from: Point2 { x: 1.0, y: 1.0 }, to: Point2 { x: -2.0, y: 5.0 } }).expect("a line");
    let shift = Map2::shift(Vec2 { x: -4.0, y: 9.5 });
    vec![
        Row { name: "identity", map: Map2::IDENTITY, handedness: Handedness::Kept },
        Row { name: "shift", map: shift, handedness: Handedness::Kept },
        Row { name: "turn", map: turn, handedness: Handedness::Kept },
        Row { name: "mirror", map: mirror, handedness: Handedness::Mirrored },
        Row { name: "turn then mirror", map: turn.then(mirror), handedness: Handedness::Mirrored },
        Row { name: "mirror then mirror", map: mirror.then(mirror), handedness: Handedness::Kept },
        Row {
            name: "shift then turn then mirror",
            map: shift.then(turn).then(mirror),
            handedness: Handedness::Mirrored,
        },
    ]
}

fn points() -> Vec<Point2> {
    vec![Point2 { x: 0.0, y: 0.0 }, Point2 { x: 10.0, y: -3.0 }, Point2 { x: -7.5, y: 4.25 }, Point2 { x: 2.0, y: 2.0 }]
}

/// Two values compared: the one a check read and the one it should be.
#[derive(Clone, Copy, Debug)]
struct Pair<T> {
    got: T,
    want: T,
}

fn same(pair: Pair<Point2>) -> bool {
    pair.got.distance(pair.want) <= tol::SAME_POINT.mm
}

#[test]
fn every_map_keeps_distances_and_its_handedness() {
    let mut failures = Vec::new();
    for row in rows() {
        if row.map.handedness() != row.handedness {
            failures.push(format!("{}: handedness {:?}", row.name, row.map.handedness()));
        }
        for a in points() {
            for b in points() {
                let before = a.distance(b);
                let after = row.map.point(a).distance(row.map.point(b));
                if (before - after).abs() > tol::SAME_POINT.mm {
                    failures.push(format!("{}: {before} became {after}", row.name));
                }
            }
        }
        let v = Vec2 { x: 3.0, y: 4.0 };
        if (row.map.vector(v).length() - v.length()).abs() > tol::SAME_POINT.mm {
            failures.push(format!("{}: a displacement changed its length", row.name));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_map_and_its_inverse_undo_each_other() {
    let mut failures = Vec::new();
    for row in rows() {
        let back = row.map.inverse();
        for p in points() {
            if !same(Pair { got: back.point(row.map.point(p)), want: p })
                || !same(Pair { got: row.map.then(back).point(p), want: p })
            {
                failures.push(format!("{}: the inverse after the map moved {p:?}", row.name));
            }
            if !same(Pair { got: back.then(row.map).point(p), want: p }) {
                failures.push(format!("{}: the map after its inverse moved {p:?}", row.name));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_chain_of_maps_applies_in_order() {
    let mut failures = Vec::new();
    for first in rows() {
        for second in rows() {
            let chain = first.map.then(second.map);
            for p in points() {
                if !same(Pair { got: chain.point(p), want: second.map.point(first.map.point(p)) }) {
                    failures.push(format!("{} then {}: out of order at {p:?}", first.name, second.name));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_turn_keeps_its_centre_and_a_mirror_keeps_its_line() {
    let centre = Point2 { x: 3.0, y: -2.0 };
    let turn = Map2::turn(centre, Angle::degrees(72.0));
    assert!(same(Pair { got: turn.point(centre), want: centre }));
    let quarter = Map2::turn(Point2::ORIGIN, Angle::degrees(90.0));
    assert!(
        same(Pair { got: quarter.point(Point2 { x: 1.0, y: 0.0 }), want: Point2 { x: 0.0, y: 1.0 } }),
        "a positive quarter turn does not run counter-clockwise"
    );
    let line = Segment2 { from: Point2 { x: 1.0, y: 1.0 }, to: Point2 { x: -2.0, y: 5.0 } };
    let mirror = Map2::mirror(line).expect("a line");
    for share in [0.0, 0.5, 1.0, 2.0] {
        let on = line.from.lerp(line.to, share);
        assert!(same(Pair { got: mirror.point(on), want: on }), "a mirror moved a point of its own line");
    }
    let off = Point2 { x: 4.0, y: 4.0 };
    assert!(!same(Pair { got: mirror.point(off), want: off }), "a mirror kept a point off its line");
}

#[test]
fn a_mirror_about_no_line_is_refused() {
    let p = Point2 { x: 1.0, y: 1.0 };
    assert_eq!(Map2::mirror(Segment2 { from: p, to: p }), None);
}

#[test]
fn an_arc_through_a_mirror_runs_the_other_way_round() {
    let arc = Curve::Round(Arc2 {
        centre: Point2 { x: 2.0, y: 0.0 },
        radius: 3.0,
        start: Angle::degrees(10.0),
        sweep: Sweep::Part(Angle::degrees(80.0)),
    });
    let mirror = Map2::mirror(Segment2 { from: Point2::ORIGIN, to: Point2 { x: 0.0, y: 1.0 } }).expect("a line");
    let Curve::Round(moved) = arc.mapped(mirror) else { panic!("an arc through a map is an arc") };
    let Sweep::Part(sweep) = moved.sweep else { panic!("a part stays a part") };
    assert!(sweep.to_radians() < 0.0, "a mirrored counter-clockwise arc still runs counter-clockwise");
    assert!(same(Pair { got: moved.centre, want: Point2 { x: -2.0, y: 0.0 } }));
    let turned = arc.mapped(Map2::turn(Point2::ORIGIN, Angle::degrees(30.0)));
    let Curve::Round(turned) = turned else { panic!("an arc through a map is an arc") };
    assert_eq!(turned.sweep, Sweep::Part(Angle::degrees(80.0)));
}
