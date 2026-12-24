//! THE CUTS OVER A SURFACE BY THEIR TOOLS, from the click: with each of the five in hand the part clicked is taken
//! whole, or the line of a sketch for a drawing projected, and the path is drawn before Enter; Enter adds one
//! operation as one step and undo takes it back; its row double-clicked reopens it with every number and choice it was
//! made with, and a value typed changes it as one step.

use qymcad_cam::{OperationKind, SurfaceRecord, SurfaceStep, SurfaceWay};
use qymcad_harness::{Driver, Fixture, RunEnds, RunOn};
use qymcad_math::Point3;
use qymcad_math::work::{WorkKind, done_here};
use qymcad_phrase::{Key, key};
use qymcad_tool::{Aim, Code, FieldKey, code};

use crate::machining::{cam_operations, the_one};
use crate::machining_engrave::path_pixels;
use crate::machining_entry::{Chosen, choose, put};

/// The top of the block, away from the box of the tool.
const TOP: Aim = Aim::Face(Point3 { x: 3.0, y: 12.0, z: qymcad_tool::kit::BLOCK.height });

/// The cuts over a surface the section holds.
fn surfaces(driver: &Driver) -> Vec<SurfaceRecord> {
    cam_operations(driver, |kind| if let OperationKind::Surface(one) = kind { Some(one.clone()) } else { None })
}

/// The command `command` taken and the part clicked, or the line of its sketch for a drawing projected; the tool left
/// in hand.
fn in_hand(driver: &mut Driver, command: Code) {
    if command == code!("project") {
        let line = Point3 { x: 15.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height };
        qymcad_harness::run_on_line(driver, command, line).expect("the command taken and the line clicked");
    } else {
        qymcad_harness::run_on(driver, RunOn { aim: &TOP, command, ends: RunEnds::InHand }).expect("the part clicked");
    }
}

#[test]
fn every_cut_over_a_surface_is_drawn_before_enter_made_as_one_step_and_taken_back_by_undo() {
    for command in [code!("rough-3d"), code!("waterline"), code!("parallel"), code!("project"), code!("pencil")] {
        // a pencil needs an inner corner: the rim of the foot of a hole 5 deep
        let fixture = if command == code!("pencil") { Fixture::HolesBlockOnSetup } else { Fixture::LinedBlockOnSetup };
        let told = command.as_str().to_owned();
        let mut driver = crate::start("machining-surface");
        fixture.build(&mut driver).expect("the block on its setup");
        let steps = driver.undo_steps().expect("the steps");
        let before = path_pixels(&mut driver);
        in_hand(&mut driver, command);
        let drawn = path_pixels(&mut driver);
        assert!(drawn > before + 20, "{told}: no path is drawn before Enter: {drawn} pixels, {before} before");
        driver.enter().expect("Enter");
        driver.settle().expect("the program comes to rest");
        assert_eq!(the_one(surfaces(&driver)).parts.len(), 1, "{told}: not the one part clicked");
        assert_eq!(driver.undo_steps().expect("the steps"), steps + 1, "{told}: not one step");
        driver.undo().expect("undo");
        driver.settle().expect("the program comes to rest");
        assert!(surfaces(&driver).is_empty(), "{told}: undo left the operation");
        driver.quit();
    }
}

#[test]
fn a_pencil_over_a_part_of_no_inner_corner_makes_no_operation_and_says_why() {
    let mut driver = crate::start("machining-surface-pencil");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    in_hand(&mut driver, code!("pencil"));
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    assert!(surfaces(&driver).is_empty(), "a pencil over a block of no inner corner was made");
    let said = driver.say(key!("toolpath-pencil-no-joint"));
    assert!(crate::machining::shown_like(&driver, &said).is_some(), "nothing on screen says why: {said:?}");
    driver.quit();
}

/// A value typed again in an operation reopened from its row.
struct Typed {
    /// The command that made it.
    command: Code,
    /// The words of its row.
    row: Key,
    /// The field.
    field: &'static str,
    /// What the record holds of it.
    held: fn(&SurfaceRecord) -> f64,
}

#[test]
fn a_cut_over_a_surface_is_reopened_from_its_row_and_a_value_typed_changes_it_in_one_step() {
    let cases = [
        Typed {
            command: code!("rough-3d"),
            row: key!("cam-plan-rough-3d-row"),
            field: "stock-to-leave",
            held: |record| record.leave.mm,
        },
        Typed {
            command: code!("parallel"),
            row: key!("cam-plan-parallel-row"),
            field: "surface-ridge",
            held: |record| match &record.way {
                SurfaceWay::Parallel(way) => way.step.ridge().map_or(f64::NAN, |ridge| ridge.mm),
                SurfaceWay::Rough(_) | SurfaceWay::Waterline(_) | SurfaceWay::Project(_) | SurfaceWay::Pencil(_) => {
                    f64::NAN
                }
            },
        },
    ];
    for case in cases {
        let told = case.command.as_str().to_owned();
        let mut driver = crate::start("machining-surface-reopened");
        Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
        in_hand(&mut driver, case.command);
        driver.enter().expect("Enter");
        driver.settle().expect("the program comes to rest");
        let row = qymcad_harness::plan_row_words(&driver, case.row, 1);
        driver.double_click_words(&row).expect("the row double-clicked");
        driver.settle().expect("the program comes to rest");
        let steps = driver.undo_steps().expect("the steps");
        driver.type_field(&FieldKey::new(case.field).expect("a field"), "0.2").expect("the value typed");
        driver.enter().expect("Enter");
        driver.settle().expect("the program comes to rest");
        let made = the_one(surfaces(&driver));
        assert!(((case.held)(&made) - 0.2).abs() < 1e-9, "{told}: the value typed is not kept: {made:?}");
        assert_eq!(driver.undo_steps().expect("the steps"), steps + 1, "{told}: the change is not one step");
        driver.quit();
    }
}

/// A number typed in a field.
struct Put {
    field: Code,
    text: &'static str,
}

/// An operation made with every number and choice of its way other than those offered.
struct Filled {
    command: Code,
    row: Key,
    chosen: Vec<Chosen>,
    typed: Vec<Put>,
}

fn filled() -> Vec<Filled> {
    let of = |group, choice| Chosen { group, choice };
    let put = |field, text| Put { field, text };
    vec![
        Filled {
            command: code!("rough-3d"),
            row: key!("cam-plan-rough-3d-row"),
            chosen: vec![
                of(code!("clearing"), code!("adaptive")),
                of(code!("flat-floors"), code!("passed")),
                of(code!("rough-order"), code!("by-depth")),
                of(code!("between"), code!("lift")),
                of(code!("entry"), code!("helix")),
            ],
            typed: vec![
                put(code!("depth"), "4"),
                put(code!("step-down"), "1.7"),
                put(code!("fine-step"), "0.6"),
                put(code!("stepover"), "1.3"),
                put(code!("stock-to-leave"), "0.35"),
                put(code!("leave-floors"), "0.15"),
            ],
        },
        Filled {
            command: code!("waterline"),
            row: key!("cam-plan-waterline-row"),
            chosen: vec![of(code!("step-by"), code!("ridge")), of(code!("between"), code!("lift"))],
            typed: vec![
                put(code!("depth"), "4"),
                put(code!("surface-ridge"), "0.03"),
                put(code!("stock-to-leave"), "0.12"),
                put(code!("least-slope"), "35"),
                put(code!("most-slope"), "88"),
            ],
        },
        Filled {
            command: code!("parallel"),
            row: key!("cam-plan-parallel-row"),
            chosen: vec![of(code!("step-by"), code!("distance")), of(code!("rows"), code!("one-way"))],
            typed: vec![
                put(code!("depth"), "4"),
                put(code!("stepover"), "0.9"),
                put(code!("rows-angle"), "35"),
                put(code!("stock-to-leave"), "0.12"),
                put(code!("least-slope"), "0"),
                put(code!("most-slope"), "80"),
            ],
        },
        Filled {
            command: code!("project"),
            row: key!("cam-plan-project-row"),
            chosen: Vec::new(),
            typed: vec![put(code!("depth"), "0.7"), put(code!("step-down"), "0.35")],
        },
        Filled {
            command: code!("pencil"),
            row: key!("cam-plan-pencil-row"),
            chosen: Vec::new(),
            typed: vec![
                put(code!("corner-angle"), "140"),
                put(code!("corner-passes"), "2"),
                put(code!("stepover"), "0.45"),
                put(code!("stock-to-leave"), "0.12"),
            ],
        },
    ]
}

#[test]
fn a_cut_over_a_surface_reopened_holds_every_number_and_choice_it_was_made_with() {
    for Filled { command, row, chosen, typed } in filled() {
        let told = command.as_str().to_owned();
        let fixture = if command == code!("pencil") { Fixture::HolesBlockOnSetup } else { Fixture::LinedBlockOnSetup };
        let mut driver = crate::start("machining-surface-kept");
        fixture.build(&mut driver).expect("the block on its setup");
        in_hand(&mut driver, command);
        for one in chosen {
            choose(&mut driver, one);
        }
        for Put { field, text } in &typed {
            put(&mut driver, field, text);
        }
        driver.enter().expect("Enter");
        driver.settle().expect("the program comes to rest");
        let made = the_one(surfaces(&driver));
        let row = qymcad_harness::plan_row_words(&driver, row, 1);
        driver.double_click_words(&row).expect("the row double-clicked");
        driver.settle().expect("the program comes to rest");
        put(&mut driver, &code!("surface-tolerance"), "0.07");
        driver.enter().expect("Enter");
        driver.settle().expect("the program comes to rest");
        let again = SurfaceRecord { tolerance: qymcad_math::Length::mm(0.07), ..made.clone() };
        assert_ne!(made, again, "{told}: the tolerance offered is the one typed");
        assert_eq!(the_one(surfaces(&driver)), again, "{told}: something is lost by the reopening");
        driver.quit();
    }
}

#[test]
fn fresh_rows_are_laid_by_the_ridge_between_them() {
    let mut driver = crate::start("machining-surface-ridge");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    in_hand(&mut driver, code!("parallel"));
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let made = the_one(surfaces(&driver));
    assert_eq!(made.way.step(), Some(SurfaceStep::RIDGE), "{made:?}");
    driver.quit();
}

#[test]
fn a_value_typed_lays_no_triangle_again_and_the_simulation_computes_no_path_again() {
    let mut driver = crate::start("machining-surface-held");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let before = done_here();
    in_hand(&mut driver, code!("rough-3d"));
    driver.settle().expect("the path is computed");
    let first = done_here().since(before);
    assert!(first.of(WorkKind::TriangleBoxed) > 0, "GUARD: the part laid for its first path counts nothing");
    let before = done_here();
    put(&mut driver, &code!("stock-to-leave"), "0.4");
    driver.settle().expect("the path is computed");
    let typed = done_here().since(before);
    assert!(typed.of(WorkKind::PathComputed) > 0, "GUARD: a value typed computes no path");
    assert_eq!(typed.of(WorkKind::TriangleBoxed), 0, "the part is laid again for a value of the cut");
    crate::entered(&mut driver);
    let before = done_here();
    driver.run_named(qymcad::harness::MACHINING, code!("simulate")).expect("the command pressed");
    driver.settle().expect("the run is made");
    let run = done_here().since(before);
    assert!(run.of(WorkKind::CellSwept) > 0, "GUARD: nothing is cut in the run");
    assert_eq!(run.of(WorkKind::PathComputed), 0, "the run computes the path the view shows again");
    driver.quit();
}

/// A PATH DRAWN BEFORE ENTER IS THE ONE MADE: the tool in hand is a new one, whose number is given at Enter, and the
/// path does not depend on it. Reported behaviour: the path over a relief was computed twice, before Enter and after.
#[test]
fn a_path_drawn_with_a_new_tool_is_not_computed_again_at_enter() {
    let mut driver = crate::start("machining-surface-entered");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    in_hand(&mut driver, code!("rough-3d"));
    crate::entered(&mut driver);
    // the finishing takes a ball, the second tool of the table
    let before = done_here();
    in_hand(&mut driver, code!("parallel"));
    driver.settle().expect("the path is computed");
    assert!(done_here().since(before).of(WorkKind::PathComputed) > 0, "GUARD: the preview computes no path");
    let before = done_here();
    crate::entered(&mut driver);
    driver.settle().expect("the program comes to rest");
    assert_eq!(surfaces(&driver).len(), 2, "GUARD: two operations");
    assert_eq!(done_here().since(before).of(WorkKind::PathComputed), 0, "Enter computes the path drawn again");
    driver.quit();
}
