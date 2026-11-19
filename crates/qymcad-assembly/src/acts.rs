//! The actions of the Assembly: the commands that take no tool. A new part and a new subassembly are one operation
//! each, in the assembly worked in; a component is inserted from a file the person chooses. The one job owned here:
//! what each action asks the program to do.

use qymcad_math::Placement;
use qymcad_ops::{AssemblyOp, NewComponent, OpRequest};
use qymcad_tool::{ActOutcome, ActionCode, AfterMade, BenchAsk, BenchView, FileAsk, MakeAsk};

use crate::common::assembly_worked_in;

/// An action of the Assembly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    /// A new part, entered at once.
    NewPart,
    /// A new subassembly, entered at once.
    NewSubassembly,
    /// A component inserted from a file.
    Insert,
}

impl Action {
    /// Every action, for the lookup by code.
    const ALL: [Action; 3] = [Action::NewPart, Action::NewSubassembly, Action::Insert];

    /// Its code: the code of the row that runs it.
    pub(crate) fn code(self) -> &'static str {
        match self {
            Action::NewPart => "new-part",
            Action::NewSubassembly => "new-subassembly",
            Action::Insert => "insert",
        }
    }

    /// The action of a code.
    fn of(code: &ActionCode) -> Option<Action> {
        Action::ALL.into_iter().find(|action| action.code() == code.as_str())
    }
}

/// What an action asks. A new part or subassembly outside an assembly asks nothing: its row needs an assembly worked
/// in, and the command door refuses the press in words before it reaches here. The file chosen for an insert comes
/// back to the same action; the formats offered are left to the program's chooser, which knows the table of formats
/// (every format read into a solid or a mesh, as for a component of an assembly).
pub(crate) fn act(action: &ActionCode, view: &BenchView<'_>) -> ActOutcome {
    let Some(known) = Action::of(action) else {
        return ActOutcome::default();
    };
    let ask = match known {
        Action::Insert => Some(BenchAsk::ChooseFile(FileAsk { action: action.clone(), formats: Vec::new() })),
        Action::NewPart => new_component(view, AssemblyOp::NewPart),
        Action::NewSubassembly => new_component(view, AssemblyOp::NewAssembly),
    };
    ActOutcome { asks: ask.into_iter().collect() }
}

/// A new component of the kind `made` makes, at the origin of the assembly worked in, entered at once as the released
/// press stepped into it (`EnterComponent`).
fn new_component(view: &BenchView<'_>, made: fn(NewComponent) -> AssemblyOp) -> Option<BenchAsk> {
    let parent = assembly_worked_in(view.doc, view.context)?;
    let op = made(NewComponent { parent, placement: Placement::IDENTITY });
    Some(BenchAsk::Make(MakeAsk { request: OpRequest::Assembly(op), then: AfterMade::Entered }))
}
