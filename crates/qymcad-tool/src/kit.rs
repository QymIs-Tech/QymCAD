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
    FixtureCode, FixtureRef, IconRef, ModeChoice, ModeOutcome, Outcome, ProductSetFault, Tool, ToolContract, ToolHead,
    ToolId, WorkbenchId,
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

/// THE CODE OF A WORLD AXIS AS A CHOICE OF A MODE GROUP: the one table of it, for every workbench that offers the
/// world's X, Y and Z on its bar (a pattern of components, a circular pattern of a part).
#[must_use]
pub fn axis_code(axis: qymcad_doc::Axis3) -> &'static str {
    match axis {
        qymcad_doc::Axis3::X => "x",
        qymcad_doc::Axis3::Y => "y",
        qymcad_doc::Axis3::Z => "z",
    }
}

/// The world axes as choices of a mode group, X, Y and Z, each said by its letter ([`axis_code`]). The assembly reads
/// the same choices through its own table of values of a bar, whose other members (kinds of joints and relations) are
/// worded by the assembly alone; a workbench outside it, the part, reads the world axis here.
///
/// # Errors
///
/// A code of the table that is no code.
pub fn axis_choices() -> Result<Vec<ModeChoice>, KitFault> {
    qymcad_doc::Axis3::ALL
        .iter()
        .map(|axis| Ok(choice(&ChoiceKey::new(axis_code(*axis))?, builtin(qymcad_doc::Axis3::word(*axis)))))
        .collect()
}

/// The world axis a choice of a mode group of [`axis_choices`] reads as; `fallback` for none or another choice.
#[must_use]
pub fn axis_chosen(choice: Option<&ChoiceKey>, fallback: qymcad_doc::Axis3) -> qymcad_doc::Axis3 {
    named_choice(qymcad_doc::Axis3::ALL, axis_code, choice.map(ChoiceKey::as_str)).unwrap_or(fallback)
}

/// THE CODE OF THE CHOICE "PICK AN AXIS" of a group of [`ring_axis_choices`].
pub const AXIS_PICK: &str = "pick";

/// What a group of [`ring_axis_choices`] reads as: a world axis, or an axis the person picks in the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingAxis {
    /// The world axis, through the origin.
    World(qymcad_doc::Axis3),
    /// An axis picked in the view: a datum axis, an edge, a round face, a line of a sketch.
    Picked,
}

/// THE AXIS OF A TURN AS ITS GROUP ON THE BAR OFFERS IT: X, Y and Z ([`axis_choices`]) and "Pick an axis", whose hint
/// says what a click takes. The one list of a circular pattern of bodies and of components alike, so both bars offer
/// the same.
///
/// # Errors
///
/// A code of the table that is no code.
pub fn ring_axis_choices() -> Result<Vec<ModeChoice>, KitFault> {
    let pick = hinted(
        choice(&ChoiceKey::new(AXIS_PICK)?, builtin(key!("opt-axis-pick"))),
        builtin(key!("cmd-array-axis-hint")),
    );
    axes_and(pick)
}

/// The world axes ([`axis_choices`]) and one choice more after them: the list of a ring and of a row.
fn axes_and(more: ModeChoice) -> Result<Vec<ModeChoice>, KitFault> {
    Ok(axis_choices()?.into_iter().chain(std::iter::once(more)).collect())
}

/// What a choice of a group of [`ring_axis_choices`] reads as; the world axis `fallback` for none.
#[must_use]
pub fn ring_axis_chosen(choice: Option<&ChoiceKey>, fallback: qymcad_doc::Axis3) -> RingAxis {
    if choice.map(ChoiceKey::as_str) == Some(AXIS_PICK) {
        return RingAxis::Picked;
    }
    RingAxis::World(axis_chosen(choice, fallback))
}

/// THE CODE OF THE CHOICE "EDGE" of a group of [`row_axis_choices`]: the row runs along a line picked in the view.
pub const AXIS_ALONG_EDGE: Code = qymcad_value::code!("edge");

/// What a group of [`row_axis_choices`] reads as: a world axis, or a line picked in the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowAxis {
    /// The world axis.
    World(qymcad_doc::Axis3),
    /// An edge or a line picked in the view.
    Edge,
}

/// THE AXIS OF A ROW AS ITS GROUP ON THE BAR OFFERS IT: X, Y and Z ([`axis_choices`]) and "Edge". The one list of a
/// linear pattern of bodies and of components alike, so both bars offer the same.
///
/// # Errors
///
/// A code of the table that is no code.
pub fn row_axis_choices() -> Result<Vec<ModeChoice>, KitFault> {
    axes_and(choice(&ChoiceKey::of(AXIS_ALONG_EDGE), builtin(key!("part-along-edge"))))
}

/// What a choice of a group of [`row_axis_choices`] reads as; the world axis `fallback` for none.
#[must_use]
pub fn row_axis_chosen(choice: Option<&ChoiceKey>, fallback: qymcad_doc::Axis3) -> RowAxis {
    if choice.map(ChoiceKey::as_str) == Some(AXIS_ALONG_EDGE.as_str()) {
        return RowAxis::Edge;
    }
    RowAxis::World(axis_chosen(choice, fallback))
}

/// The same choice with the words said when the pointer rests on it.
#[must_use]
pub fn hinted(choice: ModeChoice, hint: MessageKey) -> ModeChoice {
    ModeChoice { hint: Some(hint), ..choice }
}

/// THE CONTEXTS OF WORK OF A TOOL: every context the contract lists is kept, and those it misses are added - the
/// fixture built one level down, in `down` (a part of an assembly for the work of a part or a sketch, a sub-assembly
/// for the work of an assembly), and the ordinary use after another tool of the workbench was taken, used and put down.
/// In a part of an assembly the tool makes what it makes at the root (the part stands where the root's part stands, so
/// its bodies measure the same); in a sub-assembly it makes one assembly more, the sub-assembly it stands in.
#[must_use]
pub fn with_contexts(mut contract: ToolContract, down: ContextKind) -> ToolContract {
    let mut below = contract.result.clone();
    if down == ContextKind::Subassembly
        && let Outcome::Parts(parts) = &mut below
    {
        parts.assemblies += 1;
    }
    let added = [
        ContextCase { context: down, outcome: ModeOutcome::Builds(below) },
        ContextCase { context: ContextKind::AfterTool, outcome: ModeOutcome::Builds(contract.result.clone()) },
    ];
    for case in added {
        if contract.contexts.iter().all(|listed| listed.context != case.context) {
            contract.contexts.push(case);
        }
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

    /// The place over (x, y) of `at` on its top: of the face, or of a rim of it.
    #[must_use]
    pub const fn on_top(self, at: qymcad_math::Point2) -> qymcad_math::Point3 {
        qymcad_math::Point3 { x: at.x, y: at.y, z: self.height }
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

/// The size of a round body standing upright on XY.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrumSize {
    /// The middle of its foot.
    pub centre: qymcad_math::Point2,
    /// Its radius, mm.
    pub radius: f64,
    /// Its height, mm.
    pub height: f64,
}

impl DrumSize {
    /// The middle of its top.
    #[must_use]
    pub const fn top(self) -> qymcad_math::Point3 {
        qymcad_math::Point3 { x: self.centre.x, y: self.centre.y, z: self.height }
    }
}

/// THE DRUM ROUND THE BLOCK of the fixtures that take a body round the part as its stock: its axis upright through the
/// middle of [`BLOCK`], its radius 30 and its top 20 - the block stands inside it whole; the one place its size is
/// written.
pub const DRUM: DrumSize = DrumSize { centre: qymcad_math::Point2 { x: 20.0, y: 15.0 }, radius: 30.0, height: 20.0 };

/// The width the first dimension of the fixtures' rectangle takes in the contracts' change upstream, mm (40 as built).
pub const WIDER: f64 = 50.0;

/// A point of empty space above every fixture and inside the view the fixtures are seen in (the window's view shows
/// some 130 mm about the origin at the 2.5 points per mm it opens at): a click there hits nothing. The line of sight
/// through it runs down to the plane XY beside the fixtures, past every body they hold.
pub const NOWHERE: qymcad_math::Point3 = qymcad_math::Point3 { x: -30.0, y: -30.0, z: 90.0 };

/// THE MEMBER OF `all` THE CODE `chosen` NAMES, each member known by its code `code`; `None` for no code or a code of
/// no member. The one reading of a choice of the bar, a tab or a list as a value of a tool's own, for every workbench;
/// the caller says what stands for none.
pub fn named_choice<C: Copy>(
    all: impl IntoIterator<Item = C>,
    code: impl Fn(C) -> &'static str,
    chosen: Option<&str>,
) -> Option<C> {
    let chosen = chosen?;
    all.into_iter().find(|one| code(*one) == chosen)
}
