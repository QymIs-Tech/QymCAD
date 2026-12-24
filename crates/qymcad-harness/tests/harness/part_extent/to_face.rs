//! A cut of several contours up to a face or a plane: taken with the sketch selected or with nothing selected, the
//! contours and the target picked in one view, the target let go and picked again.

use super::lost::block_with_two_squares_on_top;
use super::{Aim, ChoiceKey, ModeKey, Point3, code, preview_volume, refusals, sketches, solid_volume};

/// How the extrusion is taken.
#[derive(Clone, Copy, Debug)]
enum Taken {
    /// With the sketch of the two squares selected in the tree.
    SketchSelected,
    /// With nothing selected: both squares clicked.
    NothingSelected,
}

/// The block 40 x 30 x 10 less the two squares 5 x 5 cut right through it, mm^3.
const CUT_THROUGH: f64 = 12000.0 - 2.0 * 25.0 * 10.0;

/// A CUT OF SEVERAL CONTOURS REACHES THE FACE PICKED: two squares on the top of the block, the extrusion taken with
/// the sketch selected or with nothing selected, both squares in the profile, cut "up to a face" and the base plane XY
/// clicked - the preview and the cut applied leave the block less both squares right through it. Reported behaviour:
/// up to a face, or along a face, refused when several closed contours were picked rather than one.
#[test]
fn a_cut_of_several_contours_reaches_the_face_picked() {
    let mut faults = Vec::new();
    for taken in [Taken::SketchSelected, Taken::NothingSelected] {
        let mut driver = block_with_two_squares_on_top(&format!("to-face-several-{taken:?}"));
        match taken {
            Taken::SketchSelected => {
                let squares = *sketches(&driver).last().expect("the sketch on the top");
                driver.select_row(squares).expect("the sketch selected");
            }
            Taken::NothingSelected => driver.clear_selection().expect("nothing selected"),
        }
        let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
        driver.take(&extrude).expect("the extrusion taken");
        driver.settle().expect("settled");
        let mode = |group, choice: &str| qymcad_tool::ModeIs {
            group: ModeKey::of(group),
            choice: ChoiceKey::of(qymcad_tool::Code::new(choice).expect("a code")),
        };
        driver.set_mode(&mode(code!("combine"), "cut")).expect("the cut chosen");
        driver.set_mode(&mode(code!("extent"), "to-face")).expect("up to a face");
        driver.settle().expect("settled");
        let held = |driver: &qymcad_harness::Driver| {
            driver.harness().held(|tool| tool.state.values(&qymcad_tool::SlotKey::of(code!("profiles"))).len())
        };
        for x in [7.5, 17.5] {
            if held(&driver) == Some(2) {
                break;
            }
            let _clicked = driver.click_aim(&Aim::Face(Point3 { x, y: 7.5, z: 10.0 }));
            driver.settle().expect("settled");
        }
        let before = refusals(&driver).len();
        let picked = driver.click_past_box(&crate::part_profile::PLANE_XY).is_ok();
        driver.settle().expect("settled");
        let previewed = preview_volume(&driver);
        let applied = driver.enter().and_then(|()| driver.settle()).is_ok();
        let refused: Vec<String> = refusals(&driver).into_iter().skip(before).collect();
        let left = solid_volume(&mut driver);
        let profiles = held(&driver);
        driver.quit();
        let near = |volume: Option<f64>| volume.is_some_and(|v| (v - CUT_THROUGH).abs() < CUT_THROUGH * 0.001);
        if !picked || !near(previewed) || !applied || !near(left) || !refused.is_empty() {
            faults.push(format!(
                "{taken:?}: picked {picked}, preview {previewed:?}, applied {applied}, left {left:?}, refused \
                 {refused:?}, profiles after {profiles:?}, wanted {CUT_THROUGH}"
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// What is done with the target of a cut up to a face once it is picked.
#[derive(Clone, Copy, Debug)]
enum Then {
    /// Esc pressed once.
    Esc,
    /// The base plane XY clicked again.
    ClickedAgain,
    /// Another base plane clicked, beside the block.
    Another,
    /// Another base plane clicked with Shift held: refused, only faces of one body are added.
    ShiftPlane,
    /// The front face of the block clicked in place of XY, then its right side with Shift held: both held.
    ShiftFaces,
}

/// How many profiles and targets the tool in hand holds; `None` with no tool in hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Held {
    profiles: Option<usize>,
    face: Option<usize>,
}

/// What the tool in hand holds now.
fn held_now(driver: &qymcad_harness::Driver) -> Held {
    let count = |slot| driver.harness().held(|tool| tool.state.values(&qymcad_tool::SlotKey::of(slot)).len());
    Held { profiles: count(code!("profiles")), face: count(code!("face")) }
}

/// THE TARGET OF A CUT UP TO A FACE IS LET GO OR REPLACED, AND ESC RESETS AT ONCE: the two squares on the block picked,
/// cut up to the base plane XY clicked; then one Esc lets every pick go and leaves the tool in hand; XY clicked again
/// lets the target go and keeps the squares; another base plane clicked takes the place of XY, and clicked with Shift
/// held is refused, a plane being no face; the front face of the block clicked takes the place of XY and its right
/// side clicked with Shift is added beside it. Reported behaviour: up to a face or along it, Esc did not reset the
/// tool, and the face picked could be neither let go nor replaced; no second face could be added.
#[test]
fn the_target_of_a_cut_up_to_a_face_is_let_go_or_replaced_and_esc_resets_at_once() {
    let mut faults = Vec::new();
    for then in [Then::Esc, Then::ClickedAgain, Then::Another, Then::ShiftPlane, Then::ShiftFaces] {
        let mut driver = block_with_two_squares_on_top(&format!("to-face-target-{then:?}"));
        driver.clear_selection().expect("nothing selected");
        let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
        driver.take(&extrude).expect("the extrusion taken");
        driver.settle().expect("settled");
        let mode = |group, choice: &str| qymcad_tool::ModeIs {
            group: ModeKey::of(group),
            choice: ChoiceKey::of(qymcad_tool::Code::new(choice).expect("a code")),
        };
        driver.set_mode(&mode(code!("combine"), "cut")).expect("the cut chosen");
        driver.set_mode(&mode(code!("extent"), "to-face")).expect("up to a face");
        driver.settle().expect("settled");
        for x in [7.5, 17.5] {
            driver.click_aim(&Aim::Face(Point3 { x, y: 7.5, z: 10.0 })).expect("a square taken");
            driver.settle().expect("settled");
        }
        driver.click_aim(&crate::part_profile::PLANE_XY).expect("XY clicked");
        driver.settle().expect("settled");
        let picked = held_now(&driver);
        if picked != (Held { profiles: Some(2), face: Some(1) }) {
            faults.push(format!("{then:?}: GUARD squares and target picked: {picked:?}"));
            driver.quit();
            continue;
        }
        let wanted = match then {
            Then::Esc => {
                driver.escape().expect("Esc");
                Held { profiles: Some(0), face: Some(0) }
            }
            Then::ClickedAgain => {
                driver.click_aim(&crate::part_profile::PLANE_XY).expect("XY clicked again");
                Held { profiles: Some(2), face: Some(0) }
            }
            Then::Another => {
                // a base plane beside the block, where no square stands in front of it on the screen
                driver.click_aim(&Aim::Space(Point3 { x: -15.0, y: 0.0, z: 15.0 })).expect("a base plane clicked");
                Held { profiles: Some(2), face: Some(1) }
            }
            Then::ShiftPlane => {
                let beside = driver.aim(&Aim::Space(Point3 { x: -15.0, y: 0.0, z: 15.0 })).expect("on screen");
                driver.click_holding(beside, egui::Modifiers::SHIFT).expect("a base plane clicked with Shift");
                Held { profiles: Some(2), face: Some(1) }
            }
            Then::ShiftFaces => {
                driver.click_aim(&Aim::Face(Point3 { x: 20.0, y: 0.0, z: 5.0 })).expect("the front in place of XY");
                driver.settle().expect("settled");
                let side = driver.aim(&Aim::Face(Point3 { x: 40.0, y: 15.0, z: 5.0 })).expect("on screen");
                driver.click_holding(side, egui::Modifiers::SHIFT).expect("the right side added");
                Held { profiles: Some(2), face: Some(2) }
            }
        };
        driver.settle().expect("settled");
        let now = held_now(&driver);
        let target = driver.harness().held(|tool| {
            tool.state.values(&qymcad_tool::SlotKey::of(code!("face"))).first().map(|value| format!("{value:?}"))
        });
        let replaced = !matches!(then, Then::Another) || target.flatten().is_some_and(|t| !t.contains("Xy"));
        if now != wanted || !replaced {
            faults.push(format!("{then:?}: held {now:?}, wanted {wanted:?}, the target replaced {replaced}"));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
