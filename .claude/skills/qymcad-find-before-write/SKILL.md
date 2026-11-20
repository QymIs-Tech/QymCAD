---
name: qymcad-find-before-write
description: Load BEFORE writing any new function, method, type, constant, closure-as-helper or test helper in QymCAD (product or test code), and before extending an existing one. How to find the existing door through the maps (MAP.md -> crate README -> crate inventory crates/<crate>/MAP.md -> code), when a read-only reviewer must approve an extension or a new door, where a new door goes, and what to update in the same commit.
---

# Find before you write

A second door for one job is the fault this procedure is for: a rule decided by hand in several places in several
wordings, one refusal built again at every caller, a new door added beside one that already does the job. Grep guards
catch form, not meaning. This procedure is the one thing that catches meaning, and it runs BEFORE the code is written,
not in the review after it.

## 1. Say the job in one sentence

What it takes, what it gives, what it is for: "the refusal that a record is gone, placed at it", "whether a slot of a
joint kind is a freedom", "the middle of an arc from its centre and ends". Write the sentence down; the search and the
reviewer work from it, not from the name you would give the function.

## 2. Walk the maps, from the whole to the crate

1. `MAP.md` at the root of the repository - the table of crates with what each owns, layer by layer. Pick the crates whose "Owns" holds the job
   (usually one or two; the layer tells: geometry in `qymcad-curve2`/`qymcad-math`, document records and their
   refusals in `qymcad-doc`, checks and operations in `qymcad-ops`, words in `qymcad-phrase`/`qymcad-words`).
2. `crates/<crate>/README.md` of each - "Owns" and "Doors".
3. `crates/<crate>/MAP.md` - the generated inventory: every function with what it takes and gives and the first
   sentence of its doc, private helpers included. Search it by MEANING: the words of the job (`gone`, `refus`,
   `count`, `arc`, `middle`, `free`), the types it takes and gives (`-> Refusal`, `AnyId)`, `-> Option<JointSlot>`).
4. The code: open what the inventory points at. Then `git grep` the core expression of the job across
   `crates/` and `examples/` - a copy written inline (`RefusalCode::Structure(StructureRefusal::Gone)`, `atan2`,
   `i64::try_from(n).unwrap_or(i64::MAX)`, `kind == JointKind::Rigid`) is invisible in any inventory.

## 3. Decide

- **Found, and it fits** -> call it. Nothing new is written.
- **Found, but it does not fit** (another input, another output, one more case) -> an EXTENSION REQUEST before any
  code: the door, what is missing, the callers that need it, the change proposed. A read-only reviewer agent checks it
  (another door that already fits? callers the change breaks?) and answers approve or reject with the reason. Then
  change THAT door; never write a second one beside it.
- **Not found** -> a read-only reviewer agent searches on its own from the job sentence (give it the sentence, not
  your conclusion) and answers: nothing alike, or these are alike and should be reshaped instead. Only "nothing alike"
  lets a new door be written.
- **Found in the wrong place** (in a workbench while a module needs it; a second caller in another crate) -> move it
  where the rules say (a shared module is made at the second caller; a module never depends on a workbench, a
  workbench never on another), the callers onto the moved door, in a commit of its own; a change of it is another
  commit.

The reviewer's brief: the job sentence, the crates the job belongs to by the map, "search MAP.md, the READMEs, the
inventories crates/*/MAP.md and the code with git grep; read-only; answer: the existing doors that do this or a part of
it with path:line, or 'nothing alike' with what was searched".

## 4. Where a new door goes

In the crate whose README "Owns" the job, at the lowest layer every caller can reach. A helper used by one function
stays private beside it; the moment a second module needs it, it moves to the module that owns the job and becomes
its door.

## 5. Before every commit, and before the work is handed in - always

Every time, whatever the size of the change, and once more before saying "done":

1. A read-only reviewer agent reads the diff of the commit, or of the batch of commits, before it is made - whether
   or not a new door was written. Its brief: the diff, "search `MAP.md`, the READMEs, the inventories
   `crates/*/MAP.md` and the code with git grep; read-only; answer, each with path:line: a second door for a job
   another door does, code copied from an existing door, an existing door bypassed under another name, a breach of
   the rules of `CLAUDE.md`; or 'nothing' with what was searched". The reviewer also runs `python3 tools/review.py`
   (the working tree; `--range A..B` for commits already made) and judges each line of it:
   - a group of repeats (functions joined by pairs at 0.82 or above, one side in the change) is made one door - the
     change calls the existing one, or the shared job moves where section 4 says - or is named as not a repeat with
     the reason: two `match` tables of different enums, two tests of different cases that share only their frame;
   - a touched function of product code above 10 (CRAP with `--coverage`, CC alone without) is split by what it does,
     or covered by probes of its own crate, or both; its kind (`logic`, `chain`, `table`) says what its CC is made
     of, and `logic` comes first;
   - `PASSED OVER` (a tool not installed) is said in the report, never taken for "nothing".

   Every finding is mended before the commit, and the next piece of work starts only after it. Before a push the same
   run over the commits that leave: `--range origin/main..HEAD --coverage "<the probes of the change>"`.
2. The hand copies the door replaces are gone in the commit that adds or reaches the door; the commit message says how
   many (`git grep -c` before and after).
3. The README of every crate whose doors changed (a public entry point added, removed, renamed, or doing something
   else): "Doors" lists it as it is now, "Owns" says a job the crate took on. Every name a README's "Doors" names still
   exists in the crate's inventory - check the names of the crates you touched against their `MAP.md`.
4. `python3 tools/map.py` (from the root of the repository) writes `MAP.md` and every `crates/*/MAP.md` again, and
   they go into the same commit.
5. `python3 tools/map.py --check` exits 0. It proves the maps are what the code makes; it cannot prove a README is
   true, which is why step 3 is done by hand every time.

The report of the work names what the reviewer found and how each finding was mended, the doors added or changed and
the READMEs updated; "none" when none.

## 6. Tests too

Test code follows the same rule: one helper per job in a test crate (a joint between two components, a block, a strip
of a PLY file), found in the test files of that crate before a new one is written.

## Checks a change still runs

Its own probe (red before, green after) and one to three neighbours by exact name, clippy and check - never the whole
harness or every crate's tests (see the skill `qymcad-gate-in-shards`: only when asked for the whole gate).
