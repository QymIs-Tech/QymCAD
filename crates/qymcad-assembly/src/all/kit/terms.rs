//! The terms of the contracts of the tools of the Assembly: what one starts from, the outcomes the harness counts on
//! an assembly, the places of the fixtures' faces the clicks aim at. The one job owned here: a contract of an assembly
//! tool is written as its own cases over one basis, so every tool states its fixtures, its runs of clicks, what follows
//! it upstream and downstream and its counts the same way.

use std::time::Duration;

use qymcad_doc::FeatureCode;
use qymcad_math::Point3;
use qymcad_phrase::{Key, MessageKey};
use qymcad_tool::{
    Aim, Budget, Code, ContractPoint, Dependency, Downstream, FieldCase, FixtureCase, ModeCase, ModeOutcome, Outcome,
    PartsOutcome, RefusalKind, SequenceCase, Skip, SkipWhy, SwitchCase, ToolContract, ToolId, Upstream, WorkbenchId,
    WrongAim,
};

use crate::common::{KitFault, PART_BENCH, builtin};
use qymcad_tool::kit::fixture;

/// What a contract of an assembly tool starts from; the cases of its modes and fields are the tool's own to add.
pub(crate) struct Basis {
    /// The tool.
    pub(crate) tool: ToolId,
    /// The fixture's code.
    pub(crate) fixture: &'static str,
    /// The ordinary clicks.
    pub(crate) picks: Vec<Aim>,
    /// The clicks refused besides a click on empty space.
    pub(crate) wrong: Vec<WrongAim>,
    /// A typical value of each field shown on a fresh take and what it makes.
    pub(crate) typical: Vec<FieldCase>,
    /// A typical value of each field shown on the record the ordinary result made, reopened, and what it makes.
    pub(crate) reopened: Vec<FieldCase>,
    /// What each mode makes.
    pub(crate) modes: Vec<ModeCase>,
    /// What each switch set makes.
    pub(crate) switches: Vec<SwitchCase>,
    /// The points that do not apply, each with its reason (the typical values of fields hidden on a fresh take).
    pub(crate) skips: Vec<Skip>,
    /// What the ordinary clicks and values make.
    pub(crate) result: Outcome,
    /// The kind of node an Apply puts in the timeline: a pattern and a mirrored part are nodes, a joint, a mate and a
    /// connector are records of the assembly beside the timeline.
    pub(crate) node: Option<FeatureCode>,
    /// The name of the undo step: the tool's name, none for a tool of the view.
    pub(crate) undo: Option<Key>,
    /// The other documents the tool is used on and what it makes there.
    pub(crate) fixtures: Vec<FixtureCase>,
    /// The runs of clicks and what the tool holds or makes after each.
    pub(crate) sequences: Vec<SequenceCase>,
    /// What follows the node upstream and downstream, for a tool that makes one.
    pub(crate) follows: Follows,
}

/// What follows the node a tool makes: a change upstream and a node downstream.
#[derive(Default)]
pub(crate) struct Follows {
    /// A change upstream and what the node makes after it.
    pub(crate) upstream: Option<Upstream>,
    /// A node downstream that follows a change of the node.
    pub(crate) dependency: Option<Dependency>,
}

/// A point of space no body of the fixtures reaches, above them and inside the view they are seen in: a click there
/// takes nothing.
pub(crate) const AWAY: Point3 = qymcad_tool::kit::NOWHERE;

/// The time an Apply of an assembly tool may take, as the old contracts gave it (10 s: a solve of the assembly).
const APPLY: Duration = Duration::from_secs(10);

/// The time one frame may take with the tool in hand.
const FRAME: Duration = Duration::from_millis(2000);

/// The contract of an assembly tool: the ordinary clicks, a click on empty space refused besides the wrong clicks
/// given, one undo step named after the tool (none for a tool of the view), the node the Apply puts in the timeline.
///
/// # Errors
///
/// A fixture code that is no code.
pub(crate) fn contract(basis: Basis) -> Result<ToolContract, KitFault> {
    let mut wrong = vec![WrongAim { aim: Aim::Space(AWAY), refused: RefusalKind::Missed }];
    wrong.extend(basis.wrong);
    let steps = u32::from(basis.undo.is_some());
    Ok(ToolContract {
        taken: qymcad_tool::TakenBy::Command,
        fixtures: basis.fixtures,
        items: Vec::new(),
        sequences: basis.sequences,
        reopened: basis.reopened,
        switches: basis.switches,
        tool: basis.tool,
        fixture: fixture(basis.fixture)?,
        picks: basis.picks,
        wrong,
        typical: basis.typical,
        words: Vec::new(),
        modes: basis.modes,
        result: basis.result,
        node: basis.node,
        undo: basis.undo.map(builtin),
        undo_steps: steps,
        kernel_refusal: None,
        upstream: basis.follows.upstream,
        dependency: basis.follows.dependency,
        contexts: Vec::new(),
        curves: Vec::new(),
        budget: Budget { apply: APPLY, frame: FRAME },
        skips: basis.skips,
    })
}

/// Another document a tool is used on: its clicks there and what they build.
///
/// # Errors
///
/// A code that is no code.
pub(crate) fn elsewhere(code: &'static str, picks: Vec<Aim>, outcome: Outcome) -> Result<FixtureCase, KitFault> {
    Ok(FixtureCase {
        fixture: fixture(code)?,
        picks,
        outcome: ModeOutcome::Builds(outcome),
        mode: None,
        setup: qymcad_tool::FixtureSetup::default(),
    })
}

/// The skip of the typical values of the fields hidden on a fresh take: their values are checked in the switch cases
/// that show them, and on the reopened record.
pub(crate) fn hidden_skipped() -> Vec<Skip> {
    vec![Skip { point: ContractPoint::ValidValues, why: SkipWhy::HiddenByDefault }]
}

/// A refusal said by its words.
pub(crate) fn said(words: Key) -> RefusalKind {
    RefusalKind::Said(MessageKey::Builtin(words))
}

/// A click on empty space refused in `words`, the released words of a miss of the tool, wherever its contract clicks
/// on nothing.
pub(crate) fn missed_said(contract: &mut ToolContract, words: Key) {
    for wrong in contract.wrong.iter_mut().filter(|wrong| matches!(wrong.aim, Aim::Space(_))) {
        wrong.refused = said(words);
    }
}

/// The counts of an assembly as the harness measures them.
pub(crate) struct Counts {
    /// The parts.
    pub(crate) parts: u32,
    /// The parts grounded.
    pub(crate) grounded: u32,
    /// The joints.
    pub(crate) joints: u32,
    /// The assemblies.
    pub(crate) assemblies: u32,
}

/// The outcome of these counts, mates, connectors and relations not counted.
pub(crate) fn parts(counts: &Counts) -> Outcome {
    Outcome::Parts(PartsOutcome {
        parts: counts.parts,
        grounded: counts.grounded,
        joints: counts.joints,
        assemblies: counts.assemblies,
        mates: None,
        connectors: None,
        relations: None,
        source: None,
    })
}

/// The mates, connectors and relations an outcome counts besides the parts, each when it is counted.
#[derive(Clone, Copy, Default)]
pub(crate) struct Records {
    /// The mates.
    pub(crate) mates: Option<u32>,
    /// The connectors.
    pub(crate) connectors: Option<u32>,
    /// The relations between joints.
    pub(crate) relations: Option<u32>,
}

/// The outcome of these counts with the mates, connectors and relations counted as `records` says.
pub(crate) fn counted(counts: &Counts, records: Records) -> Outcome {
    Outcome::Parts(PartsOutcome {
        parts: counts.parts,
        grounded: counts.grounded,
        joints: counts.joints,
        assemblies: counts.assemblies,
        mates: records.mates,
        connectors: records.connectors,
        relations: records.relations,
        source: None,
    })
}

/// The name of the first block of the fixtures as the tree shows it: the part made by "New part", named by the
/// program's own count of parts.
pub(crate) const BLOCK: &str = "Part 1";

/// A face of the first block of the fixtures, seen through its top (the blocks are 40 x 30 x 10 on XY at the origin).
pub(crate) const FIRST_TOP: Point3 = qymcad_tool::kit::BLOCK.top();

/// A face of the first block of the fixtures, seen through its side facing -Y.
pub(crate) const FIRST_FRONT: Point3 = qymcad_tool::kit::BLOCK.front();

/// A face of the second block of the fixtures, standing 60 mm along X from the first.
pub(crate) const SECOND_TOP: Point3 = Point3 { x: 80.0, y: 15.0, z: 10.0 };

/// An edge of the first block: the middle of its top edge along X at the front.
pub(crate) const FIRST_EDGE: Point3 = Point3 { x: 20.0, y: 0.0, z: 10.0 };

/// A vertex of the first block: the corner of its top at the far end of X and Y.
pub(crate) const FIRST_CORNER: Point3 = qymcad_tool::kit::BLOCK.far_top_corner();

/// The tool of the Part that lays a sketch on a face: the node a contract lays downstream on the part the tool made.
const PART_SKETCH: &str = "sketch";

/// A sketch laid after a node of the Assembly, on the face of the part seen through `at`: the Part's new sketch on
/// that face, so a contract's node downstream is a node the person lays on the part the tool made. A part of an
/// assembly is moved by its component, never by a node of its own, so no move is laid.
///
/// # Errors
///
/// A code of the Part's tool that is no code.
pub(crate) fn sketched_after(at: Point3) -> Result<Downstream, KitFault> {
    Ok(Downstream {
        tool: ToolId { bench: WorkbenchId::new(PART_BENCH)?, tool: Code::new(PART_SKETCH)? },
        picks: vec![Aim::Face(at)],
        values: Vec::new(),
    })
}
