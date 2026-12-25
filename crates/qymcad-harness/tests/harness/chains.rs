//! Generated chains of edits, driven through the window on a new part, hold after every step and come back by their
//! round trips (every step undone, every step redone, saved and opened). The number and the length of the chains
//! follow the run's tier, and the chains are dealt out one a check, each check drawing chains of its own: 32 chains of
//! up to 150 steps in a row are hours. A failing chain is shrunk and printed, and its seed is kept in a file of its
//! check beside this one, so the next run tries it first.

use proptest::test_runner::{Config, FileFailurePersistence, TestCaseError, TestRunner};
use qymcad_harness::{ChainBudget, Tier, edit_chain, run_chain};

use crate::start;

/// The chains the check `part` draws of those of `budget`: dealt one by one.
fn cases_of(part: u32, budget: ChainBudget) -> u32 {
    let parts = u32::try_from(DEALT.len()).expect("a count of checks");
    budget.cases / parts + u32::from(part < budget.cases % parts)
}

/// The chains of the check `part` hold, the seeds kept in `seeds` run first, at a tier that deals it none too.
fn the_chains_of_the_part_hold(part: u32, seeds: &'static str) {
    let tier = Tier::of_run();
    let config = Config {
        cases: cases_of(part, ChainBudget::of(tier)),
        failure_persistence: Some(Box::new(FileFailurePersistence::Direct(seeds))),
        ..Config::default()
    };
    let mut runner = TestRunner::new(config);
    // Every chain runs on a program started afresh: what a chain leaves (its document, its workbench, its windows)
    // never reaches the next, so a chain is a function of its steps alone and shrinks to the steps that fail.
    let result = runner.run(&edit_chain(tier), |steps| {
        let mut driver = start("chains");
        let report = run_chain(&mut driver, &steps);
        driver.quit();
        let report = report.map_err(|error| TestCaseError::fail(error.to_string()))?;
        if report.holds() {
            Ok(())
        } else {
            Err(TestCaseError::fail(format!("faults {:#?}, round trips {:#?}", report.faults, report.trips)))
        }
    });
    if let Err(failure) = result {
        panic!("a generated chain fails: {failure}");
    }
}

/// The checks of the parts, one a part, from one list, each with the file its seeds are kept in, in the source tree, so
/// a kept seed is seen in review.
macro_rules! parts {
    ($($name:ident = $part:literal in $seeds:literal),* $(,)?) => {
        /// The numbers of the checks the chains are dealt into: one chain each at the tier of a release.
        const DEALT: &[u32] = &[$($part),*];
        $(
            #[test]
            fn $name() {
                let seeds = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/harness/", $seeds, ".proptest-regressions");
                the_chains_of_the_part_hold($part, seeds);
            }
        )*
    };
}

parts! {
    generated_edit_chains_hold_after_every_step_and_come_back_part_00 = 0 in "chains",
    generated_edit_chains_hold_after_every_step_and_come_back_part_01 = 1 in "chains-01",
    generated_edit_chains_hold_after_every_step_and_come_back_part_02 = 2 in "chains-02",
    generated_edit_chains_hold_after_every_step_and_come_back_part_03 = 3 in "chains-03",
    generated_edit_chains_hold_after_every_step_and_come_back_part_04 = 4 in "chains-04",
    generated_edit_chains_hold_after_every_step_and_come_back_part_05 = 5 in "chains-05",
    generated_edit_chains_hold_after_every_step_and_come_back_part_06 = 6 in "chains-06",
    generated_edit_chains_hold_after_every_step_and_come_back_part_07 = 7 in "chains-07",
    generated_edit_chains_hold_after_every_step_and_come_back_part_08 = 8 in "chains-08",
    generated_edit_chains_hold_after_every_step_and_come_back_part_09 = 9 in "chains-09",
    generated_edit_chains_hold_after_every_step_and_come_back_part_10 = 10 in "chains-10",
    generated_edit_chains_hold_after_every_step_and_come_back_part_11 = 11 in "chains-11",
    generated_edit_chains_hold_after_every_step_and_come_back_part_12 = 12 in "chains-12",
    generated_edit_chains_hold_after_every_step_and_come_back_part_13 = 13 in "chains-13",
    generated_edit_chains_hold_after_every_step_and_come_back_part_14 = 14 in "chains-14",
    generated_edit_chains_hold_after_every_step_and_come_back_part_15 = 15 in "chains-15",
    generated_edit_chains_hold_after_every_step_and_come_back_part_16 = 16 in "chains-16",
    generated_edit_chains_hold_after_every_step_and_come_back_part_17 = 17 in "chains-17",
    generated_edit_chains_hold_after_every_step_and_come_back_part_18 = 18 in "chains-18",
    generated_edit_chains_hold_after_every_step_and_come_back_part_19 = 19 in "chains-19",
    generated_edit_chains_hold_after_every_step_and_come_back_part_20 = 20 in "chains-20",
    generated_edit_chains_hold_after_every_step_and_come_back_part_21 = 21 in "chains-21",
    generated_edit_chains_hold_after_every_step_and_come_back_part_22 = 22 in "chains-22",
    generated_edit_chains_hold_after_every_step_and_come_back_part_23 = 23 in "chains-23",
    generated_edit_chains_hold_after_every_step_and_come_back_part_24 = 24 in "chains-24",
    generated_edit_chains_hold_after_every_step_and_come_back_part_25 = 25 in "chains-25",
    generated_edit_chains_hold_after_every_step_and_come_back_part_26 = 26 in "chains-26",
    generated_edit_chains_hold_after_every_step_and_come_back_part_27 = 27 in "chains-27",
    generated_edit_chains_hold_after_every_step_and_come_back_part_28 = 28 in "chains-28",
    generated_edit_chains_hold_after_every_step_and_come_back_part_29 = 29 in "chains-29",
    generated_edit_chains_hold_after_every_step_and_come_back_part_30 = 30 in "chains-30",
    generated_edit_chains_hold_after_every_step_and_come_back_part_31 = 31 in "chains-31",
}

/// Every chain of a run is drawn by one check, at every tier.
#[test]
fn the_chains_of_a_run_are_dealt_out_whole() {
    for tier in [Tier::Fast, Tier::Full, Tier::Release, Tier::Time] {
        let cases = ChainBudget::of(tier).cases;
        assert_eq!(DEALT.iter().map(|part| cases_of(*part, ChainBudget::of(tier))).sum::<u32>(), cases, "{tier:?}");
    }
}
