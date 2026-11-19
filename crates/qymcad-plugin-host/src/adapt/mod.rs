//! The adapters: a plugin's tools as [`qymcad_tool::Tool`]s and its workbenches as [`qymcad_tool::Workbench`]es,
//! so the registry, the tool host and the frame take a plugin's contributions through the same doors as the
//! program's own.

mod bench;
mod tool;

pub(crate) use bench::{Contribution, WasmWorkbench};
pub(crate) use tool::WasmTool;

use qymcad_tool::{BenchView, ToolRead};
use wasmtime::Store;
use wasmtime::component::Resource;

use crate::ViewContext;
use crate::slot::PluginSlot;
use crate::state::PluginState;
use crate::view::ViewHandle;

/// The view a hook of a tool reads: the revision its event happened on, the path and the sketch of the hook's read,
/// the selection as it stands.
pub(crate) fn view_of_tool(slot: &PluginSlot, read: &ToolRead<'_>) -> ViewHandle {
    let docs = &slot.doors().docs;
    let context = ViewContext { selection: docs.context().selection, path: read.path.clone(), sketch: read.sketch };
    ViewHandle::new(docs.snapshot(read.doc.doc()), context)
}

/// The view a hook of a workbench reads: the revision, the selection, the path and the sketch of its view.
pub(crate) fn view_of_bench(slot: &PluginSlot, view: &BenchView<'_>) -> ViewHandle {
    let context =
        ViewContext { selection: view.selection.items().to_vec(), path: view.context.clone(), sketch: view.sketch };
    ViewHandle::new(slot.doors().docs.snapshot(view.doc.doc()), context)
}

/// Runs `call` with `view` lent to the plugin for the call only: the handle is the host's and is taken back after.
pub(crate) fn with_view<R>(
    store: &mut Store<PluginState>,
    view: ViewHandle,
    call: impl FnOnce(&mut Store<PluginState>, Resource<ViewHandle>) -> wasmtime::Result<R>,
) -> wasmtime::Result<R> {
    let handle = store.data_mut().table.push(view)?;
    let lent = Resource::new_borrow(handle.rep());
    let answer = call(store, lent);
    store.data_mut().table.delete(handle)?;
    answer
}
