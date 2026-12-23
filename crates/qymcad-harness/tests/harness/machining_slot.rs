//! A LINE OF A SKETCH THAT DOES NOT CLOSE, CUT ALONG AND BESIDE, from the click: "Cut slot" takes the line, offers a
//! depth half the cutter under it and says nothing of going into the part it is drawn on; reopened, it keeps what was
//! typed. "Cut contour" runs on the left of the line, with "Inside" on its right; "Clear pocket" refuses it in words.

use qymcad_cam::{ContourSide, SlotRecord};
use qymcad_harness::{Driver, Fixture, run_on_line};
use qymcad_math::{Length, Point3};
use qymcad_phrase::key;
use qymcad_tool::{FieldKey, code};

use crate::machining::{contours, enter, reopened, slots};
use crate::machining_engrave::path_pixels;
use crate::machining_entry::{Chosen, choose};

/// A place of the line of the sketch on the top of the block.
const ON_THE_LINE: Point3 = Point3 { x: 15.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height };

/// How far, in points of the screen seen from above, the foot of the arrow of the tool in hand stands off the upright
/// through `at`: the arrow stands at the bottom of the cut, a few millimetres under the line.
fn arrow_off(driver: &mut Driver, at: Point3) -> f32 {
    use qymcad_pick::HitLayout as _;
    let handles = crate::laid_handles(driver).expect("the tool shows its handles");
    let feet: Vec<_> =
        handles.elements().iter().filter_map(|one| handles.foot(one.id)).map(qymcad_ui::pos_of).collect();
    let mut under = |down: f64| driver.on_screen(Point3 { z: at.z - down, ..at }).expect("the line is in view");
    let upright = [under(0.0), under(1.0), under(2.0), under(3.0)];
    let gaps = feet.iter().flat_map(|foot| upright.iter().map(|place| foot.distance(*place)));
    gaps.fold(f32::INFINITY, f32::min)
}

#[test]
fn a_slot_runs_along_a_line_half_the_cutter_deep_and_keeps_what_was_typed_when_reopened() {
    let mut driver = crate::start("machining-slot");
    Fixture::LinedBlockOnSetup.build(&mut driver).expect("the block with a line on its setup");
    let steps = driver.undo_steps().expect("the steps");
    let before = path_pixels(&mut driver);
    run_on_line(&mut driver, code!("slot"), ON_THE_LINE).expect("Cut slot taken and the line clicked");
    let drawn = path_pixels(&mut driver);
    assert!(drawn > before + 20, "the path of the slot is not drawn before Enter: {drawn} pixels, {before} before");
    let off = arrow_off(&mut driver, ON_THE_LINE);
    assert!(off < 6.0, "the arrow of the depth stands {off} points off the middle of the line");
    driver.type_field(&FieldKey::of(code!("overcut")), "0.4").expect("the overcut typed");
    driver.type_field(&FieldKey::of(code!("slot-width")), "9").expect("the width typed");
    enter(&mut driver);
    let made = slots(&driver);
    assert_eq!(made.len(), 1, "one slot is made");
    assert!((made[0].heights.bottom.offset.mm + 3.0).abs() < 1e-9, "not half of 6 mm deep: {:?}", made[0].heights);
    assert!((made[0].overcut.mm - 0.4).abs() < 1e-9, "{:?}", made[0].overcut);
    assert!(made[0].width.is_some_and(|width| (width.mm - 9.0).abs() < 1e-9), "{:?}", made[0].width);
    assert_eq!(driver.undo_steps().expect("the steps"), steps + 1, "the slot is not one step");
    reopened(&mut driver, key!("cam-plan-slot-row"));
    driver.type_field(&FieldKey::of(code!("step-down")), "1").expect("the step typed");
    enter(&mut driver);
    let changed = slots(&driver);
    assert_eq!(changed, vec![SlotRecord { step_down: Length::mm(1.0), ..made[0].clone() }], "a change loses the rest");
    // the width of the cutter typed: the slot is of one pass again, as wide as its cutter whichever that is
    reopened(&mut driver, key!("cam-plan-slot-row"));
    driver.type_field(&FieldKey::of(code!("slot-width")), "6").expect("the width typed");
    enter(&mut driver);
    assert_eq!(slots(&driver)[0].width, None, "a slot as wide as its cutter keeps a width of its own");
    driver.quit();
}

#[test]
fn a_contour_runs_beside_a_line_on_the_side_chosen_and_a_pocket_refuses_it_in_words() {
    let mut driver = crate::start("machining-slot-beside");
    Fixture::LinedBlockOnSetup.build(&mut driver).expect("the block with a line on its setup");
    let sides = |driver: &Driver| contours(driver).into_iter().map(|contour| contour.side).collect::<Vec<_>>();
    let before = path_pixels(&mut driver);
    run_on_line(&mut driver, code!("contour"), ON_THE_LINE).expect("Cut contour taken and the line clicked");
    driver.type_field(&FieldKey::of(code!("depth")), "8").expect("the depth typed");
    driver.settle().expect("settled");
    let drawn = path_pixels(&mut driver);
    assert!(drawn > before + 20, "the path beside the line is not drawn: {drawn} pixels, {before} before");
    enter(&mut driver);
    assert_eq!(sides(&driver), vec![ContourSide::Outside]);
    reopened(&mut driver, key!("cam-plan-contour-row"));
    choose(&mut driver, Chosen { group: code!("side"), choice: code!("inside") });
    enter(&mut driver);
    assert_eq!(sides(&driver), vec![ContourSide::Inside]);
    while driver.tool_in_hand().is_some() {
        driver.escape().expect("Esc");
        driver.settle().expect("settled");
    }
    run_on_line(&mut driver, code!("pocket"), ON_THE_LINE).expect("Clear pocket taken and the line clicked");
    let says = driver.say(key!("cam-curves-open"));
    assert!(!driver.widgets(&says).is_empty(), "a pocket on an open line says nothing");
    driver.quit();
}
