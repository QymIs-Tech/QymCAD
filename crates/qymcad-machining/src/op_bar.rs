//! THE GROUPS OF THE BAR EVERY OPERATION HAS: its tool ([`crate::tools`]) and its setup ([`crate::op_setup`]). The one
//! job owned here: the two put on the bar of a tool of an operation, listed live, read into its request and set when
//! an operation is reopened - written once for the cuts, the drilling and the engraving.

use qymcad_cam::CamOperation;
use qymcad_tool::kit::KitFault;
use qymcad_tool::{Derived, FieldKey, ModeIs, ModeKey, ToolRead, ToolSpec, ToolState};
use qymcad_toolpath::CutterUse;

use crate::kept::OwnSection;
use crate::kit::KitAt;
use crate::op_setup::SetupChoice;
use crate::tools::{ToolsOffered, live, table_key, with_tool_group};

/// The groups of the bar of a tool of an operation.
pub(crate) struct OpBar {
    tool: ModeKey,
    setup: SetupChoice,
    job: CutterUse,
}

impl OpBar {
    /// The setup and the tool put on the bar of `spec` of an operation asking the job `job` of its tool, the field
    /// `diameter` shown only while the fresh tool of the diameter typed is chosen.
    ///
    /// # Errors
    ///
    /// A code of a group is no code.
    pub(crate) fn put_on(spec: &mut ToolSpec, diameter: &FieldKey, job: CutterUse) -> Result<OpBar, KitFault> {
        let setup = SetupChoice::new()?;
        spec.modes.push(setup.spec()?);
        Ok(OpBar { tool: with_tool_group(spec, diameter)?, setup, job })
    }

    /// `derived` with the live lists of the two groups, read off the section `own`; none while it does not read.
    pub(crate) fn listed(&self, derived: Derived, state: &ToolState, read: &ToolRead<'_>, own: &OwnSection) -> Derived {
        let Ok(section) = own.held_in(read.doc) else { return derived };
        let offered = ToolsOffered { section: &section, shelves: read.shelves, job: self.job };
        let tools = live(&self.tool, offered, state.choice(&self.tool));
        let derived = Derived { choices: vec![tools, self.setup.live(&section, state)], ..derived };
        self.setup.stood(derived, state, read, own)
    }

    /// What every preview of an operation starts from: the setup it goes into ([`SetupChoice::shown_in`]).
    pub(crate) fn shown_in(&self, state: &ToolState, section: &qymcad_cam::CamSection, goes: KitAt<'_>) -> Derived {
        self.setup.shown_in(state, section, goes)
    }

    /// What is chosen in the two, as a request carries it.
    pub(crate) fn asked(&self, state: &ToolState) -> impl Iterator<Item = ModeIs> {
        state.chosen(&self.tool).into_iter().chain(self.setup.asked(state))
    }

    /// `state` WITH THE TOOL AND THE SETUP OF `op` CHOSEN: what its reopening opens on.
    pub(crate) fn reopened(&self, mut state: ToolState, op: &CamOperation) -> ToolState {
        if let Some(key) = table_key(op.tool) {
            state.modes.insert(self.tool.clone(), key);
        }
        self.setup.put(state, op.setup)
    }
}
