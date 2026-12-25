//! THE RUNNER OF EVERY TOOL'S CONTRACT: the points of a contract are generated from the tool's spec and its contract
//! together ([`contract_points`]), and each point that runs is driven through the window from a fresh build of the
//! contract's fixture: the tool taken by its command, its clicks aimed at the model, its values typed into its fields,
//! Enter, Esc, F1, a save and an open - and what the program shows and holds compared with what the contract says,
//! with [`check_all`] after the point.
//!
//! - `flow`: the moves the points are made of (the ordinary use, a refusal read off the tool, a node reopened).
//! - `points`: what each point does and checks, the ones below apart.
//! - `follows`: a node following a change upstream of it, and a node laid downstream following it.
//! - `values`: the values of a field - its range swept, the bad texts refused at it, a formula over a named value, the
//!   number of one value of a slot.
//! - `preview`: the preview following the value, and the preview against what Apply builds.
//! - `places`: the contexts of work, the kinds of curve, the doors of entry.
//! - `window`: the bars that stay, the language changed with the tool in hand.
//!
//! Every point is answered: passed, failed with what failed, skipped with the reason the spec proves, or not driven
//! with the door of the window that is missing for it - never left out.

mod at_geometry;
mod flow;
mod follows;
mod fresh;
pub(crate) use flow::held_for;
pub use fresh::LeftOver;
mod picks;
mod places;
mod points;
mod preview;
mod reveal;
mod values;
mod window;
mod wrong;

use qymcad_tool::{
    About, Check, CheckPoint, ContractGap, ContractPoint, FieldKey, RefusalKind, SkipWhy, ToolContract, ToolId,
    ToolSpec, contract_points,
};

use crate::check::StepFault;
use crate::driver::Driver;
use crate::error::DriverError;
use crate::machine::Tier;
use crate::measure::Mismatch;

/// What a point of a contract came to.
#[derive(Clone, Debug)]
pub enum PointAnswer {
    /// It holds.
    Passed,
    /// It does not hold.
    Failed {
        /// What failed.
        faults: Vec<PointFault>,
    },
    /// It does not apply to the tool, for the reason its spec proves.
    Skipped {
        /// The reason.
        why: SkipWhy,
    },
    /// The window has no door the point could be driven through.
    NotDriven {
        /// The door missing.
        gap: Gap,
    },
    /// The run's tier does not reach the point.
    PassedOver,
}

/// What a tool was seen doing after Apply, against what its spec says follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterSeen {
    /// Put down where it was to start again.
    PutDown,
    /// Left in hand where it was to be put down.
    InHand,
    /// In hand again but still holding picks.
    Holding,
    /// A selection left where none was to be.
    Selected,
}

/// What failed at a point.
#[derive(Clone, Debug)]
pub enum PointFault {
    /// A gesture could not be made.
    Driver {
        /// Why.
        error: DriverError,
    },
    /// What the tool made is not what the contract says.
    Outcome {
        /// The differences.
        mismatches: Vec<Mismatch>,
    },
    /// Something that holds after every step did not hold after a step of the point.
    Steps {
        /// The steps, each with what did not hold after it.
        faults: Vec<StepFault>,
    },
    /// The tool is not in hand where it should be.
    NotInHand,
    /// The tool is still in hand where it should be put down.
    StillInHand,
    /// The selection stands after an Esc that puts down a tool a click on the selection took: the gizmo goes with the
    /// selection it was drawn on.
    SelectionKept,
    /// A refusal was expected and none was said.
    NotRefused,
    /// A choice the tool cannot take now was taken by a press of it.
    UnavailableTaken,
    /// An Enter refused was said on the status line another number of times than once.
    RefusalNotSaidOnce {
        /// How many times it was said.
        said: usize,
    },
    /// An Enter refused was said on the plate, which tells only what the tool is doing.
    RefusalOnPlate,
    /// A refusal was said with another cause than the contract's.
    OtherRefusal {
        /// The causes said.
        said: Vec<RefusalKind>,
    },
    /// The document changed where nothing may change.
    Changed,
    /// No preview was shown.
    NoPreview,
    /// The undo step is not named as the contract says.
    UndoName {
        /// The contract's.
        expected: Option<qymcad_phrase::MessageKey>,
        /// The name of the step made.
        found: Option<qymcad_phrase::MessageKey>,
    },
    /// Apply made another number of undo steps than the contract says.
    UndoSteps {
        /// The contract's.
        expected: u32,
        /// Made.
        found: usize,
    },
    /// Undo did not bring the document back.
    UndoNotBack,
    /// A mode group walked to another choice and back left the tool otherwise than the first choice did.
    ModeHanging,
    /// What it stands on deleted, the node stood built.
    BaseGoneNotRed,
    /// What it stands on deleted from its row, the record stayed in the document.
    BaseNotGone,
    /// Undo of the delete of what it stands on did not give the base back.
    BaseNotBack,
    /// Undo of the delete of what it stands on did not give the node back built.
    BaseBackRed,
    /// A door of the window did not open what a person opens by it.
    DoorShut {
        /// What the door is.
        door: &'static str,
    },
    /// A node laid red by Enter after what is named.
    BuiltRed {
        /// What was done before Enter.
        after: &'static str,
    },
    /// A pick clicked, its slot held nothing more.
    PickNotHeld,
    /// A pick clicked, the bar of the tool said nothing other than before.
    PickNotNamed,
    /// A pick clicked, nothing of the view lit up.
    PickNotLit,
    /// A pick clicked again, the tool did not let it go: its slots, its bar or the view stayed otherwise than before it.
    PickNotLetGo,
    /// The button of the tool pressed again with the tool in hand left it in hand as it stood.
    PressedAgainStays,
    /// After Apply the tool did otherwise than its spec says follows Apply: put down where it starts again, left in
    /// hand where it is put down, still holding picks where it starts again empty, or leaving a selection where it
    /// leaves none.
    AfterApplyOtherwise {
        /// What the spec says follows Apply.
        spec: qymcad_tool::AfterApply,
        /// What was seen instead.
        seen: AfterSeen,
    },
    /// Two numbers of the sweep of a field were taken and built the same body: the field reads one of them.
    SameBodyOfTwoValues {
        /// The numbers, as typed, in the order typed.
        texts: Vec<String>,
    },
    /// Tab left the keyboard where it was.
    TabStayed,
    /// The bar or the view moved when the tool was taken or put down.
    Moved,
    /// Apply or a frame took longer than the budget.
    OverBudget {
        /// Milliseconds taken.
        took_ms: u128,
        /// Milliseconds allowed.
        budget_ms: u128,
    },
    /// F1 did not open the help.
    HelpNotOpen,
    /// A field stands off the view: in a bar or a panel.
    FieldOffGeometry,
    /// The box of the fields stands over the place of the last click, where the pointer is.
    PointerCovered,
    /// A field of the tool is not on screen.
    FieldMissing,
    /// A formula typed came back as a number.
    FormulaLost,
    /// A slot holds another number of values than the contract says.
    SlotHeld {
        /// The contract's.
        expected: u32,
        /// Held.
        found: u32,
    },
    /// The tool lights another number of edges it will take than the contract says.
    Takes {
        /// The contract's.
        expected: u32,
        /// Lit.
        found: u32,
    },
    /// Another tool taken did not put this one down.
    NotExclusive,
    /// A number of the field's range was refused, or applied to nothing in words.
    ValueRefused {
        /// The text typed.
        text: String,
    },
    /// A bad text was taken by the field, or refused somewhere else than at the field.
    NotRefusedAtField {
        /// The text typed.
        text: String,
    },
    /// A field given back to the tool by being emptied ([`qymcad_tool::FieldDefault::Offered`]) was refused, or waited
    /// for a number.
    EmptiedNotGivenBack,
    /// A refusal was said with no words of the catalogue: its key stands on screen.
    RefusalWithoutWords {
        /// The text typed.
        text: String,
    },
    /// The preview stayed the same when the value changed.
    PreviewStill,
    /// The document took a step while the values were only previewed, before Apply.
    StepBeforeApply,
    /// What the preview showed is not what Apply built.
    PreviewNotResult {
        /// The differences, Apply's against the preview's.
        mismatches: Vec<Mismatch>,
    },
    /// A formula over a named value built something else than its number.
    ParameterNotFollowed {
        /// The differences, the formula's against the number's.
        mismatches: Vec<Mismatch>,
    },
    /// The language did not change in the settings window.
    LanguageNotChanged,
    /// After a change of language the box of the tool lost a field, or a field its text.
    BoxLost {
        /// The field.
        field: FieldKey,
    },
    /// The bar of the tools moved when the tool was taken or put down.
    ToolsBarMoved,
    /// The bar of the tool in hand moved while it was used.
    CommandBarMoved,
    /// The camera did not come back when the tool was put down.
    CameraMoved,
    /// The button of the tool's command is laid past the edge of the window.
    ButtonOffWindow,
}

/// A door of the window a point needs and the window does not have yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gap {
    /// No panel of the window makes or changes a parameter: a change of one upstream cannot be made.
    NoParameterPlace,
    /// The sketch the node reads holds no dimension whose caption the window lays: a node of no sketch, or a sketch
    /// with no dimension.
    NoDimensionPlace,
    /// The node made stands on no record before it a person could delete: it reads nothing but what it holds.
    NoBaseToDelete,
    /// The bar of the tool in hand ends in no button: the tool ends by its own clicks or by a key.
    NoEndButtons,
    /// The tool applied by its own clicks, so no Apply is left to give by its button.
    AppliedByClicks,
    /// The ordinary use put the tool down: no mode is left to walk.
    PutDownByUse,
    /// A context is built only from a fixture of the harness, not from a document of a plugin's archive.
    NoContextFixture,
    /// A downstream node laid by another tool's contract that the registry does not hold.
    NoDownstreamTool,
}

/// One point and what it came to.
#[derive(Clone, Debug)]
pub struct PointReport {
    /// The point.
    pub point: ContractPoint,
    /// What of the tool it is about.
    pub about: About,
    /// What it came to.
    pub answer: PointAnswer,
}

/// A contract run.
#[derive(Clone, Debug)]
pub struct ContractReport {
    /// The tool.
    pub tool: ToolId,
    /// What the contract lacks against its spec; no point is run when it lacks anything.
    pub gaps: Vec<ContractGap>,
    /// Every point.
    pub points: Vec<PointReport>,
    /// What the contract left of the window otherwise than it found it: the next contract would start elsewhere.
    pub left: Vec<LeftOver>,
}

impl ContractReport {
    /// Whether every point that ran passed and the contract lacks nothing.
    #[must_use]
    pub fn holds(&self) -> bool {
        self.gaps.is_empty()
            && self.left.is_empty()
            && self.points.iter().all(|point| !matches!(point.answer, PointAnswer::Failed { .. }))
    }
}

/// RUN EVERY CONTRACT of the registry at the run's tier: every point on [`Tier::Full`], the points of the tool as a
/// whole only on [`Tier::Fast`].
#[must_use]
pub fn run_contracts(driver: &mut Driver, tier: Tier) -> Vec<ContractReport> {
    driver.harness().contracts().iter().map(|contract| run_contract(driver, contract, tier)).collect()
}

/// Which points of a contract a run drives: those of a tier, and of them only the points named (all when none is).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Only {
    /// The tier of the run.
    pub tier: Tier,
    /// The points driven; empty drives every point.
    pub points: Vec<ContractPoint>,
}

/// RUN ONE CONTRACT: its points generated from the spec, each driven from a fresh fixture.
#[must_use]
pub fn run_contract(driver: &mut Driver, contract: &ToolContract, tier: Tier) -> ContractReport {
    run_contract_only(driver, contract, &Only { tier, points: Vec::new() })
}

/// RUN THE POINTS OF ONE CONTRACT `only` names; every other point is answered passed over.
#[must_use]
pub fn run_contract_only(driver: &mut Driver, contract: &ToolContract, only: &Only) -> ContractReport {
    let tier = only.tier;
    let tool = contract.tool.clone();
    let Some(spec) = driver.harness().spec(&tool) else {
        return ContractReport { tool, gaps: vec![ContractGap::OtherTool], points: Vec::new(), left: Vec::new() };
    };
    let points = match contract_points(&spec, contract) {
        Ok(points) => points,
        Err(gaps) => return ContractReport { tool, gaps, points: Vec::new(), left: Vec::new() },
    };
    // the state found is the one the contract's own fixture leaves: the fixture opens its workbench and the first
    // entry of a workbench writes its settings, neither of which is a trace of the contract before
    let found = run_contract_fixture(driver, contract, &spec);
    let mut reports = Vec::new();
    for CheckPoint { point, about, check } in points {
        let answer = match check {
            Check::Skipped(why) => PointAnswer::Skipped { why },
            Check::Run if !reaches(tier, &about) || !(only.points.is_empty() || only.points.contains(&point)) => {
                PointAnswer::PassedOver
            }
            Check::Run => {
                // a frame stalled in a point before is that point's fault: this one is measured from its own start
                driver.calm_frames();
                flow::Run::new(driver, contract, &spec).point(point, &about)
            }
        };
        reports.push(PointReport { point, about, answer });
    }
    let left = found.map(|found| found.left_by(&fresh::FreshState::of(driver))).unwrap_or_default();
    ContractReport { tool, gaps: Vec::new(), points: reports, left }
}

/// The state of the window once the contract's own fixture is built afresh; `None` when the fixture cannot be built,
/// and then every point that builds it fails and says why, so no state is measured to be left.
fn run_contract_fixture(driver: &mut Driver, contract: &ToolContract, spec: &ToolSpec) -> Option<fresh::FreshState> {
    match flow::Run::new(driver, contract, spec).fresh() {
        Ok(_) => Some(fresh::FreshState::of(driver)),
        Err(_) => None,
    }
}

/// Whether a run of `tier` drives a point about `about`: the tool as a whole, its doors, its modes, switches, items
/// and cases at every tier - a fast run blind to them let a tool's modes break unseen - and a field's range, a slot, a
/// context, a kind of curve on the full tier and above, for their cost.
fn reaches(tier: Tier, about: &About) -> bool {
    match about {
        About::Tool | About::Door(_) | About::Mode(_) | About::Switch(_) | About::Item(_) | About::Case(_) => true,
        About::Field(_) | About::Slot(_) | About::Context(_) | About::Curve(_) => tier.covers(Tier::Full),
    }
}

/// What a point came to: its own faults, and the steps of it after which something that holds after every step did
/// not.
fn answered(faults: Vec<PointFault>, steps: Vec<StepFault>) -> PointAnswer {
    let mut faults = faults;
    if !steps.is_empty() {
        faults.push(PointFault::Steps { faults: steps });
    }
    if faults.is_empty() { PointAnswer::Passed } else { PointAnswer::Failed { faults } }
}
