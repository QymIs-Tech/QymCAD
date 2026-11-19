//! What a plugin contributes and the hooks of its benches. The one job owned here: the declaration of a plugin's
//! workbenches, read once by the registration in `start` and again by every tool hook to find its tool.

use crate::wit::exports::qymcad::plugin::bench::{BenchCode, BenchEvent};
use crate::wit::exports::qymcad::plugin::lifecycle::WakeReason;
use crate::wit::qymcad::plugin::types::{Phrase, Refusal};
use crate::wit::qymcad::plugin::ui_types::{
    Ask, BenchDecl, Claim, CommandRow, ContextView, DeclaredCard, DeclaredPanel,
};
use crate::{Tool, View};

/// One workbench of a plugin: the bench (an add-on with a switch in the settings), the commands of its bar, and the
/// tools its commands take.
pub struct Workbench {
    /// The bench.
    pub decl: BenchDecl,
    /// Its commands: the rows its buttons, keys, search hits and menus run.
    pub commands: Vec<CommandRow>,
    /// Its tools; each spec carries the bench's code in its reference.
    pub tools: Vec<Box<dyn Tool>>,
}

/// A plugin. The type is made afresh ([`Default`]) for every call of the host: the host holds every state a plugin
/// has (a tool's state crosses each hook), so a plugin keeps none between calls.
///
/// Only [`Plugin::workbenches`] is required; every bench hook answers its neutral answer by default.
pub trait Plugin: Default + 'static {
    /// The plugin's workbenches with their commands and tools, registered in `start` through `ui`.
    fn workbenches(&self) -> Vec<Workbench>;

    /// Called in `start` once every workbench, command and tool is registered: what else the plugin opens.
    ///
    /// # Errors
    ///
    /// The refusal the plugin is shown not started with.
    fn started(&self) -> Result<(), Refusal> {
        Ok(())
    }

    /// Called when something the plugin waits for happened.
    fn wake(&self, _reason: WakeReason) {}

    /// Called before the plugin is switched off or re-instantiated with other grants.
    fn stop(&self) {}

    /// Whether the bench `bench` is the one the person works in.
    fn claims(&self, _bench: &str, _context: ContextView) -> Claim {
        Claim::Available
    }

    /// Runs a command whose row runs an action; it changes the document only through [`crate::ops`].
    fn act(&self, _action: BenchCode, _view: &View) -> Vec<Ask> {
        Vec::new()
    }

    /// The content of a card.
    fn card(&self, _card: BenchCode, _view: &View) -> DeclaredCard {
        DeclaredCard { title: Phrase::builtin("plugin-hook-unserved"), rows: Vec::new() }
    }

    /// The content of a panel.
    fn panel(&self, _panel: BenchCode, _view: &View) -> DeclaredPanel {
        DeclaredPanel { rows: Vec::new() }
    }

    /// What the person did in a declared row.
    fn on_ui_event(&self, _event: BenchEvent, _view: &View) -> Vec<Ask> {
        Vec::new()
    }
}
