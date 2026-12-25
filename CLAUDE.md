# QymCAD

The source of truth is the code and a run of it, not a description of it. Every path below is from the root of the
repository; the work happens here and nowhere else.

| Path | What |
| --- | --- |
| `crates/` | the crates of the program, one workspace (`Cargo.toml` at the root) |
| `examples/` | the example documents, and the example plugins (`plugin-box`, `plugin-probe`) |
| `i18n/` | the catalogues of words, one folder a language; the voice of the interface in `i18n/README.md` |
| `docs/help/` | the help, baked into the program by `qymcad-help` |
| `assets/` | icons, fonts and the support files baked into the program |
| `tools/` | `gate.py` (the checks), `map.py` (the maps), `review.py` (repeats and complexity of a change), `frisk.py`, `check_deps.py`, `i18n.py`, `pr_tests.py` |
| `ARCHITECTURE.md` | why the code is shaped as it is: principles, layers, the chain of an action, the kinds of tests |
| `MAP.md` | every crate with its layer, what it owns and its doors; written by `tools/map.py`, never by hand |
| `.claude/skills/` | the procedures below, loaded by the Skill tool |
| `private/` | the working notes: a repository of its own, ignored by this one; every such note is written there and nowhere else in the tree |

## Skills

Load them with the Skill tool when the work matches; each holds the whole procedure. Where a skill and this file
disagree, this file wins.

- `qymcad-find-before-write` - BEFORE writing any new function, type, constant or helper (product or test code), and
  before extending one: the job is looked for in `MAP.md` -> the crate's `README.md` -> its inventory
  `crates/<crate>/MAP.md` -> the code; a new door only after a read-only reviewer found nothing alike, an extension
  only after its approval; before every commit a read-only reviewer over the diff, its findings mended, and the
  READMEs and the maps brought up to date.
- `qymcad-gate-in-shards` - the whole gate step by step and in shares, ONLY when the whole gate is asked for; a fix
  runs its own probe and one to three neighbours by name.

## Texts

- Comments and messages of checks are in English, ASCII only: `->`, `mm^2`, `deg`, `x`, `pi` - not the Unicode signs.
- A comment says what the code does and why it is shaped so, with measured numbers. No history, no "was", no plans,
  no work codes, no names of other products. A reported fault is written as `Reported behaviour: ...`, with no name.
- Every `pub` item has a `///` doc comment; every file starts with a `//!` comment: what it holds and the one job it
  owns. Link types with intra-doc links (`[`Placement`]`); the docs build refuses broken links.
- Words for the person live only in the catalogue (`i18n/`). Module crates return `Phrase` values
  (`Phrase::new(key!("..."))`); only the interface crates turn a phrase into text, through `qymcad-words`. A new key is
  added to `i18n/en` with the code that names it; the other languages may follow.
- The voice: a command is a verb in the infinitive ("Extrude"); a hint addresses the reader politely and impersonally
  ("Select a contour"); no shouting in capitals. The table is in `i18n/README.md`.
- A raw Unicode symbol in the interface is drawn as a box: icons come from the icon themes (`qymcad-icons`) and
  `egui-phosphor`, arrows are `->`.
- A message to the person carries its tone (`qymcad_phrase::Tone`: information, done, warning, refusal, error) as a
  `qymcad_notice::Notice`, said through `NoticeBoard::say`; its colour and mark come from `qymcad_ui::look_of`. No place
  picks the colour or the icon of a warning itself.
- Help says what to press, what happens, and what to do when it did not work. No internal words, no defence of
  decisions, no history.

## The shape of code

- One door per job. When a module needs a job another crate owns, it calls that crate's door; a second way to do a
  job is a defect whatever its reason (`qymcad-find-before-write`).
- Named data: a group of values that travels together is a struct with named fields. No tuple types anywhere
  (signatures, fields, generics, aliases, returns), not even for a 2D point - `Point2`. No arrays of unnamed
  meanings. A switch is an enum with named variants, never a `bool` parameter or field. No two neighbouring
  parameters of one type; at most five parameters, past that a record.
- Private fields by default. A type whose invariant matters has private fields and a constructor that checks it and
  returns `Option` or `Result`.
- Errors and refusals are typed enums with named payload fields: no `String` errors, no `bool` success, no sentinel
  values, no `unwrap`, `expect`, `panic!` or `assert!` in product code. A refusal reaches the person: every error enum
  implements `qymcad_phrase::Said`, exhaustively (no `_` arm).
- No globals, no `static mut`, no `thread_local!` state, no `OnceLock` holding mutable state. A thread is started only
  by `qymcad-threads`.
- No `cfg(test)` code in product modules but the `#[cfg(test)] mod tests;` declaration; no `*_for_test` function.
- `as` casts are refused: `From` and `TryFrom`, or `qymcad_value::grid_cell` for a float -> integer.
- A tolerance that decides sameness (same point, parallel, welded, held, solved) comes from `qymcad_math::tol`. A
  constant of one algorithm is a named private `const` of its module, with the measurement that chose it.
- A source file holds at most 800 lines; past that it is split by what it holds.
- Zero warnings: every lint is `deny` in the manifest of the workspace, clippy included (`all`, `pedantic`). A lint is
  lifted only by `#[expect(lint, reason = "...")]` on the smallest item, never by `allow`, and a clippy remark is
  mended, not hidden behind a tuple or an alias.
- The layout is rustfmt's (`rustfmt.toml`, width 120): `cargo fmt --all` before a commit.
- `qymcad-rules` holds what the lints cannot (named data, panics, file length, the dependencies of the layers, the
  catalogue keys, colours, test hooks, ...); a breach in a file you touched is yours to mend.

## Layers, workbenches, modules, resources

A crate depends only on crates of lower layers (`ARCHITECTURE.md`; `qymcad-rules` holds the table and refuses the
build of a breach). Three different words, told apart by who sees them:

- **A workbench** - an interface and what it calls: its tools, commands, panels and cards. A crate of its own
  (`qymcad-sketch`, `qymcad-part`, `qymcad-assembly`, `qymcad-machining`). A workbench never depends on another
  workbench, on the session or on the shell; what it reads of the session comes through the door traits the session
  implements.
- **A module** - a task: the kernel, the solver, the curves, the files. No words of the interface, no switch. A
  module never depends on a workbench; what two workbenches share moves into a module, made at the second caller.
- **A resource** - a file a person brings and chooses without rebuilding: a palette, an icon theme, a library part, a
  dictionary. Built-in ones through `include_dir!`, the person's own in their folders (`qymcad-home`).

The document is one crate (`qymcad-doc`): sketches, the timeline, components, joints and parameters refer to each
other, and undo, saving and rebuilding pass through all of them. It changes only through an operation: an
`OpRequest` run by the session (`Session::run`), one run one named undo step, or a refusal and nothing changed. An
operation that changes the topology of a project is one operation under test; the interface asks for it and does
not do it itself.

The shell knows kinds of containers, not a list of panels: a workbench contributes its panels into places
(`Contribution`). The name of a workbench never appears in the shell.

## Tools

Every tool is a `ToolSpec` and a `Tool`, run by the one `ToolHost`; the rules are the same in every workbench:

1. A tool taken -> its bar at the top.
2. What was selected before the command is taken at once: the tool lands in hand with that selection and opens its
   value field. Nothing selected - the tool waits for the person to point. A button with nothing selected is never
   silent and does nothing "by default".
3. Values are fields at the geometry, not in a side panel.
4. References (a plane, an axis, a face) are picked in the view with highlighting, not chosen from a list.
5. A live preview before Enter.
6. Enter applies, Esc cancels.
7. A double click in the tree reopens the tool on its record.

A tool comes with its contract (`ToolContract`, run by `crates/qymcad-harness/tests/contracts`) and a step of the
chain of real use (`crates/qymcad-harness/src/user_case.rs`).

## Tests

- A fix comes with a test in the layer the fault lives in, and the test is red before the fix: a test green before it
  is blind.
- A new feature comes with its checks at once: a check in the crate of its logic, its contract for a tool, and a step
  of `user_case`.
- Tests live in the crate's `tests/` and check input -> output of its interface. A test covers the input space: a
  table over all members, an invariant after every step, a round trip (do/undo/redo, save/open, rebuild twice), or
  seeded generated inputs over the whole range (`proptest`). A reported fault adds the missing dimension to one of
  these, never a test of the one input. A test that passes with the function body replaced by a constant is no test.
- No fake anywhere: no fake kernel, session, tool, stub or mock. A test runs the real crates; one that needs a higher
  crate lives where that crate is reachable (the tests of a higher crate, or `qymcad-harness`). The one exception:
  the checks of the packaging (`crates/qymcad/tests/packaging/`) stand in for programs this machine lacks or must
  not touch - `otool`, `install_name_tool`, `codesign`, `rcodesign`, `dmgbuild`, the clipboard, a refused `openssl`
  export - by scripts on `PATH`, and run the real packaging scripts with them.
- The program is driven only through `qymcad::harness` by `qymcad_harness::Driver`, with real frames: the pointer
  moves, rests, presses and lets go in frames of their own; a handler called directly skips the frame and lies. What
  the view shows is looked at as a picture (`Driver::picture`, `qymcad_raster::picture_of_view`).
- A reported fault is reproduced through the reporter's own path, on their document, from the click.
- A test names what it checks in its function name, as a sentence.
- Work is counted, not timed: a probe holds the work a step did (`qymcad_math::work`); a probe of time holds the clock
  only at the tier of time of a release build (`QYMCAD_TIER=time`).
- A sample that cannot be distributed lives in `private/samples` (or the folder `QYMCAD_SAMPLES` names); a check
  that needs one says `PASSED OVER` and returns when it is absent.
- Heavy runs go under a memory cap: `systemd-run --user --scope -q -p MemoryMax=16G -p MemorySwapMax=0 cargo ...`.
- A red check is a fault and is mended before the commit; there is no list of known reds.

## The README of a crate and the maps

- Every crate has its `README.md`: `# <crate>`, `Layer: ...`, `## Owns` (what the crate can do), `## Doors` (its
  public entry points by job, each name as the inventory spells it) and `## Must not` (the dependencies and acts it is
  refused). It says what the code holds now.
- Every crate has its inventory `crates/<crate>/MAP.md`, generated with `MAP.md` by `python3 tools/map.py`; neither is
  edited by hand.
- In every commit that changes the doors of a crate: its README says them as they are, the maps are written again,
  and `python3 tools/map.py --check` exits 0.

## The document format

The document file carries `SCHEMA` (now 4). A change of what a saved file means raises `SCHEMA` by one and adds one
step to `qymcad-compat` (`v<n>` -> `v<n+1>`); opening an older file runs the steps in order. A file of a newer schema
is refused in words. Never change the meaning of a saved field without the step.

## How the work is done

- Attack the premise. When two fixes that rest on one premise fail the same check, the premise is written in one
  sentence and checked by itself before a third fix is tried.
- Subtract before adding: what the change makes needless - a second way, a work-around, a dead branch - goes out
  first, then the new code goes in.
- A new requirement is not bolted onto the old shape. Ask what would have been built had it been there from the start,
  and get there in pieces, each one checked.
- Build the lever. Work that is not obvious at a glance or repeats over many places: one unit by hand, then a tool that
  does the rest the same way, checked against that unit.
- The boundary: outside data (a file, a plugin, a typed value, a pick) is checked once where it enters - the reader,
  the door of an operation - and trusted inside.
- Idempotent: an operation run twice, or run again after a crash halfway, ends in the same state - saving, autosave,
  the steps of the schema, the rebuild.
- One writer: state two parties need is given to each of them; where both must change one thing, there is one writer,
  held by the structure (the lock of the kernel, the one door of the session), not by care.
- The report of the work says what was done and why, step by step, and what checked it. Reading in bulk goes to
  read-only agents; the main thread keeps their conclusions.

## Before a commit

A read-only reviewer agent over the diff of the commit or of the batch (`qymcad-find-before-write`, section 5): it
runs `python3 tools/review.py` and reads the diff against the maps; its findings are mended. Then `cargo fmt --all`, `cargo clippy --workspace --all-targets`, `cargo check --workspace
--all-targets`, `cargo test -p qymcad-rules -- --test-threads=4`, `python3 tools/map.py --check`, and the probes of
the change. Read the exit code of cargo itself, never of the last command of a pipe. A commit that changes no `.rs`
file and no manifest runs none of the cargo steps: a change of `tools/*.py` runs its `--self-test`, a change of a
README or of a document `python3 tools/map.py --check`, and the reviewer reads the text against the code - every name
it gives exists. `python3 tools/gate.py fast`
before a pull request.

## Working

- `main` only grows: a pull request is taken by fast-forward, never a merge commit; a mistake on `main` is mended by a
  new commit, never by rewriting it. A branch is rebased onto `main`, not merged with it.
- A commit message is in English: a conventional subject (`fix(scope): ...`), then the body - what it was, why, what
  proves the change. Dry, facts only. Every commit is signed off (`git commit -s`).
- The versions of dependencies are not raised silently: `tools/deps.toml` and its guard in `qymcad-rules` show the
  distance; raising one is a decision of its own.
- Before every push: `python3 tools/review.py --range origin/main..HEAD --coverage "<the probes of the change>"` with
  its findings mended, and `python3 tools/frisk.py --commits <range>`: nothing personal leaves the machine.
