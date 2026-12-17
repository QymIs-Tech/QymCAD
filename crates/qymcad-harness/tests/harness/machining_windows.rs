//! A WINDOW OF A PART IS TAKEN BY ONE CLICK, from the click: an edge or a wall of a window through the block gives
//! its whole rim and the depth down through the part, an edge or a wall of a recess the same down to its floor, and
//! edges of both give both in one operation, no deeper than the shallower. A boss in a recess is gone
//! round, and the windows of a face where that is asked. The operation reopened and changed keeps
//! the rim. Reported behaviour: the windows of a plate could not be milled, every edge round each had to be clicked.

use qymcad_cam::{CurvesTaken, HeightFrom, OperationKind};
use qymcad_harness::{Driver, FaceDrawn, Fixture, RunEnds, RunOn};
use qymcad_math::{Point2, Point3};
use qymcad_phrase::key;
use qymcad_tool::{Aim, FieldKey, Lit, SwitchIs, SwitchKey, code, kit::BLOCK};

use crate::machining::cam_operations;

/// How deep the recess is.
pub(crate) const RECESS: f64 = 4.0;

/// A place of the top of the block clear of everything cut into it.
pub(crate) fn the_top() -> Aim {
    Aim::Face(Point3 { x: 20.0, y: 4.0, z: BLOCK.height })
}

/// A rectangle cut into the top of the block between `corners`, `depth` deep.
fn cut_into_the_top(driver: &mut Driver, corners: qymcad_harness::Corners, depth: &'static str) {
    let on = Point3 { x: 20.0, y: 4.0, z: BLOCK.height };
    qymcad_harness::extrude_on_face(driver, FaceDrawn { on, corners, length: depth, combine: code!("cut") })
        .expect("extruded out of the face");
}

/// The block with a window 10 x 14 through it at (5, 8) and a recess 10 x 14 at (25, 8), [`RECESS`] deep and 8 deep in
/// its near right quarter, set up.
pub(crate) fn windowed(name: &str) -> Driver {
    let mut driver = crate::start(name);
    Fixture::Block.build(&mut driver).expect("the block");
    let corners = |x: f64| qymcad_harness::Corners { from: Point2 { x, y: 8.0 }, to: Point2 { x: x + 10.0, y: 22.0 } };
    cut_into_the_top(&mut driver, corners(5.0), "-20");
    cut_into_the_top(&mut driver, corners(25.0), "-4");
    let quarter = qymcad_harness::Corners { from: Point2 { x: 30.0, y: 8.0 }, to: Point2 { x: 35.0, y: 15.0 } };
    cut_into_the_top(&mut driver, quarter, "-8");
    qymcad_harness::part_set_up(&mut driver, &the_top()).expect("the part set up");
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

/// The pocket of the plan reopened by its row and its stepover changed.
fn stepover_changed(driver: &mut Driver) {
    let row = qymcad_harness::plan_row_words(driver, key!("cam-plan-pocket-row"), 1);
    driver.double_click_words(&row).expect("the row double-clicked");
    driver.settle().expect("settled");
    driver.type_field(&FieldKey::of(code!("stepover")), "1.5").expect("the stepover typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
}

/// A RECESS TAKEN BY ITS RIM GOES ROUND THE BOSS STANDING IN IT, down to the floor and not to the top of the boss,
/// the boss lower than the rim, whatever is made of the boss - left whole, drilled through, a second step put on it:
/// nothing of it is cleared; changed, the pocket keeps both.
#[test]
fn a_recess_taken_by_its_rim_is_cleared_to_its_floor_round_the_boss_in_it() {
    let on_the_boss = |length, combine| {
        let corners = qymcad_harness::Corners { from: Point2 { x: 19.0, y: 14.0 }, to: Point2 { x: 21.0, y: 16.0 } };
        Some(FaceDrawn { on: Point3 { x: 18.5, y: 13.5, z: BLOCK.height - RECESS + 2.0 }, corners, length, combine })
    };
    recess_with_a_boss("machining-window-boss", None);
    recess_with_a_boss("machining-window-boss-bored", on_the_boss("-20", code!("cut")));
    recess_with_a_boss("machining-window-boss-stepped", on_the_boss("1", code!("add")));
}

/// The recess with a boss in it, `then` made on the boss, taken by its rim.
fn recess_with_a_boss(name: &str, then: Option<FaceDrawn>) {
    let mut driver = crate::start(name);
    Fixture::Block.build(&mut driver).expect("the block");
    let up = BLOCK.height;
    let recess = qymcad_harness::Corners { from: Point2 { x: 5.0, y: 6.0 }, to: Point2 { x: 35.0, y: 25.0 } };
    cut_into_the_top(&mut driver, recess, "-4");
    let boss = FaceDrawn {
        on: Point3 { x: 10.0, y: 20.0, z: up - RECESS },
        corners: qymcad_harness::Corners { from: Point2 { x: 18.0, y: 13.0 }, to: Point2 { x: 22.0, y: 17.0 } },
        length: "2",
        combine: code!("add"),
    };
    qymcad_harness::extrude_on_face(&mut driver, boss).expect("extruded out of the face");
    if let Some(then) = then {
        qymcad_harness::extrude_on_face(&mut driver, then).expect("extruded out of the face");
    }
    qymcad_harness::part_set_up(&mut driver, &the_top()).expect("the part set up");
    let rim = Aim::Edge(Point3 { x: 20.0, y: 25.0, z: up });
    qymcad_harness::run_on(&mut driver, RunOn { aim: &rim, command: code!("pocket"), ends: RunEnds::Applied })
        .expect("a pocket by the rim");
    let shape = |driver: &Driver| {
        let found = made(driver);
        let one = found.first().expect("a pocket");
        let regions = one.curves.regions().expect("its regions");
        let holes: Vec<usize> = regions.iter().map(|region| region.holes.len()).collect();
        assert!((one.bottom + RECESS).abs() < 1e-6, "the bottom stands {} over the rim", one.bottom);
        holes
    };
    assert_eq!(shape(&driver), [1], "{name}: the boss is not the island of the recess");
    stepover_changed(&mut driver);
    assert_eq!(shape(&driver), [1], "{name}: the pocket changed lost the boss");
    driver.quit();
}

/// A POCKET ON A FACE PASSES OVER ITS WINDOWS, AND GOES ROUND THEM WHERE THE SWITCH SAYS SO, kept through a change.
#[test]
fn a_pocket_on_a_face_goes_round_its_windows_where_asked() {
    let mut driver = windowed("machining-window-round");
    let top = Aim::Face(Point3 { x: 20.0, y: 4.0, z: BLOCK.height });
    let runs = |driver: &Driver| made(driver).iter().map(|one| one.curves.runs.len()).collect::<Vec<_>>();
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("pocket"), ends: RunEnds::Applied })
        .expect("a pocket on the top");
    assert_eq!(runs(&driver), [1], "the windows are not passed over");
    driver.undo().expect("undo");
    driver.settle().expect("settled");
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("pocket"), ends: RunEnds::InHand })
        .expect("a pocket in hand");
    let round = SwitchIs { key: SwitchKey::of(code!("round-windows")), is: Lit::On };
    driver.set_switch(&round).expect("the windows gone round");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    assert_eq!(runs(&driver), [3], "the window and the recess are not gone round");
    stepover_changed(&mut driver);
    assert_eq!(runs(&driver), [3], "the pocket changed passes over the windows");
    driver.quit();
}

/// THE WINDOWS ARE GONE ROUND OR PASSED OVER AS THE SWITCH STANDS, A POCKET TAKEN BY AN EDGE OF ITS FACE reopened and
/// switched either way; it stays at its face, whatever goes down through it.
#[test]
fn the_switch_of_the_windows_works_on_a_pocket_reopened_that_was_taken_by_an_edge() {
    let mut driver = windowed("machining-window-edge");
    let edge = Aim::Edge(Point3 { x: 20.0, y: 0.0, z: BLOCK.height });
    let runs = |driver: &Driver| {
        let found = made(driver);
        assert!(found.iter().all(|one| one.bottom.abs() < 1e-6), "the pocket left its face");
        found.iter().map(|one| one.curves.runs.len()).collect::<Vec<_>>()
    };
    qymcad_harness::run_on(&mut driver, RunOn { aim: &edge, command: code!("pocket"), ends: RunEnds::Applied })
        .expect("a pocket by an edge of the top");
    assert_eq!(runs(&driver), [1], "the windows are not passed over");
    for (is, loops) in [(Lit::On, 3), (Lit::Off, 1), (Lit::On, 3)] {
        let row = qymcad_harness::plan_row_words(&driver, key!("cam-plan-pocket-row"), 1);
        driver.double_click_words(&row).expect("the row double-clicked");
        driver.settle().expect("settled");
        driver.set_switch(&SwitchIs { key: SwitchKey::of(code!("round-windows")), is }).expect("the switch pressed");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        assert_eq!(runs(&driver), [loops], "the switch {is:?}");
    }
    driver.quit();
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
    stepover_changed(&mut driver);
    assert_eq!(runs(&driver), [2], "the pocket changed lost a window");
    assert!((made(&driver)[0].bottom + RECESS).abs() < 1e-6, "the pocket changed moved its bottom");
    let kinds = cam_operations(&driver, |kind| Some(matches!(kind, OperationKind::Pocket(_))));
    assert_eq!(kinds, [true], "the operation changed is no pocket");
    driver.quit();
}

/// THE EMPTY MIDDLE OF A WINDOW CLICKED FROM ABOVE TAKES THE WINDOW: nothing is under the pointer there but the table,
/// and what the click means is the rim round it; beside the part a click still takes nothing.
#[test]
fn the_middle_of_a_window_clicked_from_above_takes_the_window_to_its_bottom() {
    let mut driver = windowed("machining-window-middle");
    driver.clear_selection().expect("nothing selected");
    driver.look_from(qymcad_view::StandardView::Top).expect("seen from above");
    driver.run_named(qymcad::harness::MACHINING, code!("pocket")).expect("Clear pocket taken");
    driver.settle().expect("settled");
    driver.click_aim(&Aim::Space(Point3 { x: -6.0, y: 15.0, z: BLOCK.height })).expect("a click beside the part");
    driver.settle().expect("settled");
    driver.click_aim(&Aim::Space(Point3 { x: 9.0, y: 14.0, z: BLOCK.height })).expect("a click in the window");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let found = made(&driver);
    let sides: Vec<usize> = found.iter().flat_map(|one| &one.curves.runs).map(|run| run.curves.len()).collect();
    assert_eq!(sides, [4], "one pocket of the four sides of the window");
    assert!((found[0].bottom + BLOCK.height).abs() < 1e-6, "its bottom stands {} over the rim", found[0].bottom);
    driver.quit();
}

/// Where a click in an empty place is made, and what the cut it makes takes.
struct InEmpty {
    says: &'static str,
    view: qymcad_view::StandardView,
    at: Point2,
    command: qymcad_value::Code,
    /// The size of the run taken along X and Y; `None` where nothing is.
    takes: Option<qymcad_math::Vec2>,
}

/// THE WINDOW A CLICK STANDS IN IS THE TIGHTEST ONE, AND ONE THAT IS SEEN: on a block with a window in the floor of a
/// recess, and beside a hub as high as the rim of another recess whose floor is cut through on one side of it - a click in
/// the window of the floor takes that window and not the recess round it, one beside the hub the rim of its recess and not
/// the hub nearer to it; from under the table nothing is taken through it, and "Engrave", which runs along one edge, takes
/// no window.
#[test]
fn a_click_in_the_empty_takes_the_rim_round_it_and_none_hidden_or_of_an_edge_alone() {
    use qymcad_math::Vec2;
    use qymcad_view::StandardView::{Bottom, Top};
    let mut driver = crate::start("machining-window-tightest");
    Fixture::Block.build(&mut driver).expect("the block");
    let corners = |from: Point2, to: Point2| qymcad_harness::Corners { from, to };
    let at = |x: f64, y: f64| Point2 { x, y };
    let up = BLOCK.height;
    cut_into_the_top(&mut driver, corners(at(3.0, 8.0), at(17.0, 22.0)), "-4");
    cut_into_the_top(&mut driver, corners(at(22.0, 8.0), at(36.0, 22.0)), "-4");
    driver.look_from(Top).expect("seen from above");
    for (on, corners, length, combine) in [
        (at(4.0, 9.0), corners(at(8.0, 13.0), at(12.0, 17.0)), "4", code!("add")),
        (at(4.0, 9.0), corners(at(3.0, 17.0), at(17.0, 22.0)), "-20", code!("cut")),
        (at(23.0, 9.0), corners(at(26.0, 12.0), at(32.0, 18.0)), "-20", code!("cut")),
    ] {
        let on = Point3 { x: on.x, y: on.y, z: up - RECESS };
        qymcad_harness::extrude_on_face(&mut driver, FaceDrawn { on, corners, length, combine }).expect("worked");
    }
    qymcad_harness::part_set_up(&mut driver, &the_top()).expect("the part set up");
    let in_floor = at(29.0, 15.0);
    let cases = [
        InEmpty {
            says: "the window in the floor of a recess",
            view: Top,
            at: in_floor,
            command: code!("pocket"),
            takes: Some(Vec2 { x: 6.0, y: 6.0 }),
        },
        InEmpty {
            says: "beside a hub",
            view: Top,
            at: at(10.0, 19.3),
            command: code!("pocket"),
            takes: Some(Vec2 { x: 14.0, y: 14.0 }),
        },
        InEmpty { says: "under the table", view: Bottom, at: in_floor, command: code!("pocket"), takes: None },
        InEmpty { says: "engraved", view: Top, at: in_floor, command: code!("engrave"), takes: None },
    ];
    let mut faults = Vec::new();
    for InEmpty { says, view, at, command, takes } in cases {
        driver.clear_selection().expect("nothing selected");
        driver.look_from(view).expect("turned");
        driver.run_named(qymcad::harness::MACHINING, command).expect("the command taken");
        driver.settle().expect("settled");
        driver.click_aim(&Aim::Space(Point3 { x: at.x, y: at.y, z: up })).expect("a click in the empty");
        driver.settle().expect("settled");
        // the gap beside the hub is 5 wide
        if takes.is_some() {
            driver.type_field(&FieldKey::of(code!("diameter")), "2").expect("a cutter of 2");
        }
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let runs =
            cam_operations(&driver, |kind| Some(kind.cut().map_or_else(Vec::new, |cut| cut.curves.runs.clone())));
        let sizes: Vec<Vec2> = runs
            .iter()
            .map(|runs| {
                let places = runs.iter().flat_map(|run| &run.curves).flat_map(|curve| [curve.at(0.0), curve.at(1.0)]);
                qymcad_math::Box2::of_points(places).size()
            })
            .collect();
        let near = |one: &Vec2, other: Vec2| (*one - other).length() < 1e-6;
        let right = match takes {
            Some(size) => sizes.len() == 1 && near(&sizes[0], size),
            None => sizes.is_empty(),
        };
        if !right {
            faults.push(format!("{says}: {sizes:?}, not {takes:?}"));
        }
        driver.put_down().expect("the tool put down");
        while !cam_operations(&driver, |_| Some(())).is_empty() {
            driver.undo().expect("undo");
            driver.settle().expect("settled");
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}
