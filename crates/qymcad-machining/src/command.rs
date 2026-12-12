//! The commands of the Machining on its bar. The one job owned here: the row of a command that takes a tool of the
//! Machining, from what names it - every tool of the Machining declares its command through it.

use qymcad_phrase::Key;
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    CommandId, CommandPlace, CommandRow, IconId, IconRef, LitBy, Needs, Runs, Shelf, ToolId, ToolRun, WorkbenchId,
};

/// What names a command of the Machining's bar.
pub(crate) struct BarCommand {
    /// The code of the command and of its tool.
    pub(crate) code: &'static str,
    /// Its name.
    pub(crate) name: Key,
    /// What it does, said under the pointer.
    pub(crate) hint: Key,
    /// Its icon.
    pub(crate) icon: IconId,
    /// The path of its article of the help.
    pub(crate) article: &'static str,
}

/// THE ROW OF THE COMMAND `command` of the workbench `bench`, taking the tool `tool`: on the bar of the Machining, no
/// key bound.
///
/// # Errors
///
/// The code of the command or the path of its article is none.
pub(crate) fn bar_row(bench: &WorkbenchId, tool: &ToolId, command: &BarCommand) -> Result<CommandRow, KitFault> {
    Ok(CommandRow {
        id: CommandId { bench: bench.clone(), command: qymcad_value::Code::new(command.code)? },
        name: builtin(command.name),
        hint: builtin(command.hint),
        icon: IconRef::Builtin(command.icon),
        help: qymcad_tool::kit::article(command.article)?,
        action: qymcad_tool::kit::action(bench, command.code)?,
        key: qymcad_tool::Binding::Unbound,
        group: None,
        shelf: Shelf::Bar,
        places: vec![CommandPlace::Toolbar],
        needs: Needs::Anything,
        runs: Runs::Tool(ToolRun { tool: tool.clone(), preset: None }),
        lit_by: LitBy::Tool,
    })
}
