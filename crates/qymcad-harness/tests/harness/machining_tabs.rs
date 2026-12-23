//! THE TABS OF A CONTOUR, from the click: the switch on the bar shows their fields, Enter keeps them in the record as
//! typed, the contour reopened shows them again and the switch pressed off takes them out, each as one step.

use qymcad_cam::{OpTabs, OperationKind};
use qymcad_harness::{Driver, Fixture, RunEnds, RunOn};
use qymcad_phrase::key;
use qymcad_tool::{Aim, FieldKey, code};

use crate::machining::cam_operations;

/// The tabs of the one contour of the section.
fn tabs(driver: &Driver) -> Option<OpTabs> {
    let contours = cam_operations(driver, |kind| match kind {
        OperationKind::Contour(contour) => Some(contour.tabs),
        OperationKind::Pocket(_)
        | OperationKind::Flats(_)
        | OperationKind::Face(_)
        | OperationKind::Slot(_)
        | OperationKind::Drill(_)
        | OperationKind::Bore(_)
        | OperationKind::Thread(_)
        | OperationKind::Engrave(_)
        | OperationKind::VCarve(_)
        | OperationKind::Surface(_)
        | OperationKind::Chamfer(_) => None,
    });
    assert_eq!(contours.len(), 1, "one contour stands in the plan");
    contours[0]
}

#[test]
fn tabs_are_kept_as_typed_shown_again_and_taken_out_by_the_switch() {
    let mut driver = crate::start("machining-tabs");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("contour"), ends: RunEnds::InHand })
        .expect("Cut contour in hand");
    driver.press(key!("cam-contour-tabs")).expect("Tabs pressed");
    driver.settle().expect("settled");
    driver.type_field(&FieldKey::of(code!("depth")), "8").expect("the depth typed");
    driver.type_field(&FieldKey::of(code!("tab-count")), "3").expect("the count typed");
    driver.type_field(&FieldKey::of(code!("tab-width")), "5").expect("the width typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let kept = tabs(&driver).expect("the tabs are not kept");
    assert_eq!(kept.count, 3);
    assert!((kept.width.mm - 5.0).abs() < 1e-9 && kept.height == OpTabs::DEFAULT.height, "{kept:?}");
    let steps = driver.undo_steps().expect("the steps");
    let row = qymcad_harness::plan_row_words(&driver, key!("cam-plan-contour-row"), 1);
    driver.double_click_words(&row).expect("the contour reopened");
    driver.settle().expect("settled");
    driver.type_field(&FieldKey::of(code!("tab-height")), "2").expect("the fields of the tabs are shown again");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let changed = tabs(&driver).expect("the tabs are lost");
    assert_eq!(changed.count, 3, "the count is lost by a change of the height");
    assert!((changed.height.mm - 2.0).abs() < 1e-9, "{changed:?}");
    driver.double_click_words(&row).expect("the contour reopened");
    driver.settle().expect("settled");
    driver.press(key!("cam-contour-tabs")).expect("Tabs pressed off");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    assert_eq!(tabs(&driver), None, "the switch off leaves the tabs");
    assert_eq!(driver.undo_steps().expect("the steps"), steps + 2, "each change is one step");
    driver.quit();
}
