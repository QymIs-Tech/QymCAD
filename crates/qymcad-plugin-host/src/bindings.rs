//! The host's bindings of the package `qymcad:plugin@0.1.0`, generated from the same `wit/` folder the guest SDK is
//! generated from, so a change of the package breaks this build at once and never a plugin at run time.
//!
//! Every import is trappable: a host function answers `wasmtime::Result`, and a handle the plugin made up or kept past
//! its life traps the call rather than reaching a record. The two resources the host hands out are its own types: a
//! [`crate::ViewHandle`] is one frozen revision, a [`crate::StepHandle`] one open step of the document.

wasmtime::component::bindgen!({
    world: "plugin",
    path: "../qymcad-plugin-api/wit",
    imports: { default: trappable },
    with: {
        "qymcad:plugin/doc-read.doc-view": crate::view::ViewHandle,
        "qymcad:plugin/doc-ops.step": crate::ops::StepHandle,
    },
});

pub(crate) use exports::qymcad::plugin::{bench as wit_bench, lifecycle as wit_lifecycle};
pub(crate) use qymcad::plugin::{
    doc_ops as wit_ops, doc_read as wit_read, log as wit_log, net as wit_net, net_local as wit_local,
    requests as wit_req, types as wit, ui as wit_ui, ui_types as wit_uit, words as wit_words,
};

impl qymcad::plugin::types::Host for crate::state::PluginState {}
impl qymcad::plugin::requests::Host for crate::state::PluginState {}
impl qymcad::plugin::ui_types::Host for crate::state::PluginState {}
impl qymcad::plugin::http_types::Host for crate::state::PluginState {}
