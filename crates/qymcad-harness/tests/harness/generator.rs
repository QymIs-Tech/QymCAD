//! The generator of the chains checked itself: every kind of step is drawn, every registered tool can be named, a seed
//! draws the same chain again, each tier's chains stay within their budget, and a chain that fails shrinks to the steps
//! it needs.

use std::collections::BTreeSet;

use proptest::strategy::{Strategy, ValueTree};
use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};
use qymcad_harness::{ChainBudget, EditStep, Heavy, TOOL_PLACES, Tier, edit_chain, edit_step};

use crate::start;

/// The kind of a step by its name. The match names every kind, so a kind added to the generator is added here or the
/// check does not build.
fn kind_of(step: &EditStep) -> &'static str {
    match step {
        EditStep::Block { .. } => "block",
        EditStep::Hole { .. } => "hole",
        EditStep::Fillet { .. } => "fillet",
        EditStep::Sketched { .. } => "sketched",
        EditStep::Contract { .. } => "contract",
        EditStep::Joint { .. } => "joint",
        EditStep::TakeAndLetGo { .. } => "take-and-let-go",
        EditStep::Click { .. } => "click",
        EditStep::Undo => "undo",
        EditStep::Redo => "redo",
        EditStep::Retype { .. } => "retype",
        EditStep::TypedRefused { .. } => "typed-refused",
        EditStep::Hurried { .. } => "hurried",
        EditStep::SaveOpen => "save-open",
    }
}

/// Every kind of step [`kind_of`] names.
const EVERY_KIND: [&str; 14] = [
    "block",
    "hole",
    "fillet",
    "sketched",
    "contract",
    "joint",
    "take-and-let-go",
    "click",
    "undo",
    "redo",
    "retype",
    "typed-refused",
    "hurried",
    "save-open",
];

/// A runner whose draws follow `seed` alone.
fn seeded(seed: u8) -> TestRunner {
    TestRunner::new_with_rng(Config::default(), TestRng::from_seed(RngAlgorithm::ChaCha, &[seed; 32]))
}

/// How many steps a check of the generator draws: enough that the rarest kind (weight 1 in 24) is drawn with a
/// certainty past one in a billion.
const DRAWS: usize = 2000;

#[test]
fn the_generator_draws_every_kind_of_step() {
    let mut runner = seeded(1);
    let strategy = edit_step();
    let drawn: BTreeSet<&str> =
        (0..DRAWS).map(|_| kind_of(&strategy.new_tree(&mut runner).expect("a step").current())).collect();
    let every: BTreeSet<&str> = EVERY_KIND.into_iter().collect();
    assert_eq!(drawn, every, "the kinds drawn are the kinds there are");
}

#[test]
fn a_seed_draws_the_same_chain_again_and_another_seed_another() {
    let draw = |seed: u8| -> Vec<Vec<EditStep>> {
        let mut runner = seeded(seed);
        let strategy = edit_chain(Tier::Full);
        (0..20).map(|_| strategy.new_tree(&mut runner).expect("a chain").current()).collect()
    };
    assert_eq!(draw(7), draw(7), "one seed, one series of chains");
    assert_ne!(draw(7), draw(8), "another seed, another series");
}

/// The most steps all the chains of a tier may hold together: what a run of that tier has time for, at about twenty
/// seconds a step through the window of the checks (measured: a block about 50 s, two blocks of an assembly about
/// 100 s, the light steps a few seconds each) - a minute on every change, two hours before a merge, a day before a
/// release.
fn step_budget(tier: Tier) -> u64 {
    match tier {
        Tier::Fast => 3,
        Tier::Full | Tier::Time => 360,
        Tier::Release => 4_800,
    }
}

#[test]
fn every_tier_draws_chains_within_its_budget_and_a_higher_tier_draws_more() {
    let tiers = [Tier::Fast, Tier::Full, Tier::Release, Tier::Time];
    for tier in tiers {
        let budget = ChainBudget::of(tier);
        let steps = u64::from(budget.cases) * u64::try_from(budget.most_steps).expect("a count");
        assert!(steps <= step_budget(tier), "{tier:?}: {steps} steps at most, budget {}", step_budget(tier));
        let mut runner = seeded(3);
        let strategy = edit_chain(tier);
        for _ in 0..50 {
            let chain = strategy.new_tree(&mut runner).expect("a chain").current();
            assert!((1..=budget.most_steps).contains(&chain.len()), "{tier:?}: a chain of {} steps", chain.len());
            let builds = chain.iter().any(|step| matches!(step, EditStep::Contract { .. } | EditStep::Joint { .. }));
            assert!(budget.heavy == Heavy::Drawn || !builds, "{tier:?} leaves out the steps that build a document");
        }
    }
    let [fast, full, release] = [Tier::Fast, Tier::Full, Tier::Release].map(ChainBudget::of);
    assert!(fast.cases < full.cases && full.cases < release.cases, "more chains up the tiers");
    assert!(fast.most_steps < full.most_steps && full.most_steps < release.most_steps, "longer chains up the tiers");
}

#[test]
fn every_registered_tool_can_be_named_by_a_step() {
    let driver = start("generator-tools");
    let tools = driver.harness().contracts().len();
    driver.quit();
    assert!(tools > 0, "the registry holds tools");
    assert!(TOOL_PLACES >= tools, "{TOOL_PLACES} places name every one of {tools} tools");
}

/// A CHAIN THAT FAILS SHRINKS TO THE STEPS IT NEEDS: a property that fails on any chain holding an undo, run over the
/// chains of the full tier, is answered by proptest with the one step that fails it: a chain of one undo.
#[test]
fn a_chain_failing_on_one_step_shrinks_to_that_step_alone() {
    let mut runner = seeded(5);
    let found = runner.run(&edit_chain(Tier::Full), |chain| {
        proptest::prop_assert!(!chain.contains(&EditStep::Undo), "the chain holds an undo");
        Ok(())
    });
    let Err(proptest::test_runner::TestError::Fail(_, shrunk)) = found else {
        panic!("GUARD: some chain of the full tier holds an undo: {found:?}");
    };
    assert_eq!(shrunk, vec![EditStep::Undo], "the failing chain shrank to {shrunk:?}");
}
