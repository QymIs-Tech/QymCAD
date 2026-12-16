//! A WINDOW OF A PART IS TAKEN BY ONE CLICK, from the click: an edge or a wall of a window through the block gives
//! its whole rim and the depth down through the part, an edge or a wall of a recess the same down to its floor, and
//! edges of both give both in one operation, no deeper than the shallower. The operation reopened and changed keeps
//! the rim. Reported behaviour: the windows of a plate could not be milled, every edge round each had to be clicked.

use qymcad_cam::{CurvesTaken, HeightFrom, OperationKind};
use qymcad_harness::{Driver, Fixture, RunEnds, RunOn};
use qymcad_math::{Point2, Point3};
use qymcad_phrase::key;
use qymcad_tool::{Aim, ChoiceKey, FieldKey, ModeIs, ModeKey, code, kit::BLOCK};

use crate::machining::cam_operations;

/// How deep the recess is.
const RECESS: f64 = 4.0;

/// A rectangle cut into the top of the block between `corners`, `depth` deep.
fn cut_into_the_top(driver: &mut Driver, corners: qymcad_harness::Corners, depth: &str) {
    qymcad_harness::sketch_on(driver, Aim::Face(Point3 { x: 20.0, y: 4.0, z: BLOCK.height })).expect("a sketch");
    qymcad_harness::rectangle(driver, corners).expect("the rectangle drawn");
    driver.finish_open().expect("the sketch finished");
    let sketch = driver.last_node(Some(qymcad_doc::FeatureCode::Sketch)).expect("the sketch");
    driver.select_row(sketch).expect("the sketch selected");
    driver.run_named("part", code!("extrude")).expect("the extrusion in hand");
    driver.settle().expect("settled");
    let cut = ModeIs { group: ModeKey::of(code!("combine")), choice: ChoiceKey::of(code!("cut")) };
    driver.set_mode(&cut).expect("the cut chosen");
    driver.type_field(&FieldKey::of(code!("length")), depth).expect("the depth typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.put_down().expect("nothing in hand");
}

/// The block with a window 10 x 14 through it at (5, 8) and a recess 10 x 14 at (25, 8), [`RECESS`] deep and 8 deep in
/// its near right quarter, set up.
fn windowed(name: &str) -> Driver {
    let mut driver = crate::start(name);
    Fixture::Block.build(&mut driver).expect("the block");
    let corners = |x: f64| qymcad_harness::Corners { from: Point2 { x, y: 8.0 }, to: Point2 { x: x + 10.0, y: 22.0 } };
    cut_into_the_top(&mut driver, corners(5.0), "-20");
    cut_into_the_top(&mut driver, corners(25.0), "-4");
    let quarter = qymcad_harness::Corners { from: Point2 { x: 30.0, y: 8.0 }, to: Point2 { x: 35.0, y: 15.0 } };
    cut_into_the_top(&mut driver, quarter, "-8");
    qymcad_harness::machining_on(&mut driver).expect("the Machining turned on");
    let top = Aim::Face(Point3 { x: 20.0, y: 4.0, z: BLOCK.height });
    qymcad_harness::bring_in_at(&mut driver, &top).expect("the part brought in");
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("setup"), ends: RunEnds::Applied })
        .expect("the part set up");
    driver
}

/// A cut made: its curves and how far its bottom stands over them.
struct Made {
    curves: CurvesTaken,
    bottom: f64,
}

/// The cuts the section holds.
fn made(driver: &Driver) -> Vec<Made> {
    cam_operations(driver, |kind| {
        let cut = kind.cut()?;
        assert_eq!(cut.heights.bottom.from, HeightFrom::Chain, "the bottom is not kept against the rim");
        Some(Made { curves: cut.curves.clone(), bottom: cut.heights.bottom.offset.mm })
    })
}

/// What one click takes: the click, the command, how far down the cut goes.
struct Click {
    says: &'static str,
    aim: Aim,
    command: qymcad_value::Code,
    down: f64,
}

#[test]
fn one_click_on_an_edge_or_a_wall_of_a_window_takes_the_window_to_its_bottom() {
    let mut driver = windowed("machining-window-click");
    let up = BLOCK.height;
    let click = |says, aim, command, down| Click { says, aim, command, down };
    let through_rim = || Aim::Edge(Point3 { x: 10.0, y: 22.0, z: up });
    let recess_rim = || Aim::Edge(Point3 { x: 30.0, y: 22.0, z: up });
    let cases = [
        click("a pocket by the rim of the window", through_rim(), code!("pocket"), up),
        click("a contour by the rim of the window", through_rim(), code!("contour"), up),
        click("a pocket by the rim of the recess", recess_rim(), code!("pocket"), RECESS),
        click(
            "a pocket by a wall of the window",
            Aim::Face(Point3 { x: 10.0, y: 22.0, z: up - 1.5 }),
            code!("pocket"),
            up,
        ),
        click(
            "a pocket by a wall of the recess",
            Aim::Face(Point3 { x: 30.0, y: 22.0, z: up - 1.5 }),
            code!("pocket"),
            RECESS,
        ),
        click(
            "a pocket by the floor of the recess",
            // the far corner of the floor: the near rim of the recess hides its middle
            Aim::Face(Point3 { x: 27.0, y: 19.0, z: up - RECESS }),
            code!("pocket"),
            0.0,
        ),
    ];
    let mut faults = Vec::new();
    for Click { says, aim, command, down } in cases {
        if let Err(refused) = qymcad_harness::run_on(&mut driver, RunOn { aim: &aim, command, ends: RunEnds::Applied })
        {
            faults.push(format!("{says}: {refused:?}"));
            driver.put_down().expect("nothing in hand");
            continue;
        }
        match made(&driver).as_slice() {
            [one] => {
                let sides: Vec<usize> = one.curves.runs.iter().map(|run| run.curves.len()).collect();
                if sides.len() != 1 || (one.bottom + down).abs() > 1e-6 {
                    faults.push(format!(
                        "{says}: runs of {sides:?} curves, the bottom {} over the rim, of {:?}",
                        one.bottom, one.curves.from
                    ));
                }
                driver.undo().expect("undo");
                driver.settle().expect("settled");
            }
            other => faults.push(format!("{says}: {} cuts made", other.len())),
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn edges_of_two_windows_make_one_pocket_of_both_which_reopened_keeps_them() {
    let mut driver = windowed("machining-window-two");
    let up = BLOCK.height;
    driver.clear_selection().expect("nothing selected");
    let rims = [Aim::Edge(Point3 { x: 10.0, y: 22.0, z: up }), Aim::Edge(Point3 { x: 30.0, y: 22.0, z: up })];
    driver.select(&rims).expect("an edge of each selected");
    driver.run_named(qymcad::harness::MACHINING, code!("pocket")).expect("Clear pocket taken");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let runs = |driver: &Driver| made(driver).iter().map(|one| one.curves.runs.len()).collect::<Vec<_>>();
    assert_eq!(runs(&driver), [2], "one pocket of two windows");
    assert!((made(&driver)[0].bottom + RECESS).abs() < 1e-6, "deeper than the recess: {}", made(&driver)[0].bottom);
    let row = qymcad_harness::plan_row_words(&driver, key!("cam-plan-pocket-row"), 1);
    driver.double_click_words(&row).expect("the row double-clicked");
    driver.settle().expect("settled");
    driver.type_field(&FieldKey::of(code!("stepover")), "1.5").expect("the stepover typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    assert_eq!(runs(&driver), [2], "the pocket changed lost a window");
    assert!((made(&driver)[0].bottom + RECESS).abs() < 1e-6, "the pocket changed moved its bottom");
    let kinds = cam_operations(&driver, |kind| Some(matches!(kind, OperationKind::Pocket(_))));
    assert_eq!(kinds, [true], "the operation changed is no pocket");
    driver.quit();
}
