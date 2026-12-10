//! THE ROUNDING OF TWO DISTANCES THROUGH THE WINDOW: the fillet taken, its way "Two distances" chosen on the bar, the
//! corner clicked, the two distances typed - the corner rounded by the arc of an ellipse touching each side at its own
//! distance; the arc double-clicked opens the fillet on it, and the second distance typed again moves its end alone.

use qymcad_harness::Fixture;
use qymcad_math::Point2;
use qymcad_tool::{Aim, ChoiceKey, FieldKey, ModeIs, ModeKey, code};

use super::line_ends;
use crate::start;

/// Whether an end of a line of the open sketch stands at `at`.
fn an_end_at(ends: &[[Point2; 2]], at: Point2) -> bool {
    ends.iter().flatten().any(|end| end.distance(at) < 1e-6)
}

/// A CORNER IS ROUNDED BY TWO DISTANCES AND THE ARC REOPENED SIZES THEM: the corner of [`Fixture::CornerInSketch`]
/// rounded "Two distances" 20 along X and 12 up - the sides end at (20, 0) and (0, 12); the arc of the ellipse
/// double-clicked off its middle, 15 typed as the second distance and Enter - the side up ends at (0, 15), the one along
/// X still at (20, 0). Reported behaviour: the rounding of the sketch had no way of two distances.
#[test]
fn a_corner_is_rounded_by_two_distances_and_its_arc_reopened_sizes_them() {
    let mut driver = start("corner-two-distances");
    Fixture::CornerInSketch.build(&mut driver).expect("a corner");
    let tool = driver.tool("sketch", code!("corner")).expect("the fillet");
    driver.take(&tool).expect("taken");
    let way = ModeIs { group: ModeKey::of(code!("fillet-by")), choice: ChoiceKey::of(code!("two-distances")) };
    driver.set_mode(&way).expect("two distances on the bar");
    driver.click_aim(&Aim::Sheet(Point2 { x: 2.0, y: 0.0 })).expect("the corner clicked");
    driver.type_field(&FieldKey::of(code!("first")), "20").expect("the first distance");
    driver.type_field(&FieldKey::of(code!("second")), "12").expect("the second distance");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let cut = line_ends(&mut driver);
    // a point of the arc clear of the dimension of 12 beside its middle: (20 - 20 sin s, 12 - 12 cos s) at s = 0.6 rad
    let sin = 0.6_f64.sin();
    let cos = 0.6_f64.cos();
    let on_arc = driver.aim(&Aim::Sheet(Point2 { x: 20.0 - 20.0 * sin, y: 12.0 - 12.0 * cos })).expect("on screen");
    driver.double_click(on_arc).expect("a double click on the arc");
    let typed = driver.type_field(&FieldKey::of(code!("second")), "15");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let sized = line_ends(&mut driver);
    driver.quit();
    assert!(
        an_end_at(&cut, Point2 { x: 20.0, y: 0.0 }) && an_end_at(&cut, Point2 { x: 0.0, y: 12.0 }),
        "rounded 20 and 12: the sides end at {cut:?}"
    );
    assert!(typed.is_ok(), "the second distance typed in the fillet the double click opened");
    assert!(
        an_end_at(&sized, Point2 { x: 20.0, y: 0.0 }) && an_end_at(&sized, Point2 { x: 0.0, y: 15.0 }),
        "the second distance 15: the sides end at {sized:?}"
    );
}

/// A LEG OF A ROUNDING OF TWO DISTANCES GIVEN BY A FORMULA COMES BACK AS THE FORMULA: the corner rounded "Two
/// distances", the first typed `10*2` and the second 12; the arc double-clicked - the first distance holds the formula
/// `10*2`, not the number it stands at, as the second holds 12. Reported behaviour: the legs of a rounding of two
/// distances reopened as plain numbers, a name or a formula given to one lost.
#[test]
fn a_leg_of_a_rounding_of_two_distances_given_by_a_formula_comes_back_as_the_formula() {
    let mut driver = start("corner-two-formula");
    Fixture::CornerInSketch.build(&mut driver).expect("a corner");
    let tool = driver.tool("sketch", code!("corner")).expect("the fillet");
    driver.take(&tool).expect("taken");
    let way = ModeIs { group: ModeKey::of(code!("fillet-by")), choice: ChoiceKey::of(code!("two-distances")) };
    driver.set_mode(&way).expect("two distances on the bar");
    driver.click_aim(&Aim::Sheet(Point2 { x: 2.0, y: 0.0 })).expect("the corner clicked");
    driver.type_field(&FieldKey::of(code!("first")), "10*2").expect("the first distance by a formula");
    driver.type_field(&FieldKey::of(code!("second")), "12").expect("the second distance");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let sin = 0.6_f64.sin();
    let cos = 0.6_f64.cos();
    let on_arc = driver.aim(&Aim::Sheet(Point2 { x: 20.0 - 20.0 * sin, y: 12.0 - 12.0 * cos })).expect("on screen");
    driver.double_click(on_arc).expect("a double click on the arc");
    let first = FieldKey::of(code!("first"));
    let held = driver.harness().held(|tool| tool.state.input(&first).cloned()).flatten();
    driver.quit();
    let formula = matches!(&held, Some(qymcad_doc::ValueInput::Formula(f)) if f.text().replace(' ', "") == "10*2");
    assert!(formula, "the first distance reopened holds {held:?}, not the formula 10*2");
}
