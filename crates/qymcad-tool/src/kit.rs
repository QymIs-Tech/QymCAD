//! The kit every workbench builds its tools, its contracts and its declarations with: the fault of a workbench's own
//! data, the record a group of tools hands to the registration, and the names built from the literals of a workbench
//! (its id, a tool's id, an article, a fixture, a key of the catalogue, a tool's head, a choice of a mode group), and
//! the contexts of work a contract is tried in when it lists none. The one job owned here: what every workbench needs
//! to declare its tools is written once, and a literal that is no name is said, never panicked on.

use std::sync::Arc;

use qymcad_help::ArticleId;
use qymcad_phrase::{Arg, Key, MessageKey, Phrase, Said, Tone, key};

use crate::{
    ActionId, ActionSpelling, ArticleRef, Binding, BodyGrab, ChoiceKey, Code, CodeError, ContextCase, ContextKind,
    FixtureCode, FixtureRef, IconRef, ModeChoice, ModeOutcome, Outcome, PartsOutcome, ProductSetFault, Tool,
    ToolContract, ToolHead, ToolId, WorkbenchId,
};

/// A fault of a workbench's own data: a literal of its crate that the checked type refuses. It never comes from the
/// person; the registry lists it and the program goes on without the workbench.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KitFault {
    /// A code of the workbench, a tool, a command, a card, a row or a key of a spec that is no code.
    Code {
        /// Why.
        error: CodeError,
    },
    /// A help path that is no article path.
    Article {
        /// The path.
        path: &'static str,
    },
    /// A factory key that is no binding.
    Binding {
        /// The spelling.
        text: &'static str,
    },
    /// A command code that names no action of the workbench's area.
    Action {
        /// The code.
        code: &'static str,
    },
    /// A tool whose head its command row gives, and no row takes it.
    Row {
        /// The code of the tool.
        tool: &'static str,
    },
    /// A help section name that is no section.
    Section {
        /// The name.
        name: &'static str,
    },
    /// A row of the workbench's section of the settings that is no row: its factory value refused by its own range,
    /// or a field the operation declares no range for.
    Setting {
        /// The name of the field in the workbench's record.
        name: &'static str,
    },
    /// The kinds a tool makes are not a set of kinds.
    Products {
        /// Why.
        fault: ProductSetFault,
    },
}

impl From<CodeError> for KitFault {
    fn from(error: CodeError) -> KitFault {
        KitFault::Code { error }
    }
}

impl From<ProductSetFault> for KitFault {
    fn from(fault: ProductSetFault) -> KitFault {
        KitFault::Products { fault }
    }
}

impl Said for KitFault {
    fn phrase(&self) -> Phrase {
        let text = |value: &str| Arg::Text(value.to_owned());
        match self {
            KitFault::Code { error } => error.phrase(),
            KitFault::Article { path } => Phrase::new(key!("workbench-bad-article")).with("path", text(path)),
            KitFault::Binding { text: spelling } => {
                Phrase::new(key!("workbench-bad-binding")).with("text", text(spelling))
            }
            KitFault::Action { code } => Phrase::new(key!("workbench-bad-action")).with("code", text(code)),
            KitFault::Row { tool } => Phrase::new(key!("workbench-no-row")).with("tool", text(tool)),
            KitFault::Section { name } => Phrase::new(key!("workbench-bad-section")).with("name", text(name)),
            KitFault::Setting { name } => Phrase::new(key!("workbench-bad-setting")).with("name", text(name)),
            KitFault::Products { fault } => fault.phrase(),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            KitFault::Code { .. }
            | KitFault::Article { .. }
            | KitFault::Binding { .. }
            | KitFault::Action { .. }
            | KitFault::Row { .. }
            | KitFault::Section { .. }
            | KitFault::Setting { .. }
            | KitFault::Products { .. } => Tone::Error,
        }
    }
}

/// What a group of tools hands to the registration: its tools, their contracts, what a press on the view takes with
/// nothing in hand, and the faults met building them. A group answers this record whole, so one tool whose data holds
/// a fault does not hide the others from the check that reports it.
pub struct ToolGroup<F> {
    /// The tools.
    pub tools: Vec<Arc<dyn Tool>>,
    /// Their contracts, one per tool.
    pub contracts: Vec<ToolContract>,
    /// What a press or a drag on a thing of the view takes with nothing in hand.
    pub grabs: Vec<BodyGrab>,
    /// The faults of the group's own data.
    pub faults: Vec<F>,
}

impl<F> Default for ToolGroup<F> {
    fn default() -> ToolGroup<F> {
        ToolGroup { tools: Vec::new(), contracts: Vec::new(), grabs: Vec::new(), faults: Vec::new() }
    }
}

/// A key of the program's own catalogue.
#[must_use]
pub fn builtin(key: Key) -> MessageKey {
    MessageKey::Builtin(key)
}

/// A workbench's id by its code.
///
/// # Errors
///
/// A code that is no code.
pub fn bench_id(code: &str) -> Result<WorkbenchId, KitFault> {
    Ok(WorkbenchId::new(code)?)
}

/// A tool of a workbench by its code.
///
/// # Errors
///
/// A code that is no code.
pub fn tool_id(bench: &WorkbenchId, code: &str) -> Result<ToolId, KitFault> {
    Ok(ToolId { bench: bench.clone(), tool: Code::new(code)? })
}

/// An article of the program's help by its path (`part/01-extrude`).
///
/// # Errors
///
/// A path that is no article path.
pub fn article(path: &'static str) -> Result<ArticleRef, KitFault> {
    ArticleId::new(path).map(ArticleRef::Builtin).ok_or(KitFault::Article { path })
}

/// The action of a command of a workbench, in the workbench's area of keys.
///
/// # Errors
///
/// A code that names no action.
pub fn action(bench: &WorkbenchId, code: &'static str) -> Result<ActionId, KitFault> {
    ActionId::new(ActionSpelling { area: bench.as_str(), action: code }).ok_or(KitFault::Action { code })
}

/// The factory key of a command by its spelling.
///
/// # Errors
///
/// A spelling that is no key.
pub fn binding(text: &'static str) -> Result<Binding, KitFault> {
    Binding::parse(text).ok_or(KitFault::Binding { text })
}

/// A fixture of the harness by its code.
///
/// # Errors
///
/// A code that is no code.
pub fn fixture(code: &str) -> Result<FixtureRef, KitFault> {
    Ok(FixtureRef::Builtin(FixtureCode::new(code)?))
}

/// The head of a tool: its name, which is also the name of its undo step, its icon and its help article.
///
/// # Errors
///
/// A help path that is no article path.
pub fn head(name: Key, icon: impl Into<IconRef>, help: &'static str) -> Result<ToolHead, KitFault> {
    Ok(ToolHead { name: builtin(name), icon: icon.into(), help: article(help)? })
}

/// One choice of a mode group of a bar, with its word and no icon.
#[must_use]
pub fn choice(key: &ChoiceKey, word: MessageKey) -> ModeChoice {
    ModeChoice { key: key.clone(), word, icon: None, hint: None }
}

/// The same choice with the words said when the pointer rests on it.
#[must_use]
pub fn hinted(choice: ModeChoice, hint: MessageKey) -> ModeChoice {
    ModeChoice { hint: Some(hint), ..choice }
}

/// THE CONTEXTS OF WORK OF A TOOL, for a contract that lists none of its own: the fixture built one level down, in
/// `down` (a part of an assembly for the work of a part or a sketch, a sub-assembly for the work of an assembly), and
/// the ordinary use after another tool of the workbench was taken, used and put down. In a part of an assembly the
/// tool makes what it makes at the root (the part stands where the root's part stands, so its bodies measure the
/// same); in a sub-assembly it makes one assembly more, the sub-assembly it stands in.
#[must_use]
pub fn with_contexts(mut contract: ToolContract, down: ContextKind) -> ToolContract {
    if contract.contexts.is_empty() {
        let below = match (down, &contract.result) {
            (ContextKind::Subassembly, Outcome::Parts(parts)) => {
                Outcome::Parts(PartsOutcome { assemblies: parts.assemblies + 1, ..parts.clone() })
            }
            (
                ContextKind::RootPart | ContextKind::PartInAssembly | ContextKind::Subassembly | ContextKind::AfterTool,
                other,
            ) => other.clone(),
        };
        contract.contexts = vec![
            ContextCase { context: down, outcome: ModeOutcome::Builds(below) },
            ContextCase { context: ContextKind::AfterTool, outcome: ModeOutcome::Builds(contract.result.clone()) },
        ];
    }
    contract
}

/// The size of a box-shaped block standing on XY from the origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockSize {
    /// Along X.
    pub width: f64,
    /// Along Y.
    pub depth: f64,
    /// Along Z.
    pub height: f64,
}

impl BlockSize {
    /// Its volume, mm^3.
    #[must_use]
    pub fn volume(self) -> f64 {
        self.width * self.depth * self.height
    }

    /// The middle of its top face, where the contracts click it.
    #[must_use]
    pub const fn top(self) -> qymcad_math::Point3 {
        qymcad_math::Point3 { x: self.width / 2.0, y: self.depth / 2.0, z: self.height }
    }

    /// The middle of its front face, the one facing -Y.
    #[must_use]
    pub const fn front(self) -> qymcad_math::Point3 {
        qymcad_math::Point3 { x: self.width / 2.0, y: 0.0, z: self.height / 2.0 }
    }

    /// The corner of its top at the far end of X and Y.
    #[must_use]
    pub const fn far_top_corner(self) -> qymcad_math::Point3 {
        qymcad_math::Point3 { x: self.width, y: self.depth, z: self.height }
    }
}

/// THE BLOCK OF THE CONTRACT FIXTURES: a 40 x 30 rectangle on XY from the origin, its first dimension the width along
/// X, extruded 10 - the one place its size is written; the harness builds it, the contracts of the workbenches click
/// it and state what the tools make of it.
pub const BLOCK: BlockSize = BlockSize { width: 40.0, depth: 30.0, height: 10.0 };

/// The width the first dimension of the fixtures' rectangle takes in the contracts' change upstream, mm (40 as built).
pub const WIDER: f64 = 50.0;

/// A point of empty space above every fixture and inside the view the fixtures are seen in (the window's view shows
/// some 130 mm about the origin at the 2.5 points per mm it opens at): a click there hits nothing. The line of sight
/// through it runs down to the plane XY beside the fixtures, past every body they hold.
pub const NOWHERE: qymcad_math::Point3 = qymcad_math::Point3 { x: -30.0, y: -30.0, z: 90.0 };
