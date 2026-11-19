//! A plugin's tool as the program's [`Tool`]: every hook one call of the plugin's `tools` export, the state crossing
//! in its serde form, the view the revision the event happened on. Nothing downstream knows the tool is a plugin's.
//!
//! Each hook is a lane ([`Lane`]): the frame waits for its answer at most the frame's budget, and a hook later than
//! that answers "still thinking" - the tool keeps its last derived state, the preview waits on its first input, a
//! pick or a press is refused with words that say the plugin is still thinking, Esc changes nothing - while the call
//! runs on; its answer arrives as an event and is the answer of the next call of the same hook with the same input.
//!
//! A call that fails answers what leaves the person safe while the program puts the tool down
//! ([`qymcad_tool::PutDownWhy::PluginFaulted`]): a refusal where the hook can refuse, nothing drawn, a draft that waits
//! on the tool's first input so Apply stays shut, Esc putting it down. The fault itself is said once by the worker.

use std::sync::Arc;

use qymcad_doc::{Refusal, RefusalCode, RefusalPlace};
use qymcad_phrase::{Arg, Notice, Phrase, Said, key};
use qymcad_tool::{
    After, Back, Derived, Draft, Follow, HitAnswer, Made, Pick, PressAnswer, PressKey, Product, ReopenTarget, Tool,
    ToolRead, ToolSpec, ToolStart, ToolState, Wanted,
};
use wasmtime::component::Resource;

use super::{view_of_tool, with_view};
use crate::answer::{Heard, Lane, Recall};
use crate::bindings::wit_uit;
use crate::slot::PluginSlot;
use crate::view::ViewKey;
use crate::wire::{
    Scope, after_in, back_in, hit_out, made_out, pointer_out, reopen_out, start_out, state_in, state_out,
};
use crate::{AnswerFault, HookName, PluginFault};

/// What a start is asked with.
#[derive(PartialEq)]
struct StartInput {
    view: ViewKey,
    start: ToolStart,
}

/// What a hook of a pick (a click, the pointer resting) is asked with.
#[derive(PartialEq)]
struct PickInput {
    view: ViewKey,
    state: ToolState,
    pick: Pick,
}

/// What a press of a button of the bar is asked with.
#[derive(PartialEq)]
struct PressInput {
    view: ViewKey,
    state: ToolState,
    press: PressKey,
}

/// What a hook of the state alone (derive, request) is asked with.
#[derive(PartialEq)]
struct StateInput {
    view: ViewKey,
    state: ToolState,
}

/// What the hook after an applied step is asked with.
#[derive(PartialEq)]
struct AfterInput {
    view: ViewKey,
    state: ToolState,
    applied: Made,
}

/// What a reopen is asked with.
#[derive(PartialEq)]
struct ReopenInput {
    view: ViewKey,
    target: ReopenTarget,
}

/// The lane of every hook of one tool.
struct Lanes {
    start: Lane<StartInput, Result<ToolState, Refusal>>,
    hit: Lane<PickInput, HitAnswer>,
    pressed: Lane<PressInput, PressAnswer>,
    pointer: Lane<PickInput, Follow>,
    derive: Lane<StateInput, Derived>,
    request: Lane<StateInput, Draft>,
    back: Lane<ToolState, Back>,
    after: Lane<AfterInput, After>,
    reopen: Lane<ReopenInput, Result<ToolState, Refusal>>,
}

impl Lanes {
    fn new() -> Lanes {
        Lanes {
            start: Lane::new(Recall::Nothing),
            hit: Lane::new(Recall::Nothing),
            pressed: Lane::new(Recall::Nothing),
            pointer: Lane::new(Recall::Nothing),
            derive: Lane::new(Recall::Last),
            request: Lane::new(Recall::Nothing),
            back: Lane::new(Recall::Nothing),
            after: Lane::new(Recall::Nothing),
            reopen: Lane::new(Recall::Nothing),
        }
    }
}

/// A tool of a plugin.
pub(crate) struct WasmTool {
    slot: Arc<PluginSlot>,
    spec: ToolSpec,
    tool: wit_uit::ToolRef,
    lanes: Lanes,
}

impl WasmTool {
    /// The tool `spec` of the plugin in `slot`, its hooks called by `tool`.
    pub(crate) fn new(slot: Arc<PluginSlot>, spec: ToolSpec, tool: wit_uit::ToolRef) -> WasmTool {
        WasmTool { slot, spec, tool, lanes: Lanes::new() }
    }
}

/// A refusal of the host saying why a hook answered nothing.
fn host_refusal(said: &dyn Said) -> Refusal {
    Refusal { cause: RefusalCode::Said(Notice::of(said)), at: RefusalPlace::Whole }
}

/// A phrase as a value that says itself, for a refusal of the host.
struct Words(Phrase);

impl Said for Words {
    fn phrase(&self) -> Phrase {
        self.0.clone()
    }

    fn tone(&self) -> qymcad_phrase::Tone {
        qymcad_phrase::Tone::Refusal
    }
}

/// The state of a tool as the package carries it, or the refusal that says the host could not write it.
fn state_or_refusal(state: &ToolState) -> Result<wit_uit::ToolState, Refusal> {
    state_out(state).ok_or_else(|| host_refusal(&Words(Phrase::new(key!("plugin-state-unwritable")))))
}

/// The draft of a faulted or thinking plugin's tool: waiting on its first slot or field, so Apply stays shut.
fn held_back(spec: &ToolSpec) -> Draft {
    if let Some(slot) = spec.slots.first() {
        return Draft::Waiting(Wanted::Slot(slot.key.clone()));
    }
    match spec.fields.first() {
        Some(field) => Draft::Waiting(Wanted::Field(field.key.clone())),
        None => Draft::Ready(Product::Nothing),
    }
}

impl WasmTool {
    fn fault_refusal(fault: PluginFault) -> Refusal {
        host_refusal(&fault)
    }

    /// The refusal of a pick, a press or a take while the plugin is still thinking about an earlier answer.
    fn thinking(&self) -> Refusal {
        let phrase = Phrase::new(key!("plugin-still-thinking"))
            .with("plugin", Arg::Text(self.slot.shelf().manifest.id.0.clone()));
        host_refusal(&Words(phrase))
    }
}

impl Tool for WasmTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let wit_start =
            start_out(start).ok_or_else(|| host_refusal(&Words(Phrase::new(key!("plugin-state-unwritable")))))?;
        let view = view_of_tool(&self.slot, read);
        let input = StartInput { view: view.key(), start: start.clone() };
        let tool = self.tool.clone();
        let heard = self.slot.ask(&self.lanes.start, input, HookName::ToolStart, move || {
            Box::new(move |plugin, store| {
                let answer = with_view(store, view, |store, view: Resource<_>| {
                    plugin.qymcad_plugin_tools().call_start(&mut *store, &tool, &wit_start, view)
                })?;
                Ok(match answer {
                    Ok(state) => state_in(&state).map(Ok),
                    Err(refusal) => store.data().scope().refusal(&refusal).map(Err).ok_or(AnswerFault::Phrase),
                })
            })
        });
        match heard {
            Heard::Now(answer) => answer.unwrap_or_else(|fault| Err(WasmTool::fault_refusal(fault))),
            Heard::Thinking { .. } => Err(self.thinking()),
        }
    }

    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        let Some(hit) = hit_out(&pick.on) else { return HitAnswer::Pass };
        let wit_state = match state_or_refusal(state) {
            Ok(state) => state,
            Err(refusal) => return HitAnswer::Refuse(refusal),
        };
        let view = view_of_tool(&self.slot, read);
        let input = PickInput { view: view.key(), state: state.clone(), pick: *pick };
        let tool = self.tool.clone();
        let heard = self.slot.ask(&self.lanes.hit, input, HookName::OnHit, move || {
            Box::new(move |plugin, store| {
                let answer = with_view(store, view, |store, view| {
                    plugin.qymcad_plugin_tools().call_on_hit(&mut *store, &tool, &wit_state, hit, view)
                })?;
                Ok(store.data().scope().hit_answer(&answer))
            })
        });
        match heard {
            Heard::Now(answer) => answer.unwrap_or_else(|fault| HitAnswer::Refuse(WasmTool::fault_refusal(fault))),
            Heard::Thinking { .. } => HitAnswer::Refuse(self.thinking()),
        }
    }

    fn pressed(&self, state: &ToolState, press: &PressKey, read: &ToolRead<'_>) -> PressAnswer {
        let wit_state = match state_or_refusal(state) {
            Ok(state) => state,
            Err(refusal) => return PressAnswer::Refuse(refusal),
        };
        let view = view_of_tool(&self.slot, read);
        let input = PressInput { view: view.key(), state: state.clone(), press: press.clone() };
        let tool = self.tool.clone();
        let code = press.as_str().to_owned();
        let heard = self.slot.ask(&self.lanes.pressed, input, HookName::Pressed, move || {
            Box::new(move |plugin, store| {
                let answer = with_view(store, view, |store, view| {
                    plugin.qymcad_plugin_tools().call_pressed(&mut *store, &tool, &wit_state, &code, view)
                })?;
                Ok(store.data().scope().press_answer(&answer))
            })
        });
        match heard {
            Heard::Now(answer) => answer.unwrap_or_else(|fault| PressAnswer::Refuse(WasmTool::fault_refusal(fault))),
            Heard::Thinking { .. } => PressAnswer::Refuse(self.thinking()),
        }
    }

    fn pointer(&self, state: &ToolState, at: &Pick, read: &ToolRead<'_>) -> Follow {
        let Some(wit_state) = state_out(state) else { return Follow::Nothing };
        let view = view_of_tool(&self.slot, read);
        let input = PickInput { view: view.key(), state: state.clone(), pick: *at };
        let tool = self.tool.clone();
        let place = pointer_out(&at.at);
        let sketch = read.sketch;
        let heard = self.slot.ask(&self.lanes.pointer, input, HookName::OnPointer, move || {
            Box::new(move |plugin, store| {
                let answer = with_view(store, view, |store, view| {
                    plugin.qymcad_plugin_tools().call_on_pointer(&mut *store, &tool, &wit_state, place, view)
                })?;
                Ok(Ok(Scope::follow(&answer, sketch)))
            })
        });
        match heard {
            Heard::Now(answer) => answer.unwrap_or(Follow::Nothing),
            Heard::Thinking { .. } => Follow::Nothing,
        }
    }

    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let Some(wit_state) = state_out(state) else { return Derived::default() };
        let view = view_of_tool(&self.slot, read);
        let input = StateInput { view: view.key(), state: state.clone() };
        let tool = self.tool.clone();
        let sketch = read.sketch;
        let heard = self.slot.ask(&self.lanes.derive, input, HookName::Derive, move || {
            Box::new(move |plugin, store| {
                let answer = with_view(store, view, |store, view| {
                    plugin.qymcad_plugin_tools().call_derive(&mut *store, &tool, &wit_state, view)
                })?;
                Ok(store.data().scope().derived(&answer, sketch))
            })
        });
        match heard {
            Heard::Now(answer) => answer.unwrap_or_default(),
            Heard::Thinking { last } => last.unwrap_or_default(),
        }
    }

    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let Some(wit_state) = state_out(state) else { return held_back(&self.spec) };
        let view = view_of_tool(&self.slot, read);
        let input = StateInput { view: view.key(), state: state.clone() };
        let tool = self.tool.clone();
        let heard = self.slot.ask(&self.lanes.request, input, HookName::Request, move || {
            Box::new(move |plugin, store| {
                let answer = with_view(store, view, |store, view| {
                    plugin.qymcad_plugin_tools().call_request(&mut *store, &tool, &wit_state, view)
                })?;
                Ok(store.data().scope().draft(&answer))
            })
        });
        match heard {
            Heard::Now(answer) => answer.unwrap_or_else(|_| held_back(&self.spec)),
            Heard::Thinking { .. } => held_back(&self.spec),
        }
    }

    fn back(&self, state: &ToolState) -> Back {
        let Some(wit_state) = state_out(state) else { return Back::Nothing };
        let tool = self.tool.clone();
        let heard = self.slot.ask(&self.lanes.back, state.clone(), HookName::StepBack, move || {
            Box::new(move |plugin, store| {
                let answer = plugin.qymcad_plugin_tools().call_step_back(&mut *store, &tool, &wit_state)?;
                Ok(back_in(&answer))
            })
        });
        match heard {
            Heard::Now(answer) => answer.unwrap_or(Back::Nothing),
            Heard::Thinking { .. } => Back::Replace(Box::new(state.clone())),
        }
    }

    fn after(&self, state: &ToolState, applied: &Made, read: &ToolRead<'_>) -> After {
        let Some(wit_state) = state_out(state) else { return After::PutDown };
        let view = view_of_tool(&self.slot, read);
        let input = AfterInput { view: view.key(), state: state.clone(), applied: applied.clone() };
        let tool = self.tool.clone();
        let made = made_out(applied);
        let heard = self.slot.ask(&self.lanes.after, input, HookName::AfterApplied, move || {
            Box::new(move |plugin, store| {
                let answer = with_view(store, view, |store, view| {
                    plugin.qymcad_plugin_tools().call_after_applied(&mut *store, &tool, &wit_state, &made, view)
                })?;
                Ok(after_in(&answer))
            })
        });
        match heard {
            Heard::Now(answer) => answer.unwrap_or(After::PutDown),
            Heard::Thinking { .. } => After::Continue(Box::new(state.clone())),
        }
    }

    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let wit_target =
            reopen_out(target).ok_or_else(|| host_refusal(&Words(Phrase::new(key!("plugin-reopen-not-carried")))))?;
        let view = view_of_tool(&self.slot, read);
        let input = ReopenInput { view: view.key(), target: *target };
        let tool = self.tool.clone();
        let heard = self.slot.ask(&self.lanes.reopen, input, HookName::Reopen, move || {
            Box::new(move |plugin, store| {
                let answer = with_view(store, view, |store, view| {
                    plugin.qymcad_plugin_tools().call_reopen(&mut *store, &tool, wit_target, view)
                })?;
                Ok(match answer {
                    Ok(state) => state_in(&state).map(Ok),
                    Err(refusal) => store.data().scope().refusal(&refusal).map(Err).ok_or(AnswerFault::Phrase),
                })
            })
        });
        match heard {
            Heard::Now(answer) => answer.unwrap_or_else(|fault| Err(WasmTool::fault_refusal(fault))),
            Heard::Thinking { .. } => Err(self.thinking()),
        }
    }
}
