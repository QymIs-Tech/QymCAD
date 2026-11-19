//! A SIDE OF A RECTANGLE DELETED LEAVES THE OTHER LINES HELD: any side picked and Delete pressed, the three lines left
//! are held as a person's lines would be - the side across from the one deleted level or upright as it stood, the two
//! sides beside it upright or level and equal - nothing more and nothing over-defined.
//!
//! Reported behaviour: the lines left were plain, held by nothing, though they still stood level and square.

use qymcad_doc::ConstraintKind;
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_tool::Aim;

use super::open_sketch;
use crate::start;

/// How many Horizontal, Vertical and Equal constraints the open sketch holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Held {
    horizontal: usize,
    vertical: usize,
    equal: usize,
}

fn held(driver: &mut Driver) -> Held {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let sketch = doc.sketch(sketch).expect("the sketch held");
            let count = |kind: fn(&ConstraintKind) -> bool| sketch.constraints.iter().filter(|c| kind(&c.kind)).count();
            Held {
                horizontal: count(|kind| matches!(kind, ConstraintKind::Horizontal { .. })),
                vertical: count(|kind| matches!(kind, ConstraintKind::Vertical { .. })),
                equal: count(|kind| matches!(kind, ConstraintKind::Equal { .. })),
            }
        })
        .expect("the program runs")
}

#[test]
fn any_side_of_a_rectangle_deleted_leaves_the_other_three_held() {
    let mut faults = Vec::new();
    // the fixture's rectangle (0, 0) - (40, 30): the top, the bottom, the left and the right side
    let sides = [
        (Point2 { x: 20.0, y: 30.0 }, Held { horizontal: 1, vertical: 2, equal: 1 }),
        (Point2 { x: 20.0, y: 0.0 }, Held { horizontal: 1, vertical: 2, equal: 1 }),
        (Point2 { x: 0.0, y: 15.0 }, Held { horizontal: 2, vertical: 1, equal: 1 }),
        (Point2 { x: 40.0, y: 15.0 }, Held { horizontal: 2, vertical: 1, equal: 1 }),
    ];
    for (side, want) in sides {
        let mut driver = start("side-deleted");
        Fixture::RectangleInSketch.build(&mut driver).expect("a rectangle");
        driver.select(&[Aim::Sheet(side)]).expect("the side picked");
        driver.key(egui::Key::Delete).expect("Delete");
        let lines = super::line_ends(&mut driver).len();
        let got = held(&mut driver);
        if lines != 3 || got != want {
            faults.push(format!("the side at {side:?} deleted: {lines} lines left held by {got:?}, wanted {want:?}"));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "a side of a rectangle deleted:\n{}", faults.join("\n"));
}
