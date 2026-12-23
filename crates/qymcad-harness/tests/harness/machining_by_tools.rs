//! "ORDER BY TOOLS", from the click: three contours of the top of the block - one of 6 mm to size, then one of 3 mm and
//! one of 6 mm leaving stock; the entry in the menu of the setup says the changes of the cutter before and after,
//! pressed it puts the roughings first in the order given and the finishing last, as one step undo takes back whole;
//! on a setup ordered so the entry says no numbers and a press of it changes nothing.

use qymcad_cam::{CamSection, OperationKind};
use qymcad_harness::{Driver, DriverError, Fixture, RunEnds, RunOn, plan_row_words};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{Aim, FieldKey, code};

use crate::machining::{cam_section, choose_typed, enter};

/// A contour: the diameter of its cutter and the stock it leaves on the wall, mm, numbers that floats hold exactly.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Cut {
    diameter: f64,
    leaves: f64,
}

/// The contours as they are made.
const MADE: [Cut; 3] =
    [Cut { diameter: 6.0, leaves: 0.0 }, Cut { diameter: 3.0, leaves: 0.5 }, Cut { diameter: 6.0, leaves: 0.5 }];
/// The order of their cutters: a roughing before the finishing of one place, the two roughings as given.
const ORDERED: [Cut; 3] =
    [Cut { diameter: 3.0, leaves: 0.5 }, Cut { diameter: 6.0, leaves: 0.5 }, Cut { diameter: 6.0, leaves: 0.0 }];

/// The contours of the plan, in its order.
fn cuts(section: &CamSection) -> Vec<Cut> {
    section
        .operations()
        .filter_map(|entry| {
            let OperationKind::Contour(contour) = &entry.op.kind else { return None };
            let tool = section.tool(entry.op.tool)?;
            Some(Cut { diameter: tool.diameter().mm, leaves: contour.stock_to_leave.mm })
        })
        .collect()
}

/// The contour `cut` of the top of the block made from the click.
fn contour_made(driver: &mut Driver, cut: Cut) {
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    let run = RunOn { aim: &top, command: code!("contour"), ends: RunEnds::InHand };
    qymcad_harness::run_on(driver, run).expect("Cut contour taken on the top");
    choose_typed(driver);
    driver.type_field(&FieldKey::of(code!("diameter")), &format!("{}", cut.diameter)).expect("the diameter typed");
    driver.type_field(&FieldKey::of(code!("stock-to-leave")), &format!("{}", cut.leaves)).expect("the stock typed");
    enter(driver);
    driver.put_down().expect("nothing in hand");
    driver.clear_selection().expect("nothing selected");
}

/// The entry saying `entry` of the menu of the row of the setup pressed: of the widgets showing the words of the row,
/// the one whose menu holds it.
fn setup_entry(driver: &mut Driver, entry: &str) -> Result<(), DriverError> {
    let row = plan_row_words(driver, key!("cam-plan-setup-row"), 1);
    let rows: Vec<_> = driver.widgets(&row).into_iter().filter_map(|node| node.bounds).collect();
    let mut missed = Err(DriverError::NoSuchWords { words: row });
    for at in rows {
        missed = driver.menu_item_over(at.center(), entry);
        if missed.is_ok() {
            return driver.settle();
        }
    }
    missed
}

/// THE PLAN PUT IN THE ORDER OF ITS CUTTERS FROM THE MENU OF ITS SETUP: the entry says 2 changes -> 1; pressed, the
/// roughings stand first and the finishing last, one step; the entry then says no numbers, and pressed changes nothing;
/// undo gives the plan back as made.
#[test]
fn order_by_tools_in_the_menu_of_a_setup_puts_its_roughings_first_in_one_step_and_then_changes_nothing() {
    let mut driver = crate::start("machining-by-tools");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    for cut in MADE {
        contour_made(&mut driver, cut);
    }
    let before = cam_section(&driver);
    assert_eq!(cuts(&before), MADE, "GUARD: the three contours as made");
    let steps = crate::undo_steps(&driver);
    let offered = Phrase::new(key!("cam-menu-order-by-tools-changes"))
        .with("before", Arg::count(2_u32))
        .with("after", Arg::count(1_u32));
    let offered = driver.harness().say(&offered);
    setup_entry(&mut driver, &offered).unwrap_or_else(|error| panic!("no entry `{offered}`: {error:?}"));
    let after = cam_section(&driver);
    assert_eq!(cuts(&after), ORDERED, "the plan is not in the order of its cutters");
    assert_eq!(crate::undo_steps(&driver), steps + 1, "ordering by tools is not one step");

    let greyed = driver.say(key!("cam-menu-order-by-tools"));
    setup_entry(&mut driver, &greyed).unwrap_or_else(|error| panic!("no entry `{greyed}`: {error:?}"));
    assert_eq!(cam_section(&driver), after, "the entry over a setup in order changed the plan");
    assert_eq!(crate::undo_steps(&driver), steps + 1, "the entry over a setup in order wrote a step");
    driver.escape().expect("the menu closed");

    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(cam_section(&driver), before, "undo does not give the plan back as made");
    driver.quit();
}
