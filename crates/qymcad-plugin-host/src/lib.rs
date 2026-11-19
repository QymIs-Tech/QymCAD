//! The one way third-party code runs in the program: a WASM component implementing the package `qymcad:plugin`, in
//! wasmtime.
//!
//! - [`PluginHost::load`]: every folder of the person's plugin folder ([`plugin_folder`]) and of the folders given is
//!   one plugin; its manifest ([`PluginManifest`]: `vendor.name`, version, the version of the package, what it asks)
//!   is read and refused in words when it is not one ([`ManifestRefusal`]); its words (`i18n/<lang>.ftl`, English
//!   required), icons and help are read with it.
//! - Grants are linking: the person's [`Grants`] decide which interfaces of the package are in a plugin's linker,
//!   one [`Capability`] each, for the build of the component they were given for ([`ComponentDigest`]). A component
//!   that imports an interface not granted does not instantiate: the plugin is listed refused
//!   ([`PluginRefusal::NotGranted`]), and nothing of it runs.
//! - Isolation: one engine with epoch interruption, ticked by one service thread every [`TICK`]; each plugin runs on
//!   a worker thread of its own, which owns its store; each call has its deadline ([`CallDeadlines`]); each store
//!   its caps of memory, instances and tables ([`PluginLimits`]). A trap, a deadline passed or an answer the host
//!   cannot take drops the instance, is said once ([`PluginHost::take_said`]), and the next call makes a fresh one
//!   ([`PluginHealth`]). Memory past the cap is a `memory.grow` answering -1 to the plugin, not a trap.
//! - The frame waits for a call at most [`CallDeadlines::frame`]: an answer later than that is "still thinking"
//!   now (the tool keeps its last derived state, the preview waits) and arrives as an event matched by its
//!   number ([`qymcad_threads::CallNumber`], [`PluginHost::take_arrived`]); an answer to an input the frame moved on from is dropped. A door
//!   the program implements may be called from a plugin's worker and may call back into the same plugin: the call
//!   is queued, not waited for, so it cannot deadlock.
//! - Adapters: a plugin's tool is a `qymcad_tool::Tool` (every hook one call; the state crosses as its serde form);
//!   a plugin's workbench is a `qymcad_tool::Workbench`, an add-on registering through the same registrar as a
//!   built-in one ([`PluginHost::benches`]); its words are `PluginKey` phrases.
//! - Doors ([`Doors`]): the document ([`DocDoor`]: revisions as [`DocSnapshot`]s, checks, the edit door, gestures),
//!   the words, the network, the journal - traits the program implements over its own owners.
//!
//! The external API bridge (MCP, JSON-RPC, Python) is one plugin of the world `bridge` granted `net-local`: the host
//! has nothing for it beyond the grants.

mod adapt;
mod answer;
mod bindings;
mod clock;
mod doors;
mod engine;
mod fault;
mod grants;
mod host;
mod load;
mod manifest;
mod ops;
mod slot;
mod state;
mod stdio;
mod talk;
mod ui;
mod view;
mod wire;
mod worker;

pub use answer::{Arrival, PluginArrived};
pub use doors::{
    DocDoor, DocSnapshot, Doors, GestureMove, JournalDoor, Landed, LogLevel, NetAnswer, NetDoor, NetFailure, NetHeader,
    NetMethod, NetRequest, NoNet, PluginLine, RunAsk, ViewContext, WordsDoor,
};
pub use engine::{CallDeadlines, EngineRefusal, PluginLimits, TICK};
pub use fault::{AnswerFault, CallKind, HookName, PluginFault, PluginHealth, PluginRefusal, TrapKind};
pub use grants::{ComponentDigest, Decision, Granted, Grants, PluginGrants};
pub use host::{LoadAsk, PLUGIN_FOLDER, PluginHost, PluginRow, PluginSaid, Standing, plugin_folder};
pub use manifest::{
    API, ApiVersion, Capability, MANIFEST_FILE, ManifestRefusal, NetOrigin, PluginManifest, PluginVersion,
    TYPE_INTERFACES, plugin_id,
};
pub use ops::StepHandle;
pub use talk::{LINE_BYTES, NET_ANSWER_BYTES, NET_WAIT_SECONDS};
pub use view::ViewHandle;

pub(crate) use fault::HostTrap;
