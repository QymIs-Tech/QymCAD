//! Generated chains of edits, driven through the window on a new part, hold after every step and come back by their
//! round trips (every step undone, every step redone, saved and opened). The number and the length of the chains
//! follow the run's tier; a failing chain is shrunk and printed, and its seed is kept in
//! `chains.proptest-regressions` beside this file, so the next run tries it first.

use proptest::test_runner::{Config, FileFailurePersistence, TestCaseError, TestRunner};
use qymcad_harness::{ChainBudget, Tier, edit_chain, run_chain};

use crate::start;

/// Where the seeds of failing chains are kept: beside this file, in the source tree, so a kept seed is seen in review.
const KEPT_SEEDS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/harness/chains.proptest-regressions");

#[test]
fn generated_edit_chains_hold_after_every_step_and_come_back() {
    let tier = Tier::of_run();
    let config = Config {
        cases: ChainBudget::of(tier).cases,
        failure_persistence: Some(Box::new(FileFailurePersistence::Direct(KEPT_SEEDS))),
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
