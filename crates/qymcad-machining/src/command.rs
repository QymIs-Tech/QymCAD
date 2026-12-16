//! The commands of the Machining on its bar. The one job owned here: the row of a command - one that takes a
//! tool of the Machining, or one that runs an action of it - from what names it.

use qymcad_phrase::Key;
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    ActionCode, CommandId, CommandPlace, CommandRow, LitBy, Needs, Runs, Shelf, ToolHead, ToolRun, ToolSpec,
    WorkbenchId,
};

/// What a command of the Machining's bar says beyond the head of its tool.
pub(crate) struct BarCommand {
    /// The code of the command and of its tool.
    pub(crate) code: &'static str,
    /// What it does, said under the pointer.
    pub(crate) hint: Key,
}

/// THE ROW OF THE COMMAND `command` taking the tool of `spec`: named, drawn and helped as the head of the tool is
/// ([`qymcad_tool::ToolHead`]), on the bar of the Machining, no key bound.
///
/// # Errors
///
/// The code of the command is none.
pub(crate) fn bar_row(spec: &ToolSpec, command: &BarCommand) -> Result<CommandRow, KitFault> {
    let tool = ToolRun { tool: spec.id.clone(), preset: None };
    row_of(&spec.id.bench, &spec.head, command, Runs::Tool(tool))
}

/// THE ROW OF THE COMMAND `command` that runs the action of the same code of the Machining
/// ([`qymcad_tool::Workbench::act`]), named, drawn and helped as `head` says, on its bar, no key bound.
///
/// # Errors
///
/// The code of the command is none.
pub(crate) fn action_row(bench: &WorkbenchId, head: &ToolHead, command: &BarCommand) -> Result<CommandRow, KitFault> {
    row_of(bench, head, command, Runs::Action(ActionCode::new(command.code)?))
}

/// The row of `command` on the bar of `bench`, running `runs`.
fn row_of(bench: &WorkbenchId, head: &ToolHead, command: &BarCommand, runs: Runs) -> Result<CommandRow, KitFault> {
    Ok(CommandRow {
        id: CommandId { bench: bench.clone(), command: qymcad_value::Code::new(command.code)? },
        name: head.name.clone(),
        hint: builtin(command.hint),
        icon: head.icon.clone(),
        help: head.help.clone(),
        action: qymcad_tool::kit::action(bench, command.code)?,
        key: qymcad_tool::Binding::Unbound,
        group: None,
        shelf: Shelf::Bar,
        places: vec![CommandPlace::Toolbar],
        needs: Needs::Anything,
        runs,
        lit_by: LitBy::Tool,
    })
}
