//! A plugin's workbench as the program's [`Workbench`]: an add-on with a switch, registering through the same
//! registrar as a built-in workbench what the plugin's start registered for it, and answering its claims, actions,
//! cards, panels and row events by calls of the plugin's `bench` export.
//!
//! A call that fails answers what leaves the program safe: no claim, no ask, and a card or a panel that shows the
//! fault in words; the fault itself is said once by the worker.
//!
//! A claim, each card and each panel are lanes: late, they answer the last claim, card or panel heard - a card or a
//! panel never heard yet says the plugin is still thinking - and the answer arrives as an event. A card is drawn and
//! asked every frame, so without the last one heard a slow card would show its answer for one frame and "still
//! thinking" for every frame its next call runs. An action and a row event are asked once each: late,
//! they ask nothing now and their asks arrive in the event.

use std::sync::Arc;

use qymcad_doc::{Id, SketchRec};
use qymcad_help::WorkbenchHelp;
use qymcad_notice::Notice;
use qymcad_ops::ContextPath;
use qymcad_phrase::{Arg, Phrase, Said, key};
use qymcad_tool::{
    ActOutcome, ActionCode, AddOnSwitch, BenchAsk, BenchHead, BenchKind, BenchView, CardKey, CardSpec, CatalogueSource,
    Claim, CommandRow, DeclaredCard, DeclaredPanel, IconSource, PanelCode, PanelSpec, RegisterRefusal, Registrar,
    SectionUse, Tool, UiEvent, UiRow, Workbench, WorkbenchId,
};

use super::{WasmTool, view_of_bench, with_view};
use crate::answer::{Arrival, Heard, Lane, LaneSet, Outcome, Recall};
use crate::bindings::wit_bench;
use crate::slot::PluginSlot;
use crate::state::RegisteredTool;
use crate::view::ViewKey;
use crate::wire::{BenchDecl, claim_in, context_out, ui_event_out};
use crate::{AnswerFault, HookName, PluginFault};

/// The place of a plugin's section in the contents of the help: after the program's own sections, which stand
/// below 100.
const PLUGIN_HELP_ORDER: u16 = 1000;

/// What a plugin's workbench contributes, gathered from the plugin's start.
pub(crate) struct Contribution {
    /// Its commands.
    pub(crate) commands: Vec<CommandRow>,
    /// Its tools.
    pub(crate) tools: Vec<RegisteredTool>,
    /// Its panels.
    pub(crate) panels: Vec<PanelSpec>,
    /// Its cards.
    pub(crate) cards: Vec<CardSpec>,
    /// The plugin's words, given by its first workbench only.
    pub(crate) words: Option<CatalogueSource>,
    /// The plugin's icons, given by its first workbench only.
    pub(crate) icons: Option<IconSource>,
}

/// What a claim is asked with: the context, as the plugin is handed it.
#[derive(PartialEq)]
struct ClaimInput {
    path: ContextPath,
    sketch: Option<Id<SketchRec>>,
}

/// What a card or a panel is asked with.
#[derive(PartialEq)]
struct ShownInput {
    view: ViewKey,
    code: String,
}

/// The lanes of the hooks of a workbench that the frame asks again and again, a lane for each card and each panel;
/// an action and a row event are asked once each, their late asks handed on in the event.
struct BenchLanes {
    claims: Lane<ClaimInput, Claim>,
    card: LaneSet<String, ShownInput, DeclaredCard>,
    panel: LaneSet<String, ShownInput, DeclaredPanel>,
}

/// The asks of an action or a row event that answered late, for the event; a call that failed brings nothing, its
/// fault said by the worker.
fn late_asks(outcome: Outcome<Vec<BenchAsk>>) -> Option<Arrival> {
    outcome.ok().map(Arrival::Asks)
}

/// The asks of an action or a row event as the frame hears them now: none while the plugin thinks or after a fault.
fn asks_now(heard: Heard<Vec<BenchAsk>>) -> Vec<BenchAsk> {
    match heard {
        Heard::Now(answer) => answer.unwrap_or_default(),
        Heard::Thinking { .. } => Vec::new(),
    }
}

/// A workbench of a plugin.
pub(crate) struct WasmWorkbench {
    slot: Arc<PluginSlot>,
    decl: BenchDecl,
    code: String,
    contribution: Contribution,
    lanes: BenchLanes,
}

impl WasmWorkbench {
    /// The workbench `decl` of the plugin in `slot`, known to the plugin as `code`, contributing `contribution`.
    pub(crate) fn new(
        slot: Arc<PluginSlot>,
        decl: BenchDecl,
        code: String,
        contribution: Contribution,
    ) -> WasmWorkbench {
        let lanes = BenchLanes {
            claims: Lane::new(Recall::Last),
            card: LaneSet::new(Recall::Last),
            panel: LaneSet::new(Recall::Last),
        };
        WasmWorkbench { slot, decl, code, contribution, lanes }
    }

    fn code(&self, code: &str) -> wit_bench::BenchCode {
        wit_bench::BenchCode { bench: self.code.clone(), code: code.to_owned() }
    }

    /// What a card or a panel says while the plugin is still thinking.
    fn thinking(&self) -> Phrase {
        Phrase::new(key!("plugin-still-thinking")).with("plugin", Arg::Text(self.slot.shelf().manifest.id.0.clone()))
    }

    /// What a card or a panel shows of a fault: the fault, in words.
    fn fault_rows(fault: PluginFault) -> Vec<UiRow> {
        vec![UiRow::Say(Notice::of(&fault))]
    }
}

impl Workbench for WasmWorkbench {
    fn id(&self) -> WorkbenchId {
        self.decl.id.clone()
    }

    fn kind(&self) -> BenchKind {
        BenchKind::AddOn(AddOnSwitch { default: self.decl.default })
    }

    fn head(&self) -> BenchHead {
        self.decl.head.clone()
    }

    fn register(&self, reg: &mut Registrar) -> Result<(), RegisterRefusal> {
        for command in &self.contribution.commands {
            reg.command(command.clone());
        }
        for tool in &self.contribution.tools {
            let wasm: Arc<dyn Tool> =
                Arc::new(WasmTool::new(Arc::clone(&self.slot), tool.spec.clone(), tool.wit.clone()));
            reg.tool(wasm);
        }
        for panel in &self.contribution.panels {
            reg.panel(panel.clone());
        }
        for card in &self.contribution.cards {
            reg.card(card.clone());
        }
        if let Some(words) = &self.contribution.words {
            reg.words(words.clone());
        }
        if let Some(icons) = &self.contribution.icons {
            reg.icons(icons.clone());
        }
        reg.help(WorkbenchHelp {
            section: self.decl.head.help.clone(),
            title: self.decl.head.name.clone(),
            order: PLUGIN_HELP_ORDER,
        });
        Ok(())
    }

    fn claims(&self, view: &BenchView<'_>) -> Claim {
        let bench = self.code.clone();
        let context = context_out(view);
        let input = ClaimInput { path: view.context.clone(), sketch: view.sketch };
        let heard = self.slot.ask(&self.lanes.claims, input, HookName::Claims, move || {
            Box::new(move |plugin, store| {
                Ok(Ok(claim_in(plugin.qymcad_plugin_bench().call_claims(&mut *store, &bench, context)?)))
            })
        });
        match heard {
            Heard::Now(answer) => answer.unwrap_or(Claim::No),
            Heard::Thinking { last } => last.unwrap_or(Claim::No),
        }
    }

    // a plugin's takes carry its own origin (`Origin::Plugin`), not the door the action was run from
    fn act(&self, action: &ActionCode, view: &BenchView<'_>, _origin: &qymcad_tool::Origin) -> ActOutcome {
        let code = self.code(action.as_str());
        let handle = view_of_bench(&self.slot, view);
        let heard = self.slot.hand(
            HookName::Act,
            Box::new(move |plugin, store| {
                let asks = with_view(store, handle, |store, view| {
                    plugin.qymcad_plugin_bench().call_act(&mut *store, &code, view)
                })?;
                Ok(store.data().scope().asks(&asks).ok_or(AnswerFault::Code))
            }),
            late_asks,
        );
        ActOutcome { asks: asks_now(heard) }
    }

    fn card(&self, card: &CardKey, view: &BenchView<'_>) -> DeclaredCard {
        let code = self.code(card.as_str());
        let handle = view_of_bench(&self.slot, view);
        let input = ShownInput { view: handle.key(), code: card.as_str().to_owned() };
        let bench = self.decl.id.clone();
        let lane = self.lanes.card.lane(&input.code);
        let heard = self.slot.ask(&lane, input, HookName::Card, move || {
            Box::new(move |plugin, store| {
                let card = with_view(store, handle, |store, view| {
                    plugin.qymcad_plugin_bench().call_card(&mut *store, &code, view)
                })?;
                Ok(store.data().scope().declared_card(&card, &bench).ok_or(AnswerFault::Code))
            })
        });
        match heard {
            Heard::Now(answer) => answer
                .unwrap_or_else(|fault| DeclaredCard { title: fault.phrase(), rows: WasmWorkbench::fault_rows(fault) }),
            Heard::Thinking { last } => {
                last.unwrap_or_else(|| DeclaredCard { title: self.thinking(), rows: Vec::new() })
            }
        }
    }

    fn panel(&self, panel: &PanelCode, view: &BenchView<'_>) -> DeclaredPanel {
        let code = self.code(panel.as_str());
        let handle = view_of_bench(&self.slot, view);
        let input = ShownInput { view: handle.key(), code: panel.as_str().to_owned() };
        let bench = self.decl.id.clone();
        let lane = self.lanes.panel.lane(&input.code);
        let heard = self.slot.ask(&lane, input, HookName::Panel, move || {
            Box::new(move |plugin, store| {
                let panel = with_view(store, handle, |store, view| {
                    plugin.qymcad_plugin_bench().call_panel(&mut *store, &code, view)
                })?;
                Ok(store.data().scope().declared_panel(&panel, &bench).ok_or(AnswerFault::Code))
            })
        });
        match heard {
            Heard::Now(answer) => {
                answer.unwrap_or_else(|fault| DeclaredPanel { rows: WasmWorkbench::fault_rows(fault) })
            }
            Heard::Thinking { last } => last.unwrap_or_else(|| DeclaredPanel {
                rows: vec![UiRow::Say(Notice { tone: qymcad_phrase::Tone::Info, phrase: self.thinking() })],
            }),
        }
    }

    fn ui_event(&self, event: &UiEvent, view: &BenchView<'_>) -> ActOutcome {
        let event = wit_bench::BenchEvent { bench: self.code.clone(), event: ui_event_out(event) };
        let handle = view_of_bench(&self.slot, view);
        let heard = self.slot.hand(
            HookName::OnUiEvent,
            Box::new(move |plugin, store| {
                let asks = with_view(store, handle, |store, view| {
                    plugin.qymcad_plugin_bench().call_on_ui_event(&mut *store, &event, view)
                })?;
                Ok(store.data().scope().asks(&asks).ok_or(AnswerFault::Code))
            }),
            late_asks,
        );
        ActOutcome { asks: asks_now(heard) }
    }

    fn section(&self) -> SectionUse {
        SectionUse::None
    }
}
