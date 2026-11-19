//! THE BOX OF A CORNER, as the corner tools lay it by hand: the caption of the first field of each way of a chamfer,
//! the values a way carries to the next, the keyboard the box takes, and the names its values give what they laid.

use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_phrase::{Key, key};
use qymcad_tool::{Aim, ChoiceKey, Code, FieldKey, ModeIs, ModeKey, code};

use super::corners::SQUARE;
use super::{chain, dimension_inputs};
use crate::{start, undo_steps};

/// EACH WAY OF A CHAMFER CAPTIONS ITS FIRST FIELD AS THE RELEASED BOX DID (`chamfer_d1_label`): both legs alike read
/// "Chamfer size", two distances "Leg 1", a leg and an angle "Length", each by the corner clicked. Red before: the first
/// field read "Leg" in every way.
#[test]
fn each_way_of_a_chamfer_captions_its_first_field_as_released() {
    let mut faults = Vec::new();
    let ways = [
        CaptionOfWay { way: code!("symmetric"), caption: key!("opt-chamfer-size") },
        CaptionOfWay { way: code!("two-distances"), caption: key!("cmd-leg1") },
        CaptionOfWay { way: code!("leg-angle"), caption: key!("cmd-chamfer-length") },
    ];
    for row in ways {
        let mut driver = start("chamfer-captions");
        Fixture::CornerInSketch.build(&mut driver).expect("a corner");
        let tool = driver.tool("sketch", code!("corner-chamfer")).expect("the chamfer");
        driver.take(&tool).expect("taken");
        let way = ModeIs { group: ModeKey::of(code!("chamfer-by")), choice: ChoiceKey::of(row.way.clone()) };
        driver.set_mode(&way).expect("the way on the bar");
        driver.click_aim(&Aim::Sheet(Point2 { x: 2.0, y: 0.0 })).expect("the corner clicked");
        let caption = driver.say(row.caption);
        if driver.field_at_geometry(&caption).is_none() {
            faults.push(format!("{}: no field after {caption:?} at the corner", row.way.as_str()));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A way of a chamfer and the caption its first field reads.
struct CaptionOfWay {
    way: Code,
    caption: Key,
}

/// THE FIRST VALUE TYPED STAYS WHEN THE WAY OF A CHAMFER CHANGES, as the released box kept its one first field, and
/// the second is what the way means (`set_chamfer_mode`): 5 typed as the size of both legs alike reads 5 and 5 as the
/// two legs of two distances, then 5 as the length and 45 deg as the angle of a leg and an angle. Red before: each way
/// showed its own values, the factory 3.
#[test]
fn the_first_value_typed_stays_when_the_way_of_a_chamfer_changes() {
    let mut driver = start("chamfer-way-kept");
    Fixture::CornerInSketch.build(&mut driver).expect("a corner");
    let tool = driver.tool("sketch", code!("corner-chamfer")).expect("the chamfer");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 2.0, y: 0.0 })).expect("the corner clicked");
    driver.type_field(&FieldKey::of(code!("size")), "5").expect("the size typed");
    let text_of = |driver: &Driver, field: Code| {
        driver.harness().held(|held| held.state.entry(&FieldKey::of(field)).map(|entry| entry.text.clone())).flatten()
    };
    let mut read = Vec::new();
    let ways = [
        WayField { way: code!("two-distances"), first: code!("first"), second: code!("second") },
        WayField { way: code!("leg-angle"), first: code!("leg"), second: code!("angle") },
    ];
    for row in ways {
        let way = ModeIs { group: ModeKey::of(code!("chamfer-by")), choice: ChoiceKey::of(row.way) };
        driver.set_mode(&way).expect("the way");
        read.push(text_of(&driver, row.first));
        read.push(text_of(&driver, row.second));
    }
    driver.quit();
    let wanted: Vec<Option<String>> = ["5", "5", "5", "45"].into_iter().map(|text| Some(text.to_owned())).collect();
    assert_eq!(read, wanted, "the first and the second value of two distances, then of a leg and an angle");
}

/// A way of a chamfer and its two fields.
struct WayField {
    way: Code,
    first: Code,
    second: Code,
}

/// THE BOX OF A CORNER TAKES THE KEYBOARD AS IT COMES UP AND AGAIN WHEN THE WAY CHANGES, as the released corner box
/// took the focus at the corner clicked and again at a way chosen with it open (`corner.focus`, its fields made anew
/// from the values of the way): the corner of the fixture clicked with the fillet and with the chamfer in hand, and the
/// bottom of a square clicked with fillet-all - the keyboard in the first field; the keyboard let go by Esc and the
/// way changed (the fillet's to a chord, the chamfer's to two distances) - the keyboard in the first field again. Red
/// before: the box came up with the keyboard free and the way left it so.
#[test]
fn the_box_of_a_corner_takes_the_keyboard_as_it_comes_up_and_when_the_way_changes() {
    let in_field = |driver: &Driver| {
        driver.harness().held(|held| matches!(held.keyboard, qymcad_tool::Keyboard::InField(_))).unwrap_or_default()
    };
    let rows = [
        WayAnew { tool: code!("corner"), group: code!("fillet-by"), choice: code!("chord") },
        WayAnew { tool: code!("corner-chamfer"), group: code!("chamfer-by"), choice: code!("two-distances") },
    ];
    let mut faults = Vec::new();
    for row in &rows {
        let mut driver = start("corner-box-keyboard");
        Fixture::CornerInSketch.build(&mut driver).expect("a corner");
        let id = driver.tool("sketch", row.tool.clone()).expect("the corner tool");
        driver.take(&id).expect("taken");
        driver.click_aim(&Aim::Sheet(Point2 { x: 2.0, y: 0.0 })).expect("the corner clicked");
        if !in_field(&driver) {
            faults.push(format!("{}: the box came up with the keyboard elsewhere", row.tool.as_str()));
        }
        driver.escape().expect("Esc");
        let way = ModeIs { group: ModeKey::of(row.group.clone()), choice: ChoiceKey::of(row.choice.clone()) };
        driver.set_mode(&way).expect("the way on the bar");
        if !in_field(&driver) {
            faults.push(format!("{}: the way changed left the keyboard elsewhere", row.tool.as_str()));
        }
        driver.quit();
    }
    let mut driver = start("fillet-all-box-keyboard");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    chain(&mut driver, &SQUARE);
    let tool = driver.tool("sketch", code!("fillet-all")).expect("fillet all");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 10.0 })).expect("the bottom of the square");
    if !in_field(&driver) {
        faults.push("fillet-all: the box came up with the keyboard elsewhere".to_owned());
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A corner tool, the group of its ways and the way chosen with its box open.
struct WayAnew {
    tool: Code,
    group: Code,
    choice: Code,
}

/// ONE VALUE OF A SET OF CORNERS NAMED NAMES THE FIRST DIMENSION AND THE OTHERS READ IT, as the released box of a corner
/// named what its value laid (`name_what_was_laid`: the first dimension takes the name, every other reads it): two
/// corners of the square picked with the fillet, 3 typed in the radius and "r" in its name row, Enter - the document
/// names one value "r", the radius of one corner is 3 and the other's reads "r", in one step. Red before: the radius had
/// no name row.
#[test]
fn one_value_of_a_set_of_corners_named_names_the_first_dimension_and_the_others_read_it() {
    let mut driver = start("corner-set-named");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    chain(&mut driver, &SQUARE);
    let id = driver.tool("sketch", code!("corner")).expect("the fillet");
    driver.take(&id).expect("taken");
    let first = driver.aim(&Aim::Sheet(SQUARE[1])).expect("on screen");
    driver.click(first).expect("the first corner");
    let second = driver.aim(&Aim::Sheet(SQUARE[2])).expect("on screen");
    driver.click_holding(second, egui::Modifiers::SHIFT).expect("the second corner with Shift");
    let radius = FieldKey::of(code!("radius"));
    driver.type_field(&radius, "3").expect("3 typed");
    let name_row = driver.name_field(&radius, "r");
    let before = undo_steps(&driver);
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let steps = undo_steps(&driver);
    let names = crate::value_names(&driver);
    let radii = dimension_inputs(&mut driver);
    driver.quit();
    assert!(name_row.is_ok(), "no name row under the radius: {name_row:?}");
    assert_eq!(steps, before + 1, "the steps of the set named");
    assert_eq!(names, ["r"], "the names of the set");
    assert_eq!(radii, ["3", "r"], "the radii of the set");
}

/// A way of a chamfer named: the corners it takes, the values typed in its fields with the name of each, and the
/// inputs its dimensions hold then.
struct ChamferNamed {
    way: Code,
    corners: usize,
    typed: Vec<NamedField>,
    inputs: Vec<&'static str>,
}

/// A value typed in a field of a box, and the name given with it.
struct NamedField {
    field: Code,
    value: &'static str,
    name: &'static str,
}

/// THE VALUES OF A CHAMFER NAMED NAME THEIR OWN LEGS, as the released box of a chamfer named what each value laid
/// (`name_what_was_laid`): both legs alike on two corners of a square, 3 named "c" - the first leg named, the three
/// others read "c"; two distances on the fixture's corner, 3 named "a" and 4 named "b" - each leg its own name, and on
/// two corners of the square the second corner's legs reading "a" and "b"; a leg and an angle, 3 named "l" and 30
/// named "t". Each name stands on the number typed with it. Red before: no field of the chamfer had a name row.
#[test]
fn the_values_of_a_chamfer_named_name_their_own_legs() {
    let field = |field: Code, value, name| NamedField { field, value, name };
    let rows = [
        ChamferNamed {
            way: code!("symmetric"),
            corners: 2,
            typed: vec![field(code!("size"), "3", "c")],
            inputs: vec!["3", "c", "c", "c"],
        },
        ChamferNamed {
            way: code!("two-distances"),
            corners: 1,
            typed: vec![field(code!("first"), "3", "a"), field(code!("second"), "4", "b")],
            inputs: vec!["3", "4"],
        },
        ChamferNamed {
            way: code!("two-distances"),
            corners: 2,
            typed: vec![field(code!("first"), "3", "a"), field(code!("second"), "4", "b")],
            inputs: vec!["3", "4", "a", "b"],
        },
        ChamferNamed {
            way: code!("leg-angle"),
            corners: 1,
            typed: vec![field(code!("leg"), "3", "l"), field(code!("angle"), "30", "t")],
            inputs: vec!["3", "30"],
        },
    ];
    let mut faults = Vec::new();
    for row in &rows {
        let mut driver = start("chamfer-named");
        // a set of corners of the square for both legs alike; a bevel of unequal legs takes one corner, the fixture's,
        // its first leg on the curve the click stands on
        if row.corners > 1 {
            Fixture::LineInSketch.build(&mut driver).expect("a sketch");
            chain(&mut driver, &SQUARE);
        } else {
            Fixture::CornerInSketch.build(&mut driver).expect("a corner");
        }
        let id = driver.tool("sketch", code!("corner-chamfer")).expect("the chamfer");
        driver.take(&id).expect("taken");
        let way = ModeIs { group: ModeKey::of(code!("chamfer-by")), choice: ChoiceKey::of(row.way.clone()) };
        driver.set_mode(&way).expect("the way");
        if row.corners > 1 {
            for (place, corner) in SQUARE[1..=row.corners].iter().enumerate() {
                if place == 0 {
                    // a bevel of unequal legs takes its first leg on the curve nearer the click, the click by the
                    // point a little toward that side, as the released corner tools took it
                    let first = Point2 { x: corner.x - 0.3, y: corner.y };
                    let at = driver.aim(&Aim::Sheet(first)).expect("on screen");
                    driver.click(at).expect("a corner");
                } else {
                    let at = driver.aim(&Aim::Sheet(*corner)).expect("on screen");
                    driver.click_holding(at, egui::Modifiers::SHIFT).expect("a corner with Shift");
                }
            }
        } else {
            driver.click_aim(&Aim::Sheet(Point2 { x: 2.0, y: 0.0 })).expect("the corner clicked by its side");
        }
        let mut rows_missing = Vec::new();
        for typed in &row.typed {
            let key = FieldKey::of(typed.field.clone());
            driver.type_field(&key, typed.value).expect("typed");
            if driver.name_field(&key, typed.name).is_err() {
                rows_missing.push(typed.field.as_str().to_owned());
            }
        }
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let inputs = dimension_inputs(&mut driver);
        let mut names = crate::value_names(&driver);
        // each name on the number typed with it: the second leg's on the leg that holds 4, the angle's on the angle
        let misplaced: Vec<String> = row
            .typed
            .iter()
            .filter(|typed| super::named_input(&driver, typed.name).as_deref() != Some(typed.value))
            .map(|typed| typed.name.to_owned())
            .collect();
        driver.quit();
        let wanted: Vec<String> = row.inputs.iter().map(|input| (*input).to_owned()).collect();
        let given: Vec<String> = row.typed.iter().map(|typed| typed.name.to_owned()).collect();
        names.sort();
        if !rows_missing.is_empty() || inputs != wanted || names != given || !misplaced.is_empty() {
            let way = row.way.as_str();
            let what = format!("inputs {inputs:?}, names {names:?}, on another number {misplaced:?}");
            faults.push(format!("{way} on {} corners: no name row {rows_missing:?}, {what}", row.corners));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The farthest under the field of the corner box the count of its set stands, points: the foot of the box is a row
/// or two under the field.
const FOOT_BELOW: f32 = 120.0;

/// A corner tool, the words its box counts its set in, and the field of its size.
struct FootCase {
    tool: Code,
    count: Key,
    field: Code,
}

/// The sides of the square a corner tool picks, the first by a click and the rest with Shift.
fn pick_sides(driver: &mut Driver, sides: &[Point2]) {
    for (place, side) in sides.iter().enumerate() {
        let at = driver.aim(&Aim::Sheet(*side)).expect("on screen");
        if place == 0 {
            driver.click(at).expect("a side");
        } else {
            driver.click_holding(at, egui::Modifiers::SHIFT).expect("a side with Shift");
        }
    }
    driver.settle().expect("settled");
}

/// Whether `words` stand under the size field `field` of the box of the tool in hand, beside it.
fn under_the_field(driver: &mut Driver, field: &Code, words: &str) -> bool {
    let caption = driver
        .harness()
        .held(|held| {
            held.shown_fields().iter().find(|spec| spec.key.code() == field).map(|spec| held.derived.field_words(spec))
        })
        .flatten()
        .map(|caption| driver.harness().say(&caption));
    let Some(size) = caption.and_then(|caption| driver.field_at_geometry(&caption)).and_then(|node| node.bounds) else {
        return false;
    };
    driver.widgets(words).iter().filter_map(|node| node.bounds).any(|said| {
        let below = said.top() - size.bottom();
        (0.0..FOOT_BELOW).contains(&below) && (said.center().x - size.center().x).abs() < FOOT_BELOW * 2.0
    })
}

/// THE BOX OF A CORNER SAYS AT ITS FOOT HOW MANY CORNERS ONE ENTER CUTS, as the released corner box did ("Corners in the
/// set: 1 (Enter rounds them all together)" under its size, `sk-corner-set-chamfer-n` for a chamfer), besides the plate:
/// with the fillet, then with the chamfer, the left and the bottom side of the square picked - the words of the count
/// stand twice, on the plate and under the size field of the box; the left side alone, a line that makes no corner yet:
/// the count is said nowhere, and no count of the values picked ("Selected: 1") stands at the foot instead. Red
/// before: the count stood on the plate only.
#[test]
fn the_corner_box_says_at_its_foot_how_many_corners_it_cuts() {
    let mut driver = start("corner-box-foot");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    chain(&mut driver, &SQUARE);
    let left = Point2 { x: 0.0, y: 25.0 };
    let bottom = Point2 { x: 20.0, y: 10.0 };
    let say = |driver: &Driver, key: Key, n: i64| {
        driver.harness().say(&qymcad_phrase::Phrase::new(key).with("n", qymcad_phrase::Arg::Count(n)))
    };
    let selected = say(&driver, key!("opt-selected-n"), 1);
    let mut faults = Vec::new();
    let cases = [
        FootCase { tool: code!("corner"), count: key!("sk-corner-set-n"), field: code!("radius") },
        FootCase { tool: code!("corner-chamfer"), count: key!("sk-corner-set-chamfer-n"), field: code!("size") },
    ];
    for FootCase { tool, count, field } in cases {
        let id = driver.tool("sketch", tool.clone()).expect("the corner tool");
        let one = say(&driver, count, 1);
        driver.take(&id).expect("taken");
        pick_sides(&mut driver, &[left, bottom]);
        let twice = driver.widgets(&one).len();
        if twice < 2 || !under_the_field(&mut driver, &field, &one) {
            faults.push(format!("{tool:?}, a corner: {one:?} drawn {twice} times, not under the size field"));
        }
        driver.put_down().expect("put down");
        driver.take(&id).expect("taken");
        pick_sides(&mut driver, &[left]);
        // one side is no corner: no count of corners stands; the bar counts the side the tool holds
        let counted = driver.widgets(&one).len();
        if counted > 0 || driver.widgets(&selected).is_empty() {
            faults.push(format!(
                "{tool:?}, one side alone: a count of corners drawn {counted} times, or no {selected:?}"
            ));
        }
        driver.put_down().expect("put down");
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE BOX OF "ROUND ALL CORNERS" SAYS AT ITS FOOT HOW MANY CORNERS IT ROUNDS, as the released box did ("Corners in the
/// set: 4 (Enter rounds them all together)" under "R of every corner"): the square drawn, the tool taken and a side
/// of the square clicked - the count of its four corners stands under the field of the radius. Red before: the box
/// held the radius alone.
#[test]
fn the_box_of_round_all_corners_says_how_many_corners_it_rounds() {
    let mut driver = start("fillet-all-foot");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    chain(&mut driver, &SQUARE);
    let id = driver.tool("sketch", code!("fillet-all")).expect("round all corners");
    driver.take(&id).expect("taken");
    pick_sides(&mut driver, &[Point2 { x: 0.0, y: 25.0 }]);
    let four = driver
        .harness()
        .say(&qymcad_phrase::Phrase::new(key!("sk-corner-set-n")).with("n", qymcad_phrase::Arg::Count(4)));
    let under = under_the_field(&mut driver, &code!("radius"), &four);
    driver.quit();
    assert!(under, "{four:?} under the radius of every corner");
}
