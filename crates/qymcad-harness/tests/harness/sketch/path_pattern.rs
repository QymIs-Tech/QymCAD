//! THE PATTERN ALONG A PATH IN THE WINDOW: the circle about (30, 0) of the fixture picked, the circle about the origin
//! clicked as the path, the count typed and Enter - the copies stand round the path, turned with it or carried as the
//! tick says; a copy double-clicked reopens the pattern on its count.

use qymcad_doc::{EntityKind, SketchRec};
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_tool::{Aim, FieldKey, Lit, SwitchIs, SwitchKey, code};

use super::open_sketch;
use crate::start;

/// How near a centre stands to where it is due.
const NEAR: f64 = 1e-6;

/// Where a circle of the fixture is clicked, from its centre: its rim at 200 deg, clear of the badges of its ties
/// (they stand from 0 to 90 deg) and of the points of its quarters.
const RIM: Point2 = Point2 { x: -4.698_463_103_929_542, y: -1.710_100_716_628_343_5 };

/// Whether the copies turn with the path.
#[derive(Clone, Copy, Debug)]
enum Turned {
    WithThePath,
    Carried,
}

/// The centres of the circles of the open sketch.
fn centres(driver: &mut Driver) -> Vec<Point2> {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            let held: &SketchRec = read.doc().sketch(sketch)?;
            Some(
                held.entities
                    .iter()
                    .filter_map(|e| match &e.kind {
                        EntityKind::Circle { centre, .. } => held.point_at(*centre),
                        EntityKind::Line(_)
                        | EntityKind::Arc(_)
                        | EntityKind::Ellipse { .. }
                        | EntityKind::Spline { .. } => None,
                    })
                    .collect(),
            )
        })
        .flatten()
        .unwrap_or_default()
}

/// The pattern along the circle about the origin laid, `count` copies over the whole circle, turned as `turned`
/// says.
fn laid(driver: &mut Driver, count: &str, turned: Turned) {
    let tool = driver.tool("sketch", code!("pattern-path")).expect("the pattern along a path");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 30.0 + RIM.x, y: RIM.y })).expect("what is copied");
    driver.click_aim(&Aim::Sheet(RIM)).expect("the path");
    let turn = match turned {
        Turned::WithThePath => Lit::On,
        Turned::Carried => Lit::Off,
    };
    let key = SwitchKey::new("turn-along-path").expect("a switch code");
    driver.set_switch(&SwitchIs { key, is: turn }).expect("the turn");
    driver.type_field(&FieldKey::new("count").expect("a field code"), count).expect("the count");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
}

/// Whether `found` holds every centre `due` and no other.
fn as_due(found: &[Point2], turned: Turned) -> bool {
    let due = match turned {
        // turned with the circle: the copies stand round the origin at the distance of the source
        Turned::WithThePath => {
            vec![
                Point2 { x: 30.0, y: 0.0 },
                Point2 { x: 0.0, y: 30.0 },
                Point2 { x: -30.0, y: 0.0 },
                Point2 { x: 0.0, y: -30.0 },
            ]
        }
        // carried: each copy moved as far as the path moved from (5, 0)
        Turned::Carried => {
            vec![
                Point2 { x: 30.0, y: 0.0 },
                Point2 { x: 25.0, y: 5.0 },
                Point2 { x: 20.0, y: 0.0 },
                Point2 { x: 25.0, y: -5.0 },
            ]
        }
    };
    let copies: Vec<Point2> = found.iter().copied().filter(|c| c.distance(Point2::ORIGIN) > NEAR).collect();
    copies.len() == due.len() && due.iter().all(|d| copies.iter().any(|c| c.distance(*d) < NEAR))
}

/// A PATTERN ALONG A CIRCLE LAYS ITS COPIES ROUND IT, TURNED OR CARRIED: the circle about (30, 0) copied 4 times over
/// the whole circle about the origin - with "Turn along the path" the copies stand round the origin, without it each
/// is carried as far as the path moved.
#[test]
fn a_pattern_along_a_circle_lays_its_copies_round_it_turned_or_carried() {
    let mut faults = Vec::new();
    for turned in [Turned::WithThePath, Turned::Carried] {
        let mut driver = start("pattern-along-a-circle");
        Fixture::TwoCirclesInSketch.build(&mut driver).expect("two circles");
        laid(&mut driver, "4", turned);
        let found = centres(&mut driver);
        driver.quit();
        if !as_due(&found, turned) {
            faults.push(format!("{turned:?}: circles about {found:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A COPY OF A PATTERN ALONG A PATH REOPENS IT: the pattern of 4 laid turned with the circle, the copy above the origin
/// double-clicked with nothing in hand - the pattern along a path is in hand, its count 4; 3 typed and Enter - two
/// copies stand, a third of a turn apart.
#[test]
fn a_copy_of_a_pattern_along_a_path_reopens_it_on_its_count() {
    let mut driver = start("pattern-along-a-path-reopens");
    Fixture::TwoCirclesInSketch.build(&mut driver).expect("two circles");
    laid(&mut driver, "4", Turned::WithThePath);
    driver.put_down().expect("put down");
    driver.escape().expect("the selection let go");
    // the copy above the origin clicked on its rim at 210 deg, clear of the badges of its ties
    let rim = Point2 { x: -5.0 * 0.866_025_403_784_438_6, y: 30.0 - 2.5 };
    let copy = driver.aim(&Aim::Sheet(rim)).expect("the copy on screen");
    driver.double_click(copy).expect("the copy double-clicked");
    driver.settle().expect("settled");
    let in_hand = driver.tool_in_hand().map(|id| id.tool.as_str().to_owned());
    let count = crate::shown_number(&mut driver, &FieldKey::new("count").expect("a field code"));
    driver.type_field(&FieldKey::new("count").expect("a field code"), "3").expect("the count");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let found = centres(&mut driver);
    driver.quit();
    let third = std::f64::consts::TAU / 3.0;
    let due = [
        Point2 { x: 30.0 * third.cos(), y: 30.0 * third.sin() },
        Point2 { x: 30.0 * third.cos(), y: -30.0 * third.sin() },
    ];
    let copies =
        found.iter().filter(|c| c.distance(Point2 { x: 30.0, y: 0.0 }) > NEAR && c.distance(Point2::ORIGIN) > NEAR);
    let copies: Vec<&Point2> = copies.collect();
    assert_eq!(in_hand.as_deref(), Some("pattern-path"), "the tool the copy reopens");
    assert_eq!(count, Some(4.0), "the count the reopened pattern shows");
    assert!(
        copies.len() == 2 && due.iter().all(|d| copies.iter().any(|c| c.distance(*d) < 1e-6)),
        "copies about {found:?}, due about {due:?}"
    );
}
