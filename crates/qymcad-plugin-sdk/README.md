# qymcad-plugin-sdk

Layer: 7 plugins

## Owns
The guest SDK of the plugin package `qymcad:plugin@0.1.0`: typed Rust over the package's WIT for a plugin built for
`wasm32-wasip2`. A plugin implements `Plugin` (its workbenches, their commands and tools) and exports it with the
`plugin!` macro, which turns the host's calls of the lifecycle, the tools and the benches into calls of the plugin;
each tool implements `Tool`, the program's tool hooks as pure functions of the state, the event and the `View` they are
handed, a hook a tool does not need answering its neutral answer. The SDK also writes the state a tool starts with and
reads the text typed into a field, in the form the program writes its tool state; changes the document through
`doc-ops` (a check, a check of a value, one request as one undo step, or several requests landing together as one
step); and builds phrases from keys of the plugin's own catalogue or the program's, says them in the person's language
and tells whether a key has words. The same WIT folder is the source the host generates its side from; on the build
machine's own target the imports are stubs, so the workspace builds and checks this crate like any other.

## Doors
- `Plugin`, `Workbench` - what a plugin is: its workbenches, their commands and tools, the hooks of a bench
- `plugin!`, `Exported` - export a type implementing `Plugin` as the component's exports; natively, the workbenches it declares for a check
- `Tool` - the tool hooks, method for method; a hook a tool does not need answers its neutral answer
- `tool_of` - find the registered `Tool` a reference names, or refuse
- `command_spec` - the spec of a command tool with the usual defaults, for a tool to fill in
- `nothing_derived` - the neutral derived state for a tool that derives nothing
- `View` - the read view of the document a hook is handed
- `state::taken`, `state::field_text` - the state a tool starts with holding nothing; the text typed into one of its fields
- `state::StateMiss`, `StateMiss::refusal` - why a state could not be written or read, and the refusal a hook answers then
- `ops::check`, `ops::check_value` - why a request may not run against the head, or a value may not stand under a key
- `ops::run` - one request as one undo step named by a phrase
- `ops::in_one_step`, `ops::Submit` - several requests landing together as one undo step, each reading what the earlier made
- `words::own`, `words::builtin` - keys of the plugin's own catalogue and of the program's
- `Phrase::of`, `Phrase::own`, `Phrase::builtin`, `Phrase::with`, `Phrase::with_phrase` - phrases built from those keys, with arguments and nested phrases
- `words::say`, `words::has`, `words::language` - a phrase said in the person's language; whether a key has words; the language
- `wit` - the generated bindings of the world `plugin`

## Must not
- depend on any crate of the program: only `wit-bindgen`, `serde` and `ron`
- depend on egui, wgpu or the kernel
- change the document except through `ops`: a plugin that never calls `ops` cannot edit
- import an interface its code does not call: the host refuses an import the manifest does not ask for
- write words for the person outside `words`: text is a phrase of a catalogue key
