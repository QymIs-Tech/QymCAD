//! A profile of a machine is read whole or refused with the problem that names what does not hold: the built-in ones
//! read and name a built-in controller, every problem is reached by its file and says its own words, and a size or a
//! rate reads exactly when it is above zero. The nose of the spindle is not known until the file tells its steps,
//! and its steps read back as told.

#[expect(dead_code, reason = "each probe of the post takes what it needs of the shared reference part")]
mod common;

use std::collections::BTreeSet;
use std::num::NonZeroU16;

use proptest::prelude::*;
use qymcad_home::{BuiltIn, Resource, ResourceBytes, RonWrong};
use qymcad_math::Length;
use qymcad_phrase::{Said, Tone};
use qymcad_post::{
    AxisRates, Machine, MachineProblem, NoseShown, SpindleRange, Table, ToolChange, Travels, built_in_controllers,
    built_in_machines,
};
use qymcad_toolpath::{ChangeSeconds, HolderStep, InputRefusal, SpindleNose};

/// The text of the built-in profile of a router, the one every row of the tables changes.
fn router() -> String {
    common::machine_source("generic-router")
}

/// The router with the text of `row`, standing there once, replaced.
fn router_with(row: &Row) -> String {
    let source = router();
    assert_eq!(source.matches(row.from).count(), 1, "`{}` stands once in the router", row.from);
    source.replacen(row.from, row.to, 1)
}

#[test]
fn every_built_in_machine_reads_and_names_a_built_in_controller() {
    let controllers: Vec<BuiltIn> = built_in_controllers();
    let machines = built_in_machines();
    assert_eq!(machines.len(), 17, "two of any size, five typical, ten of makers");
    for file in machines {
        let machine = Machine::read(file.bytes).expect("a built-in profile reads");
        assert_eq!(machine.id().as_str(), file.name.as_str(), "known by its file name");
        let named = machine.controller().as_str();
        assert!(
            controllers.iter().any(|built_in| built_in.name.as_str() == named),
            "{named} is no built-in controller"
        );
        if machine.id().as_str().starts_with("generic-") {
            assert_eq!(machine.travels(), Travels::Unknown, "nothing of a machine of any size is known");
            assert_eq!(machine.table(), Table::Unknown);
            assert_eq!(machine.spindle(), &SpindleRange::Unknown);
            assert_eq!(machine.tool_change(), ToolChange::ByHand);
        } else {
            assert_ne!(machine.travels(), Travels::Unknown, "{} says no travels", file.name.as_str());
            assert_ne!(machine.spindle(), &SpindleRange::Unknown, "{} says no speeds", file.name.as_str());
            let typical = machine.id().as_str().starts_with("typical-");
            assert_eq!(
                machine.source().is_empty(),
                typical,
                "{}: its maker's page is named, or it is typical",
                file.name.as_str()
            );
        }
    }
}

/// One broken file and the problem it must meet.
struct Row {
    /// The text as the router has it.
    from: &'static str,
    /// The text put in its place.
    to: &'static str,
    /// The problem.
    problem: MachineProblem,
}

#[test]
fn every_machine_problem_is_reached_by_its_file_and_says_its_own_words() {
    let row = |from, to, problem| Row { from, to, problem };
    let rows = [
        row(
            "travels: Unknown,",
            "travels: Unknwn,",
            MachineProblem::NotRon {
                line: 10,
                column: 14,
                wrong: RonWrong::Unknown { word: "Unknwn".to_owned(), known: &["Unknown", "Known"] },
            },
        ),
        row("format: 1,", "format: 2,", MachineProblem::Newer { format: 2 }),
        // a newer file holding a field this build does not know is said as newer, not as a word misspelt
        row("format: 1,", "format: 3, coolant_tank: 20,", MachineProblem::Newer { format: 3 }),
        row("id: \"generic-router\"", "id: \"\"", MachineProblem::BadId),
        row("controller: \"grbl\"", "controller: \" grbl\"", MachineProblem::BadController),
        row(
            "travels: Unknown",
            "travels: Known(x_mm: 300.0, y_mm: 0.0, z_mm: 45.0)",
            MachineProblem::TravelNotPositive,
        ),
        row(
            "table: Unknown",
            "table: Plate(width_mm: 300.0, depth_mm: 180.0, thickness_mm: -1.0)",
            MachineProblem::PlateNotPositive,
        ),
        row("spindle: Unknown", "spindle: Range(min_rpm: 12000.0, max_rpm: 8000.0)", MachineProblem::SpindleRangeBad),
        row("rapid: Unknown", "rapid: Known(xy_mm_min: 2000.0, z_mm_min: 0.0)", MachineProblem::RateNotPositive),
        row("tool_change: ByHand", "tool_change: Changer(pockets: 0)", MachineProblem::NoPockets),
        row(
            "tool_change: ByHand,",
            "tool_change: ByHand, tool_change_time: Known(seconds: 0.0),",
            MachineProblem::ChangeTimeNotPositive,
        ),
        row(
            "tool_change: ByHand,",
            "tool_change: ByHand, spindle_nose: Steps(steps: []),",
            MachineProblem::NoseBad { why: InputRefusal::HolderEmpty },
        ),
        row(
            "tool_change: ByHand,",
            "tool_change: ByHand, spindle_nose: Steps(steps: [(height_mm: 0.0, bottom_mm: 80.0, top_mm: 80.0)]),",
            MachineProblem::NoseBad { why: InputRefusal::HolderStepNotPositive { size: Length::mm(0.0) } },
        ),
    ];
    let mut faults = Vec::new();
    for row in &rows {
        let read = Machine::parse(router_with(row).as_bytes());
        if read.as_ref().err() != Some(&row.problem) {
            faults.push(format!("{} -> {}: {read:?}", row.from, row.to));
        }
    }
    let unread = [
        Machine::parse(&[0xff, 0xfe]).err(),
        Machine::parse(&vec![b' '; 17 * 1024]).err(),
        Machine::read(ResourceBytes::Folder(std::collections::BTreeMap::new()))
            .err()
            .filter(|refusal| refusal.phrase == MachineProblem::NotAFile.phrase())
            .map(|_| MachineProblem::NotAFile),
    ];
    assert_eq!(
        unread,
        [
            Some(MachineProblem::NotText),
            Some(MachineProblem::TooBig { limit: 16 * 1024 }),
            Some(MachineProblem::NotAFile)
        ]
    );
    let mut problems: Vec<MachineProblem> =
        rows.iter().map(|row| row.problem.clone()).chain(unread.into_iter().flatten()).collect();
    // a problem reached by two files says the words of its kind once
    problems.dedup_by(|one, other| one.phrase().key == other.phrase().key);
    let keys: BTreeSet<String> = problems.iter().map(|problem| problem.phrase().key.text().to_owned()).collect();
    assert_eq!(keys.len(), problems.len(), "two problems say the same words: {keys:?}");
    assert!(problems.iter().all(|problem| problem.tone() == Tone::Refusal));
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn the_nose_of_the_spindle_is_unknown_until_told_and_reads_back_its_steps() {
    let plain = Machine::parse(router().as_bytes()).expect("the router reads");
    assert_eq!(plain.spindle_nose(), None, "no line: no nose");
    let told = router().replacen(
        "tool_change: ByHand,",
        "tool_change: ByHand, spindle_nose: Steps(steps: [(height_mm: 40.0, bottom_mm: 80.0, top_mm: 80.0), \
         (height_mm: 60.0, bottom_mm: 100.0, top_mm: 120.0)]),",
        1,
    );
    let machine = Machine::parse(told.as_bytes()).expect("a nose of two steps reads");
    let step = |height, bottom, top| HolderStep {
        height: Length::mm(height),
        bottom: Length::mm(bottom),
        top: Length::mm(top),
    };
    assert_eq!(
        machine.spindle_nose().map(SpindleNose::steps),
        Some(&[step(40.0, 80.0, 80.0), step(60.0, 100.0, 120.0)][..])
    );
}

/// The narrowest a spindle of a typical machine stands over its holder, mm: wider than the nut of an ER11 collet (19),
/// the narrowest holder of the libraries, so a simulation draws the spindle over the holder and not the holder alone.
const SPINDLE_WIDER_THAN: f64 = 19.0;

/// THE SPINDLE OVER THE HOLDER OF EVERY BUILT-IN MACHINE: each typical machine carries a nose of its kind, one
/// cylinder wider than the nut of an ER11 collet, so its card shows it in fields; a machine of a maker and one of any
/// size tell none, as no page of a maker gives its sizes. Reported behaviour: the simulation drew the nut of the
/// collet with nothing over it on every machine.
#[test]
fn every_typical_machine_carries_a_spindle_over_its_holder_and_no_other_built_in_machine_invents_one() {
    for file in built_in_machines() {
        let machine = Machine::read(file.bytes).expect("a built-in profile reads");
        let id = machine.id().as_str();
        let shown = NoseShown::of(machine.spindle_nose());
        if id.starts_with("typical-") {
            assert!(
                matches!(shown, NoseShown::Cylinder(nose) if nose.diameter_mm > SPINDLE_WIDER_THAN),
                "{id} carries no spindle of one cylinder over its holder: {shown:?}"
            );
        } else {
            assert_eq!(shown, NoseShown::Unknown, "{id} tells a spindle no page gives");
        }
    }
}

/// A number of the whole range of a size, a speed or a rate: zero, below it, above it, and not a number.
fn any_number() -> impl Strategy<Value = f64> {
    prop_oneof![Just(0.0), Just(f64::NAN), Just(f64::INFINITY), Just(-f64::INFINITY), -1.0e6_f64..1.0e6]
}

/// A number as RON writes it; one that is not finite is written as -1, refused alike.
fn ron_number(value: f64) -> String {
    if value.is_finite() { format!("{value:?}") } else { "-1.0".to_owned() }
}

/// Whether `value` is a size, a speed or a rate the profile takes.
fn above_zero(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

/// A profile of the router with every part known, each number of the part named by the field it stands in.
#[derive(Clone, Copy)]
struct Known {
    /// The travels of X, Y and Z.
    travel: [f64; 3],
    /// The width, the depth and the thickness of the table.
    plate: [f64; 3],
    /// The slowest and the fastest speed of the spindle.
    spindle: [f64; 2],
    /// The rapids along XY and Z, then the fastest feeds along XY and Z.
    rates: [f64; 4],
    /// The pockets of the changer.
    pockets: u16,
}

impl Known {
    /// The text of the profile.
    fn source(&self) -> String {
        let [x, y, z] = self.travel.map(ron_number);
        let [width, depth, thickness] = self.plate.map(ron_number);
        let [min, max] = self.spindle.map(ron_number);
        let [rapid_xy, rapid_z, feed_xy, feed_z] = self.rates.map(ron_number);
        router()
            .replacen("travels: Unknown", &format!("travels: Known(x_mm: {x}, y_mm: {y}, z_mm: {z})"), 1)
            .replacen(
                "table: Unknown",
                &format!("table: Plate(width_mm: {width}, depth_mm: {depth}, thickness_mm: {thickness})"),
                1,
            )
            .replacen("spindle: Unknown", &format!("spindle: Range(min_rpm: {min}, max_rpm: {max})"), 1)
            .replacen("rapid: Unknown", &format!("rapid: Known(xy_mm_min: {rapid_xy}, z_mm_min: {rapid_z})"), 1)
            .replacen("feed_most: Unknown", &format!("feed_most: Known(xy_mm_min: {feed_xy}, z_mm_min: {feed_z})"), 1)
            .replacen("tool_change: ByHand", &format!("tool_change: Changer(pockets: {})", self.pockets), 1)
    }

    /// The problem the profile must meet, in the order the reader checks its parts; `None` when it reads.
    fn problem(&self) -> Option<MachineProblem> {
        let spindle_holds = self.spindle.iter().all(|rpm| above_zero(*rpm)) && self.spindle[0] <= self.spindle[1];
        [
            (!self.travel.iter().all(|mm| above_zero(*mm))).then_some(MachineProblem::TravelNotPositive),
            (!self.plate.iter().all(|mm| above_zero(*mm))).then_some(MachineProblem::PlateNotPositive),
            (!spindle_holds).then_some(MachineProblem::SpindleRangeBad),
            (!self.rates.iter().all(|rate| above_zero(*rate))).then_some(MachineProblem::RateNotPositive),
            (self.pockets == 0).then_some(MachineProblem::NoPockets),
        ]
        .into_iter()
        .flatten()
        .next()
    }
}

/// A number of a part read back, and the number it was written with.
#[derive(Clone, Copy, Debug)]
struct ReadBack {
    /// As read.
    read: f64,
    /// As written.
    written: f64,
}

impl ReadBack {
    /// Whether the number reads back to the precision it was written with.
    fn same(self) -> bool {
        (self.read - self.written).abs() <= 1e-9 * self.written.abs().max(1.0)
    }
}

proptest! {
    #[test]
    fn a_machine_of_any_sizes_is_refused_with_the_problem_of_its_first_part_not_above_zero(
        travel in [any_number(), any_number(), any_number()],
        plate in [any_number(), any_number(), any_number()],
        spindle in [any_number(), any_number()],
        rates in [any_number(), any_number(), any_number(), any_number()],
        pockets in 0_u16..=u16::MAX,
    ) {
        read_or_refused(&Known { travel, plate, spindle, rates, pockets })?;
    }

    #[test]
    fn a_machine_of_sizes_above_zero_reads_back_every_number_it_was_written_with(
        travel in [above(), above(), above()],
        plate in [above(), above(), above()],
        slowest in above(),
        faster in 0.0_f64..1.0e5,
        rates in [above(), above(), above(), above()],
        pockets in 1_u16..=u16::MAX,
    ) {
        let known = Known { travel, plate, spindle: [slowest, slowest + faster], rates, pockets };
        prop_assert_eq!(known.problem(), None);
        read_or_refused(&known)?;
    }
}

proptest! {
    /// THE TIME OF A TOOL CHANGE OF ANY NUMBER: one above zero reads back as written, any other is refused as such; a
    /// profile that does not say it, every built-in one included, holds none.
    #[test]
    fn a_tool_change_time_reads_back_as_written_and_one_not_above_zero_is_refused(seconds in any_number()) {
        let told = format!("tool_change: ByHand, tool_change_time: Known(seconds: {}),", ron_number(seconds));
        let read = Machine::parse(router().replacen("tool_change: ByHand,", &told, 1).as_bytes());
        if above_zero(seconds) {
            let machine = read.map_err(|problem| TestCaseError::fail(format!("{problem:?}")))?;
            let back = machine.change_time().map(ChangeSeconds::get);
            prop_assert!(
                back.is_some_and(|back| ReadBack { read: back, written: seconds }.same()),
                "{:?} read back of {}", back, seconds
            );
        } else {
            prop_assert_eq!(read.err(), Some(MachineProblem::ChangeTimeNotPositive));
        }
        let untold = Machine::parse(router().as_bytes()).map(|machine| machine.change_time());
        prop_assert_eq!(untold, Ok(None), "a profile that does not say it");
    }
}

/// A number above zero, over the range of a size, a speed or a rate.
fn above() -> impl Strategy<Value = f64> {
    1.0e-3_f64..1.0e6
}

/// THE PROFILE `known` READ: refused with the problem it must meet, else every number of it read back.
fn read_or_refused(known: &Known) -> Result<(), TestCaseError> {
    {
        let Known { travel, plate, spindle, rates, pockets } = *known;
        let read = Machine::parse(known.source().as_bytes());
        match (known.problem(), read) {
            (Some(problem), read) => prop_assert_eq!(read.err(), Some(problem)),
            (None, Err(problem)) => prop_assert!(false, "a profile of every part above zero refused: {:?}", problem),
            (None, Ok(machine)) => {
                let Travels::Known(travels) = machine.travels() else { return Err(TestCaseError::fail("travels")) };
                let Table::Plate(table) = machine.table() else { return Err(TestCaseError::fail("table")) };
                let SpindleRange::Range(range) = *machine.spindle() else { return Err(TestCaseError::fail("spindle")) };
                let (AxisRates::Known(rapid), AxisRates::Known(feed)) = (machine.rapid(), machine.feed_most()) else {
                    return Err(TestCaseError::fail("rates"));
                };
                let back = [
                    ReadBack { read: travels.x().mm, written: travel[0] },
                    ReadBack { read: travels.y().mm, written: travel[1] },
                    ReadBack { read: travels.z().mm, written: travel[2] },
                    ReadBack { read: table.width().mm, written: plate[0] },
                    ReadBack { read: table.depth().mm, written: plate[1] },
                    ReadBack { read: table.thickness().expect("told").mm, written: plate[2] },
                    ReadBack { read: range.min().rpm(), written: spindle[0] },
                    ReadBack { read: range.max().rpm(), written: spindle[1] },
                    ReadBack { read: rapid.xy.mm_per_min(), written: rates[0] },
                    ReadBack { read: rapid.z.mm_per_min(), written: rates[1] },
                    ReadBack { read: feed.xy.mm_per_min(), written: rates[2] },
                    ReadBack { read: feed.z.mm_per_min(), written: rates[3] },
                ];
                for (place, number) in back.into_iter().enumerate() {
                    prop_assert!(number.same(), "number {} read back: {:?}", place, number);
                }
                let changer = machine.tool_change();
                prop_assert_eq!(
                    changer,
                    ToolChange::Changer { pockets: NonZeroU16::new(pockets).expect("above zero") }
                );
            }
        }
    }
    Ok(())
}
