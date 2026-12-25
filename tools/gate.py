#!/usr/bin/env python3
"""THE GATE: a level of the run of the checks, run and reported.

    tools/gate.py fast      at every edit: the layout, the build with no warning, clippy, the rules of the code, the
                            maps, and the checks of every crate but the driver of the window
    tools/gate.py full      before a pull request: the fast level, the checks of the driver of the window with them
    tools/gate.py release   before a release: the full level at the tier of a release (every language whole, the long
                            matrices) and the probes of time. A whole run of it leaves its mark in
                            `target/gate-release.json` - the commit, whether the tree was clean, whether it passed
    tools/gate.py time      the probes of time alone, one at a time, in a release build, on the machine of the work
    tools/gate.py L --step NAME     only the step of the level whose name begins with NAME (and no mark)
    tools/gate.py L --except NAME   every step of the level but that one (and no mark)
    tools/gate.py L --shard K/N     the checks of every crate split in N shares, only the K-th run (and no mark)
                                    QYMCAD_PROGRAMS_BUILT=FILE: build the test programs, list them in FILE, run none;
                                    QYMCAD_PROGRAMS_GIVEN=FILE: run the programs listed in FILE, compile nothing
    tools/gate.py --self-test       the gate's own reckoning checked on cases: the threads it picks, the times it reads,
                                    the memory it reckons a check, and a process run, measured and stopped

EVERY RED STOPS THE GATE: a red probe is a trouble to mend before the commit, not a row to keep beside it.

Each step runs under a memory cap without swap - the checks of every crate are a process a check, at most as many at a
time as the machine has threads for (`pick_threads`; QYMCAD_TEST_THREADS sets it by hand), and fewer when the peaks of
their memory in the run before (`target/gate-check-memory.tsv`) do not fit it. The report names what passed, what is red, how
long each step took, and the slowest checks.
"""
import argparse
import json
import os
import re
import signal
import subprocess
import sys
import tempfile
import threading
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# THE CAP IS FOR A DESKTOP: without it a run that ate the memory took the editor down with it, twice. A CI runner is a
# machine of its own with no user session of systemd to put a scope in, and the machine is the bound there.
CAP_GB = 16
CAP = [] if os.environ.get("CI") else ["systemd-run", "--user", "--scope", "-q", "-p", f"MemoryMax={CAP_GB}G", "-p", "MemorySwapMax=0"]

# THE CHECKS SIDE BY SIDE: as many as the machine has threads for and memory for - one number for every machine does
# not fit a desktop of 20 threads and a laptop of 4. Each check of the pool is reckoned at `PROBE_MB` of memory; a
# machine that needs fewer side by side is told so by QYMCAD_TEST_THREADS.
PROBE_MB = 700
# On a desktop a tenth of the threads, at least one, is left to the person's own programs, so the editor and the window
# stay usable while the gate runs: 18 of 20. A runner of the CI has nobody else on it.
THREADS_VAR = "QYMCAD_TEST_THREADS"
SLOWEST = 10

# THE STEPS THE LEVELS SHARE.
BUILDS = ("the code builds with no warning", ["cargo", "check", "--workspace", "--all-targets"], {})
# THE APPLICATION BUILDS AS IT SHIPS: with no target of a check the dev-dependencies are not built, and code that
# builds only with them does not compile.
SHIPPED = ("the application builds as it ships", ["cargo", "check", "--workspace", "--lib", "--bins"], {})
LAYOUT = ("the layout is rustfmt's", ["cargo", "fmt", "--all", "--check"], {})
# CLIPPY HAS NOTHING TO SAY: every remark is an error in the manifest, and the tree was brought to none.
CLIPPY = ("clippy has nothing to say", ["cargo", "clippy", "--workspace", "--all-targets"], {})
# THE RULES OF THE CODE on four threads: on every thread the rules of the whole tree took 16 GB and were stopped.
RULES = ("the rules of the code", ["cargo", "test", "-p", "qymcad-rules", "--", "--test-threads=4"], {})
MAPS = ("the maps are what the crates make", ["python3", "tools/map.py", "--check"], {})
# the place of the number of threads in a run of the pool, filled once the machine is looked at
PICKED = "--test-threads=PICKED"

# THE CHECKS OF EVERY CRATE IN ONE POOL. `cargo test` runs the test programs of the workspace one after another, each
# with its own threads, the slowest programs holding the run with most threads idle. The pool (`--pool`) builds them,
# lists their checks and runs each check as a process of its own, as many side by side as the threads and the memory by
# the peaks of the run before hold, the
# slowest of the run before first and a check never timed before them all - so a slow one starts at once rather than
# last. The rules have a step of their own; the driver of the window, its checks seconds of frames each, is the full
# level's.
CRATES = ["cargo", "test", "--workspace", "--exclude", "qymcad-rules"]
WINDOW = "qymcad-harness"
EVERY_CRATE = ("every crate's own checks", ["python3", "tools/gate.py", "--pool", PICKED], {})
LIGHT_CRATES = ("every crate's own checks but the window's", ["python3", "tools/gate.py", "--pool", PICKED, "--light"], {})
# the time of each check of the pool, `seconds<TAB>key` a line, read to order the next run
CHECK_TIMES = os.path.join(ROOT, "target", "gate-check-times.tsv")
# THE MEMORY EACH CHECK OF THE POOL TOOK, the peak of its process in megabytes, `mb<TAB>key` a line: the next run starts
# a check only when the peaks of those running and its own fit the memory. Reckoned at `PROBE_MB` each, 18 checks side
# by side on 20 threads reach the cap of 16 GB, the heavy ones of the samples taking gigabytes: the system takes the
# pages of the programs' code back, a frame of the window takes 460 s, a job of the session does not land in 120 s, the
# killer of the kernel stops a process, and every share of the contracts is red that is green alone.
CHECK_MEMORY = os.path.join(ROOT, "target", "gate-check-memory.tsv")
# The part of the memory the checks side by side may hold by their peaks: the rest is left to the code of their
# programs and the files they read, which the system takes back first when the memory runs short.
MEMORY_SHARE = 0.8
# A CHECK STILL RUNNING AFTER THIS is stopped and red: once a check of a parallel run hung 44 min with no CPU.
CHECK_TIMEOUT_S = 1200
# A SHARE OF THE CONTRACTS OF THE TOOLS runs 2 tools, and a tool of the machining takes up to 40 min at the tier of a
# release: dealt into 24 shares of 4 to 5 tools, four of them stood stopped at 5400 s. A share holds this long before
# it is stopped.
CONTRACT_SHARE = "every_registered_tool_passes_its_contract_points_share_"
CONTRACT_TIMEOUT_S = 5400
# The other checks that go on for long by what they are, each with the ceiling of a share: the chain of real use is one
# document grown step after step and cannot be dealt out, and it stood stopped at 1200 s in a full pool; a generated
# chain is up to 150 steps, some of them 50 to 100 s. Each by the beginning of its name.
LONG_CHECKS = (
    "user_case::the_chain_of_real_use_holds_after_every_step",
    "chains::generated_edit_chains_hold_after_every_step_and_come_back_part_",
)


def timeout_of(names):
    """How long the process of the checks `names` may run before it is stopped: a share of the contracts of the tools
    and a check of [`LONG_CHECKS`] the long ceiling, every other check the ceiling against a hang."""
    long = any(n.startswith((CONTRACT_SHARE,) + LONG_CHECKS) for n in names)
    return CONTRACT_TIMEOUT_S if long else CHECK_TIMEOUT_S


# THE QUICK CHECKS GO IN BATCHES. A process a check pays the start of its program every time - the libraries of OCCT
# loaded, the fonts and the words read. A check that took less than `QUICK_S` the run before is run with others of its
# program in one process, a batch of about `BATCH_S`; a slow check and one never timed still run alone.
QUICK_S = 1.0
BATCH_S = 5.0

# THE PROBES OF TIME: they measure the machine as much as the program, and hold work to the clock only in a release
# build at the tier of time (`qymcad_math::work::measures_time`); elsewhere they hold the work done. Run apart and one
# at a time, each a test program and the modules of its probes of time.
TIME_PROBES = [
    ("the files", "qymcad-io", ["--test", "ply_time", "--test", "mesh_at_size"], []),
    ("the old documents", "qymcad-compat", ["--test", "compat"], ["free"]),
    ("the curves", "qymcad-curve2", ["--test", "offset_at_its_distance"], []),
    ("the meshes", "qymcad-mesh", ["--test", "section"], ["section_caps"]),
    ("the kernel", "qymcad-occt", ["--test", "contract"], ["measure::thread_"]),
    ("the operations", "qymcad-ops", ["--test", "gaps", "--test", "released"], ["nesting", "offset"]),
    ("the session", "qymcad-session", ["--test", "doors"], ["cache::", "kernel_time", "sketch_scale"]),
    ("the window", "qymcad-harness", ["--test", "harness"], ["speed", "sketch::dims::between"]),
]
TIME = [
    (f"the probes of time of {what}, one at a time",
     ["cargo", "test", "--release", "-p", crate] + targets + ["--"] + filters + ["--test-threads=1"],
     {"QYMCAD_TIER": "time"})
    for what, crate, targets, filters in TIME_PROBES
]

RELEASE_MARK = os.path.join(ROOT, "target", "gate-release.json")

LEVELS = {
    # every language whole, the long matrices: the checks of every crate at the tier of a release
    "release": [LAYOUT, BUILDS, SHIPPED, CLIPPY, RULES, MAPS, (EVERY_CRATE[0], EVERY_CRATE[1], {"QYMCAD_TIER": "release"})]
    + TIME,
    "full": [LAYOUT, BUILDS, SHIPPED, CLIPPY, RULES, MAPS, EVERY_CRATE],
    "time": TIME,
    "fast": [LAYOUT, BUILDS, SHIPPED, CLIPPY, RULES, MAPS, LIGHT_CRATES],
}

TEST_LINE = re.compile(r"^test (\S+) \.\.\. (ok|FAILED|ignored)$")


def heard(cmd, env, log):
    """RUN `cmd` AND HEAR IT AS IT GOES: every line of its standard output is in the file `log` at once and a red check
    is said on the screen the moment its line comes, so a run of an hour is read, or stopped, with what it has found;
    its error stream follows in the log at the end. Answers (all it said, its code)."""
    with open(log, "w", encoding="utf-8") as kept, tempfile.TemporaryFile("w+", errors="replace") as errors:
        proc = subprocess.Popen(cmd, cwd=ROOT, stdout=subprocess.PIPE, stderr=errors, text=True, errors="replace",
                                env={**os.environ, **env})
        said = []
        for line in proc.stdout:
            said.append(line)
            kept.write(line)
            kept.flush()
            m = TEST_LINE.match(line.rstrip("\n"))
            if m and m.group(2) == "FAILED":
                print(f"  red so far: {m.group(1)}", flush=True)
        code = proc.wait()
        errors.seek(0)
        tail = errors.read()
        kept.write(tail)
    return "".join(said) + tail, code


def run_step(name, cmd, env, log):
    """Run one step, its words kept in the file `log`; answer (seconds, passed names, red names, whether the step
    itself failed without a red test, the words)."""
    began = time.time()
    # cargo and the pool of checks are capped here, the pool as one scope
    said, code = heard(CAP + cmd, env, log)
    passed, red = [], []
    for line in said.splitlines():
        m = TEST_LINE.match(line)
        if m:
            (passed if m.group(2) == "ok" else red if m.group(2) == "FAILED" else []).append(m.group(1))
    # THE CODE HAS NO WARNING, not merely no error: the rule of the project is zero, and a build that warns still
    # exits well - so every warning is a red of its own, named by its first line
    for line in said.splitlines():
        if line.startswith("warning:") and "generated" not in line:
            red.append(f"{name}: {line}")
    # a step that failed with no red test of its own - it did not build, or it is not a run of tests at all
    broken = code != 0 and not red
    # the same name in two crates is two checks, so the passed are counted as they come; a red check may be named twice
    # in the words of its process, so the red are not
    return time.time() - began, passed, sorted(set(red)), broken, said


class TestProgram:
    """A TEST PROGRAM CARGO BUILT: the file to run, the folder of its crate it runs in (cargo runs a test there), the
    crate's name, and the key its checks are timed under."""

    def __init__(self, exe, crate_dir, crate, key):
        self.exe, self.crate_dir, self.crate, self.key = exe, crate_dir, crate, key


def test_programs(json_lines):
    """The test programs of the words `cargo test --no-run --message-format=json...` wrote on its standard output: the
    artifacts built for a test that have a file to run."""
    progs = []
    for line in json_lines.splitlines():
        if not line.startswith("{"):
            continue
        try:
            msg = json.loads(line)
        except ValueError:
            continue
        if msg.get("reason") != "compiler-artifact" or not msg.get("executable") or not msg.get("profile", {}).get("test"):
            continue
        target = msg.get("target", {})
        # `path+file:///.../qymcad-core#0.1.0` or `...#qymcad-core@0.1.0`: the crate's name is in the manifest's folder
        crate_dir = os.path.dirname(msg.get("manifest_path", ""))
        crate = os.path.basename(crate_dir)
        kind = "+".join(target.get("kind", []))
        progs.append(TestProgram(msg["executable"], crate_dir, crate, f"{crate}/{target.get('name', '')}/{kind}"))
    return progs


class Check:
    """ONE CHECK OF THE POOL: its program, its name there, and the key it is timed under."""

    def __init__(self, prog, name):
        self.prog, self.name, self.key = prog, name, f"{prog.key}::{name}"


def listed(prog, ignored):
    """The names of the checks of `prog` (`ignored`: only those marked to be passed over), as libtest lists them."""
    args = [prog.exe, "--list", "--format", "terse"] + (["--ignored"] if ignored else [])
    out = subprocess.run(args, cwd=prog.crate_dir, capture_output=True, text=True, env=check_env(prog))
    return [l[: -len(": test")] for l in out.stdout.splitlines() if l.endswith(": test")]


def check_env(prog):
    """THE ENVIRONMENT CARGO GIVES A TEST it runs: the crate's folder and name, and the folders of the libraries built
    beside the programs on the path of the loader."""
    deps = os.path.dirname(prog.exe)
    lib_path = os.pathsep.join(p for p in (deps, os.path.dirname(deps), os.environ.get("LD_LIBRARY_PATH", "")) if p)
    return {**os.environ, "CARGO_MANIFEST_DIR": prog.crate_dir, "CARGO_PKG_NAME": prog.crate, "LD_LIBRARY_PATH": lib_path}


def read_times(text):
    """The numbers of the run before, `number<TAB>key` a line (the seconds of `CHECK_TIMES`, the megabytes of
    `CHECK_MEMORY`), as {key: number}; a line not of that shape is passed over."""
    times = {}
    for line in text.splitlines():
        seconds, _, key = line.partition("\t")
        try:
            times[key] = float(seconds)
        except ValueError:
            continue
    return times


class Job:
    """ONE PROCESS OF THE POOL: checks of one program run together, and the time they are expected to take - none for a
    check never timed."""

    def __init__(self, checks, expected):
        self.checks, self.expected = checks, expected


def jobs_of(checks, times):
    """THE PROCESSES OF THE POOL, in the order they start: a check never timed alone and first, as it may be the slowest;
    then the slowest first - a check that took `QUICK_S` or more alone, the quicker ones of a program together in
    batches of about `BATCH_S`. The name breaks a tie, so the order is the same from run to run."""
    jobs, open_batch = [], {}
    for c in sorted(checks, key=lambda c: c.key):
        took = times.get(c.key)
        if took is None or took >= QUICK_S:
            jobs.append(Job([c], took))
            continue
        batch = open_batch.setdefault(c.prog.exe, Job([], 0.0))
        batch.checks.append(c)
        batch.expected += took
        if batch.expected >= BATCH_S:
            jobs.append(open_batch.pop(c.prog.exe))
    jobs.extend(open_batch.values())
    return sorted(jobs, key=lambda j: (j.expected is not None, -(j.expected or 0.0), j.checks[0].key))


class Ran:
    """A PROCESS RUN TO ITS END: what it said, whether it ended well, and the peak of its memory in megabytes."""

    def __init__(self, said, ended_well, peak_mb):
        self.said, self.ended_well, self.peak_mb = said, ended_well, peak_mb


def run_process(cmd, cwd, env, ceiling):
    """RUN `cmd` to its end, stopped after `ceiling` seconds with every process it started; its peak memory read from the
    system's count of the process (`wait4`, kilobytes on Linux, the one system the gate runs on), which
    `subprocess.run` throws away. The command leads a group of its own: a program it started holds the pipes open,
    and stopping the command alone would leave the readers waiting on them for ever."""
    proc = subprocess.Popen(
        cmd, cwd=cwd, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, errors="replace",
        start_new_session=True,
    )
    out = {}
    readers = [
        threading.Thread(target=lambda name, stream: out.__setitem__(name, stream.read()), args=(name, stream))
        for name, stream in (("out", proc.stdout), ("err", proc.stderr))
    ]
    for reader in readers:
        reader.start()
    stopped = threading.Event()

    def stop():
        stopped.set()
        try:
            os.killpg(proc.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass

    timer = threading.Timer(ceiling, stop)
    timer.start()
    _, status, usage = os.wait4(proc.pid, 0)
    timer.cancel()
    proc.returncode = os.waitstatus_to_exitcode(status)
    if stopped.is_set():
        # the programs the command started go with it, so the pipes close
        try:
            os.killpg(proc.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
    for reader in readers:
        reader.join()
    said = out.get("out", "") + out.get("err", "")
    if stopped.is_set() and proc.returncode == -signal.SIGKILL:
        return Ran(f"{said}\nstopped: still running after {ceiling} s", False, usage.ru_maxrss // 1024)
    return Ran(said, proc.returncode == 0, usage.ru_maxrss // 1024)


def run_job(job):
    """Run the checks of `job` as one process; answer the peak of its memory and [(key, name, seconds, state, the words
    said)] a check, the time of the process shared among them. A check libtest lists as failed is "FAILED", and so is
    every check of a process that ended badly with no list of its failures."""
    prog = job.checks[0].prog
    began = time.time()
    ran = run_process(
        [prog.exe, "--exact"] + [c.name for c in job.checks] + ["--test-threads=1"],
        prog.crate_dir, check_env(prog), timeout_of([c.name for c in job.checks]),
    )
    share = (time.time() - began) / len(job.checks)
    states = states_of([c.name for c in job.checks], ran.said, ran.ended_well)
    return ran.peak_mb, [(c.key, c.name, share, states[c.name], ran.said) for c in job.checks]


def reckoned_mb(job, peaks):
    """THE MEMORY `job` IS RECKONED TO TAKE: the greatest peak its checks took in the run before (`peaks`, megabytes by
    key), `PROBE_MB` for a check never measured."""
    return max(peaks.get(c.key, PROBE_MB) for c in job.checks)


def admits(held_mb, running, job_mb, budget_mb, threads):
    """WHETHER A JOB OF `job_mb` STARTS beside `running` jobs holding `held_mb`: a thread free and the memory fitting
    `budget_mb` - or nothing running, so a job past the budget runs alone rather than never."""
    return running == 0 or (running < threads and held_mb + job_mb <= budget_mb)


def states_of(names, said, ended_well):
    """THE STATE OF EACH OF `names` run in one process that said `said`: all "ok" when it ended well; else "FAILED" for
    those libtest lists as failed at its end - read off that list, not off the line of each check, as OCCT prints into
    that line (the IGES reader's count of entities) and the "ok" lands on a line of its own - and for all of them when
    it ended badly with no list: it stopped, it crashed, it aborted after its checks."""
    failed = set(re.findall(r"^    (\S+)$", said.rpartition("\nfailures:\n")[2], re.M)) if "\nfailures:\n" in said else set()
    return {n: "ok" if ended_well or (failed and n not in failed) else "FAILED" for n in names}


def pool(threads, share=(1, 1), light=False):
    """THE CHECKS OF EVERY CRATE, run as one pool of processes (`EVERY_CRATE`; `light`: the driver of the window left
    out, `LIGHT_CRATES`). Speaks as `cargo test` does - the build's diagnostics, then `test NAME ... ok|FAILED|ignored`
    a check - so the gate reads it the same way; the words of a red check follow its line. Answers the code to exit
    with."""
    from concurrent.futures import FIRST_COMPLETED, ThreadPoolExecutor, wait

    # BUILT ONCE, RUN ON MANY MACHINES: `QYMCAD_PROGRAMS_GIVEN` names the list a build wrote - the programs are run as
    # they are, nothing compiled; `QYMCAD_PROGRAMS_BUILT` names where a build writes that list, and only the examples
    # of the documentation are run there, compiled as they are.
    crates = CRATES + (["--exclude", WINDOW] if light else [])
    given = os.environ.get("QYMCAD_PROGRAMS_GIVEN")
    if given:
        with open(given, encoding="utf-8") as f:
            progs = [TestProgram(**p) for p in json.load(f)]
    else:
        build = subprocess.run(crates + ["--no-run", "--message-format=json-render-diagnostics"], cwd=ROOT, capture_output=True, text=True)
        # the diagnostics as cargo renders them: a warning among them is red to the gate
        sys.stdout.write(build.stderr)
        if build.returncode != 0:
            return build.returncode
        progs = test_programs(build.stdout)
        built = os.environ.get("QYMCAD_PROGRAMS_BUILT")
        if built:
            with open(built, "w", encoding="utf-8") as f:
                json.dump([vars(p) for p in progs], f)
            return docs(crates)
    checks = []
    with ThreadPoolExecutor(max_workers=threads) as ex:
        # the lists asked of every program side by side: one after another they were 762 starts of a program
        lists = list(ex.map(lambda p: (p, listed(p, ignored=False), set(listed(p, ignored=True))), progs))
    for prog, names, passed_over in lists:
        for name in names:
            if name in passed_over:
                print(f"test {name} ... ignored")
            else:
                checks.append(Check(prog, name))
    # A SHARE OF THE CHECKS, for one of several machines: every k-th of them by name, so each check is in exactly one
    # share whatever times each machine remembers
    k, n = share
    checks = [c for i, c in enumerate(sorted(checks, key=lambda c: c.key)) if i % n == k - 1]
    try:
        with open(CHECK_TIMES, encoding="utf-8") as f:
            before = read_times(f.read())
    except OSError:
        before = {}
    try:
        with open(CHECK_MEMORY, encoding="utf-8") as f:
            peaks_before = read_times(f.read())
    except OSError:
        peaks_before = {}
    jobs = jobs_of(checks, before)
    budget = int(this_machine().memory_mb * MEMORY_SHARE)
    print(f"{len(checks)} checks of {len(progs)} programs in {len(jobs)} processes, at most {threads} side by side "
          f"within {budget} MB by the peaks of the run before", flush=True)
    took, peaks, red = {}, {}, 0
    pending, running = list(jobs), {}
    with ThreadPoolExecutor(max_workers=threads) as ex:
        while pending or running:
            # in the order of the jobs, the slowest first: the next waits for room rather than be passed by smaller ones
            while pending and admits(sum(running.values()), len(running), reckoned_mb(pending[0], peaks_before), budget, threads):
                job = pending.pop(0)
                running[ex.submit(run_job, job)] = reckoned_mb(job, peaks_before)
            done, _ = wait(running, return_when=FIRST_COMPLETED)
            for future in done:
                running.pop(future)
                peak, results = future.result()
                for key, name, seconds, state, said in results:
                    took[key], peaks[key] = seconds, peak
                    print(f"test {name} ... {state}", flush=True)
                    if state == "FAILED":
                        red += 1
                        print(f"---- {key} ----\n{said}", flush=True)
    # the times and the peaks of this run over those of the run before: a share measures its own checks and keeps the
    # others' as they were
    os.makedirs(os.path.dirname(CHECK_TIMES), exist_ok=True)
    with open(CHECK_TIMES, "w", encoding="utf-8") as f:
        f.writelines(f"{t:.2f}\t{key}\n" for key, t in sorted({**before, **took}.items(), key=lambda kv: -kv[1]))
    with open(CHECK_MEMORY, "w", encoding="utf-8") as f:
        f.writelines(f"{mb}\t{key}\n" for key, mb in sorted({**peaks_before, **peaks}.items(), key=lambda kv: -kv[1]))
    if k != 1 or given:
        return 1 if red else 0
    return 1 if docs(crates) != 0 or red else 0


def docs(crates):
    """THE EXAMPLES IN THE DOCUMENTATION, run by `cargo test --doc` (by the first share, or by the machine that builds
    the programs): none today, and a new one is run. Answers cargo's code."""
    doc = subprocess.run(crates + ["--doc"], cwd=ROOT, capture_output=True, text=True)
    sys.stdout.write(doc.stdout + doc.stderr)
    return doc.returncode


class Machine:
    """What a run of the checks has to work with: logical CPUs, memory it may take in megabytes, and whether a
    person works at it."""

    def __init__(self, cpus, memory_mb, desktop):
        self.cpus, self.memory_mb, self.desktop = cpus, memory_mb, desktop


class Pick:
    """How many checks run side by side, and the words that say why."""

    def __init__(self, threads, why):
        self.threads, self.why = threads, why


def pick_threads(machine, asked):
    """THE MOST PROBES SIDE BY SIDE on `machine` (the memory their peaks take may let fewer run): what `asked` (the value of QYMCAD_TEST_THREADS, or None) says,
    else the fewer of the threads - less a tenth on a desktop - and the memory over the memory of one probe; at least
    one. A value asked for that is not a whole number above zero is refused: ValueError with the words."""
    if asked is not None and asked.strip():
        try:
            threads = int(asked)
        except ValueError:
            threads = 0
        if threads < 1:
            raise ValueError(f"{THREADS_VAR} takes a whole number above zero, not {asked!r}")
        return Pick(threads, f"{THREADS_VAR}={threads}")
    left = max(1, machine.cpus // 10) if machine.desktop else 0
    by_cpus = max(1, machine.cpus - left)
    by_memory = max(1, machine.memory_mb // PROBE_MB)
    spare = f" less {left} for the desktop" if left else ""
    why = f"{machine.cpus} threads{spare} -> {by_cpus}; {machine.memory_mb / 1024:.1f} GB / {PROBE_MB} MB a probe -> {by_memory}"
    return Pick(min(by_cpus, by_memory), why)


# WHAT A RED OF TIME SAYS, written by the probes (`qymcad_core::time_budget::SAID_OVER_BUDGET`, `SAID_NOT_IN_TIME`): a work
# over its budget, a wait for an event that did not come. Such a red on a machine busier than its threads may be the
# machine's, not the program's, and is named so - reruns of three probes one at a time on a branch and on the main line
# were the price of not knowing which.
SAID_OF_TIME = ("over its budget of time", "did not happen in time")
# how often the load of the machine is read while a step runs
LOAD_EVERY_S = 5.0


class LoadWatch:
    """THE LOAD OF THE MACHINE WHILE A STEP RUNS: the load of the last minute read every `LOAD_EVERY_S`, its mean and
    its peak."""

    def __init__(self):

        self.seen = []
        self.done = threading.Event()
        self.thread = threading.Thread(target=self.watch, daemon=True)
        self.thread.start()

    def watch(self):
        while True:
            load = read_load()
            if load is not None:
                self.seen.append(load)
            if self.done.wait(LOAD_EVERY_S):
                return

    def stop(self):
        """Stop reading; answer the load seen, None when nothing was read."""
        self.done.set()
        self.thread.join()
        return Load(sum(self.seen) / len(self.seen), max(self.seen)) if self.seen else None


class Load:
    """The load of the machine over a step: its mean and its peak."""

    def __init__(self, mean, peak):
        self.mean, self.peak = mean, peak


def read_load(text=None):
    """The load of the last minute, from the text of /proc/loadavg (read when not given); None where there is none."""
    if text is None:
        try:
            with open("/proc/loadavg", encoding="utf-8") as f:
                text = f.read()
        except OSError:
            return None
    try:
        return float(text.split()[0])
    except (IndexError, ValueError):
        return None


def reds_of_time(red, said):
    """THE REDS OF TIME among `red`, each with the line it said its time in: {name: line}. The words of a red check
    stand in a block of its own that libtest heads `---- <name> stdout ----`."""
    found = {}
    lines = said.splitlines()
    for name in red:
        head = f"---- {name} "
        for i, line in enumerate(lines):
            if not line.startswith(head):
                continue
            for body in lines[i + 1 :]:
                if body.startswith("---- ") or body == "failures:":
                    break
                if any(s in body for s in SAID_OF_TIME):
                    found[name] = body.strip()
                    break
            if name in found:
                break
    return found


def read_mb(text, key):
    """The value of `key` in the text of /proc/meminfo, in megabytes; None when it is not there."""
    for line in text.splitlines():
        if line.startswith(key + ":"):
            return int(line.split()[1]) // 1024
    return None


def this_machine():
    """THE MACHINE THE GATE RUNS ON: the CPUs this process may use, and the memory a run may take - what the system
    has available, no more than the cap the gate puts on a desktop, nor than the memory limit of the group the process
    runs in (a container of the CI)."""
    cpus = len(os.sched_getaffinity(0)) if hasattr(os, "sched_getaffinity") else (os.cpu_count() or 1)
    bounds = []
    try:
        with open("/proc/meminfo", encoding="ascii") as f:
            available = read_mb(f.read(), "MemAvailable")
        if available:
            bounds.append(available)
    except OSError:
        pass
    if CAP:
        bounds.append(CAP_GB * 1024)
    try:
        with open("/sys/fs/cgroup/memory.max", encoding="ascii") as f:
            limit = f.read().strip()
        if limit.isdigit():
            bounds.append(int(limit) // (1024 * 1024))
    except OSError:
        pass
    return Machine(cpus, min(bounds) if bounds else CAP_GB * 1024, bool(CAP))


def slowest(text, count):
    """The `count` slowest probes of the times the runner wrote (`seconds<TAB>name` a line), slowest first, as
    (seconds, name); a line that is not of that shape is passed over."""
    times = []
    for line in text.splitlines():
        seconds, _, name = line.partition("\t")
        try:
            times.append((float(seconds), name))
        except ValueError:
            continue
    return sorted(times, key=lambda t: -t[0])[:count]


def self_test():
    """THE GATE'S OWN RECKONING on cases, each with the answer it must give."""
    wrong = []

    def expect(what, got, want):
        if got != want:
            wrong.append(f"{what}: {got!r}, not {want!r}")

    expect("a share of the contracts holds its own ceiling", timeout_of([CONTRACT_SHARE + "07"]), CONTRACT_TIMEOUT_S)
    expect("any other check the ceiling against a hang", timeout_of(["delete::a_part_stays_drawn"]), CHECK_TIMEOUT_S)
    expect("the chain of real use the long one", timeout_of(list(LONG_CHECKS)), CONTRACT_TIMEOUT_S)
    expect("a batch with a share in it the share's", timeout_of(["a", CONTRACT_SHARE + "00"]), CONTRACT_TIMEOUT_S)
    gb = 1024
    expect("the owner's desktop, 20 threads, under the cap of 16 GB", pick_threads(Machine(20, 16 * gb, True), None).threads, 18)
    expect("a runner of the CI, 4 threads, 15 GB", pick_threads(Machine(4, 15 * gb, False), None).threads, 4)
    expect("a laptop, 4 threads, 2 GB available", pick_threads(Machine(4, 2 * gb, True), None).threads, 2)
    expect("one thread on a desktop", pick_threads(Machine(1, 16 * gb, True), None).threads, 1)
    heavy = Job([Check(TestProgram("x", ".", "c", "c/t"), "samples")], 60.0)
    light = Job([Check(TestProgram("x", ".", "c", "c/t"), "a"), Check(TestProgram("x", ".", "c", "c/t"), "b")], 3.0)
    expect("a check never measured reckoned at a probe", reckoned_mb(heavy, {}), PROBE_MB)
    expect("a check measured reckoned at its peak", reckoned_mb(heavy, {"c/t::samples": 5200}), 5200)
    expect("a batch reckoned at the greatest of its checks", reckoned_mb(light, {"c/t::a": 300, "c/t::b": 900}), 900)
    expect("a job that fits the memory starts", admits(8000, 5, 4000, 13000, 18), True)
    expect("a job past the memory left waits", admits(10000, 5, 4000, 13000, 18), False)
    expect("no thread free, the job waits", admits(1000, 18, 100, 13000, 18), False)
    expect("a job past the whole budget runs alone", admits(0, 0, 20000, 13000, 18), True)
    peak = run_process([sys.executable, "-c", "b = bytearray(200 * 1024 * 1024); print('held')"], ROOT, os.environ, 60)
    expect("the peak of a process that held 200 MB", (peak.ended_well, peak.peak_mb >= 200), (True, True))
    stopped = run_process([sys.executable, "-c", "import time; time.sleep(30)"], ROOT, os.environ, 1)
    expect("a process past its ceiling stopped and red", (stopped.ended_well, "still running after 1 s" in stopped.said), (False, True))
    # a program the command started holds the pipes: it goes with the command, and the run ends
    began = time.time()
    held = run_process(["sh", "-c", "sleep 60 & sleep 60"], ROOT, os.environ, 1)
    expect("a command whose child holds its pipes stopped within its ceiling", (held.ended_well, time.time() - began < 10), (False, True))
    # the log of a step is written as it goes: the process reads its own red line back out of it before it ends
    log = os.path.join(tempfile.gettempdir(), f"gate-self-test-{os.getpid()}.log")
    reads = f"import time; print('test a ... FAILED', flush=True); time.sleep(0.5); print(open({log!r}).read().count('FAILED'))"
    said, code = heard([sys.executable, "-c", reads], {}, log)
    os.remove(log)
    expect("a red check is in the log before the step ends", (said, code), ("test a ... FAILED\n1\n", 0))
    expect("no memory to speak of", pick_threads(Machine(8, 100, False), None).threads, 1)
    expect("asked by hand", pick_threads(Machine(20, 16 * gb, True), "6").threads, 6)
    expect("asked empty is not asked", pick_threads(Machine(20, 16 * gb, True), " ").threads, 18)
    for bad in ("0", "-2", "many"):
        try:
            pick_threads(Machine(20, 16 * gb, True), bad)
            wrong.append(f"{THREADS_VAR}={bad!r} was taken")
        except ValueError:
            pass
    interleaved = "running 1 test\ntest iges::read ... \x1b[32;1mTotal number of loaded entities 49.\n\x1b[0m\nok\n\ntest result: ok. 1 passed"
    expect("a check OCCT printed into the line of", states_of(["iges::read"], interleaved, True), {"iges::read": "ok"})
    listed = "test a ... ok\ntest b ... FAILED\n\nfailures:\n\n---- b stdout ----\npanicked\n\nfailures:\n    b\n\ntest result: FAILED"
    expect("the checks libtest lists as failed", states_of(["a", "b"], listed, False), {"a": "ok", "b": "FAILED"})
    expect("a process that aborted after its checks", states_of(["a", "b"], "test a ... ok\ntest b ... ok\n", False), {"a": "FAILED", "b": "FAILED"})
    meminfo = "MemTotal:       32000000 kB\nMemAvailable:   18061028 kB\n"
    expect("the available memory of /proc/meminfo", read_mb(meminfo, "MemAvailable"), 17637)
    expect("a key that is not there", read_mb(meminfo, "SwapTotal"), None)
    times = "1.5\tpart::a\n30.2\tsketch::b\nnonsense\n7.0\tasm::c\n"
    expect("the slowest two", slowest(times, 2), [(30.2, "sketch::b"), (7.0, "asm::c")])
    expect("the times of the run before", read_times(times), {"part::a": 1.5, "sketch::b": 30.2, "asm::c": 7.0})
    built = "\n".join([
        "not json",
        json.dumps({"reason": "compiler-artifact", "manifest_path": "/w/crates/qymcad-ops/Cargo.toml", "target": {"name": "released", "kind": ["test"]}, "profile": {"test": True}, "executable": "/w/target/debug/deps/released-1"}),
        json.dumps({"reason": "compiler-artifact", "manifest_path": "/w/crates/qymcad-ops/Cargo.toml", "target": {"name": "qymcad_ops", "kind": ["lib"]}, "profile": {"test": False}, "executable": None}),
        json.dumps({"reason": "build-finished", "success": True}),
    ])
    progs = test_programs(built)
    expect("the test programs of the build", [(p.exe, p.crate_dir, p.crate, p.key) for p in progs], [("/w/target/debug/deps/released-1", "/w/crates/qymcad-ops", "qymcad-ops", "qymcad-ops/released/test")])
    a, b, c, d, e = (Check(progs[0], n) for n in ("a", "b", "c", "d", "e"))
    known = {a.key: 3.0, b.key: 90.0, d.key: 0.2, e.key: 0.3}
    expect(
        "the processes of the pool: the untimed alone first, then the slowest, the quick ones together",
        [[x.name for x in j.checks] for j in jobs_of([a, b, c, d, e], known)],
        [["c"], ["b"], ["a"], ["d", "e"]],
    )
    expect("the load of /proc/loadavg", read_load("47.67 40.24 28.74 23/3125 3816593\n"), 47.67)
    expect("a load not to be read", read_load(""), None)
    said = "\n".join([
        "test a ... FAILED",
        "test b ... FAILED",
        "",
        "failures:",
        "",
        "---- a stdout ----",
        "thread 'a' panicked at x.rs:1:1:",
        "the rebuild over its budget of time: 31 s of work, budget 30 s",
        "---- b stdout ----",
        "thread 'b' panicked at y.rs:2:2:",
        "a face is missing",
        "",
        "failures:",
        "    a",
        "    b",
    ])
    expect("the reds of time among the red, with their measure", reds_of_time(["a", "b"], said), {"a": "the rebuild over its budget of time: 31 s of work, budget 30 s"})
    for w in wrong:
        print(f"  wrong: {w}")
    print("the gate's reckoning: " + ("right" if not wrong else f"{len(wrong)} wrong"))
    return 0 if not wrong else 1


def main():
    if sys.argv[1:] == ["--self-test"]:
        return self_test()
    if sys.argv[1:2] == ["--pool"]:
        # the pool of the checks of every crate, run by the step `EVERY_CRATE` with the threads picked, and a share of it
        share = next((tuple(int(x) for x in a.partition("=")[2].split("/")) for a in sys.argv[3:] if a.startswith("--share=")), (1, 1))
        return pool(int(sys.argv[2].partition("=")[2]), share, "--light" in sys.argv[3:])
    ap = argparse.ArgumentParser(description="Run a level of the checks and report it.")
    ap.add_argument("level", choices=sorted(LEVELS))
    ap.add_argument("--step", help="run only the step whose name begins with this")
    ap.add_argument("--except", dest="skip", help="run every step but the one whose name begins with this")
    ap.add_argument("--shard", help="K/N: of the checks of every crate, run only the K-th of N shares (1-based)")
    args = ap.parse_args()
    steps = [
        s for s in LEVELS[args.level]
        if (args.step is None or s[0].startswith(args.step)) and (args.skip is None or not s[0].startswith(args.skip))
    ]
    if not steps:
        print(f"the {args.level} level has no such step: " + "; ".join(s[0] for s in LEVELS[args.level]))
        return 2
    if args.shard:
        try:
            k, n = (int(x) for x in args.shard.split("/"))
            assert 1 <= k <= n
        except (ValueError, AssertionError):
            print(f"--shard takes K/N with 1 <= K <= N, not {args.shard!r}")
            return 2
        steps = [(name, cmd + [f"--share={k}/{n}"], env) if "--pool" in cmd else (name, cmd, env) for name, cmd, env in steps]
    if any(PICKED in cmd for _, cmd, _ in steps):
        try:
            pick = pick_threads(this_machine(), os.environ.get(THREADS_VAR))
        except ValueError as e:
            print(e)
            return 2
        print(f"checks side by side: {pick.threads} ({pick.why})", flush=True)
        steps = [(name, [f"--test-threads={pick.threads}" if a == PICKED else a for a in cmd], env) for name, cmd, env in steps]
    whole = args.step is None and args.skip is None and args.shard is None
    total_began = time.time()
    all_red, broken_steps = [], []
    for name, cmd, env in steps:
        times = None
        log = os.path.join(ROOT, "target", f"gate-{args.level}-" + re.sub(r"[^a-z]+", "-", name.lower()).strip("-") + ".log")
        os.makedirs(os.path.dirname(log), exist_ok=True)
        watch = LoadWatch()
        # THE WHOLE OF WHAT A STEP SAID is kept in its log: a red chain comes back shrunk and written out as a probe, and
        # that is in the words, not in the report
        seconds, passed, red, broken, said = run_step(name, cmd, env, log)
        load = watch.stop()
        state = "did not run" if broken else (f"{len(red)} red" if red else "green")
        threads = os.cpu_count() or 1
        busy = f", the machine under a load of {load.mean:.1f} (at most {load.peak:.1f}) on {threads} threads" if load else ""
        print(f"{name}: {len(passed)} passed, {state} ({seconds:.0f} s{busy}); its words in {os.path.relpath(log, ROOT)}")
        for probe, line in reds_of_time(red, said).items():
            # a red of time with the machine past its threads may be the machine's: said so, the measure beside it
            if load and load.mean > threads:
                print(f"    red of time with the machine busy, a load of {load.mean:.0f} on {threads} threads: {probe}: {line}")
            else:
                print(f"    red of time with the machine not past its threads: {probe}: {line}")
        if broken:
            broken_steps.append(name)
            print("\n".join("    " + l for l in said.splitlines()[-15:]))
        if "--pool" in cmd:
            times = CHECK_TIMES
        # a machine that only built the programs has no times yet
        if times and os.path.exists(times):
            with open(times, encoding="utf-8") as f:
                for took, probe in slowest(f.read(), SLOWEST):
                    print(f"    {took:6.1f} s  {probe}")
        all_red.extend(red)
    print(f"\nthe {args.level} level: {time.time() - total_began:.0f} s; {len(all_red)} red" + (f", {len(broken_steps)} steps did not run" if broken_steps else ""))
    for r in all_red:
        print(f"  red: {r}")
    passed = not all_red and not broken_steps
    if args.level == "release" and whole:
        # THE MARK OF A WHOLE RELEASE RUN, for `tools/publish.py`: the commit it ran on, and whether the tree held
        # nothing uncommitted - a run over uncommitted changes vouches for no commit at all
        head = subprocess.run(["git", "rev-parse", "HEAD"], cwd=ROOT, capture_output=True, text=True).stdout.strip()
        clean = subprocess.run(["git", "status", "--porcelain"], cwd=ROOT, capture_output=True, text=True).stdout.strip() == ""
        os.makedirs(os.path.dirname(RELEASE_MARK), exist_ok=True)
        with open(RELEASE_MARK, "w", encoding="utf-8") as f:
            json.dump({"commit": head, "clean": clean, "passed": passed, "red": all_red, "seconds": round(time.time() - total_began)}, f, ensure_ascii=False, indent=1)
        print(f"the mark of the release level is left in {RELEASE_MARK}: {'passed' if passed else 'not passed'}, commit {head[:9]}, tree {'clean' if clean else 'with uncommitted changes'}")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
