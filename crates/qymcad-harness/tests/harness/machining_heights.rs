//! THE CLEARANCE AND THE RETRACT HEIGHT OF AN OPERATION SET BY HAND, from the click: typed in the section "Heights" of
//! the box of its tool, they are what the operation keeps - for a contour and a drilling alike; a retract above the
//! clearance is refused and nothing is made. A contour planned after a facing of its setup starts at the faced top.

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

/// Whether a facing of the setup stands before the contour.
#[derive(Clone, Copy, Debug)]
enum Faced {
    /// No facing.
    No,
    /// A facing down to the top of the block, made before the contour.
    Before,
}

/// A CONTOUR AFTER A FACING OF ITS SETUP CUTS NOTHING OVER THE FACED TOP, from the click: on the block on its setup,
/// its stock 1 mm over it, a contour of its top 3 mm deep at 0.5 mm a level cuts its first level over the top of the
/// block, and after a facing down to that top - the facing tool clicked on it - the same contour cuts nothing over it.
/// Reported behaviour: after a facing every cut began at the top of the raw stock, its first pass in the air.
#[test]
fn a_contour_after_a_facing_of_its_setup_cuts_nothing_over_the_faced_top() {
    let block_top = qymcad_tool::kit::BLOCK.height;
    for faced in [Faced::No, Faced::Before] {
        let mut driver = crate::start(&format!("machining-faced-top-{faced:?}"));
        Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
        let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
        match faced {
            Faced::No => {}
            Faced::Before => {
                qymcad_harness::run_on(
                    &mut driver,
                    RunOn { aim: &top, command: code!("face"), ends: RunEnds::Applied },
                )
                .expect("the facing");
            }
        }
        qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("contour"), ends: RunEnds::InHand })
            .expect("the contour in hand");
        driver.type_field(&FieldKey::of(code!("step-down")), "0.5").expect("the step-down typed");
        driver.type_field(&FieldKey::of(code!("depth")), "3").expect("the depth typed");
        driver.enter().expect("Enter");
        driver.settle().expect("the program comes to rest");
        let section = cam_section(&driver);
        driver.quit();
        let contour = section
            .operations()
            .find(|entry| matches!(entry.op.kind, qymcad_cam::OperationKind::Contour(_)))
            .expect("the contour");
        let cuts = crate::machining::path_in_world(&section, contour);
        let highest = cuts
            .iter()
            .filter(|run| run.kind == qymcad_toolpath::RunKind::Cut)
            .flat_map(|run| run.points.iter().map(|at| at.z))
            .fold(f64::NEG_INFINITY, f64::max);
        match faced {
            Faced::No => assert!(highest > block_top + 0.25, "with no facing the first level is at {highest}"),
            Faced::Before => {
                assert!(highest <= block_top + qymcad_math::tol::WELD.mm, "after the facing it cuts at {highest}");
            }
        }
    }
}
