# qymcad-plugin-host

Layer: 7 plugins

## Owns
The one way third-party code runs in the program: a WASM component implementing the package `qymcad:plugin`, in
wasmtime. `PluginHost` finds each plugin folder, reads and checks its manifest (id, version, the package version it was
built for, the capabilities and network origins it asks for), loads its component, words, icons and help, links only
the interfaces the person granted for that build of the component (by the digest of its bytes), and runs every plugin
on a worker thread of its own under one engine whose epoch sets the deadlines, with memory, instance and table caps per
plugin. A plugin's workbenches and tools reach the registry as ordinary `Workbench` and `Tool` values through adapters,
so the frame never tells them from built-in ones; every value crossing the boundary is translated and checked both
ways (requests, tool specs, states, values, phrases, ids). What a plugin's calls reach is a set of doors the program
implements: the document (a frozen revision to read, the check and the edit door to write, gestures), the words, the
journal and the network. A plugin that asked to follow the head is woken when it moves; an answer that came after the
frame stopped waiting is handed over later; a trap, a passed deadline or a bad answer drops the instance and is said
once, never crashing the program. The read grant answers the document's info, components, parameters, values, value
specs, nodes, the selection, the path worked in and the open sketch; sketches, datums, bodies, faces and edges, meshes
and world placements are answered as not carried yet.

## Doors
- `PluginHost::load`, `LoadAsk` - load the plugins of the person's folder and the folders given, with the grants, limits and doors; a refused plugin is listed, never a crash
- `plugin_folder`, `PLUGIN_FOLDER` - the person's plugin folder under the home
- `PluginHost::benches` - the plugin workbenches for the registry, beside the built-in ones
- `PluginHost::rows`, `PluginRow`, `Standing` - every plugin found, loaded or refused, as a list of plugins shows it
- `PluginHost::health`, `PluginHealth` - where a loaded plugin stands
- `PluginHost::take_said`, `PluginSaid` - what the plugins and their faults said since the last ask, each said once
- `PluginHost::take_arrived`, `PluginArrived`, `Arrival` - the answers that came after the frame stopped waiting
- `PluginHost::document_changed` - wake the plugins that follow the head
- `PluginManifest::read`, `PluginManifest::asks_for`, `ManifestRefusal`, `MANIFEST_FILE` - read and check a plugin's manifest, refused in words when it is not one
- `plugin_id`, `PluginVersion`, `ApiVersion::served`, `API` - the id `vendor.name`, a plugin's version, whether this host serves the package version a component was built for
- `Capability::interface`, `Capability::of_interface`, `Capability::code`, `Capability::phrase`, `TYPE_INTERFACES` - what a plugin may be granted: one interface of the package each, its code and its sentence for the person
- `NetOrigin::new`, `NetOrigin::of_url` - an origin a plugin may reach, checked
- `Grants::of`, `Grants::none`, `Grants::with`, `PluginGrants`, `Granted::holds`, `Granted::origin`, `Decision` - the person's grants per plugin, tied to the build of its component
- `ComponentDigest::of` - the digest of a component's bytes the grants are tied to
- `PluginLimits::FACTORY`, `CallDeadlines::FACTORY`, `CallDeadlines::of`, `TICK` - the caps of a plugin's store and how long a call may run by its kind
- `EngineRefusal`, `PluginRefusal`, `PluginFault`, `AnswerFault`, `TrapKind`, `HookName`, `CallKind` - why the engine did not start, why a plugin did not load, how a call failed, which hook it was
- `Doors` - every door a plugin's calls end at, implemented by the program over its own owners
- `DocDoor`, `RunAsk`, `GestureMove`, `Landed`, `ViewContext` - the document as the session gives it to plugins: snapshot, head, context, check, check of a value, run one step, a gesture move
- `DocSnapshot::of`, `DocSnapshot::underived`, `DocSnapshot::view`, `DocSnapshot::derived` - one revision of the document with the derived data of that very revision, as a plugin reads it
- `WordsDoor` - the program's words a plugin may name and, when granted, phrases said as text
- `JournalDoor`, `PluginLine`, `LogLevel`, `LINE_BYTES` - the program's journal for a plugin granted the log
- `NetDoor`, `NoNet`, `NetRequest`, `NetAnswer`, `NetFailure`, `NetHeader`, `NetMethod`, `NET_ANSWER_BYTES`, `NET_WAIT_SECONDS` - the network for a plugin granted it, through the program's own client
- `ViewHandle`, `StepHandle` - a view and an open step handed to a plugin

## Must not
- depend on egui, eframe, wgpu, `qymcad-words`, the session, the shell, a workbench or `qymcad-occt`
- give a plugin an interface it was not granted: an import that is not granted does not instantiate
- grant ambient authority: no preopens, environment, arguments or network beyond the grants
- let a plugin's fault reach the frame as a panic: a trap, a passed deadline or a bad answer drops the instance
- start a thread outside the engine tick and the per-plugin workers
