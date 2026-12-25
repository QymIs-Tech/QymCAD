# QymCAD architecture

Why the code is shaped as it is. What exists - every crate, its layer, what it owns and its doors - is in `MAP.md`,
written from the code by `tools/map.py`; the rules of writing code are in `CLAUDE.md`; what the build refuses is held
by the lints of the workspace and by `qymcad-rules`. This document holds what none of them can: the principles, the
shared words, the reason of the layers, the path of one action, and the kinds of tests.

## 1. Principles

1. **One door per job.** Every job of the program (parse a formula, change the document, pick under the cursor, say
   something to the person, read a file, ...) has exactly one public entry point, named in the `Doors` of the README
   of the crate that owns it. A second way to do a job is a defect, whatever its reason.
2. **The compiler holds the rules.** A rule that a type, a visibility or a crate boundary can hold is held by them, not
   by a comment, a guard or a review: private fields, `pub(crate)` constructors, typed ids, enums instead of codes,
   crates that cannot see each other.
3. **Layers call down only.** A crate depends only on crates of lower layers (section 3). A cycle does not build.
4. **Authored and derived data are different types.** The document holds what the person made. Meshes, solved
   placements, evaluated values, errors of a rebuild, caches are derived, computed on demand from the document, never
   stored in it, never in an undo step, never in the dirty key.
5. **The document changes only through an operation.** Every change is an `OpRequest` run by the session; the edit
   transaction that writes the document exists only inside that run. One run = one named undo step, or a refusal and
   no change.
6. **An operation checks itself.** The field, the pick, the preview, Apply and the rebuild ask the same `refusal()` of
   the operation. Every operation states its intent and the door compares the result with it ("cut removed nothing" is
   a refusal, never "Done").
7. **No silent outcome.** A request that is not honoured returns a typed refusal that reaches the person in words. No
   `bool`, `0`, sentinel, `Option` without reason, `assert!` or `Err(String)` stands for a refusal.
8. **Words only at the edge.** Modules produce `Phrase` values (key + typed arguments). Only the interface crates turn a
   phrase into text, through the catalogue. No module depends on the catalogue or on egui.
9. **Tests check contracts.** A test feeds an interface its input and checks its output, over the whole input space
   (section 6).
10. **Named data.** A group of values that travels together is a struct with named fields; a switch is an enum; no two
    neighbouring parameters of one type; at most five parameters.

## 2. Vocabulary

| Thing | Name and home | Notes |
| --- | --- | --- |
| Typed id | `Id<T>` in `qymcad-doc` | `Copy`, `Ord`, serde as `u64`, no `Default`, no `0` sentinel. `AnyId` = enum over record kinds |
| Id allocation | `IdAlloc` owned by `History` | not in `Document`; monotonic across undo; saved as `next_id` |
| Read view of the document | `DocView<'a>` in `qymcad-doc` | the only read API |
| Revision | `DocRev`, `DocState { rev, doc: Arc<Document>, evaluation: Arc<Evaluation>, key: DocKey }` | |
| Write transaction | `Edit<'h>` in `qymcad-doc`, created only by `History::run` and the gestures | |
| A message part | `Phrase { key: MessageKey, args }` in `qymcad-phrase` | `MessageKey::{Builtin, Plugin}`; `Said` is the trait `fn phrase(&self) -> Phrase` |
| Tone | `Tone::{Info, Done, Warning, Refusal, Error}` in `qymcad-phrase` | a property of the code that produced it, never of the call site |
| A message to the person | `Notice { tone, phrase }` in `qymcad-notice`; `NoticeBoard::say(notice, source)` | the only way to tell the person something outside a field |
| Refusal of an operation | `Refusal { cause: RefusalCode, at: RefusalPlace }` in `qymcad-doc`; causes carry their facts as named payloads | the kernel's `KernelRefusal { op, reason }` enters as `RefusalFacts::Kernel`; files as `RefusalCode::File` |
| After-the-fact problem | `Fault { code, at, facts }` from `Document::audit`, `Evaluation.faults`, `Derived` | never a refusal |
| A typed value | `Value`, `ValueInput::{Literal(f64), Formula(Formula)}`, `ValueKey`, `ValueSpec` | |
| Colour | `Rgb { r, g, b }` in `qymcad-math` | egui's colour only in the interface crates |
| World placement | `Placement` in `qymcad-math`; `world_of(item)` in `qymcad-doc` | used by the scene, the pick, the export, the overlays |
| Body identity | `BodyKey { node, slot }`, from the node that makes the body | the rebuild allocates no ids |
| Sub-shape reference | `SubRef` in `qymcad-select` (face, edge, vertex by `NameId` + body) | picks hold `Picked { item, sub }`, never an index |
| A request from a panel or a tool | `Ask` in the program (`qymcad`); the shell is generic `Shell<A>` | `Ask::Operation(OpRequest)` is the only path to the document |
| The door tools use | the trait `OpDoor { check, preview }` in `qymcad-ops`, implemented by the session | tools never hold the session |

## 3. Layers

A crate may depend on a crate of a lower layer, never on a higher one, and on its own layer only where the table of
`qymcad-rules` allows it (`LAYER_TABLE`, `SAME_LAYER_SIGHT`); a breach does not build. The layer of each crate is in
`MAP.md`.

| Layer | What it holds | Why it stands there |
| --- | --- | --- |
| 0 base | numbers and geometry, the one thread budget, phrases | everything reads them, they read nothing of the program |
| 1 value, geometry | the value language, plane curves, meshes | geometry reads values; nothing of the document |
| 2 solvers, kernel port | the constraint solvers, mesh recognition, the port to the B-rep kernel | they solve and answer typed questions; they know no document |
| 3 kernel, document | the one kernel (OCCT) behind the port; the document and its one door of change | the document is the data every behaviour works on |
| 4 behaviour, files, resources | the operations and their checks, the jobs, the rebuild, files and the old schemas, the person's resources (home, settings, words, help, scheme, icons, fonts, library, diagnostics, update) | what can be done to a document, and what a person brings |
| 5 view | the camera, the scene, the pick, the selection, notices, the picture on the processor | what is shown and what is under the pointer, read from a revision |
| 6 session | the one owner of an open document and its doors; the tree and the cards read from one revision | the only place that holds a document and its derived data together |
| 7 tools, plugins | the contract of every tool and workbench, the plugin host and its SDK | what a tool is, independent of any workbench |
| 8 workbenches | Sketch, Part, Assembly, and the add-on Machining | each a set of tools against the contract of layer 7 |
| 9 interface | the shell, the widgets, the 3D area, the picture on the graphics card | the only crates that know egui |
| 10 program | the binary: it composes the crates and holds no logic of theirs | |
| dev | the driver of the program in a check, the source rules | they reach everything; nothing reaches them |

Inside the resources the order is home -> settings -> the rest: settings owns the choices the others read. The rules
the layers keep, besides the order:

- No crate below the interface depends on `egui`, `eframe`, `wgpu` or the catalogue of words.
- Only the program and the driver of checks depend on the kernel (`qymcad-occt`); everyone else speaks the port.
- A workbench depends on no other workbench, on the session, on the shell or on egui. What it reads of the session
  comes through the door traits the session implements (`OpDoor`, `ClipDoor`, `DerivedFacts`).
- The shell names no workbench and no tool type; a workbench contributes its panels into places (`Contribution`).

Machining (`qymcad-machining`) is an add-on workbench: off until the person ticks it on the page of the add-ons, its
data in a section of the document of its own. What it computes stands below it: the data of the machining and its operations
in `qymcad-cam`, the paths in `qymcad-toolpath`, the programs in `qymcad-post`, the cutters in `qymcad-tooling`.

## 4. One door per job

Every crate's `README.md` names its doors by job, and `MAP.md` gathers them: that is the list. A job not named there
is not public API; it is a private function of the crate that owns it. Before a new door is written the existing one
is looked for (`qymcad-find-before-write`); a door that does not fit is extended, never doubled.

## 5. The chain of one person's action

```
pointer/keys --(viewport, shell)--> Hit / Ask
Hit --> ToolHost (tool in hand: Wants filter -> slot) or Selection::apply
ToolHost: ToolSpec fields + slots --> OpRequest (pending)
   every keystroke / pick: OpDoor::check(request)  -> Option<Refusal>   (against the head; field red, words on the plate)
   preview:                OpDoor::preview(request) -> Preview         (kernel trial / solver, never the document)
                        or Session::gesture(request)                   (the draft in a pending revision shown, the
                                                                         head untouched; Enter finishes it as one step,
                                                                         a put-down drops it)
Enter --> Ask::Operation(request) --> Session::run
Session::run --> History::run(name, settle, |edit| ops::run(request, edit, ctx))
   Operation::apply -> refusal() first -> writes through Edit -> Applied
   Settle: evaluate values, materialise counts, re-solve touched sketches
   audit (debug) -> authored_key -> Step (or Unchanged, or Refusal and nothing changed)
   OpEffect::Topology -> Selection::revalidate, context check
Rebuilder sees a new head revision --> Job: derive(DocState, memo, KernelSession) --> Derived (+ intent checks)
RebuildReport --> rebuild_said --> NoticeBoard
Scene::of(DocView, Derived, ViewState) --> Renderer --> pixels;  pick reads the same Scene
Save --> to_file(head) + cache section stamped with key --> bundle --> write_atomically
Open --> read_bundle --> cache of this build: Derived::from_cache (no rebuild)
                     --> an older schema: the steps of qymcad-compat, the bodies it kept shown until rebuilt
```

## 6. Tests

- A test lives in the crate whose interface it checks, in `tests/` of that crate, and checks input -> output.
- Tables over all members: every `ExprError` variant, every `ValueKey` variant, every `OpRequest` variant
  (`OpRequest::samples`), every `RefusalCode` (a catalogue key and a triggering input), every tool (`ToolContract`),
  every format (a `FormatTable` row round trip), every setting row, every catalogue key in every language.
- `Document::audit()` runs after every step of every test that changes a document.
- A test covers the input space of its interface, never one reported case. Four kinds:
  1. **Tables over all members** (above): every variant, every tool x every case kind its contract declares.
  2. **Invariants** checked after every step: `Document::audit()`, one undo step per run, a refusal changes nothing,
     every refusal has words, the scene and the pick agree on what is shown.
  3. **Round trips**: do -> undo -> redo equals do; save -> open equals the document and its derived data; rebuild
     twice equals rebuild once; a value typed as a formula and as its number build the same body; what the raster
     draws is what the pick takes.
  4. **Generated inputs**: seeded random documents, edit chains and values over each interface's whole range (edges,
     zero, negative, huge, degenerate geometry), checked by 2 and 3 (`proptest`), the failing input shrunk and printed.
- No fakes: every test runs the real crates - the real kernel, session, tools, and the program through
  `qymcad-harness`. `qymcad-rules` refuses a kernel, session or tool implementor in test code.
- A reported defect is used as a probe of the suite: which of the four kinds should have caught its whole class? The
  missing dimension is added to that kind - a new invariant, a new axis of the generator, a new round trip - never a
  test of that one input.
- No test reaches a private field, calls a `*_for_test` function, or depends on `cfg(test)` code in product modules.
  The program is driven only through `qymcad::harness` by `qymcad_harness::Driver`, through real frames.
- Work is counted, not timed (`qymcad_math::work`): a step among many shapes is held to the work it does among few,
  the same on any machine; a probe of time holds the clock only at the tier of time of a release build.

## 7. The kernel

OCCT is built from its source with the flags the bridge needs, never taken from the system, and the bridge depends
on those flags to refuse in words instead of failing silently.

- The checks of OCCT that throw stay in (`BUILD_RELEASE_DISABLE_EXCEPTIONS=OFF`) and signals are converted
  (`OCC_CONVERT_SIGNALS`; the bridge compiles with it too); shared libraries; only the modules the program uses.
- The bridge checks the build at start: `qym_process_init` provokes one known `Standard_Failure` inside the guard and
  one converted signal, and reports whether both came back as typed reasons. If not, the program does not open
  documents and says why (`kernel-built-without-exceptions`).
- Every entry of the bridge runs inside the one guard (`qym_guarded`): signals turned into exceptions on the thread,
  every exception caught and written as a typed reason. No entry returns without a reason when it fails. The contract
  of each entry is in `crates/qymcad-occt/docs/FFI.md`.
- OCCT is not thread-safe: its low-level booleans run under the lock, and a probe of a body runs on a copy of it.
- A change inside OCCT itself is made only for a fault first shown by a probe against plain OCCT, and offered
  upstream.
