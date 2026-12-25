//! THE CONTRACT OF EVERY REGISTERED TOOL, in a binary of its own: the longest run of the harness. Every registered tool
//! passes the points its contract generates, driven through the window from a fresh fixture. A point the window has no
//! door for yet is answered "not driven" with the door named, and listed; it is no pass.
//!
//! The tools are dealt into [`SHARES`] checks, each on a program of its own, which the test runner runs side by side:
//! one run of the 90 tools in a row took about 90 s a tool, two and a quarter hours, with nothing said on the way. Each
//! tool done is said on the error stream, so a share that stops is seen at the tool it stopped on.
//!
//! `QYMCAD_CONTRACTS` narrows a run to the tools named (`bench:tool` or a whole `bench`, comma-separated) and
//! `QYMCAD_POINTS` to the points named (as they are written in the report, comma-separated): a run while a tool is
//! mended. Unset, every tool and every point of the run's tier is driven.

use qymcad_harness::{Only, PointAnswer, Tier, run_contract_only};
use qymcad_tool::{ContractPoint, ToolContract};

use std::io::Write;
use std::path::Path;

use qymcad_harness::{CheckHome, ContractReport, Driver, Machine};

/// THE PROGRAM STARTED for the check `name` on a fresh home under the build's folder of checks, every add-on on.
fn start(name: &str) -> Driver {
    let home = CheckHome::under(Path::new(env!("CARGO_TARGET_TMPDIR")), name).expect("a home of the check");
    let _written = home
        .change_settings(|settings| {
            // every add-on the program ships, so its tools register and pass their contracts beside the CAD's
            let on = qymcad::harness::built_in_add_ons()
                .into_iter()
                .fold(settings.add_ons.clone(), |states, code| states.with(code, qymcad_settings::Switched::On));
            qymcad_settings::SettingsChange {
                field: qymcad_settings::FieldId::AddOns,
                value: qymcad_settings::SettingValue::AddOns(on),
            }
        })
        .expect("the add-ons switched on");
    match Driver::start(Machine::of(home)) {
        Ok(driver) => driver,
        Err(error) => panic!("the program starts: {error}"),
    }
}

/// The tools and the points a run is narrowed to by its environment.
struct Narrowed {
    tools: Vec<String>,
    points: Vec<String>,
}

impl Narrowed {
    fn of_run() -> Narrowed {
        let list = |name: &str| -> Vec<String> {
            std::env::var(name)
                .unwrap_or_default()
                .split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(str::to_owned)
                .collect()
        };
        Narrowed { tools: list("QYMCAD_CONTRACTS"), points: list("QYMCAD_POINTS") }
    }

    fn takes(&self, contract: &ToolContract) -> bool {
        let bench = contract.tool.bench.to_string();
        let tool = format!("{bench}:{}", contract.tool.tool.as_str());
        self.tools.is_empty() || self.tools.iter().any(|named| *named == bench || *named == tool)
    }

    fn points(&self) -> Vec<ContractPoint> {
        ALL_POINTS.into_iter().filter(|point| self.points.contains(&format!("{point:?}"))).collect()
    }
}

/// Every point, for the names a run is narrowed by.
const ALL_POINTS: [ContractPoint; 43] = [
    ContractPoint::Entry,
    ContractPoint::Bar,
    ContractPoint::Picks,
    ContractPoint::WrongPicks,
    ContractPoint::ValidValues,
    ContractPoint::InvalidValues,
    ContractPoint::Preview,
    ContractPoint::PreviewIsResult,
    ContractPoint::Apply,
    ContractPoint::ApplyByButton,
    ContractPoint::Cancel,
    ContractPoint::CancelByButton,
    ContractPoint::CancelLeavesNoTrace,
    ContractPoint::Result,
    ContractPoint::Undo,
    ContractPoint::SaveOpen,
    ContractPoint::Reopen,
    ContractPoint::ReopenRoundTrip,
    ContractPoint::ReopenedValues,
    ContractPoint::Upstream,
    ContractPoint::Dependency,
    ContractPoint::BaseGone,
    ContractPoint::ByParameter,
    ContractPoint::Contexts,
    ContractPoint::KernelRefusal,
    ContractPoint::Budget,
    ContractPoint::Help,
    ContractPoint::TakenBefore,
    ContractPoint::AtGeometry,
    ContractPoint::Tab,
    ContractPoint::EscSteps,
    ContractPoint::EnterWaits,
    ContractPoint::BarStays,
    ContractPoint::FormulaKept,
    ContractPoint::EveryField,
    ContractPoint::KeyEqualsButton,
    ContractPoint::LanguageKeepsBox,
    ContractPoint::Exclusive,
    ContractPoint::ItemValues,
    ContractPoint::Sequence,
    ContractPoint::OtherFixture,
    ContractPoint::ModeWalk,
    ContractPoint::CurveKinds,
];

/// What fails in the report of one tool, a line each: what its contract lacks, what it left of the window otherwise,
/// and every point failed with its faults.
fn faults_of(report: &ContractReport) -> Vec<String> {
    let mut failed = Vec::new();
    if !report.gaps.is_empty() {
        failed.push(format!("{:?}: the contract lacks {:?}", report.tool, report.gaps));
    }
    if !report.left.is_empty() {
        failed.push(format!("{:?}: the contract left the window otherwise: {:?}", report.tool, report.left));
    }
    failed.extend(report.points.iter().filter_map(|point| match &point.answer {
        PointAnswer::Failed { faults } => {
            Some(format!("{} {:?} {:?}: {faults:?}", report.tool.tool.as_str(), point.point, point.about))
        }
        PointAnswer::NotDriven { .. } | PointAnswer::Passed | PointAnswer::Skipped { .. } | PointAnswer::PassedOver => {
            None
        }
    }));
    failed
}

/// THE TOOLS OF ONE SHARE PASS THEIR CONTRACT POINTS: every `SHARES`-th registered tool from the `share`-th, on a
/// program of its own.
fn every_tool_of_the_share_passes_its_contract_points(share: usize) {
    let mut driver = start(&format!("contracts-{share}"));
    let narrowed = Narrowed::of_run();
    let only = Only { tier: Tier::of_run(), points: narrowed.points() };
    let contracts: Vec<ToolContract> = driver
        .harness()
        .contracts()
        .into_iter()
        .filter(|contract| narrowed.takes(contract))
        .enumerate()
        .filter(|(place, _)| place % SHARES == share)
        .map(|(_, contract)| contract)
        .collect();
    let reports: Vec<_> = contracts
        .iter()
        .map(|contract| {
            let report = run_contract_only(&mut driver, contract, &only);
            // said as it goes, not at the end: a share that stops shows the tool it stopped on and what failed before
            let red = faults_of(&report);
            let _said = writeln!(
                std::io::stderr(),
                "share {share}: {}:{} done, red {}: {red:#?}",
                contract.tool.bench,
                contract.tool.tool.as_str(),
                red.len()
            );
            report
        })
        .collect();
    driver.quit();
    let mut failed: Vec<String> = Vec::new();
    let mut not_driven: Vec<String> = Vec::new();
    let mut tally: Vec<String> = Vec::new();
    for report in &reports {
        failed.extend(faults_of(report));
        let mut passed = 0;
        let mut red = 0;
        for point in &report.points {
            match &point.answer {
                PointAnswer::Failed { .. } => red += 1,
                PointAnswer::NotDriven { gap } => {
                    not_driven.push(format!("{} {:?}: {gap:?}", report.tool.tool.as_str(), point.point));
                }
                PointAnswer::Passed => passed += 1,
                PointAnswer::Skipped { .. } | PointAnswer::PassedOver => {}
            }
        }
        tally.push(format!("{}:{} green {passed} red {red}", report.tool.bench, report.tool.tool.as_str()));
    }
    let _said = writeln!(std::io::stdout(), "points per tool: {tally:#?}");
    let _said = writeln!(std::io::stdout(), "points not driven, by the door missing: {not_driven:#?}");
    assert!(failed.is_empty(), "contract points that fail: {failed:#?}");
}

/// The checks of the shares, one a share, from one list: [`SHARES`] is the length of the list.
macro_rules! shares {
    ($($name:ident = $share:expr),* $(,)?) => {
        /// How many checks the tools are dealt into.
        const SHARES: usize = [$($share),*].len();
        $(
            #[test]
            fn $name() {
                every_tool_of_the_share_passes_its_contract_points($share);
            }
        )*
    };
}

shares! {
    every_registered_tool_passes_its_contract_points_share_00 = 0,
    every_registered_tool_passes_its_contract_points_share_01 = 1,
    every_registered_tool_passes_its_contract_points_share_02 = 2,
    every_registered_tool_passes_its_contract_points_share_03 = 3,
    every_registered_tool_passes_its_contract_points_share_04 = 4,
    every_registered_tool_passes_its_contract_points_share_05 = 5,
    every_registered_tool_passes_its_contract_points_share_06 = 6,
    every_registered_tool_passes_its_contract_points_share_07 = 7,
    every_registered_tool_passes_its_contract_points_share_08 = 8,
    every_registered_tool_passes_its_contract_points_share_09 = 9,
    every_registered_tool_passes_its_contract_points_share_10 = 10,
    every_registered_tool_passes_its_contract_points_share_11 = 11,
    every_registered_tool_passes_its_contract_points_share_12 = 12,
    every_registered_tool_passes_its_contract_points_share_13 = 13,
    every_registered_tool_passes_its_contract_points_share_14 = 14,
    every_registered_tool_passes_its_contract_points_share_15 = 15,
    every_registered_tool_passes_its_contract_points_share_16 = 16,
    every_registered_tool_passes_its_contract_points_share_17 = 17,
    every_registered_tool_passes_its_contract_points_share_18 = 18,
    every_registered_tool_passes_its_contract_points_share_19 = 19,
    every_registered_tool_passes_its_contract_points_share_20 = 20,
    every_registered_tool_passes_its_contract_points_share_21 = 21,
    every_registered_tool_passes_its_contract_points_share_22 = 22,
    every_registered_tool_passes_its_contract_points_share_23 = 23,
    every_registered_tool_passes_its_contract_points_share_24 = 24,
    every_registered_tool_passes_its_contract_points_share_25 = 25,
    every_registered_tool_passes_its_contract_points_share_26 = 26,
    every_registered_tool_passes_its_contract_points_share_27 = 27,
    every_registered_tool_passes_its_contract_points_share_28 = 28,
    every_registered_tool_passes_its_contract_points_share_29 = 29,
    every_registered_tool_passes_its_contract_points_share_30 = 30,
    every_registered_tool_passes_its_contract_points_share_31 = 31,
    every_registered_tool_passes_its_contract_points_share_32 = 32,
    every_registered_tool_passes_its_contract_points_share_33 = 33,
    every_registered_tool_passes_its_contract_points_share_34 = 34,
    every_registered_tool_passes_its_contract_points_share_35 = 35,
    every_registered_tool_passes_its_contract_points_share_36 = 36,
    every_registered_tool_passes_its_contract_points_share_37 = 37,
    every_registered_tool_passes_its_contract_points_share_38 = 38,
    every_registered_tool_passes_its_contract_points_share_39 = 39,
    every_registered_tool_passes_its_contract_points_share_40 = 40,
    every_registered_tool_passes_its_contract_points_share_41 = 41,
    every_registered_tool_passes_its_contract_points_share_42 = 42,
    every_registered_tool_passes_its_contract_points_share_43 = 43,
    every_registered_tool_passes_its_contract_points_share_44 = 44,
    every_registered_tool_passes_its_contract_points_share_45 = 45,
    every_registered_tool_passes_its_contract_points_share_46 = 46,
    every_registered_tool_passes_its_contract_points_share_47 = 47,
}

#[test]
fn the_registry_holds_contracts() {
    let driver = start("contracts-registry");
    let contracts = driver.harness().contracts();
    driver.quit();
    // a run narrowed by a name of no tool would pass every share with nothing run
    let narrowed = Narrowed::of_run();
    let taken = contracts.iter().filter(|contract| narrowed.takes(contract)).count();
    assert!(!contracts.is_empty(), "the registry holds no contracts");
    assert!(taken > 0, "the run is narrowed to no tool of the {} contracts", contracts.len());
}
