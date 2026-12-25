//! Every fixture the contracts name is built by the harness, through the window as a person builds it, and the
//! program holds after each build what holds after every step: as the contract names it (in twelve parts, each on a
//! program of its own, so each fits the time a check is given), and in every place a context builds it (a part of an
//! assembly, a sub-assembly) with and without the named value a formula reads.

use qymcad_doc::Nest;
use qymcad_harness::{
    Fixture, PARAMETER, PARAMETER_VALUE, Parameter, Place, Setup, Snapshot, StepKind, Tier, check_all,
};
use qymcad_math::Point2;
use qymcad_tool::{Aim, ModeIs, code};

use crate::start;

/// How many parts the fixtures are built in: three or four a part, so each part runs within the time a check is given
/// (150 s), each on a program of its own. Measured: in four parts the last, eleven assemblies, took 149.5 s alone; in
/// eight the last, six assemblies, 107 s.
const FIXTURE_PARTS: usize = 12;

/// The `part`-th share of the fixtures built through the window, each holding what holds after every step; the first
/// part asks too that the harness builds every fixture a contract names.
fn built_through_the_window(part: usize) {
    let mut driver = start("fixtures");
    let contracts = driver.harness().contracts();
    assert!(!contracts.is_empty(), "the built-in workbenches register contracts");
    let missing = if part == 0 { Fixture::missing(&contracts) } else { Vec::new() };
    let from = Fixture::ALL.len() * part / FIXTURE_PARTS;
    let to = Fixture::ALL.len() * (part + 1) / FIXTURE_PARTS;
    let mut failed: Vec<String> = Vec::new();
    for fixture in Fixture::ALL.get(from..to).unwrap_or_default() {
        let before = Snapshot::of(&driver).expect("the program runs");
        if let Err(error) = fixture.build(&mut driver) {
            failed.push(format!("{}: {error}", fixture.code()));
            let _down = driver.put_down();
            continue;
        }
        let checked = check_all(&mut driver, &before, StepKind::File);
        if !checked.violations.is_empty() {
            failed.push(format!("{}: {:?}", fixture.code(), checked.violations));
        }
    }
    driver.quit();
    assert!(missing.is_empty(), "fixtures the contracts name that the harness does not build: {missing:?}");
    assert!(failed.is_empty(), "fixtures not built as a person builds them: {failed:#?}");
}

#[test]
fn every_fixture_the_contracts_name_is_built_through_the_window_part_1() {
    built_through_the_window(0);
}

#[test]
fn every_fixture_the_contracts_name_is_built_through_the_window_part_2() {
    built_through_the_window(1);
}

#[test]
fn every_fixture_the_contracts_name_is_built_through_the_window_part_3() {
    built_through_the_window(2);
}

#[test]
fn every_fixture_the_contracts_name_is_built_through_the_window_part_4() {
    built_through_the_window(3);
}

#[test]
fn every_fixture_the_contracts_name_is_built_through_the_window_part_5() {
    built_through_the_window(4);
}

#[test]
fn every_fixture_the_contracts_name_is_built_through_the_window_part_6() {
    built_through_the_window(5);
}

#[test]
fn every_fixture_the_contracts_name_is_built_through_the_window_part_7() {
    built_through_the_window(6);
}

#[test]
fn every_fixture_the_contracts_name_is_built_through_the_window_part_8() {
    built_through_the_window(7);
}

#[test]
fn every_fixture_the_contracts_name_is_built_through_the_window_part_9() {
    built_through_the_window(8);
}

#[test]
fn every_fixture_the_contracts_name_is_built_through_the_window_part_10() {
    built_through_the_window(9);
}

#[test]
fn every_fixture_the_contracts_name_is_built_through_the_window_part_11() {
    built_through_the_window(10);
}

#[test]
fn every_fixture_the_contracts_name_is_built_through_the_window_part_12() {
    built_through_the_window(11);
}

#[test]
fn every_fixture_has_its_own_code_and_is_found_by_it() {
    for fixture in Fixture::ALL {
        let code = qymcad_tool::FixtureCode::new(fixture.code()).expect("a fixture's code is a code");
        let named = qymcad_tool::FixtureRef::Builtin(code);
        assert_eq!(Fixture::of(&named), Some(fixture), "{} is found by its code", fixture.code());
        let same = Fixture::ALL.iter().filter(|other| other.code() == fixture.code()).count();
        assert_eq!(same, 1, "{} is the code of one fixture", fixture.code());
    }
}

/// Every place a fixture is built in and whether a named value stands before it (the root with none is every other
/// probe's own).
const SETUPS: [Setup; 7] = [
    Setup { place: Place::Root, parameter: Parameter::Named },
    Setup { place: Place::PartInAssembly, parameter: Parameter::None },
    Setup { place: Place::PartInAssembly, parameter: Parameter::Named },
    Setup { place: Place::Subassembly, parameter: Parameter::None },
    Setup { place: Place::Subassembly, parameter: Parameter::Named },
    Setup { place: Place::AssemblyOverPart, parameter: Parameter::None },
    Setup { place: Place::AssemblyOverPart, parameter: Parameter::Named },
];

/// How many parts the fixtures placed are dealt into: 469 builds, 16 or 17 a part; measured, an assembly takes 14 s to
/// build through the window.
const PLACED_PARTS: usize = 28;

/// A fixture and where it is built.
#[derive(Clone, Copy, Debug)]
struct Placed {
    setup: Setup,
    fixture: Fixture,
}

/// The builds of the `part`-th part: every place with every fixture, dealt one by one, so the assemblies spread over
/// the parts.
fn placed_of(part: usize) -> impl Iterator<Item = Placed> {
    let of_setup = |setup| Fixture::ALL.into_iter().map(move |fixture| Placed { setup, fixture });
    SETUPS.into_iter().flat_map(of_setup).skip(part).step_by(PLACED_PARTS)
}

/// The builds of the `part`-th part made through the window, each holding what holds after every step, the name of the
/// value before it reading its value.
fn placed_through_the_window(part: usize) {
    if !Tier::of_run().covers(Tier::Full) {
        return;
    }
    let mut driver = start("fixtures-placed");
    let mut failed: Vec<String> = Vec::new();
    for Placed { setup, fixture } in placed_of(part) {
        let before = Snapshot::of(&driver).expect("the program runs");
        if let Err(error) = fixture.build_in(&mut driver, setup) {
            failed.push(format!("{} {setup:?}: {error}", fixture.code()));
            let _down = driver.put_down();
            continue;
        }
        let checked = check_all(&mut driver, &before, StepKind::File);
        if !checked.violations.is_empty() {
            failed.push(format!("{} {setup:?}: {:?}", fixture.code(), checked.violations));
        }
        if setup.parameter == Parameter::Named {
            let name = qymcad_value::Ident::new(PARAMETER).expect("the parameter is a name");
            let value = driver.harness().read(|read| read.state().evaluation.number_of_name(&name).ok()).flatten();
            if value.is_none_or(|value| (value - PARAMETER_VALUE).abs() > 1e-9) {
                failed.push(format!("{} {setup:?}: the parameter reads {value:?}", fixture.code()));
            }
        }
    }
    driver.quit();
    assert!(failed.is_empty(), "fixtures not built where a context places them: {failed:#?}");
}

#[test]
fn every_fixture_placed_is_of_one_part() {
    let mut dealt: Vec<String> = (0..PLACED_PARTS)
        .flat_map(placed_of)
        .map(|Placed { setup, fixture }| format!("{setup:?} {fixture:?}"))
        .collect();
    let all = dealt.len();
    dealt.sort();
    dealt.dedup();
    assert_eq!(all, SETUPS.len() * Fixture::ALL.len(), "every fixture in every place");
    assert_eq!(dealt.len(), all, "each of them once");
}

/// The checks of the parts, one a part, from one list.
macro_rules! placed_parts {
    ($($name:ident = $part:expr),* $(,)?) => {
        const _: () = assert!([$($part),*].len() == PLACED_PARTS, "a check for every part");
        $(
            #[test]
            fn $name() {
                placed_through_the_window($part);
            }
        )*
    };
}

placed_parts! {
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_00 = 0,
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_01 = 1,
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_02 = 2,
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_03 = 3,
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_04 = 4,
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_05 = 5,
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_06 = 6,
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_07 = 7,
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_08 = 8,
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_09 = 9,
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_10 = 10,
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_11 = 11,
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_12 = 12,
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_13 = 13,
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_14 = 14,
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_15 = 15,
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_16 = 16,
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_17 = 17,
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_18 = 18,
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_19 = 19,
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_20 = 20,
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_21 = 21,
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_22 = 22,
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_23 = 23,
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_24 = 24,
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_25 = 25,
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_26 = 26,
    every_fixture_is_built_in_every_place_and_after_a_named_value_part_27 = 27,
}

/// Where the parts of a fixture stand: the parts inside the assembly worked in and the parts outside it.
#[derive(Debug, PartialEq)]
struct PartsPlaced {
    inside: usize,
    outside: usize,
}

/// AN ASSEMBLY FIXTURE PLACED IN A SUBASSEMBLY IS BUILT INSIDE IT, as `Place::Subassembly` says: the subassembly the
/// fixture made is the assembly worked in after it, and both blocks stand in it. Red before the new subassembly was
/// entered as it is made: the root stayed worked in, the blocks stood there and the subassembly was left empty.
#[test]
fn an_assembly_fixture_placed_in_a_subassembly_is_built_inside_it() {
    let mut driver = start("fixture-in-subassembly");
    let setup = Setup { place: Place::Subassembly, parameter: Parameter::None };
    Fixture::TwoBlocksInAssembly.build_in(&mut driver, setup).expect("two blocks in a subassembly");
    let worked_in = driver.harness().read(|read| read.context().active()).flatten();
    let placed = driver.harness().read(|read| {
        let doc = read.doc();
        let tree = doc.components();
        let parts: Vec<_> = tree.store().iter().filter(|c| c.kind == qymcad_doc::ComponentKind::Part).collect();
        let inside =
            parts.iter().filter(|c| worked_in.is_some_and(|sub| tree.within(Nest { inner: c.id, outer: sub }))).count();
        PartsPlaced { inside, outside: parts.len() - inside }
    });
    driver.quit();
    assert!(worked_in.is_some(), "the root is worked in after the fixture");
    assert_eq!(placed, Some(PartsPlaced { inside: 2, outside: 0 }), "the blocks of the fixture");
}

/// A DOUBLE CLICK ON THE ROW OF A SUBASSEMBLY STEPS INTO IT: the two blocks in a subassembly, the root worked in again,
/// a double click on the subassembly's row makes it the assembly worked in.
#[test]
fn a_double_click_on_the_row_of_a_subassembly_steps_into_it() {
    let mut driver = start("step-into-subassembly");
    let setup = Setup { place: Place::Subassembly, parameter: Parameter::None };
    Fixture::TwoBlocksInAssembly.build_in(&mut driver, setup).expect("two blocks in a subassembly");
    let sub = driver.harness().read(|read| read.context().active()).flatten().expect("the subassembly is worked in");
    driver.finish_open().expect("the root worked in again");
    let at_root = driver.harness().read(|read| read.context().active()).flatten();
    driver.open_row(qymcad_doc::AnyId::Component(sub)).expect("the subassembly's row double-clicked");
    driver.settle().expect("the program comes to rest");
    let worked_in = driver.harness().read(|read| read.context().active()).flatten();
    driver.quit();
    assert_ne!(at_root, Some(sub), "GUARD: the root is worked in before the double click");
    assert_eq!(worked_in, Some(sub), "the double click on the subassembly's row worked in {worked_in:?}");
}

/// A FIXTURE BUILT AFTER A TOOL WAS PUT DOWN ON ANOTHER CHOICE LAYS WHAT IT LAYS ON A FRESH PROGRAM: the rectangle
/// taken, each choice of its way that is not a fresh take's chosen, a rectangle drawn and the tool put down - as the
/// steps of a chain leave it - then the rectangle of [`Fixture::RectangleInSketch`] built on the same program; its lines
/// are the ones a fresh program's build lays, and no tool keeps a choice off a fresh take's after the build. Red before:
/// a rectangle kept from its centre laid the fixture's rectangle about its first corner.
#[test]
fn a_fixture_built_after_a_tool_was_put_down_on_another_choice_lays_what_it_lays_fresh() {
    let mut fresh = start("fixture-fresh");
    Fixture::RectangleInSketch.build(&mut fresh).expect("the rectangle on a fresh program");
    let laid = crate::sketch::line_ends(&mut fresh);
    let rect = fresh.tool("sketch", code!("rect")).expect("the rectangle");
    let spec = fresh.harness().spec(&rect).expect("the spec of the rectangle");
    fresh.quit();
    let mut faults = Vec::new();
    for group in &spec.modes {
        for choice in group.choices.iter().filter(|choice| choice.key != group.default) {
            let mut driver = start("fixture-after-choice");
            Fixture::LineInSketch.build(&mut driver).expect("a sketch");
            driver.take(&rect).expect("taken");
            let mode = ModeIs { group: group.key.clone(), choice: choice.key.clone() };
            driver.set_mode(&mode).expect("the choice pressed");
            driver.click_aim(&Aim::Sheet(Point2 { x: 60.0, y: 60.0 })).expect("a first point");
            driver.click_aim(&Aim::Sheet(Point2 { x: 70.0, y: 75.0 })).expect("a second point");
            driver.put_down().expect("put down");
            assert!(!driver.harness().kept_off_fresh().is_empty(), "GUARD: the rectangle keeps {mode:?}");
            match Fixture::RectangleInSketch.build(&mut driver) {
                Ok(()) => {
                    let after = crate::sketch::line_ends(&mut driver);
                    let kept = driver.harness().kept_off_fresh();
                    if after != laid || !kept.is_empty() {
                        faults.push(format!("{mode:?}: lines {after:?} against {laid:?}, kept {kept:?}"));
                    }
                }
                Err(error) => faults.push(format!("{mode:?}: {error}")),
            }
            driver.quit();
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A FIXTURE IS DRAWN OF ORDINARY CURVES WHATEVER THE CONSTRUCTION WAS LEFT AT: construction switched on with X in a
/// sketch, then a fixture of a corner built - its two lines are geometry, as a fresh program draws them, and the
/// switch of construction stands off again.
///
/// Reported behaviour: the construction a drawing tool's contract ticked stayed on for the next contract of the share,
/// its fixture was drawn of construction lines, and a corner of two of them was refused as no corner.
#[test]
fn a_fixture_is_drawn_of_ordinary_curves_whatever_the_construction_was_left_at() {
    let mut driver = start("fixture-after-construction");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    driver.key(egui::Key::X).expect("X pressed");
    driver.settle().expect("settled");
    Fixture::CornerInSketch.build(&mut driver).expect("the corner in a sketch");
    let sketch = driver.view().expect("the view").sketch.expect("the sketch of the corner open");
    let usages: Vec<qymcad_doc::EntityUse> = driver
        .harness()
        .read(|read| read.doc().sketch(sketch).map(|held| held.entities.iter().map(|e| e.usage).collect()))
        .flatten()
        .unwrap_or_default();
    driver.quit();
    assert!(!usages.is_empty(), "the corner's sketch holds no curve");
    assert!(
        usages.iter().all(|usage| *usage == qymcad_doc::EntityUse::Geometry),
        "the corner's curves drawn as {usages:?}"
    );
}
