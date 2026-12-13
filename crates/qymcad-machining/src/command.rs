//! The commands of the Machining on its bar. The one job owned here: the row of a command that takes a tool of the
//! Machining, from what names it - every tool of the Machining declares its command through it.

use qymcad_phrase::Key;
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{CommandId, CommandPlace, CommandRow, LitBy, Needs, Runs, Shelf, ToolRun, ToolSpec};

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
    let bench = &spec.id.bench;
    Ok(CommandRow {
        id: CommandId { bench: bench.clone(), command: qymcad_value::Code::new(command.code)? },
        name: spec.head.name.clone(),
        hint: builtin(command.hint),
        icon: spec.head.icon.clone(),
        help: spec.head.help.clone(),
        action: qymcad_tool::kit::action(bench, command.code)?,
        key: qymcad_tool::Binding::Unbound,
        group: None,
        shelf: Shelf::Bar,
        places: vec![CommandPlace::Toolbar],
        needs: Needs::Anything,
        runs: Runs::Tool(ToolRun { tool: spec.id.clone(), preset: None }),
        lit_by: LitBy::Tool,
    })
}
