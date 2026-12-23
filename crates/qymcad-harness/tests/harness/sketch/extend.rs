//! THE EXTENSION OF A CURVE: the curve taken by a first click is held, the preview follows the pointer, and a second
//! click past its end lengthens it to the next curve that way and lets it go, one undo step "Extend"; Esc with a curve
//! held lets it go and keeps the tool.

use qymcad_harness::{Driver, Fixture};
use qymcad_math::{Point2, tol};
use qymcad_raster::{Dash, Overlay, OverlayRole};
use qymcad_tool::{Aim, Lit, SwitchIs, SwitchKey, code};

use super::{chain, line_ends};
use crate::start;

/// The line of the fixture that stops at x = 20 short of the line across its way at x = 30: its far end along X.
fn reach(driver: &mut Driver) -> Option<f64> {
    line_ends(driver).into_iter().filter(|[a, b]| (a.y - b.y).abs() < 1e-9).map(|[a, b]| a.x.max(b.x)).reduce(f64::max)
}

#[test]
fn a_curve_held_by_a_first_click_is_lengthened_by_a_second_past_its_end() {
    let mut driver = start("extend-by-two-clicks");
    Fixture::LineShortOfLine.build(&mut driver).expect("the two lines");
    let before = reach(&mut driver);
    let undo = crate::undo_steps(&driver);
    let tool = driver.tool("sketch", code!("extend")).expect("extend");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 18.0, y: 0.0 })).expect("the line taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 25.0, y: 3.0 })).expect("past its end");
    driver.settle().expect("settled");
    let after = reach(&mut driver);
    let steps = crate::undo_steps(&driver) - undo;
    let held = driver.values_held();
    assert_eq!(before, Some(20.0), "the fixture's line stops at x = 20");
    assert!(after.is_some_and(|x| (x - 30.0).abs() < 1e-6), "the line reaches {after:?}, not the line at x = 30");
    assert_eq!(steps, 1, "the extension is not one undo step");
    assert_eq!(held, Some(0), "the tool still holds a curve after the extension");
    driver.quit();
}

#[test]
fn esc_with_a_curve_held_lets_it_go_and_keeps_the_tool() {
    let mut driver = start("extend-esc");
    Fixture::LineShortOfLine.build(&mut driver).expect("the two lines");
    let tool = driver.tool("sketch", code!("extend")).expect("extend");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 18.0, y: 0.0 })).expect("the line taken");
    let held = |driver: &Driver| driver.values_held();
    assert_eq!(held(&driver), Some(1), "the first click holds no curve");
    driver.escape().expect("Esc");
    assert_eq!(driver.tool_in_hand(), Some(tool), "Esc with a curve held put the tool down");
    assert_eq!(held(&driver), Some(0), "Esc did not let the curve go");
    assert_eq!(reach(&mut driver), Some(20.0), "Esc lengthened the line");
    driver.quit();
}

/// The ends along X of the line of the fixture along y = 0, the lower first.
fn span(driver: &mut Driver) -> Option<[f64; 2]> {
    line_ends(driver)
        .into_iter()
        .find(|[a, b]| a.y.abs() < 1e-9 && b.y.abs() < 1e-9)
        .map(|[a, b]| [a.x.min(b.x), a.x.max(b.x)])
}

/// Whether `got` runs from `want[0]` to `want[1]` along X.
fn runs(got: Option<[f64; 2]>, want: [f64; 2]) -> bool {
    got.is_some_and(|[low, high]| (low - want[0]).abs() < 1e-6 && (high - want[1]).abs() < 1e-6)
}

/// The fixture with an upright line from (`x`, -5) to (`x`, 8) added for each of `across`.
fn short_line_and(driver: &mut Driver, across: &[f64]) {
    Fixture::LineShortOfLine.build(driver).expect("the two lines");
    for x in across {
        chain(driver, &[Point2 { x: *x, y: -5.0 }, Point2 { x: *x, y: 8.0 }]);
    }
}

/// ENTER LENGTHENS THE CURVE AS ITS PREVIEW AT THE POINTER SHOWS: the line selected before the tool is held, the
/// pointer rests past its end and Enter lengthens it to the nearest curve that way, the line at x = 30.
#[test]
fn enter_lengthens_the_curve_held_toward_the_pointer() {
    let mut driver = start("extend-by-enter");
    short_line_and(&mut driver, &[40.0]);
    driver.select(&[Aim::Sheet(Point2 { x: 10.0, y: 0.0 })]).expect("the line selected");
    let tool = driver.tool("sketch", code!("extend")).expect("extend");
    driver.take(&tool).expect("taken");
    let past = driver.aim(&Aim::Sheet(Point2 { x: 25.0, y: 1.0 })).expect("on screen");
    driver.rest_over(past);
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let got = span(&mut driver);
    assert!(runs(got, [0.0, 30.0]), "Enter lengthened the line to {got:?}, not to the line at x = 30");
    driver.quit();
}

/// BOTH SIDES LENGTHEN EACH END TO ITS OWN, A SIDE MEETING NOTHING STAYS, AND TAKING THE CURVE LENGTHENS NOTHING: with
/// "Both sides" on, a click takes the line and holds it as without the switch, and Enter lengthens both ends - to
/// x = -40 and x = 30 with a line across at -40, to 0 and 30 without.
#[test]
fn both_sides_lengthen_each_end_on_enter_after_the_click_that_takes_the_curve() {
    let mut wrong = Vec::new();
    for (across, want) in [(&[-40.0][..], [-40.0, 30.0]), (&[][..], [0.0, 30.0])] {
        let mut driver = start("extend-both-sides");
        short_line_and(&mut driver, across);
        let tool = driver.tool("sketch", code!("extend")).expect("extend");
        driver.take(&tool).expect("taken");
        driver
            .set_switch(&SwitchIs { key: SwitchKey::of(code!("extend-both")), is: Lit::On })
            .expect("both sides switched on");
        driver.click_aim(&Aim::Sheet(Point2 { x: 14.0, y: 0.0 })).expect("the line taken");
        driver.settle().expect("settled");
        let taken = span(&mut driver);
        if !runs(taken, [0.0, 20.0]) {
            wrong.push(format!("across at {across:?}: the click that took the line lengthened it to {taken:?}"));
        }
        let aside = driver.aim(&Aim::Sheet(Point2 { x: 10.0, y: 12.0 })).expect("on screen");
        driver.rest_over(aside);
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let got = span(&mut driver);
        if !runs(got, want) {
            wrong.push(format!("across at {across:?}: Enter lengthened the line to {got:?}, wanted {want:?}"));
        }
        driver.quit();
    }
    assert!(wrong.is_empty(), "both sides:\n{}", wrong.join("\n"));
}

/// THE PREVIEW OF A CURVE HELD IS THE CURVE AS IT WILL RUN, DASHED: with the line held and the pointer resting past
/// its end, what follows the pointer holds a dashed line in the colour of what is added from the start of the line to
/// x = 30, where the end lands.
#[test]
fn the_preview_of_a_curve_held_is_the_curve_as_it_will_run_dashed() {
    let mut driver = start("extend-preview");
    Fixture::LineShortOfLine.build(&mut driver).expect("the two lines");
    let tool = driver.tool("sketch", code!("extend")).expect("extend");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 14.0, y: 0.0 })).expect("the line taken");
    let past = driver.aim(&Aim::Sheet(Point2 { x: 25.0, y: 1.0 })).expect("on screen");
    driver.rest_over(past);
    let dashed: Vec<[f64; 2]> = driver
        .harness()
        .held(|tool| {
            let Some(ghost) = tool.follow.ghost() else { return Vec::new() };
            ghost
                .items
                .iter()
                .filter_map(|item| {
                    let (Overlay::Lines { role: OverlayRole::Add, stroke, .. }
                    | Overlay::Curves { role: OverlayRole::Add, stroke, .. }) = item
                    else {
                        return None;
                    };
                    let points = item.line_points(tol::SAG_MAX)?;
                    let xs = points.iter().map(|p| p.x);
                    matches!(stroke.dash, Dash::Dashed { .. })
                        .then(|| [xs.clone().fold(f64::INFINITY, f64::min), xs.fold(f64::NEG_INFINITY, f64::max)])
                })
                .collect()
        })
        .unwrap_or_default();
    let reaches = dashed.iter().any(|[low, high]| low.abs() < 1e-6 && (high - 30.0).abs() < 1e-6);
    assert!(reaches, "no dashed line of the line as it will run, from 0 to 30: {dashed:?}");
    driver.quit();
}

/// THE CURVE CLICKED IS WHERE THE CURVE HELD GOES, PAST A NEARER ONE: with uprights at x = 30 and x = 40 across the way
/// of the line from (0, 0) to (20, 0), the line held and a click on the upright at x = 40 lengthen it to x = 40, the
/// curve under the pointer, not to the nearer one at x = 30.
#[test]
fn a_curve_held_goes_to_the_curve_clicked_past_a_nearer_one() {
    let mut driver = start("extend-to-the-curve-clicked");
    short_line_and(&mut driver, &[40.0]);
    let tool = driver.tool("sketch", code!("extend")).expect("extend");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 14.0, y: 0.0 })).expect("the line taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 40.0, y: 3.0 })).expect("the upright at x = 40 clicked");
    driver.settle().expect("settled");
    let got = span(&mut driver);
    driver.quit();
    assert!(runs(got, [0.0, 40.0]), "the line clicked to the upright at x = 40 runs {got:?}");
}
