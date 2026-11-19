//! THE ORACLE OF AN OUTCOME NAMES WHAT IT FINDS: it says the document changed where it changed and holds where it
//! stands.

use qymcad_harness::{Fixture, Mismatch, Snapshot, ToolUse, outcome_holds};
use qymcad_math::Point3;
use qymcad_tool::{Aim, Outcome, code};

use crate::start;

#[test]
fn the_oracle_of_an_outcome_says_the_document_changed_and_holds_where_it_stands() {
    let mut driver = start("helpers-oracle");
    Fixture::Block.build(&mut driver).expect("the block");
    let before = Snapshot::of(&driver).expect("a snapshot");
    let still = outcome_holds(&mut driver, &Outcome::Unchanged, &before);
    let tool = driver.tool("part", code!("box")).expect("the box tool");
    let used = ToolUse::of(tool, vec![Aim::Space(Point3 { x: 80.0, y: 0.0, z: 0.0 })], Vec::new());
    driver.use_tool(&used).expect("the box placed");
    driver.settle().expect("settled");
    let changed = outcome_holds(&mut driver, &Outcome::Unchanged, &before);
    driver.quit();
    assert!(still.is_ok(), "nothing done, the oracle finds {still:?}");
    assert!(
        matches!(&changed, Err(found) if found.iter().any(|m| matches!(m, Mismatch::Changed))),
        "the document changed, the oracle finds {changed:?}"
    );
}
