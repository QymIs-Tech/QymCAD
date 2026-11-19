//! A LINE AND A SECOND THING GIVEN TO THE LINEAR DIMENSION: the length the first line offers turns into the distance to
//! the second thing when that is a point of the sketch, an axis, a curve or a line parallel to the first - wherever
//! along the second line it is clicked, its middle too - and stays the length, its label put there, when the second
//! line crosses the first.

use qymcad_doc::{ConstraintRec, EntityUse, ValueInput};
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_phrase::key;
use qymcad_tool::{Aim, code};

use super::{chain, open_sketch};
use crate::start;

/// A dimension laid: what it holds, by the name of its kind, and its number.
#[derive(Debug, Clone, PartialEq)]
struct Laid {
    kind: String,
    number: f64,
}

/// The name of the kind of a constraint, as its variant is named.
fn kind_name(constraint: &ConstraintRec) -> String {
    let shown = format!("{:?}", constraint.kind);
    shown.split(|c: char| !c.is_alphanumeric()).next().unwrap_or_default().to_owned()
}

/// Every dimension of the open sketch with its kind and number, in the order laid.
fn laid(driver: &mut Driver) -> Vec<Laid> {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch).expect("the sketch held");
            held.constraints
                .iter()
                .filter_map(|constraint| match constraint.dimension()?.value.input() {
                    ValueInput::Literal(number) => Some(Laid { kind: kind_name(constraint), number: *number }),
                    ValueInput::Formula(_) => None,
                })
                .collect()
        })
        .expect("the program runs")
}

/// Nothing drawn beside the fixture.
fn nothing(_driver: &mut Driver) {}

/// A construction line from (-20, 10) to (20, 10), parallel to the fixture's line along y = 0: drawn, selected and
/// turned by the construction tool.
fn construction_parallel(driver: &mut Driver) {
    chain(driver, &[Point2 { x: -20.0, y: 10.0 }, Point2 { x: 20.0, y: 10.0 }]);
    driver.select(&[Aim::Sheet(Point2 { x: 5.0, y: 10.0 })]).expect("the line selected");
    let tool = driver.tool("sketch", code!("construction")).expect("the construction tool");
    // the tool acts on what is selected at its take and is put down at once: the driver says it was not taken
    driver.take(&tool).ok();
    if driver.tool_in_hand().is_some() {
        driver.put_down().expect("put down");
    }
    let sketch = open_sketch(driver);
    let construction = driver
        .harness()
        .read(|read| {
            read.doc()
                .sketch(sketch)
                .map(|held| held.entities.iter().filter(|e| e.usage == EntityUse::Construction).count())
        })
        .expect("the program runs");
    assert_eq!(construction, Some(1), "the construction lines of the sketch");
}

/// An upright line from (10, 10) to (10, 30), across the line of the fixture along y = 0 were it longer.
fn upright(driver: &mut Driver) {
    chain(driver, &[Point2 { x: 10.0, y: 10.0 }, Point2 { x: 10.0, y: 30.0 }]);
}

/// A line from (40, 10) to (10, 10) and on from there at 45 deg to (31.21, 31.21): their middles at (25, 10) and
/// (20.61, 20.61).
fn level_and_sloping(driver: &mut Driver) {
    chain(driver, &[Point2 { x: 40.0, y: 10.0 }, Point2 { x: 10.0, y: 10.0 }]);
    chain(driver, &[Point2 { x: 10.0, y: 10.0 }, Point2 { x: 31.213_203, y: 31.213_203 }]);
}

/// A hexagon about (0, 50), its corner at (20, 50): its level sides at y = 50 -/+ 17.32.
fn hexagon(driver: &mut Driver) {
    let tool = driver.tool("sketch", code!("polygon")).expect("the polygon tool");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 0.0, y: 50.0 })).expect("the centre");
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 50.0 })).expect("the corner");
    driver.put_down().expect("put down");
}

/// A slot from (0, 40) to (30, 40), 5 across: its straight sides along y = 35 and y = 45.
fn slot(driver: &mut Driver) {
    let tool = driver.tool("sketch", code!("slot")).expect("the slot tool");
    driver.take(&tool).expect("taken");
    for at in [Point2 { x: 0.0, y: 40.0 }, Point2 { x: 30.0, y: 40.0 }, Point2 { x: 15.0, y: 45.0 }] {
        driver.click_aim(&Aim::Sheet(at)).expect("a click of the slot");
    }
    driver.put_down().expect("put down");
}

/// One row: the fixture, what is drawn beside it, the clicks of the dimension tool (the last puts the label) and what
/// is laid by them with Enter - the kind of the dimension and its number.
struct Row {
    name: &'static str,
    tool: &'static str,
    fixture: Fixture,
    drawn: fn(&mut Driver),
    clicks: &'static [Point2],
    kind: &'static str,
    number: f64,
}

/// The rectangle of the fixture is (0, 0) - (40, 30).
const PLACE: Point2 = Point2 { x: 55.0, y: 15.0 };

/// Every row as the released window did it (stand `the_words_of_the_released_window`,
/// `a_line_and_a_second_thing_given_to_the_linear_dimension`): the parallel sides of a rectangle, a hexagon and a slot,
/// and a construction line, clicked second gave the distance from the first line (`DistancePL`) off their middles; at
/// their middles a point is made at each middle and the distance stands between them (`Distance`), as a dimension from
/// the middle of a line stands on a point there; a line at its middle then a line across it, the distance of the point
/// made from that line; a corner, the distance of the point; a line alone clicked at its middle and a line across it
/// clicked second, the length, its label put where the second click was; two lines to the angle tool, their angle, at
/// their middles as off them. Reported behaviour: the bottom then the top side of a rectangle clicked at their middles
/// put the length of the bottom on the top - the snap to the middle of the top gave a bare place of the sheet, the
/// dimension tool did not want a middle, and the place took the label. No click of a row is refused: the label put
/// after two points was refused once every slot of the tool was full (the picker asked with the wish of no tool).
#[test]
fn a_line_then_a_parallel_line_or_a_point_measures_the_distance_between_them() {
    let faults: Vec<String> = rows().iter().filter_map(fault_of).collect();
    assert!(faults.is_empty(), "a line and a second thing:\n{}", faults.join("\n"));
}

/// The rows of the check.
fn rows() -> Vec<Row> {
    let mut rows = line_rows();
    rows.extend(point_rows());
    rows
}

/// The rows of a line and a second thing, and of two lines to the angle tool.
fn line_rows() -> Vec<Row> {
    vec![
        Row {
            tool: "dim",
            name: "the bottom then the top of a rectangle, at their middles",
            fixture: Fixture::RectangleInSketch,
            drawn: nothing,
            clicks: &[Point2 { x: 20.0, y: 0.0 }, Point2 { x: 20.0, y: 30.0 }, PLACE],
            kind: "Distance",
            number: 30.0,
        },
        Row {
            tool: "dim",
            name: "the bottom then the top of a rectangle, off their middles",
            fixture: Fixture::RectangleInSketch,
            drawn: nothing,
            clicks: &[Point2 { x: 10.0, y: 0.0 }, Point2 { x: 13.0, y: 30.0 }, PLACE],
            kind: "DistancePL",
            number: 30.0,
        },
        Row {
            tool: "dim",
            name: "the bottom of a rectangle then its top right corner",
            fixture: Fixture::RectangleInSketch,
            drawn: nothing,
            clicks: &[Point2 { x: 20.0, y: 0.0 }, Point2 { x: 40.0, y: 30.0 }, PLACE],
            kind: "Distance",
            number: 30.0,
        },
        Row {
            tool: "dim",
            name: "a line then a parallel construction line",
            fixture: Fixture::LineInSketch,
            drawn: construction_parallel,
            clicks: &[Point2 { x: 8.0, y: 0.0 }, Point2 { x: 8.0, y: 10.0 }, Point2 { x: 30.0, y: 5.0 }],
            kind: "DistancePL",
            number: 10.0,
        },
        Row {
            tool: "dim",
            name: "the level sides of a hexagon",
            fixture: Fixture::LineInSketch,
            drawn: hexagon,
            clicks: &[Point2 { x: 5.0, y: 32.679_492 }, Point2 { x: 5.0, y: 67.320_508 }, Point2 { x: 35.0, y: 50.0 }],
            kind: "DistancePL",
            number: 34.641_016,
        },
        Row {
            tool: "dim",
            name: "the straight sides of a slot, at their middles",
            fixture: Fixture::LineInSketch,
            drawn: slot,
            clicks: &[Point2 { x: 15.0, y: 35.0 }, Point2 { x: 15.0, y: 45.0 }, Point2 { x: 45.0, y: 40.0 }],
            kind: "Distance",
            number: 10.0,
        },
        Row {
            tool: "dim",
            name: "the top of a rectangle alone, at its middle",
            fixture: Fixture::RectangleInSketch,
            drawn: nothing,
            clicks: &[Point2 { x: 20.0, y: 30.0 }, Point2 { x: 20.0, y: 40.0 }],
            kind: "Distance",
            number: 40.0,
        },
        Row {
            tool: "dim-angle",
            name: "a level and a sloping line, at their middles",
            fixture: Fixture::LineInSketch,
            drawn: level_and_sloping,
            clicks: &[
                Point2 { x: 25.0, y: 10.0 },
                Point2 { x: 20.606_602, y: 20.606_602 },
                Point2 { x: 35.0, y: 18.0 },
            ],
            kind: "AngleLines",
            number: 45.0,
        },
        Row {
            tool: "dim-angle",
            name: "a level and a sloping line, off their middles",
            fixture: Fixture::LineInSketch,
            drawn: level_and_sloping,
            clicks: &[Point2 { x: 32.0, y: 10.0 }, Point2 { x: 15.0, y: 15.0 }, Point2 { x: 35.0, y: 18.0 }],
            kind: "AngleLines",
            number: 45.0,
        },
        Row {
            tool: "dim",
            name: "a line then an upright line across it",
            fixture: Fixture::LineInSketch,
            drawn: upright,
            clicks: &[Point2 { x: 5.0, y: 0.0 }, Point2 { x: 10.0, y: 20.0 }],
            kind: "Distance",
            number: 40.0,
        },
    ]
}

/// The rows of a line and a point - a point made at the middle of a line among them - and of two points.
fn point_rows() -> Vec<Row> {
    vec![
        Row {
            tool: "dim",
            name: "an upright line at its middle then the line across it",
            fixture: Fixture::LineInSketch,
            drawn: upright,
            clicks: &[Point2 { x: 10.0, y: 20.0 }, Point2 { x: 5.0, y: 0.0 }, PLACE],
            kind: "DistancePL",
            number: 20.0,
        },
        Row {
            tool: "dim",
            name: "a sloping line at its middle then the free end of a level line",
            fixture: Fixture::LineInSketch,
            drawn: level_and_sloping,
            clicks: &[
                Point2 { x: 20.606_602, y: 20.606_602 },
                Point2 { x: 40.0, y: 10.0 },
                Point2 { x: -15.0, y: 35.0 },
            ],
            kind: "Distance",
            number: 10.606_602,
        },
        Row {
            tool: "dim",
            name: "a sloping line then an end of the fixture's line",
            fixture: Fixture::LineInSketch,
            drawn: level_and_sloping,
            clicks: &[Point2 { x: 15.0, y: 15.0 }, Point2 { x: 20.0, y: 0.0 }, Point2 { x: -15.0, y: 35.0 }],
            kind: "DistancePL",
            number: 14.142_136,
        },
        Row {
            tool: "dim",
            name: "the two ends of a line, then a place",
            fixture: Fixture::LineInSketch,
            drawn: nothing,
            clicks: &[Point2 { x: -20.0, y: 0.0 }, Point2 { x: 20.0, y: 0.0 }, Point2 { x: 30.0, y: 12.0 }],
            kind: "Distance",
            number: 40.0,
        },
    ]
}

/// What went wrong with one row, or `None` when it laid what it should.
fn fault_of(row: &Row) -> Option<String> {
    let mut driver = start("dim-pairs");
    row.fixture.build(&mut driver).expect("the fixture");
    (row.drawn)(&mut driver);
    let before = laid(&mut driver).len();
    let tool = driver.tool("sketch", qymcad_tool::Code::new(row.tool).expect("a code")).expect("the tool");
    driver.take(&tool).expect("taken");
    let said = driver.harness().told_count();
    let mut plates = Vec::new();
    for at in row.clicks {
        driver.click_aim(&Aim::Sheet(*at)).expect("a click");
        let plate: Vec<String> = driver
            .harness()
            .held(|tool| tool.derived.says.iter().map(|said| format!("{:?}", said.phrase.key)).collect())
            .unwrap_or_default();
        plates.push(plate);
    }
    let not_taken = driver.say(key!("tool-pick-not-taken"));
    let refused = driver.harness().told_since(said).iter().filter(|told| told.words == not_taken).count();
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let now: Vec<Laid> = laid(&mut driver).into_iter().skip(before).collect();
    let told: Vec<String> = driver.harness().told().into_iter().rev().take(3).map(|told| told.words).collect();
    driver.quit();
    let fits = matches!(now.as_slice(), [one] if one.kind == row.kind && (one.number - row.number).abs() < 0.2);
    (!fits || refused > 0).then(|| {
        format!(
            "{}: laid {now:?}, wanted {} {}; a click refused {refused} times; told {told:?}; plates {plates:?}",
            row.name, row.kind, row.number
        )
    })
}

/// A point the probe of the side of a distance puts, and where it ends.
struct SideCase {
    /// Where the point is put.
    at: Point2,
    /// The height it is wanted at once the distance is 3: its own side of the line.
    wanted: f64,
}

/// THE DISTANCE OF A POINT FROM A LINE KEEPS THE SIDE THE POINT STANDS ON, the number typed its length, as the released
/// dimension stored its sign and took the length typed: a point put at (5, 7) above the line of the fixture along
/// y = 0 and one put at (5, -7) under it, each measured from the line and given 3 - the first stands at y = 3, the
/// second at y = -3.
#[test]
fn the_distance_of_a_point_from_a_line_keeps_the_side_the_point_stands_on() {
    let cases = [
        SideCase { at: Point2 { x: 5.0, y: 7.0 }, wanted: 3.0 },
        SideCase { at: Point2 { x: 5.0, y: -7.0 }, wanted: -3.0 },
    ];
    let mut faults = Vec::new();
    for case in &cases {
        let mut driver = start("dim-point-side");
        Fixture::LineInSketch.build(&mut driver).expect("a line in a sketch");
        let point = driver.tool("sketch", code!("point")).expect("the point tool");
        driver.take(&point).expect("taken");
        driver.click_aim(&Aim::Sheet(case.at)).expect("the point put");
        driver.put_down().expect("put down");
        let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
        driver.take(&tool).expect("taken");
        let place = Point2 { x: 25.0, y: case.at.y / 2.0 };
        for at in [case.at, Point2 { x: 12.0, y: 0.0 }, place] {
            driver.click_aim(&Aim::Sheet(at)).expect("a click");
        }
        driver.type_field(&qymcad_tool::FieldKey::of(code!("value")), "3").expect("the distance typed");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let sketch = open_sketch(&mut driver);
        let lone = driver
            .harness()
            .read(|read| {
                let held = read.doc().sketch(sketch)?;
                held.lone_points().next().map(|p| p.at)
            })
            .flatten();
        driver.quit();
        if !lone.is_some_and(|at| (at.y - case.wanted).abs() < 1e-6) {
            faults.push(format!("the point put at {:?} stands at {lone:?}, wanted y = {}", case.at, case.wanted));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A LINE MOVED ACROSS THE AXIS IT IS MEASURED FROM IN ONE GO KEEPS ITS SIDE, as the released dimension stored the
/// side in its sign and the solve held the line there: a line drawn from (20, 7) to (30, 7), measured 3 from the X axis
/// of the sketch (which stays where it is), then selected and moved by the Move tool 9 down, the step that carries it
/// across the axis before the solve - its end the dimension holds stands at y = 3, not at y = -3 on the other side.
#[test]
fn a_line_moved_across_its_axis_in_one_go_keeps_its_side() {
    let mut driver = start("dim-line-side-moved");
    Fixture::CircleInSketch.build(&mut driver).expect("a circle in a sketch");
    let line = driver.tool("sketch", code!("line")).expect("the line tool");
    driver.take(&line).expect("taken");
    for at in [Point2 { x: 20.0, y: 7.0 }, Point2 { x: 30.0, y: 7.0 }] {
        driver.click_aim(&Aim::Sheet(at)).expect("an end of the line");
    }
    driver.put_down().expect("put down");
    let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
    driver.take(&tool).expect("taken");
    for at in [Point2 { x: 25.0, y: 7.0 }, Point2 { x: 35.0, y: 0.0 }, Point2 { x: 45.0, y: 3.5 }] {
        driver.click_aim(&Aim::Sheet(at)).expect("a click");
    }
    driver.type_field(&qymcad_tool::FieldKey::of(code!("value")), "3").expect("the distance typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.put_down().expect("put down");
    let sketch = open_sketch(&mut driver);
    let ends = |driver: &Driver| -> Vec<Point2> {
        driver
            .harness()
            .read(|read| {
                let held = read.doc().sketch(sketch)?;
                let lines = held
                    .entities
                    .iter()
                    .filter_map(|e| if let qymcad_doc::EntityKind::Line(line) = &e.kind { Some(*line) } else { None });
                Some(lines.flat_map(|l| [l.start, l.end]).filter_map(|p| held.point_at(p)).collect())
            })
            .flatten()
            .unwrap_or_default()
    };
    let at = |ends: &[Point2], y: f64| ends.iter().any(|end| (end.y - y).abs() < 1e-6);
    let laid = ends(&driver);
    assert!(at(&laid, 3.0), "GUARD: an end of the line measured 3 from the axis: {laid:?}");
    let middle = laid.iter().fold(Point2::ORIGIN, |sum, end| Point2 { x: sum.x + end.x / 2.0, y: sum.y + end.y / 2.0 });
    driver.click_aim(&Aim::Sheet(middle)).expect("the line selected");
    let mover = driver.tool("sketch", code!("move")).expect("the move tool");
    driver.take(&mover).expect("taken with the line");
    for at in [middle, Point2 { x: middle.x, y: middle.y - 9.0 }] {
        driver.click_aim(&Aim::Sheet(at)).expect("a click of the move");
    }
    driver.settle().expect("settled");
    let after = ends(&driver);
    driver.quit();
    assert!(at(&after, 3.0) && !at(&after, -3.0), "the line moved across stands at {after:?}");
}

/// A DIMENSION FROM THE MIDDLE OF A LINE STANDS ON A POINT MADE THERE: the rectangle 40 x 30 from the origin, the
/// dimension tool, a click at the middle of its bottom (20, 0), a click at its corner (40, 30), a click for the label
/// to the right and Enter: a point stands at (20, 0) held at the middle of the bottom, and the dimension is the
/// distance from it to the corner upright, 30, as a label beside two points lays it. Reported behaviour: a dimension
/// from the middle of a line stood with no point at the middle.
#[test]
fn a_dimension_from_the_middle_of_a_line_stands_on_a_point_made_there() {
    let mut driver = start("dim-from-a-middle");
    Fixture::RectangleInSketch.build(&mut driver).expect("the rectangle");
    let before = laid(&mut driver).len();
    let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
    driver.take(&tool).expect("taken");
    for at in [Point2 { x: 20.0, y: 0.0 }, Point2 { x: 40.0, y: 30.0 }, Point2 { x: 60.0, y: 10.0 }] {
        driver.click_aim(&Aim::Sheet(at)).expect("a click");
    }
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let now: Vec<Laid> = laid(&mut driver).into_iter().skip(before).collect();
    let sketch = open_sketch(&mut driver);
    let middle = driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch)?;
            Some(held.constraints.iter().any(|c| {
                let qymcad_doc::ConstraintKind::Midpoint { point, .. } = c.kind else { return false };
                held.point_at(point).is_some_and(|p| p.distance(Point2 { x: 20.0, y: 0.0 }) < 1e-6)
            }))
        })
        .flatten()
        .unwrap_or(false);
    driver.quit();
    let wanted = 30.0;
    let fits = matches!(now.as_slice(), [one] if one.kind == "Distance" && (one.number - wanted).abs() < 0.01);
    assert!(middle && fits, "a point held at the middle {middle}; laid {now:?}, wanted Distance {wanted:.2}");
}
