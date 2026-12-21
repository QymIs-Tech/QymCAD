//! THE CLEARANCE AND THE RETRACT HEIGHT OF AN OPERATION SET BY HAND, from the click: typed in the section "Heights" of
//! the box of its tool, they are what the operation keeps - for a contour and a drilling alike; a retract above the
//! clearance is refused and nothing is made.

use qymcad_harness::{Fixture, RunEnds, RunOn};
use qymcad_math::Point3;
use qymcad_tool::{Aim, FieldKey, code};
use qymcad_value::Code;

use crate::machining::cam_section;

/// An operation made with its heights typed.
struct Made {
    fixture: Fixture,
    aim: Aim,
    command: Code,
}

/// The clearance typed, mm over the top of the stock.
const CLEARANCE: f64 = 25.0;
/// The retract typed, mm over the top of the stock.
const RETRACT: f64 = 5.0;

/// The operations of the table: a contour of the top of the block, a drilling of the rim of its hole.
fn every() -> Vec<Made> {
    let height = qymcad_tool::kit::BLOCK.height;
    vec![
        Made {
            fixture: Fixture::BlockOnSetup,
            aim: Aim::Face(qymcad_tool::kit::BLOCK.top()),
            command: code!("contour"),
        },
        Made {
            fixture: Fixture::HoleBlockOnSetup,
            aim: Aim::Edge(Point3 { x: 20.0, y: 5.0, z: height }),
            command: code!("drill"),
        },
    ]
}

/// THE HEIGHTS TYPED ARE THE HEIGHTS KEPT: for each operation of the table, 25 typed into the clearance and 5 into the
/// retract, Enter - the operation keeps 25 and 5; 30 typed into the retract over a clearance of 25 is refused and makes
/// nothing. Reported behaviour: the safe height and the retract of an operation could not be changed by hand anywhere.
#[test]
fn the_clearance_and_the_retract_typed_are_kept_by_the_operation_and_a_retract_above_is_refused() {
    for made in every() {
        let mut driver = crate::start(&format!("machining-heights-{}", made.command.as_str()));
        made.fixture.build(&mut driver).expect("the fixture");
        let run = RunOn { aim: &made.aim, command: made.command.clone(), ends: RunEnds::InHand };
        qymcad_harness::run_on(&mut driver, run).expect("the tool in hand");
        driver.type_field(&FieldKey::of(code!("clearance-height")), "25").expect("the clearance typed");
        driver.type_field(&FieldKey::of(code!("retract-height")), "30").expect("a retract above typed");
        driver.enter().expect("Enter");
        driver.settle().expect("the program comes to rest");
        let refused = cam_section(&driver).operations().count();
        driver.type_field(&FieldKey::of(code!("retract-height")), "5").expect("the retract typed");
        driver.enter().expect("Enter");
        driver.settle().expect("the program comes to rest");
        let section = cam_section(&driver);
        let travel = section.operations().next().map(|entry| entry.op.kind.travel());
        driver.quit();
        assert_eq!(refused, 0, "{}: a retract above the clearance made an operation", made.command.as_str());
        let travel = travel.unwrap_or_else(|| panic!("{}: no operation made", made.command.as_str()));
        assert!(
            (travel.clearance.mm - CLEARANCE).abs() <= qymcad_math::tol::SAME_POINT.mm
                && (travel.retract.mm - RETRACT).abs() <= qymcad_math::tol::SAME_POINT.mm,
            "{}: the operation keeps {travel:?}",
            made.command.as_str()
        );
    }
}
