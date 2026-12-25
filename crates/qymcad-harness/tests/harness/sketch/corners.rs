//! THE CORNERS OF A SKETCH, as the corner tools take them by hand.
//!
//! - A set of corners takes its size whole: a set of several corners is rounded by the chord or the arc length the bar
//!   says on every corner, and a set one corner of which cannot take the size is not cut at all.
//! - A construction line is no side of a corner: a side of a rectangle drawn from its centre and its diagonal, picked
//!   together with the fillet or the chamfer in hand, make no corner, and Enter cuts nothing.
//!
//! Reported behaviour: a set of corners was rounded by the value taken as a radius whatever the bar said, and cut on
//! the corners that took the value and left whole on the one that did not; a side and the construction diagonal picked
//! with the chamfer made a corner and Enter cut it.

use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_tool::{Aim, ChoiceKey, Code, FieldKey, ModeIs, ModeKey, code};

use super::{arc_radii, arcs, chain, curve_count, line_ends, round_sizes};
use crate::{start, undo_steps};

mod clicks;
mod kinds;
mod whole;

/// A square 40 x 30 from (0, 10), drawn as one chain: clear of the fixture's line along y = 0.
pub(super) const SQUARE: [Point2; 5] = [
    Point2 { x: 0.0, y: 10.0 },
    Point2 { x: 40.0, y: 10.0 },
    Point2 { x: 40.0, y: 40.0 },
    Point2 { x: 0.0, y: 40.0 },
    Point2 { x: 0.0, y: 10.0 },
];

/// A way a rounding is given: its choice on the bar, its field, and the radius a value of 3 makes on a square corner.
pub(super) struct By {
    choice: Code,
    field: Code,
    radius: f64,
}

/// The chord of 3 on a square corner is a radius of 3 / (2 sin 45 deg); an arc of 3 is a radius of 3 / (pi / 2).
fn every_by() -> [By; 3] {
    [
        By { choice: code!("radius"), field: code!("radius"), radius: 3.0 },
        By { choice: code!("chord"), field: code!("chord"), radius: 3.0 / (2.0 * std::f64::consts::FRAC_PI_4.sin()) },
        By { choice: code!("arc-length"), field: code!("length"), radius: 3.0 / std::f64::consts::FRAC_PI_2 },
    ]
}

/// A point of the arc the bottom left corner of [`SQUARE`] is rounded to with 8: the quarter arc about (8, 18) at
/// 200 deg, 25 deg off its middle. The leader of the radius runs through the middle, and a click there takes the
/// dimension; here the arc is 3.5 mm (14 px at 4 px/mm) clear of it and of the sharp corner (0, 10) the rounding keeps
/// as a point.
pub(super) const ROUNDED_ARC: Point2 = Point2 { x: 0.482, y: 15.264 };

/// The curves through `on` picked with the tool `tool` in hand, the first by a click and the rest with Shift, the
/// rounding given `by`, `value` typed and Enter pressed; the tool is left in hand, its plate saying what it refused.
pub(super) fn cut(driver: &mut Driver, tool: &Code, by: Option<&By>, on: &[Point2], value: f64) {
    let id = driver.tool("sketch", tool.clone()).expect("the corner tool");
    driver.take(&id).expect("taken");
    if let Some(by) = by {
        let mode = ModeIs { group: ModeKey::of(code!("fillet-by")), choice: ChoiceKey::of(by.choice.clone()) };
        driver.set_mode(&mode).expect("the way of the rounding chosen");
    }
    for (place, at) in on.iter().enumerate() {
        let pos = driver.aim(&Aim::Sheet(*at)).expect("on screen");
        if place == 0 {
            driver.click(pos).expect("a click");
        } else {
            driver.click_holding(pos, egui::Modifiers::SHIFT).expect("a click with Shift");
        }
    }
    let field = by.map_or(code!("radius"), |by| by.field.clone());
    let field = if *tool == code!("corner-chamfer") { code!("size") } else { field };
    // a set that makes no corner shows no field: the value typed goes nowhere, and Enter is what is checked
    let _no_field = driver.type_field(&FieldKey::of(field), &format!("{value}"));
    driver.enter().expect("Enter");
}

/// The two fields of a corner's box the values go in, in the order typed.
struct TwoFields {
    first: Code,
    second: Code,
}

#[test]
fn a_set_of_corners_is_rounded_by_the_size_the_bar_says() {
    let mut faults = Vec::new();
    for by in every_by() {
        let mut driver = start("corner-set-by");
        Fixture::LineInSketch.build(&mut driver).expect("a sketch");
        chain(&mut driver, &SQUARE);
        // the left side, the bottom and the right side: the two corners of the bottom
        let sides = [Point2 { x: 0.0, y: 25.0 }, Point2 { x: 20.0, y: 10.0 }, Point2 { x: 40.0, y: 25.0 }];
        cut(&mut driver, &code!("corner"), Some(&by), &sides, 3.0);
        let radii = arc_radii(&mut driver);
        if radii.len() != 2 || radii.iter().any(|r| (r - by.radius).abs() > 1e-6) {
            faults.push(format!("by {}: two corners rounded to {}, the arcs are {radii:?}", by.choice, by.radius));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "a set of corners:\n{}", faults.join("\n"));
}

#[test]
fn a_set_one_corner_of_which_cannot_take_the_size_is_not_cut() {
    // a square corner and a corner of 135 deg on a short line: a chord of 18 is a radius of 12.7 on the first and of
    // 23.5 on the second, which takes no more than 8.49 tan(67.5 deg) = 20.5
    let mut driver = start("corner-set-whole");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let path = [
        Point2 { x: 0.0, y: 40.0 },
        Point2 { x: 0.0, y: 10.0 },
        Point2 { x: 40.0, y: 10.0 },
        Point2 { x: 46.0, y: 16.0 },
    ];
    chain(&mut driver, &path);
    let before = curve_count(&mut driver);
    let chord = &every_by()[1];
    let lines = [Point2 { x: 0.0, y: 25.0 }, Point2 { x: 20.0, y: 10.0 }, Point2 { x: 43.0, y: 13.0 }];
    cut(&mut driver, &code!("corner"), Some(chord), &lines, 18.0);
    let arcs = arc_radii(&mut driver);
    let after = curve_count(&mut driver);
    assert!(arcs.is_empty() && after == before, "a set one corner of which cannot take the chord was cut: {arcs:?}");
    driver.quit();
}

#[test]
fn a_side_and_a_construction_diagonal_make_no_corner() {
    let mut faults = Vec::new();
    for tool in [code!("corner"), code!("corner-chamfer")] {
        let mut driver = start("diagonal-no-corner");
        Fixture::LineInSketch.build(&mut driver).expect("a sketch");
        let rect = driver.tool("sketch", code!("rect")).expect("the rectangle");
        driver.take(&rect).expect("taken");
        let mode = ModeIs { group: ModeKey::of(code!("mode")), choice: ChoiceKey::of(code!("centre")) };
        driver.set_mode(&mode).expect("centre and corner");
        // from its centre (20, 25) to the corner (40, 40): the rectangle (0, 10) - (40, 40) and its diagonals
        driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 25.0 })).expect("the centre");
        driver.click_aim(&Aim::Sheet(Point2 { x: 40.0, y: 40.0 })).expect("the corner");
        driver.put_down().expect("put down");
        let before = curve_count(&mut driver);
        // the right side near the top corner, and the diagonal from that corner
        let picks = [Point2 { x: 40.0, y: 30.0 }, Point2 { x: 32.0, y: 34.0 }];
        cut(&mut driver, &tool, None, &picks, 3.0);
        let after = curve_count(&mut driver);
        if after != before || !arc_radii(&mut driver).is_empty() {
            faults
                .push(format!("{tool}: a side and the diagonal were cut as a corner, {before} curves became {after}"));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A CORNER OF A RECTANGLE DRAWN FROM ITS CENTRE IS ROUNDED BY ITS POINT: the rectangle (0, 10) - (40, 40) with its
/// construction diagonals, the corner (40, 40) clicked alone and 3 typed - the corner is rounded R3, the diagonal ending
/// there no side of it. Reported behaviour: the corner of such a rectangle could not be rounded by its point, only by
/// picking its two sides.
#[test]
fn a_corner_of_a_rectangle_from_its_centre_is_rounded_by_its_point() {
    let mut driver = start("centre-rect-corner-point");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let rect = driver.tool("sketch", code!("rect")).expect("the rectangle");
    driver.take(&rect).expect("taken");
    let mode = ModeIs { group: ModeKey::of(code!("mode")), choice: ChoiceKey::of(code!("centre")) };
    driver.set_mode(&mode).expect("centre and corner");
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 25.0 })).expect("the centre");
    driver.click_aim(&Aim::Sheet(Point2 { x: 40.0, y: 40.0 })).expect("the corner");
    driver.put_down().expect("put down");
    cut(&mut driver, &code!("corner"), None, &[Point2 { x: 40.0, y: 40.0 }], 3.0);
    let radii = arc_radii(&mut driver);
    driver.quit();
    assert!(
        radii.len() == 1 && radii.iter().all(|r| (r - 3.0).abs() < 1e-6),
        "the corner clicked by its point: arcs {radii:?}, not one of R3"
    );
}

/// The ends of the line the corner of [`Fixture::CornerInSketch`] at the origin was cut by, as legs: how far it
/// starts along X and how far up Y; `None` while the corner stands sharp.
fn chamfer_legs(driver: &mut Driver) -> Option<Point2> {
    let on_x = |p: Point2| p.y.abs() < 1e-9 && p.x > 1e-9;
    let on_y = |p: Point2| p.x.abs() < 1e-9 && p.y > 1e-9;
    line_ends(driver).into_iter().find_map(|[a, b]| {
        if on_x(a) && on_y(b) {
            Some(Point2 { x: a.x, y: b.y })
        } else if on_y(a) && on_x(b) {
            Some(Point2 { x: b.x, y: a.y })
        } else {
            None
        }
    })
}

/// Whether a refusal stands in words: on the board of the program, or on the plate of the tool in hand.
fn refused(driver: &Driver) -> bool {
    let on_board = driver.harness().told().iter().any(|told| told.tone == qymcad_phrase::Tone::Refusal);
    let on_plate = driver.harness().held(|held| matches!(held.stage, qymcad_tool::Stage::Refused { .. }));
    on_board || on_plate == Some(true)
}

#[test]
fn a_corner_is_rounded_by_its_radius_its_chord_or_its_arc_length_and_too_much_is_refused() {
    let mut faults = Vec::new();
    // a value of 5 on a square corner: a radius of 5, a chord of 5 = a radius of 5 / sqrt 2, an arc of 5 = 10 / pi;
    // a chord of 45 on lines of 30 takes more than the lines hold
    let rows = [(0, 5.0, Some(5.0)), (1, 5.0, Some(5.0 / 2f64.sqrt())), (2, 5.0, Some(10.0 / std::f64::consts::PI))];
    let too_much = [(1, 45.0, None)];
    for (by, value, radius) in rows.into_iter().chain(too_much) {
        let by = &every_by()[by];
        let mut driver = start("corner-by-the-way");
        Fixture::CornerInSketch.build(&mut driver).expect("a corner");
        cut(&mut driver, &code!("corner"), Some(by), &[Point2::ORIGIN], value);
        let radii = arc_radii(&mut driver);
        match radius {
            Some(r) if !matches!(radii.as_slice(), [one] if (one - r).abs() < 1e-5) => {
                faults.push(format!("by {} {value}: arcs {radii:?}, wanted one of {r:.4}", by.choice));
            }
            None if !radii.is_empty() || !refused(&driver) => {
                faults.push(format!(
                    "by {} {value}: arcs {radii:?}, refused in words: {}",
                    by.choice,
                    refused(&driver)
                ));
            }
            Some(_) | None => {}
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "a corner rounded:\n{}", faults.join("\n"));
}

#[test]
fn a_chamfer_takes_two_legs_or_a_leg_and_an_angle_at_the_corner() {
    let mut faults = Vec::new();
    let near_x = Point2 { x: 2.0, y: 0.0 };
    let near_y = Point2 { x: 0.0, y: 2.0 };
    let tan30 = 30f64.to_radians().tan();
    let rows = [
        (code!("two-distances"), near_x, ["5", "2"], Some(Point2 { x: 5.0, y: 2.0 })),
        (code!("two-distances"), near_y, ["5", "2"], Some(Point2 { x: 2.0, y: 5.0 })),
        (code!("leg-angle"), near_x, ["5", "30"], Some(Point2 { x: 5.0, y: 5.0 * tan30 })),
        (code!("leg-angle"), near_x, ["5", "95"], None),
    ];
    for (mode, click, [first, second], want) in rows {
        let mut driver = start("chamfer-two-values");
        Fixture::CornerInSketch.build(&mut driver).expect("a corner");
        let tool = driver.tool("sketch", code!("corner-chamfer")).expect("the chamfer");
        driver.take(&tool).expect("taken");
        let way = ModeIs { group: ModeKey::of(code!("chamfer-by")), choice: ChoiceKey::of(mode.clone()) };
        driver.set_mode(&way).expect("the mode on the bar");
        driver.click_aim(&Aim::Sheet(click)).expect("the corner clicked");
        let fields = if mode == code!("leg-angle") {
            TwoFields { first: code!("leg"), second: code!("angle") }
        } else {
            TwoFields { first: code!("first"), second: code!("second") }
        };
        driver.type_field(&FieldKey::of(fields.first), first).expect("the first value");
        driver.type_field(&FieldKey::of(fields.second), second).expect("the second value");
        driver.enter().expect("Enter");
        let got = chamfer_legs(&mut driver);
        match want {
            Some(want) if !got.is_some_and(|got| got.distance(want) < 1e-6) => {
                faults.push(format!("{mode} {first}, {second} at {click:?}: legs {got:?}, wanted {want:?}"));
            }
            None if got.is_some() || !refused(&driver) => {
                faults.push(format!("{mode} {first}, {second}: legs {got:?}, refused in words: {}", refused(&driver)));
            }
            Some(_) | None => {}
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "a chamfer of two values:\n{}", faults.join("\n"));
}

/// THE SECOND LINE OF A PAIR IS TAKEN WITHOUT SHIFT: of two lines crossing at the origin, one clicked and then the
/// other with no key held name the corner of their crossing; a click in the quarter above right fixes its side and
/// Enter rounds it. Taken alone, the second line makes no corner and Enter would cut nothing. The click in
/// the quarter is the empty sheet wanted while the corner follows the pointer: refused as a click on nothing, the corner
/// stood where the second line was clicked, on the upright line itself, and was cut above left.
#[test]
fn the_second_line_of_a_pair_is_taken_by_a_plain_click() {
    let mut driver = start("corner-pair-plain");
    Fixture::LineInSketch.build(&mut driver).expect("a line along X");
    chain(&mut driver, &[Point2 { x: 0.0, y: -20.0 }, Point2 { x: 0.0, y: 20.0 }]);
    let tool = driver.tool("sketch", code!("corner")).expect("the fillet");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 0.0 })).expect("the line along X");
    driver.click_aim(&Aim::Sheet(Point2 { x: 0.0, y: 10.0 })).expect("the line up Y");
    driver.click_aim(&Aim::Sheet(Point2 { x: 6.0, y: 6.0 })).expect("the quarter above right");
    let _typed = driver.type_field(&FieldKey::of(code!("radius")), "3");
    driver.enter().expect("Enter");
    let radii = arc_radii(&mut driver);
    let centres = arc_centres(&mut driver);
    driver.quit();
    let above_right = centres.iter().all(|c| (c.x - 3.0).abs() < 1e-6 && (c.y - 3.0).abs() < 1e-6);
    assert!(
        radii.len() == 1 && (radii[0] - 3.0).abs() < 1e-6 && above_right,
        "the corner above right is not rounded to 3: radii {radii:?}, centres {centres:?}"
    );
}

/// Where the picks the corner tool in hand holds were clicked, on the sheet.
fn held_places(driver: &Driver) -> Vec<Point2> {
    driver
        .harness()
        .held(|tool| {
            tool.state
                .values(&qymcad_tool::SlotKey::of(code!("corners")))
                .iter()
                .filter_map(
                    |value| if let qymcad_tool::SlotValue::Sheet(point) = value { Some(point.at) } else { None },
                )
                .collect()
        })
        .unwrap_or_default()
}

/// How a pick of a corner tool is made: a plain click, or a click with Shift.
#[derive(Clone, Copy, Debug)]
enum Press {
    Plain,
    Shift,
}

/// A click of the corner tool in hand at `at` on the sheet, `press` held.
fn corner_click(driver: &mut Driver, at: Point2, press: Press) {
    let pos = driver.aim(&Aim::Sheet(at)).expect("on screen");
    match press {
        Press::Plain => driver.click(pos).expect("a click"),
        Press::Shift => driver.click_holding(pos, egui::Modifiers::SHIFT).expect("a click with Shift"),
    }
}

/// THE PICKS OF THE CORNER TOOLS GO AS THE RELEASED ONES WENT, on a corner from (30, 0) through (0, 0) to (0, 30):
/// the two legs chosen, a click and a click with Shift, then the second clicked again elsewhere on it, plainly
/// or with Shift, lets it go and leaves one; the point of the corner clicked, then clicked again plainly, empties the
/// set; the bevel of unequal legs clicked on the point of a corner of two lines is fixed at once, not following the
/// pointer. Measured before the fix: the leg clicked again left in place of the other, put in twice with Shift, the
/// point kept, and the bevel following.
#[test]
fn the_picks_of_the_corner_tools_go_as_the_released_ones_went() {
    let mut wrong = Vec::new();
    for again in [Press::Plain, Press::Shift] {
        let mut driver = start("corner-line-again");
        Fixture::CornerInSketch.build(&mut driver).expect("a corner");
        let tool = driver.tool("sketch", code!("corner")).expect("the fillet");
        driver.take(&tool).expect("taken");
        corner_click(&mut driver, Point2 { x: 20.0, y: 0.0 }, Press::Plain);
        corner_click(&mut driver, Point2 { x: 0.0, y: 20.0 }, Press::Shift);
        let both = set_size(&driver);
        corner_click(&mut driver, Point2 { x: 0.0, y: 12.0 }, again);
        // the leg along X is left, the one clicked again gone
        let left = held_places(&driver);
        if both != 2 || left.len() != 1 || left.iter().any(|at| at.y.abs() > 1e-6) {
            wrong.push(format!("{again:?}: two legs held {both}, the second clicked again leaves {left:?}"));
        }
        driver.quit();
    }
    let mut driver = start("corner-point-again");
    Fixture::CornerInSketch.build(&mut driver).expect("a corner");
    let tool = driver.tool("sketch", code!("corner")).expect("the fillet");
    driver.take(&tool).expect("taken");
    corner_click(&mut driver, Point2::ORIGIN, Press::Plain);
    let point = set_size(&driver);
    corner_click(&mut driver, Point2::ORIGIN, Press::Plain);
    if point != 1 || set_size(&driver) != 0 {
        wrong.push(format!("the point chosen held {point}, clicked again {}", set_size(&driver)));
    }
    driver.quit();
    let mut driver = start("bevel-on-a-corner");
    Fixture::CornerInSketch.build(&mut driver).expect("a corner");
    let tool = driver.tool("sketch", code!("corner-chamfer")).expect("the bevel");
    driver.take(&tool).expect("taken");
    let unequal = ModeIs { group: ModeKey::of(code!("chamfer-by")), choice: ChoiceKey::of(code!("two-distances")) };
    driver.set_mode(&unequal).expect("two distances");
    corner_click(&mut driver, Point2::ORIGIN, Press::Plain);
    if driver.widget(&driver.say(qymcad_phrase::key!("sk-corner-click-to-fix"))).is_some() {
        wrong.push("the bevel clicked on the point of a corner of two lines follows the pointer".to_owned());
    }
    driver.quit();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The centres of the arcs of the open sketch.
fn arc_centres(driver: &mut Driver) -> Vec<Point2> {
    arcs(driver).into_iter().map(|arc| arc.centre).collect()
}

/// The line along X of the fixture and an upright line from (0, -20) to (0, 20), crossing it at the origin.
pub(super) fn crossing_lines(name: &str) -> Driver {
    let mut driver = start(name);
    Fixture::LineInSketch.build(&mut driver).expect("a line along X");
    chain(&mut driver, &[Point2 { x: 0.0, y: -20.0 }, Point2 { x: 0.0, y: 20.0 }]);
    driver
}

/// A CLICK AT THE CROSSING OF TWO LINES NAMES ITS CORNER: the line along X of the fixture and an upright through
/// (10, 0); with the fillet in hand and nothing picked, a click 6 px up and 6 px right of where they cross (within the
/// reach of a point, 10 px) names the corner of the crossing; it follows the pointer, a click in the quarter above right
/// fixes it there, and R 3 with Enter rounds it - one arc of 3 about (13, 3).
#[test]
fn a_click_at_the_crossing_of_two_lines_names_its_corner_and_a_click_fixes_its_quarter() {
    let mut driver = start("corner-at-a-crossing");
    Fixture::LineInSketch.build(&mut driver).expect("a line along X");
    chain(&mut driver, &[Point2 { x: 10.0, y: -20.0 }, Point2 { x: 10.0, y: 20.0 }]);
    let tool = driver.tool("sketch", code!("corner")).expect("the fillet");
    driver.take(&tool).expect("taken");
    let crossing = driver.aim(&Aim::Sheet(Point2 { x: 10.0, y: 0.0 })).expect("the crossing on screen");
    driver.click(crossing + egui::vec2(6.0, -6.0)).expect("at the crossing");
    driver.click_aim(&Aim::Sheet(Point2 { x: 16.0, y: 6.0 })).expect("the quarter above right");
    let _typed = driver.type_field(&FieldKey::of(code!("radius")), "3");
    driver.enter().expect("Enter");
    let radii = arc_radii(&mut driver);
    let centres = arc_centres(&mut driver);
    driver.quit();
    let above_right = centres.iter().all(|c| (c.x - 13.0).abs() < 1e-6 && (c.y - 3.0).abs() < 1e-6);
    assert!(
        radii.len() == 1 && (radii[0] - 3.0).abs() < 1e-6 && above_right,
        "the corner above right of the crossing is not rounded to 3: radii {radii:?}, centres {centres:?}"
    );
}

/// THE CORNER OF A CROSSING LEFT UNCUT GIVES THE LINES BACK WHOLE: the two crossing lines picked, the side above right
/// fixed by a click, then a size of 0 and Enter cut nothing; the corner named again and the tool put down cut nothing
/// either. The document is as it was - two lines whole, no step of undo.
#[test]
fn the_corner_of_a_crossing_cut_by_nothing_or_put_down_leaves_the_lines_whole() {
    let mut driver = crossing_lines("corner-crossing-left");
    let lines = |driver: &mut Driver| line_ends(driver).len();
    let before = lines(&mut driver);
    let was = undo_steps(&driver);
    let tool = driver.tool("sketch", code!("corner")).expect("the fillet");
    driver.take(&tool).expect("taken");
    let pair = [Point2 { x: 10.0, y: 0.0 }, Point2 { x: 0.0, y: 10.0 }, Point2 { x: 6.0, y: 6.0 }];
    for at in pair {
        driver.click_aim(&Aim::Sheet(at)).expect("a click");
    }
    let _typed = driver.type_field(&FieldKey::of(code!("radius")), "0");
    driver.enter().expect("Enter");
    let mut faults = Vec::new();
    if lines(&mut driver) != before || !arc_radii(&mut driver).is_empty() || undo_steps(&driver) != was {
        faults.push(format!("0 and Enter changed the sketch: {:?}", line_ends(&mut driver)));
    }
    for at in pair {
        driver.click_aim(&Aim::Sheet(at)).expect("a click");
    }
    driver.put_down().expect("put down");
    if lines(&mut driver) != before || !arc_radii(&mut driver).is_empty() || undo_steps(&driver) != was {
        faults.push(format!("put down, the sketch changed: {:?}", line_ends(&mut driver)));
    }
    driver.quit();
    assert!(faults.is_empty(), "the corner of a crossing left uncut: {faults:#?}");
}

/// A click in a sector of a point and the centre of the rounding it fixes.
struct Sector {
    click: Point2,
    centre: Point2,
}

/// A POINT OF SEVERAL CORNERS CLICKED ON ITSELF FOLLOWS THE POINTER: three lines leave (10, 10) - right, up and down
/// to the left. With the fillet in hand the point is clicked right on itself: the corner follows the pointer, a click
/// in the sector between two of the lines fixes it there, and R 3 with Enter rounds that corner alone - one arc of 3,
/// about (13, 13) for the sector between right and up, about (10 - 3, 10 + 3 / tan(67.5 deg)) for the sector between
/// up and the line down to the left (a corner of 135 deg).
#[test]
fn a_point_of_several_corners_clicked_on_itself_follows_the_pointer_to_the_sector_a_click_fixes() {
    let mut faults = Vec::new();
    let half = 67.5f64.to_radians().tan();
    let rows = [
        Sector { click: Point2 { x: 20.0, y: 20.0 }, centre: Point2 { x: 13.0, y: 13.0 } },
        Sector { click: Point2 { x: 2.0, y: 20.0 }, centre: Point2 { x: 7.0, y: 10.0 + 3.0 / half } },
    ];
    for Sector { click: sector, centre } in rows {
        let mut driver = start("corner-of-several");
        Fixture::LineInSketch.build(&mut driver).expect("a sketch");
        chain(&mut driver, &[Point2 { x: 40.0, y: 10.0 }, Point2 { x: 10.0, y: 10.0 }, Point2 { x: 10.0, y: 40.0 }]);
        chain(&mut driver, &[Point2 { x: 10.0, y: 10.0 }, Point2 { x: -10.0, y: -10.0 }]);
        let tool = driver.tool("sketch", code!("corner")).expect("the fillet");
        driver.take(&tool).expect("taken");
        driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 10.0 })).expect("the point of three lines");
        driver.click_aim(&Aim::Sheet(sector)).expect("a click in a sector");
        let _typed = driver.type_field(&FieldKey::of(code!("radius")), "3");
        driver.enter().expect("Enter");
        let radii = arc_radii(&mut driver);
        let centres = arc_centres(&mut driver);
        driver.quit();
        let at = centres.iter().all(|c| c.distance(centre) < 1e-6);
        if radii.len() != 1 || (radii[0] - 3.0).abs() > 1e-6 || !at {
            faults.push(format!(
                "sector at {sector:?}: radii {radii:?}, centres {centres:?}, wanted one of 3 at {centre:?}"
            ));
        }
    }
    assert!(faults.is_empty(), "the corner of a point of three lines:\n{}", faults.join("\n"));
}

/// A CLICK IN THE ZONE OF A CORNER NAMES IT: on the corner of the fixture at the origin the fillet in hand is clicked on
/// the empty sheet 12 px right of and 12 px above the corner (17 px off, past the reach of a point, 10 px, and of a
/// line, 8 px; within the zone of a corner, 30 px), and a click beside a crossing likewise: 14 px each way above right
/// of where two lines cross (20 px off) fixes the corner of that quarter at once. R 3 with Enter rounds each - an arc
/// of 3 about (3, 3) and about (13, 3).
#[test]
fn a_click_in_the_zone_of_a_corner_or_a_crossing_names_it() {
    let mut faults = Vec::new();
    for crossing in [false, true] {
        let mut driver = start("corner-zone");
        let Sector { click: at, centre } = if crossing {
            Fixture::LineInSketch.build(&mut driver).expect("a line along X");
            chain(&mut driver, &[Point2 { x: 10.0, y: -20.0 }, Point2 { x: 10.0, y: 20.0 }]);
            Sector { click: Point2 { x: 10.0, y: 0.0 }, centre: Point2 { x: 13.0, y: 3.0 } }
        } else {
            Fixture::CornerInSketch.build(&mut driver).expect("a corner");
            Sector { click: Point2::ORIGIN, centre: Point2 { x: 3.0, y: 3.0 } }
        };
        let tool = driver.tool("sketch", code!("corner")).expect("the fillet");
        driver.take(&tool).expect("taken");
        let place = driver.aim(&Aim::Sheet(at)).expect("on screen");
        let off = if crossing { egui::vec2(14.0, -14.0) } else { egui::vec2(12.0, -12.0) };
        driver.click(place + off).expect("a click in the zone");
        let _typed = driver.type_field(&FieldKey::of(code!("radius")), "3");
        driver.enter().expect("Enter");
        let radii = arc_radii(&mut driver);
        let centres = arc_centres(&mut driver);
        driver.quit();
        let near = centres.iter().all(|c| c.distance(centre) < 1e-6);
        if radii.len() != 1 || (radii[0] - 3.0).abs() > 1e-6 || !near {
            let what = if crossing { "crossing" } else { "corner" };
            faults.push(format!("{what}: radii {radii:?}, centres {centres:?}, wanted one of 3 at {centre:?}"));
        }
    }
    assert!(faults.is_empty(), "a click in the zone:\n{}", faults.join("\n"));
}

/// A CLICK INTO THE FIELD OF THE CORNER BOX IS THE FIELD'S: the corner of the fixture named with the fillet in hand, its
/// box open; the radius field clicked again, "4" typed into it and Enter - one arc of 4, the keyboard held by the field
/// after the click and the set unchanged.
#[test]
fn a_click_into_the_field_of_the_corner_box_keeps_the_keyboard_there() {
    let mut driver = start("corner-field-click");
    Fixture::CornerInSketch.build(&mut driver).expect("a corner");
    let tool = driver.tool("sketch", code!("corner")).expect("the fillet");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2::ORIGIN)).expect("the corner");
    let radius = FieldKey::of(code!("radius"));
    let set = |driver: &Driver| {
        driver.harness().held(|held| format!("{:?}", held.state.values(&qymcad_tool::SlotKey::of(code!("corners")))))
    };
    let named = set(&driver);
    let caption = driver
        .harness()
        .held(|held| {
            held.shown_fields().iter().find(|spec| spec.key == radius).map(|spec| held.derived.field_words(spec))
        })
        .flatten()
        .expect("the radius shown at the corner");
    let words = driver.harness().say(&caption);
    let field = driver.field_at_geometry(&words).and_then(|node| node.bounds).expect("the field at the corner");
    driver.click(field.center()).expect("a click into the field");
    let held = driver.harness().held(|held| *held.keyboard == qymcad_tool::Keyboard::InField(radius.clone()));
    let kept = set(&driver);
    driver.type_field(&radius, "4").expect("4 typed");
    driver.enter().expect("Enter");
    let radii = arc_radii(&mut driver);
    driver.quit();
    assert_eq!(held, Some(true), "the click into the field left the keyboard elsewhere");
    assert_eq!(kept, named, "the click into the field changed the set");
    assert!(matches!(radii.as_slice(), [r] if (r - 4.0).abs() < 1e-6), "the corner after 4 and Enter: {radii:?}");
}

/// How a corner tool draws its corners: the cuts (lines) and the rings at their ends (glyphs), by their meaning.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Drawn {
    cuts: usize,
    rings: usize,
}

/// The cuts and the rings of `list` drawn in `role`.
fn drawn(list: &qymcad_raster::OverlayList, role: qymcad_raster::OverlayRole) -> Drawn {
    let mut drawn = Drawn::default();
    for item in &list.items {
        if let qymcad_raster::Overlay::Lines { role: of, .. } | qymcad_raster::Overlay::Curves { role: of, .. } = item
            && *of == role
        {
            drawn.cuts += 1;
        }
        if let qymcad_raster::Overlay::Glyph { role: of, .. } = item
            && *of == role
        {
            drawn.rings += 1;
        }
    }
    drawn
}

/// THE CORNER UNDER THE POINTER IS DRAWN IN AMBER BEFORE ANY CLICK, THE SET IN VIOLET AFTER IT, EACH WITH THE MARKS OF
/// ITS CUT: with the fillet in hand and nothing named, the pointer resting 12 px right of and 12 px above the corner of
/// the fixture (in its zone, past the reach of a point) draws that corner as R 3 would cut it in the colour of what is
/// not named yet, with a ring at each end of the cut; the corner clicked is drawn in the colour of the set, its rings
/// with it.
#[test]
fn the_corner_under_the_pointer_and_the_set_are_drawn_with_the_marks_of_their_cut() {
    let mut driver = start("corner-preview");
    Fixture::CornerInSketch.build(&mut driver).expect("a corner");
    let tool = driver.tool("sketch", code!("corner")).expect("the fillet");
    driver.take(&tool).expect("taken");
    let corner = driver.aim(&Aim::Sheet(Point2::ORIGIN)).expect("on screen");
    driver.rest_over(corner + egui::vec2(12.0, -12.0));
    let ghost = |follow: &qymcad_tool::Follow| match follow {
        qymcad_tool::Follow::Ghost(list) => list.clone(),
        qymcad_tool::Follow::Moves(moved) => moved.ghost.clone(),
        qymcad_tool::Follow::Nothing => qymcad_raster::OverlayList::default(),
    };
    let hover =
        driver.harness().held(|held| drawn(&ghost(held.follow), qymcad_raster::OverlayRole::CornerUnderPointer));
    driver.click(corner).expect("the corner named");
    let set = driver.harness().held(|held| drawn(&held.derived.inputs, qymcad_raster::OverlayRole::CornerInSet));
    driver.quit();
    let one = Some(Drawn { cuts: 1, rings: 2 });
    assert_eq!(hover, one, "the corner under the pointer before any click");
    assert_eq!(set, one, "the corner of the set");
}

/// A DOUBLE CLICK ON THE ARC OF A ROUNDED CORNER OPENS THE BOX OF ITS SIZE, AND THE SIZE TYPED SIZES THE ROUNDING: the
/// bottom left corner of the square rounded to 8, its arc double-clicked off its middle, 10 typed and Enter pressed -
/// the arc is of radius 10, the one dimension of the rounding holds 10, the rounding still touches both sides (each end of the arc on
/// its side), one undo step.
#[test]
fn a_double_click_on_the_arc_of_a_rounded_corner_sizes_the_rounding() {
    let mut driver = start("corner-reopened");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    chain(&mut driver, &SQUARE);
    let sides = [Point2 { x: 0.0, y: 25.0 }, Point2 { x: 20.0, y: 10.0 }];
    cut(&mut driver, &code!("corner"), None, &sides, 8.0);
    driver.put_down().expect("put down");
    let radii = arc_radii(&mut driver);
    assert!(radii.len() == 1 && (radii[0] - 8.0).abs() < 1e-6, "GUARD: the corner rounded to 8: {radii:?}");
    let on_arc = driver.aim(&Aim::Sheet(ROUNDED_ARC)).expect("the arc on screen");
    let steps_before = undo_steps(&driver);
    driver.double_click(on_arc).expect("a double click on the arc");
    let field = driver
        .harness()
        .held(|held| held.shown_fields().iter().map(|f| f.key.clone()).collect::<Vec<_>>())
        .unwrap_or_default();
    let typed = driver.type_field(&FieldKey::of(code!("radius")), "10");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let radii = arc_radii(&mut driver);
    let held = round_sizes(&mut driver);
    let ends = line_ends(&mut driver);
    let steps_after = undo_steps(&driver);
    driver.quit();
    assert!(typed.is_ok(), "the radius typed in the box the double click opened: fields {field:?}");
    assert!(radii.len() == 1 && (radii[0] - 10.0).abs() < 1e-6, "the arc after 10 typed: {radii:?}");
    let ten: Vec<f64> = held.iter().map(|size| size.number).collect();
    assert_eq!(ten, vec![10.0], "the dimensions of round curves after 10 typed");
    // the sides start where the arc of radius 10 about (10, 20) touches them: (0, 20) and (10, 10)
    let touch = |at: Point2| ends.iter().flatten().any(|end| end.distance(at) < 1e-6);
    assert!(touch(Point2 { x: 0.0, y: 20.0 }) && touch(Point2 { x: 10.0, y: 10.0 }), "the sides: {ends:?}");
    assert_eq!(steps_after, steps_before + 1, "undo steps");
}

/// A ROUNDING GIVEN BY ITS CHORD OR BY THE LENGTH OF ITS ARC OPENS BY THAT SIZE AND IS SIZED BY IT: the bottom left
/// corner of the square rounded to a radius of 8 by its chord (or by its arc), the arc double-clicked - the one field
/// shown is the chord (the arc), holding what was given; the size of a radius of 10 typed there makes a radius of 10,
/// and the one dimension of the rounding is still the chord (the arc), holding what was typed.
#[test]
fn a_rounding_given_by_a_chord_or_an_arc_opens_by_that_size() {
    let mut wrong = Vec::new();
    let sides = [Point2 { x: 0.0, y: 25.0 }, Point2 { x: 20.0, y: 10.0 }];
    for by in every_by() {
        // a size of 3 makes `by.radius`: the size in proportion makes the radius asked
        let size_of = |radius: f64| 3.0 * radius / by.radius;
        let field = FieldKey::of(by.field.clone());
        let mut driver = start("corner-reopened-by");
        Fixture::LineInSketch.build(&mut driver).expect("a sketch");
        chain(&mut driver, &SQUARE);
        cut(&mut driver, &code!("corner"), Some(&by), &sides, size_of(8.0));
        driver.put_down().expect("put down");
        let kept = sizes_held(&mut driver);
        let on_arc = driver.aim(&Aim::Sheet(ROUNDED_ARC)).expect("the arc on screen");
        driver.double_click(on_arc).expect("a double click on the arc");
        let shown = driver
            .harness()
            .held(|held| held.shown_fields().iter().map(|shown| shown.key.clone()).collect::<Vec<_>>())
            .unwrap_or_default();
        let typed = driver.type_field(&field, &format!("{}", size_of(10.0)));
        driver.enter().expect("Enter");
        driver.put_down().expect("put down");
        let radii = arc_radii(&mut driver);
        let sized = sizes_held(&mut driver);
        driver.quit();
        let same_way = matches!((kept.as_slice(), sized.as_slice()), ([was], [is])
            if was.of == is.of && (is.number - size_of(10.0)).abs() < 1e-6);
        let ten = matches!(radii.as_slice(), [radius] if (radius - 10.0).abs() < 1e-6);
        if shown != [field] || typed.is_err() || !same_way || !ten {
            wrong.push(format!("{:?}: shown {shown:?}, {typed:?}, radii {radii:?}, {kept:?} -> {sized:?}", by.choice));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A dimension of the open sketch: what it measures and its number as typed.
#[derive(Debug)]
struct SizeHeld {
    of: std::mem::Discriminant<qymcad_doc::ConstraintKind>,
    number: f64,
}

/// Every dimension of the open sketch.
fn sizes_held(driver: &mut Driver) -> Vec<SizeHeld> {
    super::sizes_laid(driver, |_, laid| {
        Some(SizeHeld { of: std::mem::discriminant(&laid.constraint.kind), number: laid.number })
    })
}

/// The words the plate of the tool in hand holds now.
fn plate(driver: &Driver) -> Vec<String> {
    driver
        .harness()
        .held(|tool| tool.derived.says.iter().map(|said| driver.harness().say(&said.phrase)).collect())
        .unwrap_or_default()
}

/// THE WORDS OF THE FILLET OF CORNERS on its plate, as the released status line said them (`corner_set_says`,
/// `corner_preview`): one line picked makes no corner yet and says what to click ("Click a line or the corner
/// vertex"); the second line makes one ("Corners in the set: 1"); a click at a crossing leaves its corner following
/// the pointer and says to lead it to a side and click ("Lead the pointer ..."). The released window said the same
/// after one line and after two (stand `the_words_of_the_fillet_of_corners`). Red before: one line said "Corners in the
/// set: 1".
#[test]
fn the_fillet_of_corners_says_on_its_plate_what_its_set_holds_and_to_fix_a_corner_that_follows() {
    let mut wrong = Vec::new();
    let mut driver = start("corner-set-words");
    Fixture::CornerInSketch.build(&mut driver).expect("the corner");
    let tool = driver.tool("sketch", code!("corner")).expect("the fillet");
    driver.take(&tool).expect("taken");
    let none = driver.say(qymcad_phrase::key!("sk-click-corner"));
    let one = driver.harness().say(
        &qymcad_phrase::Phrase::new(qymcad_phrase::key!("sk-corner-set-n")).with("n", qymcad_phrase::Arg::Count(1)),
    );
    driver.click_aim(&Aim::Sheet(Point2 { x: 15.0, y: 0.0 })).expect("the first line");
    driver.settle().expect("settled");
    if !plate(&driver).contains(&none) {
        wrong.push(format!("one line: the plate holds {:?}", plate(&driver)));
    }
    driver.click_aim(&Aim::Sheet(Point2 { x: 0.0, y: 15.0 })).expect("the second line");
    driver.settle().expect("settled");
    if !plate(&driver).contains(&one) {
        wrong.push(format!("two lines: the plate holds {:?}", plate(&driver)));
    }
    driver.quit();
    let mut driver = start("corner-following-words");
    Fixture::LineInSketch.build(&mut driver).expect("a line along X");
    chain(&mut driver, &[Point2 { x: 10.0, y: -20.0 }, Point2 { x: 10.0, y: 20.0 }]);
    let tool = driver.tool("sketch", code!("corner")).expect("the fillet");
    driver.take(&tool).expect("taken");
    let crossing = driver.aim(&Aim::Sheet(Point2 { x: 10.0, y: 0.0 })).expect("the crossing on screen");
    driver.click(crossing + egui::vec2(6.0, -6.0)).expect("at the crossing");
    driver.settle().expect("settled");
    let follow = driver.say(qymcad_phrase::key!("sk-corner-click-to-fix"));
    if !plate(&driver).contains(&follow) {
        wrong.push(format!("a corner following: the plate holds {:?}", plate(&driver)));
    }
    driver.quit();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// How many values (curves, points) the tool in hand holds in its set of corners.
pub(super) fn set_size(driver: &Driver) -> usize {
    driver
        .harness()
        .held(|tool| tool.state.values(&qymcad_tool::SlotKey::of(code!("corners"))).len())
        .unwrap_or_default()
}
