# qymcad-rules

Layer: dev rules

## Owns
The source rules of the workspace: the rules the compiler's lints and clippy do not hold, checked over the whole tree
of `crates/`. `SourceTree::load` reads every `.rs` file once and parses it with `syn`, marks it product, test or build
code (a module of `src/` declared under `#[cfg(test)]` is test code), and reads every `Cargo.toml` for its package and
its dependencies (`Manifest`). A `Rule` walks that tree and returns every `Breach` with its file and line; `run` gathers
them into `Findings`, so one red run names all of them at once, and a path a rule must not judge is exempt with its
reason (`Allowed`). A rule that judges code reads the syntax tree, never the text of a comment; the rules whose
subject is text read it: the `// SAFETY:` comment, a document of work named, a line rooting a walk, the lines of code
of a build script. The rules: the dependencies follow the layer table, which is data here (`LAYER_TABLE`,
`SAME_LAYER_SIGHT`: lower layers only, no interface toolkit and no words below layer 9, the kernel only for the program
and the harness, a workbench blind to the session and to other workbenches); no panics in product code; no tuple types;
named parameters; at most 800 lines a source file; no test hooks in product code; one thread budget; every catalogue key
the code names in the English catalogue; every phrase passing exactly the placeholders its English entry names; `unsafe`
only in the kernel bridge, each block with its `// SAFETY:` comment; every folder baked in by `include_dir!` and the
release tag rebuild their crate; no colour written as a number outside the scheme; a workbench holds only its own
words and tool ids; the checks reach the program through `qymcad::harness` alone; names are filed into the table only
in the places that name by recipe; no check walks the `src` of its own crate; a package two crates declare comes from
the workspace; no source names a document of work; no Russian in a literal of working code. A rule whose exceptions carry reasons also refuses an exception that says
why in fewer than four words; the words of every workbench of the layer table are listed; some build script stamps
the release tag. Its tests run each rule over the tree, plant one
breach of each rule in a scratch tree to prove the rule sees it, and check that every key of the English catalogue is
named by product code or by another message. The direct dependencies are held to the snapshot of their releases (`tools/deps.toml`, written by `tools/check_deps.py --refresh`): every one there with a note of what it does, the releases behind at their mark, one package at one version.

## Doors
- `SourceTree::load`, `SourceTree::files`, `SourceTree::manifests`, `SourceTree::parse_faults`, `SourceTree::root`, `LoadError` - read and parse every source file and manifest under a workspace root, and the files that did not parse
- `SourceFile::path`, `SourceFile::crate_name`, `SourceFile::place`, `SourceFile::text`, `SourceFile::syntax`, `Place` - one file: its path, its crate, whether it is product, test or build code, its text and its syntax tree
- `Manifest::parse`, `Manifest::path`, `Manifest::package`, `Manifest::dependencies`, `Dependency`, `DepSection` - a `Cargo.toml` read for its package name and its dependencies by table
- `Rule`, `Reads`, `run`, `Findings`, `Findings::is_clean`, `Findings::breaches`, `Breach`, `Breach::new`, `Breach::crate_name` - the trait of a rule (`name`, `reads`, `check`), running one rule over a tree and its breaches sorted by file and line
- `Allowed`, `Allowed::covers`, `Reason`, `Reason::is_said`, `allowed`, `slash_path` - a path exempt from a rule with its reason, whether the reason says why in words, a path written with `/` on every system
- `LAYER_TABLE`, `row_of`, `CrateRow`, `Kind`, `Within`, `Within::may_read`, `SAME_LAYER_SIGHT`, `sight_in_layer` - every crate with its layer, kind and order inside the resources layer, and the edges allowed inside one layer
- `DependencyTable` - every crate depends only on what the layer table allows it, read from every `Cargo.toml`
- `NoPanics`, `NoTuples`, `NamedParameters` - no `unwrap`, `expect`, `panic!`, `assert!`, `unreachable!` or `todo!` in product code; no tuple types and no struct or enum variant of two or more unnamed fields; no `bool` parameter of a public function, no two neighbouring parameters of one type, at most five parameters
- `FileLength`, `NoTestHooks`, `OneThreadBudget` - at most 800 lines a source file; no `cfg(test)` in product code but on a `mod tests;` declaration, no `*_for_test` function; no thread started outside `qymcad-threads`, no async runtime of the program's own
- `BuildWatchesItsInputs`, `NoColourAsANumber`, `OwnTools`, `OneDoorForChecks`, `OneDoorForChecks::checks_met`, `MintSites`, `MintSites::calls_met` - a folder baked in and the release tag watched by the build script; no literal number in a colour constructor outside `qymcad-scheme`; no `key!` of another workbench's prefix and no `BENCH` of another name in a workbench; nothing after `qymcad::` in a check but `harness` and `StartFailure`, and how many files are judged as checks; `NameTable::intern`, `land` and `holding` only in the listed places, and how many such calls are met
- `NoRootedWalk`, `OneDeclaration`, `NoWorkDocuments`, `NoRussianLiterals` - no walk rooted at `CARGO_MANIFEST_DIR` and `src` but the one listed with its reason; a dependency of two crates declared through the workspace by both; no archive folder of documents under `docs/`, no document named in capitals and underscores, no `docs/` file the tree does not hold; no Cyrillic in a literal of product code but in the files listed with their reasons
- `CatalogueKeys`, `PhraseArguments`, `PhraseArguments::unseen`, `UnsafeInItsPlace` - every `key!` literal in the English catalogue; every phrase passing the placeholders its entry names, and the sites the rule cannot judge whole; `unsafe` only in the kernel bridge with its `// SAFETY:` comment

## Must not
- be depended on by any crate: it is a dev crate and its tests in `tests/` are the gate's run of the rules
- read the text of a comment as code: a call written in a comment is not a call
- stop at the first breach: every rule reports all of its breaches at once
- depend on a crate of the program: it reads the tree as text through `syn`, `fluent-syntax` and `quote` only
- hold a rule a compiler lint or clippy already holds
