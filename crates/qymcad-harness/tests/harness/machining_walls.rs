//! THE WALLS OF A CONTOUR, OF A POCKET AND OF A BORING, from the click: the stock, the finishing pass, the overcut and
//! the way of milling typed in the box are kept in the record, stand in the box again when the operation is reopened,
//! and a change of one of them leaves the rest as they were.

use qymcad_cam::{ContourRecord, PocketRecord};
use qymcad_harness::{Driver, Fixture, RunEnds, RunOn};
use qymcad_phrase::key;
use qymcad_tool::{Aim, Code, code};
use qymcad_toolpath::Direction;

use crate::machining::{contours, enter, pockets, reopened, the_one};

/// A field and what is typed in it.
struct Typed {
    field: Code,
    text: &'static str,
}

/// Types `fields` in turn.
fn type_in(driver: &mut Driver, fields: &[Typed]) {
    for Typed { field, text } in fields {
        crate::machining_entry::put(driver, field, text);
    }
}

#[test]
fn the_walls_of_a_contour_are_kept_as_typed_and_shown_again() {
    let mut driver = crate::start("machining-walls-contour");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("contour"), ends: RunEnds::InHand })
        .expect("Cut contour in hand");
    driver.press(key!("cam-finishing")).expect("Finishing pass pressed");
    driver.press(key!("cam-conventional")).expect("Conventional pressed");
    driver.settle().expect("settled");
    type_in(
        &mut driver,
        &[
            Typed { field: code!("depth"), text: "8" },
            Typed { field: code!("stock-to-leave"), text: "0.3" },
            Typed { field: code!("finish-stock"), text: "0.4" },
            Typed { field: code!("overcut"), text: "0.5" },
        ],
    );
    enter(&mut driver);
    let made = the_one(contours(&driver));
    let near = |one: f64, other: f64| (one - other).abs() < 1e-9;
    assert!(near(made.stock_to_leave.mm, 0.3) && near(made.overcut.mm, 0.5), "{made:?}");
    assert!(made.finish.is_some_and(|finish| near(finish.mm, 0.4)), "{:?}", made.finish);
    assert_eq!(made.direction, Direction::Conventional);

    // one value changed: every other stays, the depth with it
    reopened(&mut driver, key!("cam-plan-contour-row"));
    type_in(&mut driver, &[Typed { field: code!("overcut"), text: "0" }]);
    enter(&mut driver);
    let changed = the_one(contours(&driver));
    assert_eq!(changed, ContourRecord { overcut: qymcad_math::Length::mm(0.0), ..made });

    // the switches off take the finishing pass out and turn the cut round
    reopened(&mut driver, key!("cam-plan-contour-row"));
    driver.press(key!("cam-finishing")).expect("Finishing pass pressed off");
    driver.press(key!("cam-conventional")).expect("Conventional pressed off");
    enter(&mut driver);
    let climb = the_one(contours(&driver));
    assert_eq!(climb, ContourRecord { finish: None, direction: Direction::Climb, ..changed });
    driver.quit();
}

/// The borings the section holds.
fn borings(driver: &Driver) -> Vec<qymcad_cam::BoreRecord> {
    use qymcad_cam::OperationKind::Bore;
    crate::machining::cam_operations(driver, |kind| if let Bore(one) = kind { Some(one.clone()) } else { None })
}

#[test]
fn the_finishing_pass_of_a_boring_is_kept_as_typed_and_shown_again() {
    let mut driver = crate::start("machining-walls-boring");
    Fixture::HoleBlockOnSetup.build(&mut driver).expect("the block with a hole on its setup");
    let rim = Aim::Edge(qymcad_math::Point3 { x: 20.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height });
    qymcad_harness::run_on(&mut driver, RunOn { aim: &rim, command: code!("bore"), ends: RunEnds::InHand })
        .expect("Bore in hand");
    driver.press(key!("cam-finishing")).expect("Finishing pass pressed");
    driver.settle().expect("settled");
    type_in(&mut driver, &[Typed { field: code!("finish-stock"), text: "0.4" }]);
    enter(&mut driver);
    let made = the_one(borings(&driver));
    assert!(made.finish.is_some_and(|finish| (finish.mm - 0.4).abs() < 1e-9), "{:?}", made.finish);

    // the pitch changed: the finishing pass stays as it was
    reopened(&mut driver, key!("cam-plan-bore-row"));
    type_in(&mut driver, &[Typed { field: code!("pitch"), text: "0.5" }]);
    enter(&mut driver);
    let changed = the_one(borings(&driver));
    assert_eq!(changed, qymcad_cam::BoreRecord { pitch: qymcad_math::Length::mm(0.5), ..made });

    reopened(&mut driver, key!("cam-plan-bore-row"));
    driver.press(key!("cam-finishing")).expect("Finishing pass pressed off");
    enter(&mut driver);
    assert_eq!(the_one(borings(&driver)), qymcad_cam::BoreRecord { finish: None, ..changed });
    driver.quit();
}

#[test]
fn the_walls_of_a_pocket_are_kept_as_typed_and_shown_again() {
    let mut driver = crate::start("machining-walls-pocket");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("pocket"), ends: RunEnds::InHand })
        .expect("Clear pocket in hand");
    driver.press(key!("cam-finishing")).expect("Finishing pass pressed");
    driver.press(key!("cam-conventional")).expect("Conventional pressed");
    driver.settle().expect("settled");
    type_in(
        &mut driver,
        &[
            Typed { field: code!("depth"), text: "4" },
            Typed { field: code!("stock-to-leave"), text: "0.3" },
            Typed { field: code!("finish-stock"), text: "0.4" },
        ],
    );
    enter(&mut driver);
    let made = the_one(pockets(&driver));
    assert!((made.stock_to_leave.mm - 0.3).abs() < 1e-9, "{made:?}");
    assert!(made.finish.is_some_and(|finish| (finish.mm - 0.4).abs() < 1e-9), "{:?}", made.finish);
    assert_eq!(made.direction, Direction::Conventional);
    reopened(&mut driver, key!("cam-plan-pocket-row"));
    type_in(&mut driver, &[Typed { field: code!("stepover"), text: "2" }]);
    enter(&mut driver);
    let changed = the_one(pockets(&driver));
    assert_eq!(changed, PocketRecord { stepover: qymcad_math::Length::mm(2.0), ..made }, "a change loses the rest");
    driver.quit();
}

/// THE PASSES ASIDE OF A CONTOUR, from the click: chosen in the box with the stepover typed they are kept in the record
/// and stand in the box again when the contour is reopened; one pass chosen again takes them out.
#[test]
fn the_passes_aside_of_a_contour_are_chosen_kept_and_taken_out() {
    let aside = |choice| crate::machining_entry::Chosen { group: code!("aside"), choice };
    let mut driver = crate::start("machining-walls-aside");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("contour"), ends: RunEnds::InHand })
        .expect("Cut contour in hand");
    crate::machining_entry::choose(&mut driver, aside(code!("stock-edge")));
    type_in(&mut driver, &[Typed { field: code!("stepover"), text: "2" }]);
    enter(&mut driver);
    let made = the_one(contours(&driver));
    reopened(&mut driver, key!("cam-plan-contour-row"));
    type_in(&mut driver, &[Typed { field: code!("overcut"), text: "0.5" }]);
    enter(&mut driver);
    let changed = the_one(contours(&driver));
    reopened(&mut driver, key!("cam-plan-contour-row"));
    crate::machining_entry::choose(&mut driver, aside(code!("one")));
    enter(&mut driver);
    let one = the_one(contours(&driver));
    driver.quit();
    assert_eq!(made.aside, Some(qymcad_math::Length::mm(2.0)), "the passes aside are not kept");
    assert_eq!(changed, ContourRecord { overcut: qymcad_math::Length::mm(0.5), ..made }, "a change loses the rest");
    assert_eq!(one, ContourRecord { aside: None, ..changed }, "one pass chosen again is not kept");
}
