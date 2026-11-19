//! The guest SDK of the plugin package `qymcad:plugin@0.1.0`: what a plugin written in Rust is built with for
//! `wasm32-wasip2`, as typed Rust over the package's WIT.
//!
//! - [`wit`]: the bindings of the world `plugin`, generated from the package's `wit/` folder, the one the host
//!   generates its own from. Every type of the package is there under its interface (`wit::qymcad::plugin::types`,
//!   `requests`, `ui_types`, ...).
//! - [`Plugin`]: what a plugin is - its workbenches ([`Workbench`]: the bench, its commands, its tools), and the
//!   hooks of a bench (claims, actions, cards, panels, rows). [`plugin!`] exports a type implementing it as the
//!   component's three exports: the lifecycle registers every workbench, command and tool through `ui` in `start`;
//!   the tool hooks reach the [`Tool`] whose spec carries the tool's reference.
//! - [`Tool`]: the program's tool hooks, method for method, as pure functions of the state, the event and the
//!   [`View`] they are handed. A hook a tool does not need answers its neutral answer.
//! - [`state`]: the state of a tool in hand as the program writes it: the state a tool starts with
//!   ([`state::taken`]) and the text typed into one of its fields ([`state::field_text`]).
//! - [`words`]: keys of the plugin's own catalogue and of the program's ([`words::own`], [`words::builtin`]),
//!   phrases built from them, and the `words` door for a plugin whose text leaves the program.
//! - [`ops`]: the document changed through `doc-ops`: one request as one undo step, or several landing together.
//!
//! A component imports only the interfaces its code calls: a plugin that never calls [`ops`] cannot change the
//! document, whatever the world lists, and the host refuses an import its manifest does not ask for. The
//! registration in `start` always calls `ui`.
//!
//! How a plugin is built: as a `cdylib`. For `wasm32-wasip2` rustc's linker writes the component itself, and Rust's
//! standard library for that target imports the WASI command interfaces (streams, the monotonic clock, the
//! environment, exit; 14 interfaces in a build of the example plugin, debug or release with `panic = "abort"`), which
//! the host must link for the plugin to load. For `wasm32-unknown-unknown` the module imports the package's
//! interfaces only, and `wasm-tools component new` makes it the component.
//!
//! On the build machine's own target the imports are stubs that are never called: the crate builds, lints and is
//! documented with the workspace, and its pure parts are checked there.

mod bench;
mod export;
pub mod ops;
pub mod state;
mod tool;
pub mod words;

/// The bindings of the world `plugin`: the imports under `qymcad::plugin`, the exports under
/// `exports::qymcad::plugin`, and the `export!` macro [`plugin!`] calls.
#[expect(missing_docs, reason = "generated from the WIT package, whose cases and fields carry no comment each")]
#[expect(
    clippy::same_length_and_capacity,
    reason = "generated: a list the canonical ABI hands over is rebuilt with its length as its capacity"
)]
pub mod wit {
    wit_bindgen::generate!({
        path: "../qymcad-plugin-api/wit",
        world: "plugin",
        pub_export_macro: true,
        default_bindings_module: "qymcad_plugin_sdk::wit",
        // A reference compares with the one a spec carries, and a check compares what a hook answered.
        additional_derives: [PartialEq],
    });
}

pub use bench::{Plugin, Workbench};
pub use export::Exported;
pub use tool::{Tool, command_spec, nothing_derived, tool_of};

/// The read view of the document a hook is handed: one frozen revision and what was derived from it. Its methods
/// are the `doc-read` interface; a component calling one imports `doc-read`.
pub use wit::qymcad::plugin::doc_read::DocView as View;

/// Exports the type `$ty`, which implements [`Plugin`] and [`Default`], as the component's `lifecycle`, `tools` and
/// `bench`. Called once, at the root of the plugin crate.
///
/// The exports exist only on `wasm32`: their symbol names (`qymcad:plugin/tools@0.1.0#start`) are no names a native
/// linker's version script takes, so a plugin crate in a native build of a workspace would not link. On the build
/// machine's own target the macro writes `declared()` instead: the plugin's workbenches, for the plugin's own
/// checks.
#[macro_export]
macro_rules! plugin {
    ($ty:ty) => {
        /// The component's exports: the plugin type behind the SDK's adapter.
        #[cfg(target_arch = "wasm32")]
        type QymcadPluginExports = $crate::Exported<$ty>;
        #[cfg(target_arch = "wasm32")]
        $crate::wit::export!(QymcadPluginExports with_types_in $crate::wit);

        /// The plugin's workbenches, as its `start` registers them: what a native check of the plugin reads.
        #[cfg(not(target_arch = "wasm32"))]
        #[must_use]
        pub fn declared() -> ::std::vec::Vec<$crate::Workbench> {
            $crate::Plugin::workbenches(&<$ty as ::std::default::Default>::default())
        }
    };
}

/// A refusal of cause `unsupported` about the whole request, in the words of the program's key `key`: what a hook
/// answers for something this plugin does not serve.
fn unsupported(key: &str) -> wit::qymcad::plugin::types::Refusal {
    use wit::qymcad::plugin::types::{Phrase, Refusal, RefusalCause, RefusalPlace, Tone};
    Refusal {
        cause: RefusalCause::Unsupported,
        at: RefusalPlace::Whole,
        phrase: Phrase::builtin(key),
        tone: Tone::Refusal,
    }
}
