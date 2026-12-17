//! THE WALLS OF A CONTOUR AND OF A POCKET, from the click: the stock, the finishing pass, the overcut and the way of
//! milling typed in the box are kept in the record, stand in the box again when the operation is reopened, and a
//! change of one of them leaves the rest as they were.

use qymcad_cam::{ContourRecord, PocketRecord};
use qymcad_harness::{Driver, Fixture, RunEnds, RunOn};
use qymcad_phrase::key;
use qymcad_tool::{Aim, Code, FieldKey, code};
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
        driver.type_field(&FieldKey::of(field.clone()), text).unwrap_or_else(|fault| panic!("{field:?}: {fault:?}"));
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
