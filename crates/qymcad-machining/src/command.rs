//! The commands of the Machining on its bar. The one job owned here: the row of a command - one that takes a
//! tool of the Machining, or one that runs an action of it - from what names it and the group it stands in, and a
//! tool offered with its command and its contract.

use std::sync::Arc;

use qymcad_phrase::{Key, key};
use qymcad_tool::kit::{KitFault, builtin, head};
use qymcad_tool::{
    ActionCode, BarGroup, BenchAsk, Binding, CommandId, CommandPlace, CommandRow, IconId, LitBy, Needs, Origin,
    Registrar, RowKind, Runs, Shelf, TakeRequest, Tool, ToolContract, ToolHead, ToolId, ToolRequest, ToolRun, ToolSpec,
    WorkbenchId,
};

/// THE ID OF THE TOOL `code` of the Machining.
///
/// # Errors
///
/// The code is no code: a fault of this crate's own data.
pub(crate) fn tool_id(code: &str) -> Result<ToolId, KitFault> {
    qymcad_tool::kit::tool_id(&qymcad_tool::kit::bench_id(crate::CODE)?, code)
}

/// WHAT A ROW OF THE PLAN ASKS FOR A TOOL BY: the tool `code` of the Machining taken afresh, with what is selected.
pub(crate) fn taken(code: &str) -> Option<BenchAsk> {
    Some(BenchAsk::Tool(ToolRequest::Take(TakeRequest::fresh(tool_id(code).ok()?, None, Origin::Button))))
}

/// THE GROUPS OF THE BAR of the Machining in the order of the work, each under its caption.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CamGroup {
    /// The part brought in and set up, what is done by hand.
    Prepare,
    /// What mills along contours, areas and curves.
    Mill,
    /// What drills.
    Holes,
    /// What shows the work before it is cut.
    Check,
    /// What leaves for the machine.
    Output,
    /// The files the work is chosen from.
    Library,
}

impl CamGroup {
    /// The group as the bar takes it, with the words of its caption.
    fn group(self) -> Result<BarGroup, KitFault> {
        Ok(match self {
            CamGroup::Prepare => BarGroup::of("cam-prepare", key!("cam-group-prepare")),
            CamGroup::Mill => BarGroup::of("cam-mill", key!("cam-group-mill")),
            CamGroup::Holes => BarGroup::of("cam-holes", key!("cam-group-holes")),
            CamGroup::Check => BarGroup::of("cam-check", key!("cam-group-check")),
            CamGroup::Output => BarGroup::of("cam-output", key!("cam-group-output")),
            CamGroup::Library => BarGroup::of("cam-library", key!("cam-group-library")),
        }?)
    }
}

/// THE HEAD OF A COMMAND of the Machining: what its tool, its row on the bar, its rows of the plan and the button the
/// plan leads on by are named and drawn from.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CommandHead {
    /// The code of the command and of its tool.
    pub(crate) code: &'static str,
    /// Its name.
    pub(crate) word: Key,
    /// Its icon.
    pub(crate) icon: IconId,
    /// Its article of the help.
    pub(crate) article: &'static str,
}

impl CommandHead {
    /// The head as a tool bears it.
    ///
    /// # Errors
    ///
    /// The article is no article path.
    pub(crate) fn tool_head(&self) -> Result<ToolHead, KitFault> {
        head(self.word, self.icon, self.article)
    }
}

/// A command of the Machining on its bar: its head, and what the bar says beyond it.
pub(crate) struct BarCommand {
    /// What it is named and drawn by.
    pub(crate) head: CommandHead,
    /// What it does, said under the pointer.
    pub(crate) hint: Key,
    /// The group it stands in.
    pub(crate) group: CamGroup,
}

/// THE ROW OF THE COMMAND `command` taking its tool, on the bar of the Machining, no key bound.
///
/// # Errors
///
/// The code of the command is none, or its article no article path.
pub(crate) fn bar_row(spec: &ToolSpec, command: &BarCommand) -> Result<CommandRow, KitFault> {
    Ok(CommandRow {
        runs: Runs::Tool(ToolRun { tool: spec.id.clone(), preset: None }),
        ..action_row(&spec.id.bench, command)?
    })
}

/// THE COMMAND `row` OFFERED ON A SKETCH TOO: in the menu of the row of a sketch in the tree of the CAD.
pub(crate) fn on_a_sketch(mut row: CommandRow) -> CommandRow {
    row.places.push(CommandPlace::CadTreeMenu(vec![RowKind::Sketch]));
    row
}

/// THE ROW OF THE COMMAND `command` that runs the action of the same code of the Machining
/// ([`qymcad_tool::Workbench::act`]), on its bar, no key bound.
///
/// # Errors
///
/// The code of the command is none, or its article no article path.
pub(crate) fn action_row(bench: &WorkbenchId, command: &BarCommand) -> Result<CommandRow, KitFault> {
    Ok(CommandRow {
        group: Some(command.group.group()?),
        shelf: Shelf::Bar,
        places: vec![CommandPlace::Toolbar],
        ..picked_row(bench, &PickedCommand { head: command.head, hint: command.hint, key: Binding::Unbound })?
    })
}

/// A command of the Machining on what is selected in the plan: in the menu of a row, found by the search and the keys.
pub(crate) struct PickedCommand {
    /// What it is named and drawn by.
    pub(crate) head: CommandHead,
    /// What it does, said under the pointer.
    pub(crate) hint: Key,
    /// Its factory key.
    pub(crate) key: Binding,
}

/// THE ROW OF THE COMMAND `command` on what is selected, running the action of the same code of the Machining; it is on
/// no bar.
///
/// # Errors
///
/// The code of the command is none, or its article no article path.
pub(crate) fn picked_row(bench: &WorkbenchId, command: &PickedCommand) -> Result<CommandRow, KitFault> {
    let head = command.head.tool_head()?;
    Ok(CommandRow {
        id: CommandId { bench: bench.clone(), command: qymcad_value::Code::new(command.head.code)? },
        name: head.name,
        hint: builtin(command.hint),
        icon: head.icon,
        help: head.help,
        action: qymcad_tool::kit::action(bench, command.head.code)?,
        key: command.key.clone(),
        group: None,
        shelf: Shelf::SearchOnly,
        places: Vec::new(),
        needs: Needs::Anything,
        runs: Runs::Action(ActionCode::new(command.head.code)?),
        lit_by: LitBy::Tool,
    })
}

/// A TOOL OF THE MACHINING AS IT IS OFFERED: the row of its command on the bar and its contract.
pub(crate) trait Offered: Tool + 'static {
    /// The row of its command.
    ///
    /// # Errors
    ///
    /// The fault of its spec.
    fn command(&self) -> Result<CommandRow, KitFault>;

    /// Its contract, run by the contracts of the tools.
    ///
    /// # Errors
    ///
    /// The fault of its spec.
    fn contract(&self) -> Result<ToolContract, KitFault>;
}

/// THE TOOL `tool` OFFERED in `reg`: its command, its contract and the tool itself.
///
/// # Errors
///
/// The fault of its command or its contract.
pub(crate) fn offer(reg: &mut Registrar, tool: impl Offered) -> Result<(), KitFault> {
    reg.command(tool.command()?);
    reg.contract(tool.contract()?);
    reg.tool(Arc::new(tool));
    Ok(())
}
