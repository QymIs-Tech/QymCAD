//! The component's exports over a [`Plugin`]: the one job owned here is turning the host's calls into the plugin's
//! declaration and hooks - the registration of every workbench, command and tool in `start`, and each tool hook
//! sent to the tool whose spec carries the reference the host names.

use std::marker::PhantomData;

use crate::tool::{nothing_derived, writes_nothing};
use crate::wit::exports::qymcad::plugin::bench::{self, BenchCode, BenchEvent};
use crate::wit::exports::qymcad::plugin::lifecycle::{self, WakeReason};
use crate::wit::exports::qymcad::plugin::tools;
use crate::wit::qymcad::plugin::requests::Applied;
use crate::wit::qymcad::plugin::types::Refusal;
use crate::wit::qymcad::plugin::ui;
use crate::wit::qymcad::plugin::ui_types::{
    After, Ask, Back, Claim, ContextView, DeclaredCard, DeclaredPanel, Derived, Draft, Follow, Hit, HitAnswer,
    PointerPlace, PressAnswer, ReopenTarget, ToolRef, ToolStart, ToolState,
};
use crate::{Plugin, Tool, View, tool_of};

/// The exports of the plugin `P`. Named by [`crate::plugin!`]; never made, only its associated functions run.
pub struct Exported<P> {
    plugin: PhantomData<P>,
}

/// Every tool of `plugin`, from all its workbenches.
fn tools_of<P: Plugin>(plugin: &P) -> Vec<Box<dyn Tool>> {
    plugin.workbenches().into_iter().flat_map(|bench| bench.tools).collect()
}

/// Runs `hook` on the tool `id` of a fresh `P`, or answers `missing` when the plugin has no such tool.
fn with_tool<P: Plugin, A>(id: &ToolRef, missing: impl FnOnce(Refusal) -> A, hook: impl FnOnce(&dyn Tool) -> A) -> A {
    let tools = tools_of(&P::default());
    match tool_of(&tools, id) {
        Ok(tool) => hook(tool),
        Err(refusal) => missing(refusal),
    }
}

impl<P: Plugin> lifecycle::Guest for Exported<P> {
    fn start() -> Result<(), Refusal> {
        let plugin = P::default();
        // A refused registration is said by the host in the plugin's row of the settings and in the journal, with
        // its cause; the rest of the plugin still registers, so one bad row does not hide the others.
        for bench in plugin.workbenches() {
            // The bench first, then its tools, then the commands that take them: a command naming a tool not yet
            // registered is refused.
            let _ = ui::add_bench(&bench.decl);
            for tool in &bench.tools {
                let _ = ui::add_tool(&tool.spec());
            }
            for row in &bench.commands {
                let _ = ui::add_command(row);
            }
        }
        plugin.started()
    }

    fn wake(reason: WakeReason) {
        P::default().wake(reason);
    }

    fn stop() {
        P::default().stop();
    }
}

impl<P: Plugin> tools::Guest for Exported<P> {
    fn start(tool: ToolRef, start: ToolStart, view: &View) -> Result<ToolState, Refusal> {
        with_tool::<P, _>(&tool, Err, |found| found.start(start, view))
    }

    fn on_hit(tool: ToolRef, state: ToolState, hit: Hit, view: &View) -> HitAnswer {
        with_tool::<P, _>(&tool, HitAnswer::Refuse, |found| found.on_hit(state, hit, view))
    }

    fn pressed(tool: ToolRef, state: ToolState, press: String, view: &View) -> PressAnswer {
        with_tool::<P, _>(&tool, PressAnswer::Refuse, |found| found.pressed(state, press, view))
    }

    fn on_pointer(tool: ToolRef, state: ToolState, at: PointerPlace, view: &View) -> Follow {
        with_tool::<P, _>(&tool, |_| Follow::Nothing, |found| found.on_pointer(state, at, view))
    }

    fn derive(tool: ToolRef, state: ToolState, view: &View) -> Derived {
        with_tool::<P, _>(&tool, |_| nothing_derived(), |found| found.derive(state, view))
    }

    fn request(tool: ToolRef, state: ToolState, view: &View) -> Draft {
        with_tool::<P, _>(&tool, |_| writes_nothing(), |found| found.request(state, view))
    }

    fn step_back(tool: ToolRef, state: ToolState) -> Back {
        with_tool::<P, _>(&tool, |_| Back::Nothing, |found| found.step_back(state))
    }

    fn after_applied(tool: ToolRef, state: ToolState, applied: Applied, view: &View) -> After {
        with_tool::<P, _>(&tool, |_| After::PutDown, |found| found.after_applied(state, applied, view))
    }

    fn reopen(tool: ToolRef, target: ReopenTarget, view: &View) -> Result<ToolState, Refusal> {
        with_tool::<P, _>(&tool, Err, |found| found.reopen(target, view))
    }
}

impl<P: Plugin> bench::Guest for Exported<P> {
    fn claims(bench: String, context: ContextView) -> Claim {
        P::default().claims(&bench, context)
    }

    fn act(action: BenchCode, view: &View) -> Vec<Ask> {
        P::default().act(action, view)
    }

    fn card(card: BenchCode, view: &View) -> DeclaredCard {
        P::default().card(card, view)
    }

    fn panel(panel: BenchCode, view: &View) -> DeclaredPanel {
        P::default().panel(panel, view)
    }

    fn on_ui_event(event: BenchEvent, view: &View) -> Vec<Ask> {
        P::default().on_ui_event(event, view)
    }
}
