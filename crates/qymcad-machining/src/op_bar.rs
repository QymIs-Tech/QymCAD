//! THE GROUPS OF THE BAR EVERY OPERATION HAS: its tool ([`crate::tools`]), its setup ([`crate::op_setup`]) and its
//! coolant ([`crate::op_coolant`]). The one job owned here: the three put on the bar of a tool of an operation,
//! listed live, read into its request and set when an operation is reopened - written once for the cuts, the drilling
//! and the engraving.

use qymcad_cam::{AskedAt, CamOperation, CamSection, OperationDraft, OperationId};
use qymcad_tool::kit::KitFault;
use qymcad_tool::{Derived, FieldKey, ModeCase, ModeIs, ModeKey, Outcome, ToolRead, ToolSpec, ToolState};
use qymcad_toolpath::CutterUse;

use crate::kept::OwnSection;
use crate::kit::KitAt;
use crate::named::reopened;
use crate::op_coolant::COOLANT;
use crate::op_setup::SetupChoice;
use crate::tools::{ToolsOffered, live, table_key, with_tool_group};

/// An operation in hand and the machine of the setup it goes into.
#[derive(Clone, Copy)]
pub(crate) struct Going<'a> {
    /// The operation.
    pub(crate) op: &'a OperationDraft,
    /// Its setup and the machine of it.
    pub(crate) kit: KitAt<'a>,
}

/// The groups of the bar of a tool of an operation.
pub(crate) struct OpBar {
    tool: ModeKey,
    setup: SetupChoice,
    job: CutterUse,
}

impl OpBar {
    /// The setup, the tool and the coolant put on the bar of `spec` of an operation asking the job `job` of its tool,
    /// the field `diameter` shown only while the fresh tool of the diameter typed is chosen.
    ///
    /// # Errors
    ///
    /// A code of a group is no code.
    pub(crate) fn put_on(spec: &mut ToolSpec, diameter: &FieldKey, job: CutterUse) -> Result<OpBar, KitFault> {
        let setup = SetupChoice::new()?;
        spec.modes.push(setup.spec()?);
        let tool = with_tool_group(spec, diameter)?;
        spec.modes.push(COOLANT.spec()?);
        Ok(OpBar { tool, setup, job })
    }

    /// `derived` with the live lists of the tool and the setup, read off the section `own`; none while it does not
    /// read.
    pub(crate) fn listed(&self, derived: Derived, state: &ToolState, read: &ToolRead<'_>, own: &OwnSection) -> Derived {
        let Ok(section) = own.held_in(read.doc) else { return derived };
        let offered = ToolsOffered { section: &section, shelves: read.shelves, job: self.job };
        let tools = live(&self.tool, offered, state.choice(&self.tool));
        let derived = Derived { choices: vec![tools, self.setup.live(&section, state)], ..derived };
        self.setup.stood(derived, state, read, own)
    }

    /// What every preview of the operation `op` starts from: the setup it goes into ([`SetupChoice::shown_in`]), and
    /// the word of the operation before it that lets go of what it cuts ([`crate::let_go::said`]).
    pub(crate) fn shown_in(&self, state: &ToolState, section: &CamSection, goes: Going<'_>) -> Derived {
        let Going { op, kit } = goes;
        let mut derived = self.setup.shown_in(state, section, kit);
        let at = AskedAt { asked: op, id: reopened::<OperationId>(state.editing).map(|named| named.id) };
        let by = section.lets_go_before(at);
        derived.says.extend(by.and_then(|by| crate::let_go::said(section, by)));
        derived
    }

    /// WHAT THE CONTRACT OF A TOOL CHOOSES on its bar: every coolant, each making what `made` says.
    ///
    /// # Errors
    ///
    /// The code of a choice is no code.
    pub(crate) fn cases(made: &Outcome) -> Result<Vec<ModeCase>, KitFault> {
        COOLANT.cases(made)
    }

    /// What is chosen in the three, as a request carries it.
    pub(crate) fn asked(&self, state: &ToolState) -> impl Iterator<Item = ModeIs> {
        state.chosen(&self.tool).into_iter().chain(self.setup.asked(state)).chain(COOLANT.chosen(state))
    }

    /// `state` WITH THE TOOL, THE SETUP AND THE COOLANT OF `op` CHOSEN: what its reopening opens on.
    pub(crate) fn reopened(&self, mut state: ToolState, op: &CamOperation) -> ToolState {
        if let Some(key) = table_key(op.tool) {
            state.modes.insert(self.tool.clone(), key);
        }
        self.setup.put(COOLANT.put(state, op.coolant), op.setup)
    }
}
