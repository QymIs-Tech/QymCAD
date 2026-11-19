#!/usr/bin/env python3
"""LOOK AT A CHANGE BEFORE IT IS COMMITTED: what of it repeats code already in the tree, and which of its functions are
complex and not run by a probe. The reviewer of a commit runs it; its findings are mended before the commit.

    python3 tools/review.py                       the change of the working tree against HEAD, untracked files included
    python3 tools/review.py --range A..B          the commits of a range; before a push: --range origin/main..HEAD
    python3 tools/review.py --coverage "SPEC"     also run probes under coverage; SPEC is the arguments of `cargo test`
                                                  (`-p qymcad-solver --test kept_layout -- touched`); may be repeated
    python3 tools/review.py --self-test           check that the reading of a diff and the table filter tell cases apart

Repeats (dryer, https://github.com/unclebob/dryer): every top-level function of every `.rs` file of `crates/` and
`examples/`, `tests/` included, is reduced to the shape of its syntax tree; each function the change touches is
compared with every other function of the tree, and a pair at or above `--threshold` (0.82, dryer's own default) is a
finding. Comparing every function with every other took 495 s on 8954 functions of `crates/`; reading the tree takes
14 s, and comparing only the touched ones brings the whole step to the time of the reading. A pair of two `match`
tables (a body that is one `match` whose every arm gives a plain value: an enum turned into a key, a tone, a number)
is passed over: the shape is one, the work of each is its own; it was 459 of 770 pairs of the whole tree.

Complexity (crapper, https://github.com/unclebob/crapper): each touched function of product code (not under `tests/`)
gets its cyclomatic complexity CC; with `--coverage` the probes named run under `cargo llvm-cov`, and the function
gets CRAP = CC^2 x (1 - coverage)^3 + CC. A function above `--crap` (10) is a finding: it is split, or covered, or both.
Without `--coverage` a function whose CC alone is above the mark is a finding.

The tools live outside the tree, each in its own clone with its own `.venv`: `QYMCAD_DRYER` and `QYMCAD_CRAPPER` name the
clones. A tool not named or not installed says `PASSED OVER` and its part is skipped. Exit code: 0 nothing found,
1 findings, 2 a run failed.
"""
import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TREES = ("crates/", "examples/")
REPEAT_THRESHOLD = 0.82
CRAP_MARK = 10.0
# dryer's own defaults: a function shorter than 4 lines or 20 nodes of normalised syntax is too small to be a repeat.
MIN_LINES = 4
MIN_NODES = 20
HUNK = re.compile(r"^@@ -\d+(?:,\d+)? \+(\d+)(?:,(\d+))? @@")
# The value of an arm of a `match` table: a path, a literal, a macro (`key!(...)`), a call or a field read - no block,
# no branch, no closure inside it.
TABLE_ARM_FORBIDDEN = {
    "block", "match_expression", "if_expression", "closure_expression", "for_expression", "while_expression",
    "loop_expression", "let_declaration", "return_expression",
}


def git(*args):
    done = subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True)
    if done.returncode != 0:
        raise RuntimeError(f"git {' '.join(args)}: {done.stderr.strip()}")
    return done.stdout


def changed_lines(diff_text):
    """{path: set of line numbers of the new side} from the text of `git diff -U0`."""
    found, path = {}, None
    for line in diff_text.splitlines():
        if line.startswith("+++ "):
            name = line[4:].strip()
            path = None if name == "/dev/null" else name.removeprefix("b/")
            continue
        hunk = HUNK.match(line)
        if hunk and path is not None:
            start, count = int(hunk.group(1)), int(hunk.group(2) or "1")
            found.setdefault(path, set()).update(range(start, start + count))
    return found


def in_trees(path):
    return path.endswith(".rs") and path.startswith(TREES)


def the_change(span):
    """The touched lines of `.rs` files of the trees, for the working tree (span None) or a range of commits."""
    if span is None:
        lines = changed_lines(git("diff", "-U0", "--no-color", "--no-ext-diff", "HEAD"))
        for path in git("ls-files", "--others", "--exclude-standard").splitlines():
            if in_trees(path):
                text = (ROOT / path).read_text(encoding="utf-8", errors="replace")
                lines[path] = set(range(1, text.count("\n") + 2))
    else:
        lines = changed_lines(git("diff", "-U0", "--no-color", "--no-ext-diff", span))
    return {path: touched for path, touched in lines.items() if in_trees(path) and (ROOT / path).is_file()}


def every_rust_file():
    tracked = git("ls-files", "--", *TREES).splitlines()
    untracked = git("ls-files", "--others", "--exclude-standard", "--", *TREES).splitlines()
    return sorted({p for p in tracked + untracked if p.endswith(".rs") and (ROOT / p).is_file()})


def venv_python(variable):
    """The interpreter of the tool's clone, or None and the words why it is passed over."""
    clone = os.environ.get(variable)
    if not clone:
        return None, f"{variable} names no clone"
    python = Path(clone) / ".venv" / "bin" / "python"
    if not python.is_file():
        return None, f"{python} is not there (the tool is not installed in its clone)"
    return python, None


def in_tool(python, mode, request):
    """Run this file in the tool's own interpreter in `mode`, the request as JSON on stdin, the answer as JSON."""
    done = subprocess.run([str(python), "-I", __file__, mode], input=json.dumps(request), capture_output=True,
                          text=True, cwd=ROOT)
    if done.returncode != 0:
        raise RuntimeError(f"{mode}: {done.stderr.strip()[-2000:]}")
    return json.loads(done.stdout)


# ---- inside dryer's interpreter ----

def dryer_side(request):
    from dryer.astnorm import normalize
    from dryer.shape import fingerprints, jaccard, node_count
    from dryer.treesitter import child_of_type, descendants, end_line, node_text, parse, start_line

    def is_table(node):
        body = child_of_type(node, "block")
        inner = [c for c in body.named_children if c.type not in ("line_comment", "block_comment")]
        if len(inner) != 1:
            return False
        only = inner[0]
        if only.type == "expression_statement" and only.named_child_count == 1:
            only = only.named_children[0]
        if only.type != "match_expression":
            return False
        arms = [d for d in descendants(only) if d.type == "match_arm"]
        for arm in arms:
            value = arm.child_by_field_name("value")
            if value is None or value.type in TABLE_ARM_FORBIDDEN:
                return False
            if any(d.type in TABLE_ARM_FORBIDDEN for d in descendants(value)):
                return False
        return bool(arms)

    forms = []
    for path in request["files"]:
        data, tree = parse((ROOT / path).read_text(encoding="utf-8", errors="replace"), "rust")
        for node in descendants(tree.root_node):
            if node.type != "function_item" or child_of_type(node, "block") is None:
                continue
            if node.parent is not None and node.parent.type == "block":
                continue
            normalized = normalize(node, data)
            if normalized is None:
                continue
            first, last = start_line(node), end_line(node)
            nodes = node_count(normalized)
            if last - first + 1 < MIN_LINES or nodes < MIN_NODES:
                continue
            name = child_of_type(node, "identifier")
            forms.append({"path": path, "first": first, "last": last, "fn": node_text(data, name) if name else "?",
                          "prints": fingerprints(normalized), "table": is_table(node)})

    touched = request["touched"]
    mine = [i for i, f in enumerate(forms)
            if any(line in set(touched.get(f["path"], ())) for line in range(f["first"], f["last"] + 1))]
    pairs, seen = [], set()
    for i in mine:
        left = forms[i]
        for j, right in enumerate(forms):
            if i == j or (min(i, j), max(i, j)) in seen:
                continue
            if left["table"] and right["table"] and not request.get("keep_tables"):
                continue
            score = jaccard(left["prints"], right["prints"])
            if score >= request["threshold"]:
                seen.add((min(i, j), max(i, j)))
                pairs.append({"score": round(score, 2), "left": {k: left[k] for k in ("path", "first", "last", "fn")},
                              "right": {k: right[k] for k in ("path", "first", "last", "fn")}})
    pairs.sort(key=lambda p: (-p["score"], p["left"]["path"], p["left"]["first"]))
    return {"forms": len(forms), "touched": len(mine), "pairs": pairs}


# ---- inside crapper's interpreter ----

def crapper_side(request):
    from crapper.coverage import CoverageBundle, parse_lcov
    from crapper.crap import crap_score
    from crapper.languages import functions_in_file

    bundle = None
    if request["lcov"]:
        bundle = CoverageBundle(lcov=parse_lcov(Path(request["lcov"]).read_text(encoding="utf-8")), root=ROOT)
        bundle.bind_sources(list(request["touched"]))
    rows = []
    for path, touched in request["touched"].items():
        lines = set(touched)
        source = (ROOT / path).read_text(encoding="utf-8", errors="replace")
        for function in functions_in_file("rust", source, path, str(ROOT)):
            if not lines.intersection(range(function.start_line, function.end_line + 1)):
                continue
            coverage = None
            if bundle is not None:
                coverage = bundle.percent_for(function)
                coverage = 0.0 if coverage is None else coverage
            score = crap_score(function.complexity, coverage) if coverage is not None else None
            rows.append({"path": path, "first": function.start_line, "fn": function.name,
                         "cc": function.complexity, "coverage": coverage, "crap": score})
    return {"rows": rows}


# ---- the run ----

def cover(specs):
    """Run the probes named under `cargo llvm-cov` and return the path of the LCOV report, or raise."""
    if shutil.which("cargo-llvm-cov") is None:
        raise RuntimeError("cargo-llvm-cov is not installed")
    env = dict(os.environ)
    for variable, tool in (("LLVM_COV", "llvm-cov"), ("LLVM_PROFDATA", "llvm-profdata")):
        if variable not in env and shutil.which(tool):
            env[variable] = shutil.which(tool)
    target = Path(env.get("CARGO_TARGET_DIR", ROOT / "target"))
    report = target / "review" / "lcov.info"
    report.parent.mkdir(parents=True, exist_ok=True)
    cap = ["systemd-run", "--user", "--scope", "-q", "-p", "MemoryMax=16G", "-p", "MemorySwapMax=0"]
    steps = [["cargo", "llvm-cov", "clean", "--workspace"]]
    steps += [["cargo", "llvm-cov", "--no-report", *spec.split()] for spec in specs]
    steps += [["cargo", "llvm-cov", "report", "--lcov", "--output-path", str(report)]]
    for step in steps:
        done = subprocess.run(cap + step, cwd=ROOT, env=env, stdout=sys.stderr)
        if done.returncode != 0:
            raise RuntimeError(f"{' '.join(step)} exited {done.returncode}")
    return report


def where(form):
    return f"{form['path']}:{form['first']}-{form['last']} {form['fn']}"


def run(argv):
    span, specs, threshold, mark = None, [], REPEAT_THRESHOLD, CRAP_MARK
    args = list(argv)
    while args:
        arg = args.pop(0)
        if arg == "--range":
            span = args.pop(0)
        elif arg == "--coverage":
            specs.append(args.pop(0))
        elif arg == "--threshold":
            threshold = float(args.pop(0))
        elif arg == "--crap":
            mark = float(args.pop(0))
        else:
            print(__doc__)
            return 2
    touched = the_change(span)
    if not touched:
        print("no .rs file of crates/ or examples/ is changed")
        return 0
    request_touched = {path: sorted(lines) for path, lines in touched.items()}
    findings = 0

    python, why = venv_python("QYMCAD_DRYER")
    if python is None:
        print(f"repeats: PASSED OVER - {why}")
    else:
        answer = in_tool(python, "--dryer-side",
                         {"files": every_rust_file(), "touched": request_touched, "threshold": threshold})
        pairs = answer["pairs"]
        print(f"repeats: {answer['touched']} touched functions against {answer['forms']}, {len(pairs)} at or above "
              f"{threshold}")
        for pair in pairs:
            print(f"  {pair['score']:.2f}  {where(pair['left'])}  ~  {where(pair['right'])}")
        findings += len(pairs)

    python, why = venv_python("QYMCAD_CRAPPER")
    if python is None:
        print(f"complexity: PASSED OVER - {why}")
    else:
        product = {p: lines for p, lines in request_touched.items() if "/tests/" not in p}
        lcov = str(cover(specs)) if specs else None
        rows = in_tool(python, "--crapper-side", {"touched": product, "lcov": lcov})["rows"]
        judged = "crap" if lcov else "cc"
        over = [r for r in rows if (r[judged] or 0) > mark]
        over.sort(key=lambda r: -(r[judged] or 0))
        print(f"complexity: {len(rows)} touched functions of product code, {len(over)} above {mark} by "
              f"{'CRAP' if lcov else 'CC alone (no --coverage)'}")
        for r in over:
            covered = "" if r["coverage"] is None else f"  covered {r['coverage']:.0f}%  CRAP {r['crap']:.1f}"
            print(f"  {r['path']}:{r['first']} {r['fn']}  CC {r['cc']}{covered}")
        findings += len(over)
    return 1 if findings else 0


def self_test():
    diff = (
        "+++ b/crates/a/src/x.rs\n@@ -3,0 +4,2 @@\n+a\n+b\n@@ -10 +12 @@\n-c\n+d\n"
        "+++ /dev/null\n@@ -1,3 +0,0 @@\n-gone\n"
    )
    got = changed_lines(diff)
    assert got == {"crates/a/src/x.rs": {4, 5, 12}}, got
    assert changed_lines("+++ b/y.rs\n@@ -5,2 +5,0 @@\n") == {"y.rs": set()}
    assert in_trees("crates/a/tests/t.rs") and in_trees("examples/p/src/lib.rs")
    assert not in_trees("tools/gate.py") and not in_trees("docs/x.rs")
    python, _ = venv_python("QYMCAD_DRYER")
    if python is None:
        print("self-test: the table filter PASSED OVER (QYMCAD_DRYER)")
    else:
        sample = Path(ROOT / "target" / "review" / "self_test.rs")
        sample.parent.mkdir(parents=True, exist_ok=True)
        sample.write_text(
            "fn tone(k: K) -> T {\n    match k {\n        K::A => T::One,\n        K::B => T::Two,\n"
            "        K::C => T::Three,\n        K::D => T::Four,\n    }\n}\n"
            "fn hue(k: K) -> H {\n    match k {\n        K::A => H::Red,\n        K::B => H::Green,\n"
            "        K::C => H::Blue,\n        K::D => H::Grey,\n    }\n}\n"
            "fn walk(k: K) -> u32 {\n    match k {\n        K::A => { let a = f(1); a + 1 }\n"
            "        K::B => { let b = f(2); b + 2 }\n        _ => 0,\n    }\n}\n"
            "fn step(k: K) -> u32 {\n    match k {\n        K::A => { let a = f(1); a + 1 }\n"
            "        K::B => { let b = f(2); b + 2 }\n        _ => 0,\n    }\n}\n",
            encoding="utf-8")
        rel = sample.relative_to(ROOT).as_posix()
        def pairs(keep_tables):
            answer = in_tool(python, "--dryer-side", {"files": [rel], "touched": {rel: list(range(1, 40))},
                                                        "threshold": REPEAT_THRESHOLD, "keep_tables": keep_tables})
            return sorted(tuple(sorted((p["left"]["fn"], p["right"]["fn"]))) for p in answer["pairs"])

        raw, kept = pairs(True), pairs(False)
        sample.unlink()
        assert raw == [("hue", "tone"), ("step", "walk")], f"both pairs are repeats by shape: {raw}"
        assert kept == [("step", "walk")], f"two tables are passed over, two bodies with blocks are not: {kept}"
    print("self-test passed")
    return 0


def main():
    argv = sys.argv[1:]
    try:
        if argv[:1] == ["--dryer-side"]:
            json.dump(dryer_side(json.load(sys.stdin)), sys.stdout)
            return 0
        if argv[:1] == ["--crapper-side"]:
            json.dump(crapper_side(json.load(sys.stdin)), sys.stdout)
            return 0
        if argv[:1] == ["--self-test"]:
            return self_test()
        return run(argv)
    except RuntimeError as error:
        print(f"review: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
