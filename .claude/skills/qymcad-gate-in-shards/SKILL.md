---
name: qymcad-gate-in-shards
description: How to run the whole QymCAD gate (tools/gate.py - the layout, the builds, clippy, the rules, the maps, every crate's checks, the driver of the window, the probes of time) step by step and in shares. ONLY when asked to run the whole gate (a piece of work closes, a release is built). NOT for a fix or a review finding - a fix runs its own probe and 1-3 neighbours by name.
---

# The gate in parts

**When: only when asked for the whole gate** - a piece of work closes, or a release is built. A single fix, a batch
of review findings or a refactor never runs it: it runs its new probe (red before, green after), 1-3 neighbouring
probes by exact name, `cargo clippy --workspace --all-targets` and `cargo check --workspace --all-targets`.

Everything below runs from the root of the repository. `tools/gate.py` puts each step under a memory cap of its own
(16 GB, no swap); a cargo command run by hand goes under one too:
`systemd-run --user --scope -q -p MemoryMax=16G -p MemorySwapMax=0 cargo ...`.

## The levels

- `python3 tools/gate.py fast` - the layout (`cargo fmt --all --check`), the build with no warning, the build as it
  ships, clippy, the rules of the code (`qymcad-rules` on four threads), the maps (`tools/map.py --check`), and the
  checks of every crate but the driver of the window.
- `python3 tools/gate.py full` - the same with the checks of the driver of the window (`qymcad-harness`).
- `python3 tools/gate.py release` - the full level at the tier of a release (`QYMCAD_TIER=release`: every language
  whole, the long matrices) and the probes of time; a whole run leaves its mark in `target/gate-release.json`.
- `python3 tools/gate.py time` - the probes of time alone, one at a time, in a release build.

A level is green only when every step is: any red stops the work until it is mended.

## Step by step

A level runs its steps in order; one step alone is `--step NAME` (the beginning of its name), every step but one is
`--except NAME`. `python3 tools/gate.py fast --step nothing` prints the names of the steps of a level. Run a long level
a step at a time rather than whole, and read each step's result before the next.

## The pool in shares

The step of every crate's checks runs each check as a process of its own, at most as many side by side as the machine
has threads for (`QYMCAD_TEST_THREADS` sets that number by hand), and fewer when the peaks of their memory in the run
before do not fit it. Split it in shares with `--shard K/N`:
`python3 tools/gate.py full --step "every crate" --shard 1/4`, then 2/4, 3/4 and 4/4. Every check is in exactly one
share; add the passed and the red of the shares up. The times of the checks of a run are kept in
`target/gate-check-times.tsv` and order the next run, the slowest first; the peaks of their memory in
`target/gate-check-memory.tsv` decide how many run side by side.

## What a run leaves

Each step's whole output is in `target/gate-<level>-<step>.log`; the report names what passed, what is red, how long
each step took and the slowest checks. A red check's own words follow its line in the log.

## Reading reds

- A probe of time red under load: run it alone (`python3 tools/gate.py time --step "the probes of time of ..."`) and
  say the load. Green alone, it is not a fault of the change; red alone, it is a fault.
- Any other red is a fault to fix before the commit. Report the counts per step and per share and the total.
