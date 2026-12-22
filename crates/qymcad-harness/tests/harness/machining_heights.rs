//! THE CLEARANCE AND THE RETRACT HEIGHT OF AN OPERATION SET BY HAND, from the click: typed in the section "Heights" of
//! the box of its tool, they are what the operation keeps - for a contour and a drilling alike; a retract above the
//! clearance is refused and nothing is made. The top of a cut from what is chosen, the height it feeds from and the
//! return of a drill between holes are kept and stand in the box again when the operation is reopened; the next cut
//! starts from the top of the stock again. A contour planned after a facing of its setup starts at the faced top.

use qymcad_cam::{ContourRecord, CycleBack, FeedHeight, HeightAt, HeightFrom, OperationKind};
use qymcad_harness::{Driver, Fixture, RunEnds, RunOn};
use qymcad_math::{Length, Point3};
use qymcad_phrase::key;
use qymcad_tool::{Aim, FieldKey, code};
use qymcad_toolpath::Between;
use qymcad_value::Code;

use crate::machining::{block_in_hand, cam_operations, cam_section, contours, enter, reopened, the_one};
use crate::machining_entry::{Chosen, choose};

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

/// A top asked of a contour: what it is measured from, its choice and the offset typed.
struct TopAsked {
    from: HeightFrom,
    choice: Code,
    typed: &'static str,
    offset: f64,
}

/// THE TOP OF A CUT FROM EVERY REFERENCE, typed with its offset, is kept by the contour, stays when it is reopened and
/// another value is changed, and is not taken over by the next contour, which starts from the top of the stock.
#[test]
fn the_top_of_a_cut_from_what_is_chosen_is_kept_reopened_and_not_taken_over_by_the_next_cut() {
    let rows = [
        TopAsked { from: HeightFrom::StockTop, choice: code!("stock-top"), typed: "-0.25", offset: -0.25 },
        TopAsked { from: HeightFrom::Chain, choice: code!("chain"), typed: "0.5", offset: 0.5 },
        TopAsked { from: HeightFrom::Zero, choice: code!("zero"), typed: "-0.25", offset: -0.25 },
    ];
    for row in rows {
        let mut driver = block_in_hand(&format!("machining-top-{}", row.choice.as_str()), code!("contour"));
        choose(&mut driver, Chosen { group: code!("top-from"), choice: row.choice.clone() });
        crate::machining_entry::put(&mut driver, &code!("top-height"), row.typed);
        enter(&mut driver);
        let made = the_one(contours(&driver));
        assert_eq!(made.heights.top, HeightAt { from: row.from, offset: Length::mm(row.offset) });

        reopened(&mut driver, key!("cam-plan-contour-row"));
        crate::machining_entry::put(&mut driver, &code!("step-down"), "0.75");
        enter(&mut driver);
        let changed = the_one(contours(&driver));
        assert_eq!(changed, ContourRecord { step_down: Length::mm(0.75), ..made }, "{:?}: reopened", row.from);

        let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
        let next = RunOn { aim: &top, command: code!("contour"), ends: RunEnds::Applied };
        qymcad_harness::run_on(&mut driver, next).expect("the next contour made");
        let every = contours(&driver);
        driver.quit();
        let last = every.last().expect("the next contour");
        assert_eq!(every.len(), 2, "{:?}", row.from);
        assert_eq!(last.heights.top, qymcad_cam::OpHeights::DEFAULT.top, "{:?}: taken over", row.from);
    }
}

/// THE FEED HEIGHT TYPED is where the contour feeds from; one above the retract makes nothing; left alone, the contour
/// feeds from its retract, and still does when the retract alone is changed.
#[test]
fn the_feed_height_typed_is_kept_one_above_the_retract_is_refused_and_untyped_it_follows_the_retract() {
    let mut driver = block_in_hand("machining-feed-height", code!("contour"));
    crate::machining_entry::put(&mut driver, &code!("feed-height"), "8");
    enter(&mut driver);
    assert!(contours(&driver).is_empty(), "a feed height above the retract made a contour");
    crate::machining_entry::put(&mut driver, &code!("feed-height"), "2");
    enter(&mut driver);
    let made = the_one(contours(&driver));
    let two = FeedHeight::At(HeightAt { from: HeightFrom::StockTop, offset: Length::mm(2.0) });
    assert_eq!(made.heights.feed, two);
    reopened(&mut driver, key!("cam-plan-contour-row"));
    crate::machining_entry::put(&mut driver, &code!("retract-height"), "4");
    enter(&mut driver);
    let changed = the_one(contours(&driver));
    assert_eq!(changed.heights.feed, two, "a change of the retract loses the feed height");
    driver.quit();

    let mut driver = block_in_hand("machining-feed-height-untyped", code!("contour"));
    enter(&mut driver);
    reopened(&mut driver, key!("cam-plan-contour-row"));
    crate::machining_entry::put(&mut driver, &code!("retract-height"), "1.5");
    enter(&mut driver);
    let made = the_one(contours(&driver));
    assert_eq!(made.heights.feed, FeedHeight::Retract, "the feed height does not follow the retract");
    driver.quit();
}

/// THE RETURN TO THE PLANE R BETWEEN HOLES chosen at the drilling is kept, and stays when the drilling is reopened and
/// its feed changed.
#[test]
fn a_drilling_returns_to_the_plane_r_as_chosen_and_still_does_reopened() {
    let returns = |driver: &Driver| {
        the_one(cam_operations(driver, |kind| if let OperationKind::Drill(one) = kind { Some(one.back) } else { None }))
    };
    let mut driver = crate::start("machining-drill-back");
    Fixture::HoleBlockOnSetup.build(&mut driver).expect("the block with a hole on its setup");
    let rim = Aim::Edge(Point3 { x: 20.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height });
    let drill = RunOn { aim: &rim, command: code!("drill"), ends: RunEnds::InHand };
    qymcad_harness::run_on(&mut driver, drill).expect("the drill in hand");
    choose(&mut driver, Chosen { group: code!("back"), choice: code!("retract") });
    enter(&mut driver);
    assert_eq!(returns(&driver), CycleBack::Retract);
    reopened(&mut driver, key!("cam-plan-drill-row"));
    crate::machining_entry::put(&mut driver, &code!("feed"), "123");
    enter(&mut driver);
    assert_eq!(returns(&driver), CycleBack::Retract, "a change of the feed loses the return");
    driver.quit();
}

/// AN ENGRAVING ASKED TO STAY DOWN BETWEEN LEVELS STAYS DOWN. Reported behaviour: "Stay down" chosen in the box of an
/// engraving made one that lifts after every level.
#[test]
fn an_engraving_asked_to_stay_down_between_levels_is_kept_so() {
    let mut driver = crate::start("machining-engrave-between");
    Fixture::LinedBlockOnSetup.build(&mut driver).expect("the block with a line on its setup");
    let line = Point3 { x: 15.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height };
    qymcad_harness::run_on_line(&mut driver, code!("engrave"), line).expect("Engrave on the line");
    choose(&mut driver, Chosen { group: code!("between"), choice: code!("stay-down") });
    enter(&mut driver);
    let made =
        cam_operations(&driver, |kind| if let OperationKind::Engrave(one) = kind { Some(one.between) } else { None });
    driver.quit();
    assert_eq!(the_one(made), Between::StayDown);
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
        let contour =
            section.operations().find(|entry| matches!(entry.op.kind, OperationKind::Contour(_))).expect("the contour");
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
