//! ONE THING CLICKED TWICE BY A DIMENSION TOOL makes no pair: a point clicked again (or a point standing where it
//! stands) is no second thing to measure from, so no dimension of nought is laid; the angle tool given one line twice
//! lays no angle of a line with itself; the radius tool given one circle twice lays its one size.

use qymcad_doc::ValueInput;
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_phrase::key;
use qymcad_tool::{Aim, code};

use super::open_sketch;
use crate::start;

/// How the second click comes.
#[derive(Clone, Copy, Debug)]
enum Pace {
    /// A second after the first: two clicks.
    Rested,
    /// Inside the time of a double click.
    Double,
}

/// One row: the fixture, what is drawn beside it, the tool, the place clicked twice and the place of the label.
struct Row {
    name: &'static str,
    fixture: Fixture,
    drawn: fn(&mut Driver),
    tool: &'static str,
    twice: Point2,
    label: Point2,
    /// Whether the click after is a place the tool puts a label at: the linear tool with one point picked takes it;
    /// the angle tool with one line picked waits for a second line, and the radius tool refuses a click off its
    /// circle with its box open, as the released ones did.
    label_taken: bool,
}

/// Nothing drawn beside the fixture.
fn nothing(_driver: &mut Driver) {}

/// A free point at (0, 20), laid by the point tool.
fn free_point(driver: &mut Driver) {
    let tool = driver.tool("sketch", code!("point")).expect("the point tool");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 0.0, y: 20.0 })).expect("the point");
    driver.put_down().expect("put down");
}

/// The dimensions of the open sketch: their numbers, and every point where it stands.
#[derive(Debug, PartialEq)]
struct Held {
    numbers: Vec<f64>,
    points: Vec<Point2>,
}

/// What the open sketch holds.
fn held(driver: &mut Driver) -> Held {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch).expect("the sketch held");
            let numbers = held
                .constraints
                .iter()
                .filter_map(|c| match c.dimension()?.value.input() {
                    ValueInput::Literal(number) => Some(*number),
                    ValueInput::Formula(_) => None,
                })
                .collect();
            Held { numbers, points: held.points.iter().map(|point| point.at).collect() }
        })
        .expect("the program runs")
}

/// What went wrong with one row at one pace, or `None`.
fn fault_of(row: &Row, pace: Pace) -> Option<String> {
    let mut driver = start("same-twice");
    row.fixture.build(&mut driver).expect("the fixture");
    (row.drawn)(&mut driver);
    let before = held(&mut driver);
    let tool = driver.tool("sketch", qymcad_tool::Code::new(row.tool).expect("a code")).expect("the tool");
    driver.take(&tool).expect("taken");
    match pace {
        Pace::Rested => {
            driver.click_aim(&Aim::Sheet(row.twice)).expect("the first click");
            driver.click_aim(&Aim::Sheet(row.twice)).expect("the second click");
        }
        Pace::Double => {
            let at = driver.aim(&Aim::Sheet(row.twice)).expect("on the screen");
            driver.double_click(at).expect("the double click");
        }
    }
    let said = driver.harness().told_count();
    // the box of the tool may stand over the place: it is dragged off, as a person drags it
    driver.click_past_box(&Aim::Sheet(row.label)).expect("the label");
    let label_refused = if row.label_taken { refused(&driver, said, key!("tool-pick-not-taken")) } else { 0 };
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    if driver.tool_in_hand().is_some() {
        driver.put_down().expect("put down");
    }
    let after = held(&mut driver);
    let paired = refused(&driver, 0, key!("sketch-constraint-same-point"));
    let told: Vec<String> = driver.harness().told().into_iter().rev().take(4).map(|told| told.words).collect();
    driver.quit();
    let added: Vec<f64> = after.numbers.iter().skip(before.numbers.len()).copied().collect();
    let nought = added.iter().any(|number| number.abs() < 1e-6);
    let moved = before.points.iter().zip(&after.points).any(|(a, b)| (a.x - b.x).hypot(a.y - b.y) > 1e-6);
    (nought || moved || paired > 0 || label_refused > 0).then(|| {
        format!(
            "{} ({pace:?}): laid {added:?}, the points moved {moved}, a pair of one point refused {paired} times, the \
             label refused {label_refused} times; told {told:?}",
            row.name
        )
    })
}

/// How many times the words of `words` were told since `from`.
fn refused(driver: &Driver, from: u64, words: qymcad_phrase::Key) -> usize {
    let said = driver.harness().say(&qymcad_phrase::Phrase::new(words));
    driver.harness().told_since(from).iter().filter(|told| told.words == said).count()
}

/// Every row at both paces: no dimension of nought is laid, no point moves, no pair of one point is made (and refused at
/// Enter), and the click that puts the label is not refused. Reported behaviour: two clicks of the
/// dimension tool on one and the same point laid a reference dimension of 0, and the sketch misbehaved after it.
#[test]
fn one_thing_clicked_twice_by_a_dimension_tool_makes_no_pair() {
    let rows = [
        Row {
            name: "the end of a line",
            fixture: Fixture::LineInSketch,
            drawn: nothing,
            tool: "dim",
            twice: Point2 { x: 20.0, y: 0.0 },
            label: Point2 { x: 30.0, y: 10.0 },
            label_taken: true,
        },
        Row {
            name: "a free point",
            fixture: Fixture::LineInSketch,
            drawn: free_point,
            tool: "dim",
            twice: Point2 { x: 0.0, y: 20.0 },
            label: Point2 { x: -10.0, y: 30.0 },
            label_taken: true,
        },
        Row {
            name: "a corner of a rectangle",
            fixture: Fixture::RectangleInSketch,
            drawn: nothing,
            tool: "dim",
            twice: Point2 { x: 40.0, y: 30.0 },
            label: Point2 { x: 50.0, y: 40.0 },
            label_taken: true,
        },
        Row {
            name: "one line to the angle tool",
            fixture: Fixture::LineInSketch,
            drawn: nothing,
            tool: "dim-angle",
            twice: Point2 { x: 8.0, y: 0.0 },
            label: Point2 { x: 12.0, y: 8.0 },
            label_taken: false,
        },
        Row {
            name: "one circle to the radius tool",
            fixture: Fixture::CircleInSketch,
            drawn: nothing,
            tool: "dim-radius",
            twice: Point2 { x: 10.0, y: 0.0 },
            label: Point2 { x: 18.0, y: 8.0 },
            label_taken: false,
        },
    ];
    let mut faults = Vec::new();
    for row in &rows {
        for pace in [Pace::Rested, Pace::Double] {
            faults.extend(fault_of(row, pace));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
