//! What can go wrong with a plugin, in words: why one was not loaded ([`PluginRefusal`]), how a call of a running one
//! failed ([`PluginFault`]), and where a plugin stands ([`PluginHealth`]). The one job owned here: every failure of a
//! plugin is a typed value with a phrase, so the plugins section, the board and a check all say the same thing and
//! nothing about a plugin is a crash.

use std::fmt;

use qymcad_home::Refusal as FileRefusal;
use qymcad_phrase::{Arg, Phrase, PluginId, Said, Tone, key};

use crate::{Capability, ManifestRefusal};

/// Why a plugin found in a folder was not loaded. It is listed with this refusal; the program goes on without it.
#[derive(Clone, Debug, PartialEq)]
pub enum PluginRefusal {
    /// The folder holds no manifest.
    NoManifest,
    /// A file of the plugin could not be read.
    File(FileRefusal),
    /// The manifest is not one.
    Manifest(ManifestRefusal),
    /// Another plugin with the same id was loaded first.
    Twice {
        /// The id.
        id: PluginId,
    },
    /// The plugin brings no English words: every language falls back to English.
    NoEnglishWords,
    /// The file is not a component wasmtime can compile.
    NotAComponent,
    /// The component calls interfaces of the package the manifest does not ask for. An interface imported for its
    /// types only (the `doc-view` every hook is handed) is not a call.
    ImportsUnasked {
        /// The capabilities imported and not asked for.
        capabilities: Vec<Capability>,
    },
    /// The component imports something outside the package: the host has nothing to link for it.
    ImportsForeign {
        /// The names imported.
        imports: Vec<String>,
    },
    /// The component imports interfaces the person did not grant: they are not linked, so it does not instantiate.
    NotGranted {
        /// The capabilities imported and not granted.
        capabilities: Vec<Capability>,
    },
    /// Every interface the component calls is granted, yet its imports do not match what this host links: it was
    /// built against another shape of the package than the version it names.
    ImportsMismatched,
    /// The component does not export what every plugin exports (the lifecycle, the tool and the bench hooks).
    MissingExports,
    /// The plugin's start failed: a trap, a deadline passed, memory past the cap.
    StartFaulted(PluginFault),
    /// The plugin's start refused, in the plugin's own words.
    StartRefused {
        /// What the plugin said.
        said: Phrase,
    },
}

impl Said for PluginRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            PluginRefusal::NoManifest => Phrase::new(key!("plugin-refused-no-manifest")),
            PluginRefusal::File(refusal) => refusal.phrase.clone(),
            PluginRefusal::Manifest(refusal) => refusal.phrase(),
            PluginRefusal::Twice { id } => {
                Phrase::new(key!("plugin-refused-twice")).with("plugin", Arg::Text(id.0.clone()))
            }
            PluginRefusal::NoEnglishWords => Phrase::new(key!("plugin-refused-no-english")),
            PluginRefusal::NotAComponent => Phrase::new(key!("plugin-refused-not-component")),
            PluginRefusal::ImportsUnasked { capabilities } => {
                Phrase::new(key!("plugin-refused-imports-unasked")).with("capabilities", codes(capabilities))
            }
            PluginRefusal::ImportsForeign { imports } => {
                Phrase::new(key!("plugin-refused-imports-foreign")).with("imports", Arg::Text(imports.join(", ")))
            }
            PluginRefusal::NotGranted { capabilities } => {
                Phrase::new(key!("plugin-refused-not-granted")).with("capabilities", codes(capabilities))
            }
            PluginRefusal::ImportsMismatched => Phrase::new(key!("plugin-refused-imports-mismatched")),
            PluginRefusal::MissingExports => Phrase::new(key!("plugin-refused-missing-exports")),
            PluginRefusal::StartFaulted(fault) => {
                Phrase::new(key!("plugin-refused-start-faulted")).with("fault", Arg::Phrase(Box::new(fault.phrase())))
            }
            PluginRefusal::StartRefused { said } => {
                Phrase::new(key!("plugin-refused-start-refused")).with("said", Arg::Phrase(Box::new(said.clone())))
            }
        }
    }

    fn tone(&self) -> Tone {
        match self {
            PluginRefusal::File(refusal) => refusal.tone,
            PluginRefusal::StartFaulted(_) => Tone::Error,
            PluginRefusal::NoManifest
            | PluginRefusal::Manifest(_)
            | PluginRefusal::Twice { .. }
            | PluginRefusal::NoEnglishWords
            | PluginRefusal::NotAComponent
            | PluginRefusal::ImportsUnasked { .. }
            | PluginRefusal::ImportsForeign { .. }
            | PluginRefusal::NotGranted { .. }
            | PluginRefusal::ImportsMismatched
            | PluginRefusal::MissingExports
            | PluginRefusal::StartRefused { .. } => Tone::Refusal,
        }
    }
}

/// The codes of capabilities, as a phrase names them: codes, never translated.
fn codes(capabilities: &[Capability]) -> Arg {
    Arg::Text(capabilities.iter().map(|c| c.code()).collect::<Vec<&str>>().join(", "))
}

/// A call of a plugin, by the hook it calls. Each has its deadline ([`crate::CallDeadlines`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HookName {
    /// `lifecycle.start`.
    Start,
    /// `lifecycle.wake`.
    Wake,
    /// `lifecycle.stop`.
    Stop,
    /// `tools.start`.
    ToolStart,
    /// `tools.on-hit`.
    OnHit,
    /// `tools.pressed`.
    Pressed,
    /// `tools.on-pointer`.
    OnPointer,
    /// `tools.derive`.
    Derive,
    /// `tools.request`.
    Request,
    /// `tools.step-back`.
    StepBack,
    /// `tools.after-applied`.
    AfterApplied,
    /// `tools.reopen`.
    Reopen,
    /// `bench.claims`.
    Claims,
    /// `bench.act`.
    Act,
    /// `bench.card`.
    Card,
    /// `bench.panel`.
    Panel,
    /// `bench.on-ui-event`.
    OnUiEvent,
}

impl HookName {
    /// Every hook.
    pub const ALL: [HookName; 17] = [
        HookName::Start,
        HookName::Wake,
        HookName::Stop,
        HookName::ToolStart,
        HookName::OnHit,
        HookName::Pressed,
        HookName::OnPointer,
        HookName::Derive,
        HookName::Request,
        HookName::StepBack,
        HookName::AfterApplied,
        HookName::Reopen,
        HookName::Claims,
        HookName::Act,
        HookName::Card,
        HookName::Panel,
        HookName::OnUiEvent,
    ];

    /// How the call is timed and what it may do.
    #[must_use]
    pub const fn kind(self) -> CallKind {
        match self {
            HookName::Start | HookName::Wake | HookName::Stop | HookName::Act | HookName::OnUiEvent => CallKind::Action,
            HookName::ToolStart
            | HookName::OnHit
            | HookName::Pressed
            | HookName::OnPointer
            | HookName::Derive
            | HookName::Request
            | HookName::StepBack
            | HookName::AfterApplied
            | HookName::Reopen
            | HookName::Claims
            | HookName::Card
            | HookName::Panel => CallKind::Hook,
        }
    }

    /// The name the hook has in the package, for the words of a fault.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            HookName::Start => "lifecycle.start",
            HookName::Wake => "lifecycle.wake",
            HookName::Stop => "lifecycle.stop",
            HookName::ToolStart => "tools.start",
            HookName::OnHit => "tools.on-hit",
            HookName::Pressed => "tools.pressed",
            HookName::OnPointer => "tools.on-pointer",
            HookName::Derive => "tools.derive",
            HookName::Request => "tools.request",
            HookName::StepBack => "tools.step-back",
            HookName::AfterApplied => "tools.after-applied",
            HookName::Reopen => "tools.reopen",
            HookName::Claims => "bench.claims",
            HookName::Act => "bench.act",
            HookName::Card => "bench.card",
            HookName::Panel => "bench.panel",
            HookName::OnUiEvent => "bench.on-ui-event",
        }
    }
}

/// How a call is timed and what it may do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CallKind {
    /// A hook of a tool or of what a bench shows: the short deadline; it reads and answers, it never writes the
    /// document.
    Hook,
    /// A start, a wake, an action or a row event: the long deadline; it may change the document through `doc-ops`.
    Action,
}

/// The kind of a trap, as the plugin's row tells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TrapKind {
    /// The code reached `unreachable` (a Rust panic ends so).
    Unreachable,
    /// A read or a write outside its memory.
    OutOfBounds,
    /// The stack overflowed.
    StackOverflow,
    /// A division by zero or an overflowing conversion.
    Arithmetic,
    /// Any other trap of the virtual machine.
    Other,
}

/// What of a plugin's answer the host could not take.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AnswerFault {
    /// A state of a tool that does not read as one.
    State,
    /// A value of a slot that does not read as one.
    SlotValue,
    /// A code not of the code grammar, or naming nothing the plugin registered.
    Code,
    /// A phrase whose parts do not nest (a part naming itself or one before it, deeper than eight).
    Phrase,
    /// A request this version of the package does not carry, or one that names records of the wrong kind.
    Request,
    /// A handle the host never gave or that is gone.
    Handle,
}

/// A host function's refusal to go on with a call: the plugin handed it something it cannot take. The call traps;
/// the trap is told as [`PluginFault::BadAnswer`] with `what`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct HostTrap {
    /// What the plugin handed.
    pub(crate) what: AnswerFault,
}

impl fmt::Display for HostTrap {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "the host could not take the plugin's {:?}", self.what)
    }
}

impl core::error::Error for HostTrap {}

/// How a call of a plugin failed. The instance is dropped; the next call makes a fresh one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PluginFault {
    /// The call ran past its deadline and was stopped.
    OutOfTime {
        /// The hook.
        call: HookName,
    },
    /// The call trapped.
    Trapped {
        /// The hook.
        call: HookName,
        /// The trap.
        trap: TrapKind,
    },
    /// The answer could not be taken.
    BadAnswer {
        /// The hook.
        call: HookName,
        /// What of it.
        what: AnswerFault,
    },
    /// A fresh instance could not be made or started.
    NoInstance,
}

impl Said for PluginFault {
    fn phrase(&self) -> Phrase {
        match self {
            PluginFault::OutOfTime { call } => {
                Phrase::new(key!("plugin-fault-out-of-time")).with("hook", Arg::Text(call.code().to_owned()))
            }
            PluginFault::Trapped { call, trap } => Phrase::new(match trap {
                TrapKind::Unreachable => key!("plugin-fault-trap-unreachable"),
                TrapKind::OutOfBounds => key!("plugin-fault-trap-out-of-bounds"),
                TrapKind::StackOverflow => key!("plugin-fault-trap-stack"),
                TrapKind::Arithmetic => key!("plugin-fault-trap-arithmetic"),
                TrapKind::Other => key!("plugin-fault-trap-other"),
            })
            .with("hook", Arg::Text(call.code().to_owned())),
            PluginFault::BadAnswer { call, what } => Phrase::new(match what {
                AnswerFault::State => key!("plugin-fault-answer-state"),
                AnswerFault::SlotValue => key!("plugin-fault-answer-slot-value"),
                AnswerFault::Code => key!("plugin-fault-answer-code"),
                AnswerFault::Phrase => key!("plugin-fault-answer-phrase"),
                AnswerFault::Request => key!("plugin-fault-answer-request"),
                AnswerFault::Handle => key!("plugin-fault-answer-handle"),
            })
            .with("hook", Arg::Text(call.code().to_owned())),
            PluginFault::NoInstance => Phrase::new(key!("plugin-fault-no-instance")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            PluginFault::OutOfTime { .. }
            | PluginFault::Trapped { .. }
            | PluginFault::BadAnswer { .. }
            | PluginFault::NoInstance => Tone::Error,
        }
    }
}

/// Where a loaded plugin stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PluginHealth {
    /// It answers.
    Running,
    /// Its last call failed; its instance was dropped, and the next call makes a fresh one.
    Faulted(PluginFault),
}
