//! THE VIEW OF A SKETCH TURNED BY QUARTERS: "Turn view" on the path bar turns the sheet a quarter counter-clockwise
//! about the sketch's zero each press - only the view: the points of the sketch keep their coordinates, a click takes
//! what is drawn under it, and four presses bring the view back.

use qymcad_doc::{AnyId, ItemRef};
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_phrase::key;
use qymcad_tool::Aim;
use qymcad_view::{ScreenPoint, ScreenVec, SheetTurn, View};

use crate::start;

/// The turn of the sheet shown and where the sketch's zero and the corner (40, 0) of the rectangle stand on screen.
#[derive(Clone, Copy, Debug)]
struct Seen {
    turn: Option<SheetTurn>,
    zero: ScreenPoint,
    corner: ScreenPoint,
}

/// What the view shows now.
fn seen(driver: &mut Driver) -> Seen {
    let turn = driver
        .harness()
        .read(|read| match read.view().view {
            View::Flat(sheet) => Some(sheet.turn),
            View::Space(_) => None,
        })
        .flatten();
    let at = |driver: &mut Driver, p: Point2| {
        let pos = driver.aim(&Aim::Sheet(p)).expect("on screen");
        ScreenPoint { x: f64::from(pos.x), y: f64::from(pos.y) }
    };
    Seen { turn, zero: at(driver, Point2::ORIGIN), corner: at(driver, Point2 { x: 40.0, y: 0.0 }) }
}

/// The coordinates of every point of the open sketch, in order.
fn coordinates(driver: &mut Driver) -> Vec<Point2> {
    let sketch = super::kit::held_sketch(driver);
    sketch.points.iter().map(|point| point.at).collect()
}

/// "TURN VIEW" PRESSED FOUR TIMES on the rectangle 40 x 30 in its sketch: each press turns the sheet a quarter further,
/// the zero standing where it stood and the corner (40, 0) laid a quarter further round it counter-clockwise - above
/// the zero after the first press; after the first press a click where the corner (40, 30) is drawn picks that point;
/// the coordinates of the sketch never change; after four presses the sheet stands unturned.
#[test]
fn turn_view_turns_the_sheet_by_quarters_about_the_zero_and_only_the_view() {
    let mut driver = start("sketch-turn-view");
    Fixture::RectangleInSketch.build(&mut driver).expect("a rectangle in its sketch");
    driver.settle().expect("settled");
    let before = coordinates(&mut driver);
    let first = seen(&mut driver);
    let press = driver.say(key!("wb-turn-sheet"));
    // the way the corner stands from the zero after each press, a unit on the screen (its y down)
    let ways = [
        ScreenVec { x: 0.0, y: -1.0 },
        ScreenVec { x: -1.0, y: 0.0 },
        ScreenVec { x: 0.0, y: 1.0 },
        ScreenVec { x: 1.0, y: 0.0 },
    ];
    let mut faults = Vec::new();
    let mut picked = Vec::new();
    let mut presses = 0;
    for way in ways {
        presses += 1;
        driver.press_words(&press).expect("Turn view pressed");
        driver.settle().expect("settled");
        let now = seen(&mut driver);
        let off = now.corner.since(now.zero);
        let length = off.length();
        let miss = (off.x / length - way.x).hypot(off.y / length - way.y);
        if now.zero.distance(first.zero) > 1.0 || miss > 1e-3 {
            faults.push(format!("press {presses}: {now:?}, the zero at first {:?}", first.zero));
        }
        if presses == 1 {
            driver.clear_selection().expect("nothing selected");
            driver.click_aim(&Aim::Sheet(Point2 { x: 40.0, y: 30.0 })).expect("the corner clicked");
            driver.settle().expect("settled");
            picked = driver
                .harness()
                .read(|read| read.selection().items().iter().map(|p| p.item).collect::<Vec<ItemRef>>())
                .expect("the program runs");
        }
    }
    let after = coordinates(&mut driver);
    let last = seen(&mut driver);
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
    assert!(
        matches!(picked.as_slice(), [ItemRef::Record(AnyId::SketchPoint(_))]),
        "the corner clicked where it is drawn on the turned sheet picked {picked:?}"
    );
    assert_eq!(before, after, "the coordinates of the sketch stand as they were");
    assert_eq!(last.turn, Some(SheetTurn::Square), "four presses bring the view round");
}
