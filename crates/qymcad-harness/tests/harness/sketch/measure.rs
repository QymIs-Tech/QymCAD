//! THE MEASURE SAYS ITS DISTANCE ONCE ON THE STATUS LINE: two clicks of the measure on the sheet and the distance
//! between them, with its runs along X and Y, said as information on the status line - not again while the pointer
//! moves on, and anew when a third and a fourth click measure again (released: `sk-distance-dxdy` set as the status
//! `Notice::info` at the second click, `measure_click`).

use qymcad_harness::Fixture;
use qymcad_math::Point2;
use qymcad_tool::{Aim, code};

use crate::start;

/// The words of a distance of 40 along X, as the program says them in English.
const FORTY: &str = "Distance: 40 mm (\u{394}x 40, \u{394}y 0)";

/// Words said on the status line, in their tone.
#[derive(Debug, PartialEq)]
struct Said {
    tone: qymcad_phrase::Tone,
    words: String,
}

#[test]
fn the_measure_says_its_distance_once_on_the_status_line() {
    let mut driver = start("measure-said-once");
    Fixture::LineInSketch.build(&mut driver).expect("the line in a sketch");
    let tool = driver.tool("sketch", code!("measure")).expect("the measure");
    driver.take(&tool).expect("taken");
    let before = driver.harness().told_count();
    driver.click_aim(&Aim::Sheet(Point2 { x: -20.0, y: 0.0 })).expect("the first end");
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 0.0 })).expect("the second end");
    let past = driver.aim(&Aim::Sheet(Point2 { x: 5.0, y: 25.0 })).expect("on screen");
    driver.move_to(past);
    driver.settle().expect("settled");
    let once: Vec<Said> = driver
        .harness()
        .told_since(before)
        .iter()
        .map(|told| Said { tone: told.tone, words: told.words.clone() })
        .collect();
    driver.click_aim(&Aim::Sheet(Point2 { x: -20.0, y: 0.0 })).expect("a third click");
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 0.0 })).expect("a fourth click");
    driver.settle().expect("settled");
    let again = driver.harness().told_since(before).iter().filter(|told| told.words == FORTY).count();
    let in_hand = driver.tool_in_hand().is_some();
    driver.quit();
    let forty = Said { tone: qymcad_phrase::Tone::Info, words: FORTY.to_owned() };
    assert_eq!(once, vec![forty], "two clicks and the pointer moved on");
    assert_eq!(again, 2, "measured again by a third and a fourth click");
    assert!(in_hand, "the measure put down");
}

/// What the measure lays on the sheet, by kind, in the colour of a measure.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Laid {
    ends: usize,
    lines: usize,
    lengths: usize,
}

/// The ends, the lines and the length captions of `list` drawn in the colour of a measure.
fn laid(list: &qymcad_raster::OverlayList) -> Laid {
    let measure = qymcad_raster::OverlayRole::Measure;
    let mut laid = Laid::default();
    for item in &list.items {
        match item {
            qymcad_raster::Overlay::Glyph { role, .. } if *role == measure => laid.ends += 1,
            qymcad_raster::Overlay::Lines { role, .. } if *role == measure => laid.lines += 1,
            qymcad_raster::Overlay::Text { role, phrase, .. }
                if *role == measure
                    && phrase.key == qymcad_phrase::Phrase::new(qymcad_phrase::key!("sk-dim-caption-length")).key =>
            {
                laid.lengths += 1;
            }
            qymcad_raster::Overlay::Lines { .. }
            | qymcad_raster::Overlay::Glyph { .. }
            | qymcad_raster::Overlay::Text { .. }
            | qymcad_raster::Overlay::Curves { .. }
            | qymcad_raster::Overlay::ScreenLines { .. }
            | qymcad_raster::Overlay::Faces { .. }
            | qymcad_raster::Overlay::Triangles { .. }
            | qymcad_raster::Overlay::Region { .. }
            | qymcad_raster::Overlay::Layout { .. }
            | qymcad_raster::Overlay::Kept(_) => {}
        }
    }
    laid
}

/// THE MEASURE IS DRAWN ON THE SHEET: with the measure in hand a click lays a dot where it stands, and the second
/// click the dashed line from the first to it with its length over its middle - the measure seen on the sheet, as the
/// released measure drew it, not only said on the status line. Reported behaviour: the measure drew nothing on the
/// sheet, only the words on the status line.
#[test]
fn the_measure_is_drawn_on_the_sheet_with_its_ends_its_line_and_its_length() {
    let mut driver = start("measure-drawn");
    Fixture::LineInSketch.build(&mut driver).expect("the line in a sketch");
    let tool = driver.tool("sketch", code!("measure")).expect("the measure");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: -20.0, y: 0.0 })).expect("the first end");
    driver.settle().expect("settled");
    let one = driver.harness().held(|held| laid(&held.derived.inputs));
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 0.0 })).expect("the second end");
    driver.settle().expect("settled");
    let two = driver.harness().held(|held| laid(&held.derived.inputs));
    driver.quit();
    assert_eq!(one, Some(Laid { ends: 1, lines: 0, lengths: 0 }), "after the first click");
    assert_eq!(two, Some(Laid { ends: 2, lines: 1, lengths: 1 }), "after the second click");
}
