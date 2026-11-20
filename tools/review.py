#!/usr/bin/env python3
"""LOOK AT A CHANGE BEFORE IT IS COMMITTED: what of it repeats code already in the tree, and which of its functions are
complex and not run by a probe. The reviewer of a commit runs it; its findings are mended before the commit.

    python3 tools/review.py                       the change of the working tree against HEAD, untracked files included
    python3 tools/review.py --range A..B          the commits of a range; before a push: --range origin/main..HEAD
    python3 tools/review.py --coverage "SPEC"     also run probes under coverage; SPEC is the arguments of `cargo test`
                                                  (`-p qymcad-solver --test kept_layout -- touched`); may be repeated
    python3 tools/review.py --threshold X         the score of a repeat (0.82); --crap X the mark of complexity (10)
    python3 tools/review.py --self-test           check that each reading of the run tells its cases apart
    python3 tools/review.py --help                these words

What is read. A range is read as its right end stands: the files of commit B, laid out once under
`target/review/at-<commit>`, unless B is HEAD and the trees are clean, when the working tree is read. A function is
every `fn` with a body that is not nested in another body: free functions, methods of `impl` and `trait` blocks, and
the functions written inside `proptest! { ... }` (their text is parsed again in place, the lines kept). The bodies of
`macro_rules!` are not read: their text is not Rust until it is expanded. A function is touched when a line of it is
changed, or when lines were cut from inside it.

Repeats (dryer, https://github.com/unclebob/dryer): each function of `crates/` and `examples/`, `tests/` included, is
reduced to the set of shapes of its syntax tree; each touched function is compared with every other function whose set
is near enough in size to reach the threshold (a Jaccard score is at most the smaller set over the larger), and each
pair of two touched functions once. A pair at or above `--threshold` (0.82, dryer's own default) is a finding. Pairs are
printed as groups: functions joined by a pair are one group, printed once with every member, its type named
(`Type::f`, `<Type as Trait>::f`). A pair of two `match` tables is passed over and counted: a body that is one `match`
(also inside a call of one argument, `Phrase::new(match ...)`) whose every arm gives a plain value (a path, a literal,
a macro, a call, a field read, or one such value in braces as rustfmt wraps a long arm), of three arms or more, or of
two arms that each give a bare path or literal (`A => X, B => Y`); the shape is one, the work of each is its own.

Complexity (crapper, https://github.com/unclebob/crapper): each touched function of product code - under `src/` of a
crate of `crates/` or of a plugin of `examples/`, outside a `tests.rs` or `tests/` module, not a build script - gets its
cyclomatic complexity CC, which counts every `if`, loop, `&&`/`||`, match arm and `?`. With `--coverage` the probes
named run under `cargo llvm-cov`, and the function gets CRAP = CC^2 x (1 - coverage)^3 + CC. A function above `--crap`
(10) is a finding: it is split, or covered, or both; without `--coverage` its CC alone is judged. Each finding is
named by its kind, read from what its CC is made of: `logic` (more than three branches of `if`, loops and `&&`/`||`)
first, the candidates for a split; then `chain` (a row of more than two `?`, at least as many as its match arms, over
few branches) and `table` (match arms over few branches, more of them than of `?`), one job each, whose CC the arms
and the `?` raise.

The tools live outside the tree, each in its own clone with its own `.venv`: `QYMCAD_DRYER` and `QYMCAD_CRAPPER` name
the clones. A tool not named or not installed says `PASSED OVER` and its part is skipped. The repeats tell how far they
are on the error stream. Exit code: 0 nothing found, 1 findings, 2 a run failed or the arguments are wrong.
"""
import bisect
import contextlib
import io
import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
from map import is_product  # noqa: E402 - the one door of what product code is, beside this file

ROOT = Path(__file__).resolve().parent.parent
TREES = ("crates/", "examples/")
# dryer's own default score of a repeat: the pairs it finds on the whole tree were read by hand on 20.11, each a repeat
# or a shape two jobs share.
REPEAT_THRESHOLD = 0.82
# crapper's own mark, the one of the CRAP metric: a function above it is split or covered.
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
# The macros whose body holds functions the review reads: `proptest!` writes its checks as `fn name(x in s) { ... }`.
MACROS_OF_FUNCTIONS = {"proptest"}
# The kinds of a complex function: past this many branches (`if`, loops, `&&`/`||`) it is logic; past this many `?`,
# at least as many as its arms, it is a chain. The marks are those of the reading by hand of the 870 functions above CC
# 10 of the tree on 20.11 (a table at most 2 branches and 2 `?`, a chain at most 3 branches).
LOGIC_BRANCHES = 3
TABLE_TRIES = 2
# A `match` of two arms is a table only when each arm gives a bare value - a path, a literal, a negative number, a
# `key!` of one literal (`A => X, B => Y`): of the 267 two-arm pairs of the whole tree on 20.11, 195 gave bare paths and
# literals, and the flips of signs and of keys more; two two-arm `Option` readings of a body's axis that call methods
# (0.84) are a repeat.
MIN_TABLE_ARMS = 3
BARE_VALUES = {
    "identifier", "scoped_identifier", "integer_literal", "float_literal", "string_literal", "char_literal",
    "boolean_literal", "negative_literal", "unit_expression",
}
# How often the repeats tell how far they are: the share of the touched functions between two lines; a whole-tree run
# of 5 min (20.11) tells every 30 s.
PROGRESS_SHARE = 0.1
# How many trees of earlier commits stay laid out under `target/review`, the last used first, besides the one read:
# a tree of crates/ and examples/ takes 54 MB (20.11).
KEPT_TREES = 2


class ArgError(Exception):
    """The arguments of the run are wrong: said, and the run ends with code 2."""


def git(*args):
    # a binary file cut or changed in the range (an IGES file of another code page) holds bytes that are no UTF-8:
    # its lines are read with the bytes replaced, as only the Rust sources are judged
    done = subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, encoding="utf-8", errors="replace")
    if done.returncode != 0:
        raise RuntimeError(f"git {' '.join(args)}: {done.stderr.strip()}")
    return done.stdout


def changed_lines(diff_text):
    """{path: {"lines": the changed lines of the new side, "cuts": the lines after which lines were only cut}} from the
    text of `git diff -U0`."""
    found, path = {}, None
    for line in diff_text.splitlines():
        if line.startswith("+++ "):
            name = line[4:].strip()
            path = None if name == "/dev/null" else name.removeprefix("b/")
            continue
        hunk = HUNK.match(line)
        if hunk and path is not None:
            start, count = int(hunk.group(1)), int(hunk.group(2) or "1")
            touch = found.setdefault(path, {"lines": set(), "cuts": set()})
            if count == 0:
                touch["cuts"].add(start)
            else:
                touch["lines"].update(range(start, start + count))
    return found


def in_trees(path):
    return path.endswith(".rs") and path.startswith(TREES)


def touches(touch, first, last):
    """Whether a function of lines `first..=last` is touched: a line of it changed, or lines cut from inside it."""
    return any(first <= line <= last for line in touch["lines"]) or any(
        first <= cut and cut + 1 <= last for cut in touch["cuts"])


def right_end(span):
    """The commit a range is read at: B of `A..B` or `A...B`, HEAD when B is left out."""
    for mark in ("...", ".."):
        if mark in span:
            return span.split(mark, 1)[1] or "HEAD"
    raise ArgError(f"--range {span} names no range: A..B")


def target_dir():
    return Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))


def commit_read(span):
    """The commit a run reads its files at: None for the working tree - no range, or a range whose right end is HEAD
    while the trees are clean."""
    if span is None:
        return None
    commit = git("rev-parse", "--verify", "--quiet", right_end(span) + "^{commit}").strip()
    head = git("rev-parse", "HEAD").strip()
    if commit == head and not git("status", "--porcelain", "--", *TREES).strip():
        return None
    return commit


def alive(pid):
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        return True
    return True


def tree_at(span):
    """Where the files are read and at what commit: the working tree (commit None), or the files of the commit
    `commit_read` names, laid out once under `target/review`."""
    commit = commit_read(span)
    if commit is None:
        return ROOT, None
    review = target_dir() / "review"
    review.mkdir(parents=True, exist_ok=True)
    for left in review.glob("laying-*"):
        pid = left.name.rsplit("-", 1)[-1]
        if not pid.isdigit() or not alive(int(pid)):
            shutil.rmtree(left, ignore_errors=True)
    folder = review / f"at-{commit}"
    if not folder.is_dir():
        # laid out under a name of this run alone, then renamed: a run beside it lays out its own copy, and the
        # first rename wins
        laying = review / f"laying-{commit}-{os.getpid()}"
        shutil.rmtree(laying, ignore_errors=True)
        laying.mkdir(parents=True)
        archive = subprocess.Popen(["git", "archive", commit, "--", *TREES], cwd=ROOT, stdout=subprocess.PIPE)
        unpacked = subprocess.run(["tar", "-x", "-C", str(laying)], stdin=archive.stdout)
        archive.stdout.close()
        if archive.wait() != 0 or unpacked.returncode != 0:
            shutil.rmtree(laying, ignore_errors=True)
            raise RuntimeError(f"the files of {commit} could not be laid out under {laying}")
        try:
            laying.rename(folder)
        except OSError:
            shutil.rmtree(laying, ignore_errors=True)
            if not folder.is_dir():
                raise RuntimeError(f"the files of {commit} could not be put at {folder}") from None
    os.utime(folder)
    others = sorted((p for p in review.glob("at-*") if p != folder), key=lambda p: p.stat().st_mtime, reverse=True)
    for old in others[KEPT_TREES:]:
        shutil.rmtree(old, ignore_errors=True)
    return folder, commit


def the_change(span, root):
    """The touched lines of `.rs` files of the trees, for the working tree (span None) or a range of commits."""
    if span is None:
        touched = changed_lines(git("diff", "-U0", "--no-color", "--no-ext-diff", "HEAD"))
        for path in git("ls-files", "--others", "--exclude-standard").splitlines():
            if in_trees(path):
                text = (ROOT / path).read_text(encoding="utf-8", errors="replace")
                touched[path] = {"lines": set(range(1, text.count("\n") + 2)), "cuts": set()}
    else:
        touched = changed_lines(git("diff", "-U0", "--no-color", "--no-ext-diff", span))
    return {path: touch for path, touch in touched.items() if in_trees(path) and (root / path).is_file()}


def every_rust_file(root, commit):
    if commit is None:
        tracked = git("ls-files", "--", *TREES).splitlines()
        untracked = git("ls-files", "--others", "--exclude-standard", "--", *TREES).splitlines()
        listed = tracked + untracked
    else:
        listed = git("ls-tree", "-r", "--name-only", commit, "--", *TREES).splitlines()
    return sorted({p for p in listed if p.endswith(".rs") and (root / p).is_file()})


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
    """Run this file in the tool's own interpreter in `mode`, the request as JSON on stdin, the answer as JSON; what
    the tool says on its error stream reaches the person as it is said."""
    done = subprocess.run([str(python), "-I", __file__, mode], input=json.dumps(request), stdout=subprocess.PIPE,
                          text=True, cwd=ROOT)
    if done.returncode != 0:
        raise RuntimeError(f"{mode} exited {done.returncode}; its words are above")
    return json.loads(done.stdout)


def as_request(touched):
    return {path: {"lines": sorted(t["lines"]), "cuts": sorted(t["cuts"])} for path, t in touched.items()}


# ---- inside the interpreter of a tool: the functions of a file ----

def functions_of(parse, data, tree):
    """Every function with a body not nested in another body, as (bytes, node): those of the file, and those written
    in the body of a macro of `MACROS_OF_FUNCTIONS`, parsed again with every byte outside the body blanked (the lines
    and the offsets kept)."""
    found = []
    stack = [tree.root_node]
    while stack:
        node = stack.pop()
        if node.type == "function_item":
            body = node.child_by_field_name("body")
            if body is not None and not (node.parent is not None and node.parent.type == "block"):
                found.append((data, node))
        elif node.type == "macro_invocation" and macro_name(data, node) in MACROS_OF_FUNCTIONS:
            inner = [c for c in node.children if c.type == "token_tree"]
            if inner:
                start, end = inner[0].start_byte + 1, inner[0].end_byte - 1
                padded = blanked(data[:start]) + data[start:end] + blanked(data[end:])
                again, again_tree = parse(padded.decode("utf-8", errors="replace"), "rust")
                found.extend(functions_of(parse, again, again_tree))
            continue
        stack.extend(reversed(node.children))
    found.sort(key=lambda item: item[1].start_byte)
    return found


def blanked(data):
    return bytes(byte if byte == 10 else 32 for byte in data)


def macro_name(data, node):
    head = node.child_by_field_name("macro") or (node.children[0] if node.children else None)
    if head is None:
        return ""
    return data[head.start_byte:head.end_byte].decode("utf-8", errors="replace").rsplit("::", 1)[-1]


def owner_of(data, node):
    """The type a method belongs to as it is written: `Type`, `<Type as Trait>`, a trait's own `Trait`; None for a
    free function."""
    holder = node.parent
    if holder is None or holder.type != "declaration_list" or holder.parent is None:
        return None
    block = holder.parent
    text = lambda field: (lambda n: None if n is None else data[n.start_byte:n.end_byte].decode("utf-8", "replace"))(
        block.child_by_field_name(field))
    if block.type == "impl_item":
        kind, trait = text("type"), text("trait")
        return f"<{kind} as {trait}>" if trait else kind
    if block.type == "trait_item":
        return text("name")
    return None


def function_name(data, node):
    name = node.child_by_field_name("name")
    own = "?" if name is None else data[name.start_byte:name.end_byte].decode("utf-8", errors="replace")
    owner = owner_of(data, node)
    return f"{owner}::{own}" if owner else own


# ---- inside dryer's interpreter ----

def table_match(node):
    """The `match` a body is, alone or inside one call (`Phrase::new(match ...)`, `Some(match ...)`), or None."""
    while node is not None:
        if node.type == "expression_statement" and node.named_child_count == 1:
            node = node.named_children[0]
        elif node.type == "call_expression":
            arguments = node.child_by_field_name("arguments")
            inner = [] if arguments is None else [c for c in arguments.named_children if "comment" not in c.type]
            node = inner[0] if len(inner) == 1 else None
        elif node.type == "match_expression":
            return node
        else:
            return None
    return None


def plain_value(value, descendants):
    """The value an arm gives when it is plain - no branch, block or closure inside, or one such value in braces -
    else None."""
    if value is None:
        return None
    if value.type == "block":
        inner = [c for c in value.named_children if "comment" not in c.type]
        if len(inner) != 1 or inner[0].type in ("expression_statement", "let_declaration"):
            return None
        value = inner[0]
    if value.type in TABLE_ARM_FORBIDDEN or any(d.type in TABLE_ARM_FORBIDDEN for d in descendants(value)):
        return None
    return value


def is_table(node, descendants):
    body = node.child_by_field_name("body")
    inner = [c for c in body.named_children if "comment" not in c.type]
    if len(inner) != 1:
        return False
    found = table_match(inner[0])
    if found is None:
        return False
    arms = [d for d in descendants(found) if d.type == "match_arm"]
    values = [plain_value(arm.child_by_field_name("value"), descendants) for arm in arms]
    if not values or any(value is None for value in values):
        return False
    return len(values) >= MIN_TABLE_ARMS or all(bare(value) for value in values)


def bare(value):
    """Whether a value is bare: a path or a literal, a negative literal (`-1.0`), or a macro of one literal
    (`key!("x")`)."""
    if value.type in BARE_VALUES:
        return True
    inner = [c for c in value.named_children if "comment" not in c.type]
    if value.type == "unary_expression":
        return len(inner) == 1 and inner[0].type in BARE_VALUES
    if value.type == "macro_invocation":
        tokens = [c for c in value.children if c.type == "token_tree"]
        held = [] if not tokens else [c for c in tokens[0].named_children if "comment" not in c.type]
        return len(held) == 1 and held[0].type in BARE_VALUES
    return False


def dryer_side(request):
    from dryer.astnorm import normalize
    from dryer.shape import fingerprints, jaccard, node_count
    from dryer.treesitter import descendants, end_line, parse, start_line

    root = Path(request["root"])
    forms = []
    for path in request["files"]:
        data, tree = parse((root / path).read_text(encoding="utf-8", errors="replace"), "rust")
        for source, node in functions_of(parse, data, tree):
            normalized = normalize(node, source)
            if normalized is None:
                continue
            first, last = start_line(node), end_line(node)
            if last - first + 1 < MIN_LINES or node_count(normalized) < MIN_NODES:
                continue
            forms.append({"path": path, "first": first, "last": last, "fn": function_name(source, node),
                          "prints": fingerprints(normalized), "table": is_table(node, descendants)})

    touched = request["touched"]
    mine = [i for i, f in enumerate(forms) if f["path"] in touched and touches(touched[f["path"]], f["first"], f["last"])]
    mine_set = set(mine)
    threshold = request["threshold"]
    by_size = sorted(range(len(forms)), key=lambda k: len(forms[k]["prints"]))
    sizes = [len(forms[k]["prints"]) for k in by_size]
    pairs, tables, compared = [], 0, 0
    step = max(1, int(len(mine) * PROGRESS_SHARE))
    began = time.monotonic()
    for done, i in enumerate(mine, start=1):
        left = forms[i]
        size = len(left["prints"])
        if request.get("exhaustive"):
            candidates = range(len(forms))
        else:
            candidates = by_size[bisect.bisect_left(sizes, threshold * size - 1e-9):
                                 bisect.bisect_right(sizes, size / threshold + 1e-9)]
        for j in candidates:
            if i == j or (j in mine_set and j < i):
                continue
            right = forms[j]
            compared += 1
            score = jaccard(left["prints"], right["prints"])
            if score < threshold:
                continue
            if left["table"] and right["table"] and not request.get("keep_tables"):
                tables += 1
                continue
            low, high = (left, right) if (left["path"], left["first"]) <= (right["path"], right["first"]) else (right, left)
            pairs.append({"score": round(score, 2), "left": {k: low[k] for k in ("path", "first", "last", "fn")},
                          "right": {k: high[k] for k in ("path", "first", "last", "fn")}})
        if not request.get("quiet") and (done % step == 0 or done == len(mine)):
            print(f"repeats: {done} of {len(mine)} touched functions compared, {time.monotonic() - began:.0f} s",
                  file=sys.stderr, flush=True)
    pairs.sort(key=lambda p: (-p["score"], p["left"]["path"], p["left"]["first"]))
    return {"forms": len(forms), "touched": len(mine), "pairs": pairs, "tables": tables, "compared": compared}


# ---- inside crapper's interpreter ----

def kind_of(node, descendants):
    """The kind of a complex function by what its CC is made of: logic, chain or table (see the words of the run)."""
    arms = tries = branches = 0
    for d in descendants(node):
        if d.type == "match_arm":
            arms += 1
        elif d.type == "try_expression":
            tries += 1
        elif d.type in ("if_expression", "for_expression", "while_expression", "loop_expression"):
            branches += 1
        elif d.type == "binary_expression" and any(c.type in ("&&", "||") for c in d.children):
            branches += 1
    if branches > LOGIC_BRANCHES:
        return "logic"
    if tries > TABLE_TRIES and tries >= arms:
        return "chain"
    return "table"


def crapper_side(request):
    from crapper.coverage import CoverageBundle, parse_lcov
    from crapper.crap import crap_score
    from crapper.languages import functions_in_file
    from crapper.languages.treesitter import descendants, parse

    root = Path(request["root"])
    bundle = None
    if request["lcov"]:
        bundle = CoverageBundle(lcov=parse_lcov(Path(request["lcov"]).read_text(encoding="utf-8")), root=root)
        bundle.bind_sources(list(request["touched"]))
    rows = []
    for path, touch in request["touched"].items():
        source = (root / path).read_text(encoding="utf-8", errors="replace")
        data, tree = parse(source, "rust")
        nodes = {(n.start_point[0] + 1, n.end_point[0] + 1): n for _, n in functions_of(parse, data, tree)}
        for function in functions_in_file("rust", source, path, str(root)):
            if not touches(touch, function.start_line, function.end_line):
                continue
            coverage = None
            if bundle is not None:
                coverage = bundle.percent_for(function)
                coverage = 0.0 if coverage is None else coverage
            score = crap_score(function.complexity, coverage) if coverage is not None else None
            node = nodes.get((function.start_line, function.end_line))
            rows.append({"path": path, "first": function.start_line, "last": function.end_line,
                         "fn": function_name(data, node) if node is not None else function.name,
                         "cc": function.complexity, "coverage": coverage, "crap": score,
                         "kind": kind_of(node, descendants) if node is not None else "logic"})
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
    report = target_dir() / "review" / "lcov.info"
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


def groups_of(pairs):
    """The functions joined by pairs, as groups: each with its members in the order of the tree and its scores."""
    parent = {}

    def find(key):
        while parent.setdefault(key, key) != key:
            parent[key] = parent[parent[key]]
            key = parent[key]
        return key

    forms = {}
    for pair in pairs:
        keys = []
        for side in ("left", "right"):
            form = pair[side]
            key = (form["path"], form["first"])
            forms[key] = form
            keys.append(key)
        parent[find(keys[0])] = find(keys[1])
    grouped = {}
    for pair in pairs:
        key = find((pair["left"]["path"], pair["left"]["first"]))
        group = grouped.setdefault(key, {"members": set(), "scores": []})
        group["members"].update({(pair["left"]["path"], pair["left"]["first"]),
                                 (pair["right"]["path"], pair["right"]["first"])})
        group["scores"].append(pair["score"])
    found = [{"members": [forms[k] for k in sorted(g["members"])], "high": max(g["scores"]), "low": min(g["scores"]),
              "pairs": len(g["scores"])} for g in grouped.values()]
    found.sort(key=lambda g: (-g["high"], -len(g["members"]), g["members"][0]["path"], g["members"][0]["first"]))
    return found


def parse_args(argv):
    """The settings of the run, or None for `--help`; wrong arguments raise `ArgError`."""
    settings = {"span": None, "specs": [], "threshold": REPEAT_THRESHOLD, "mark": CRAP_MARK}
    args = list(argv)
    while args:
        arg = args.pop(0)
        if arg in ("--help", "-h"):
            return None
        if arg not in ("--range", "--coverage", "--threshold", "--crap"):
            raise ArgError(f"{arg} is not an argument of the review (--help says them)")
        if not args:
            raise ArgError(f"{arg} wants a value")
        value = args.pop(0)
        if arg == "--range":
            right_end(value)
            if settings["span"] is not None:
                raise ArgError(f"--range is given twice: {settings['span']} and {value}")
            settings["span"] = value
        elif arg == "--coverage":
            settings["specs"].append(value)
        else:
            try:
                number = float(value)
            except ValueError:
                raise ArgError(f"{arg} {value} is not a number") from None
            if arg == "--threshold" and not 0.0 < number <= 1.0:
                raise ArgError(f"--threshold {value} is no score: a repeat is scored above 0 and at most 1")
            if arg == "--crap" and not 0.0 <= number < float("inf"):
                raise ArgError(f"--crap {value} is no mark: a function scores a finite number from 0 up")
            settings["threshold" if arg == "--threshold" else "mark"] = number
    return settings


def run(argv):
    settings = parse_args(argv)
    if settings is None:
        print(__doc__)
        return 0
    if settings["specs"] and commit_read(settings["span"]) is not None:
        raise ArgError("--coverage runs the probes of the working tree, and this range is read at another commit: "
                       "check that commit out, or leave --coverage out")
    root, commit = tree_at(settings["span"])
    touched = the_change(settings["span"], root)
    if not touched:
        print("no .rs file of crates/ or examples/ is changed")
        return 0
    if commit is not None:
        print(f"read at {commit[:12]}, laid out under {root}")
    request = as_request(touched)
    findings = 0
    threshold, mark = settings["threshold"], settings["mark"]

    python, why = venv_python("QYMCAD_DRYER")
    if python is None:
        print(f"repeats: PASSED OVER - {why}")
    else:
        answer = in_tool(python, "--dryer-side", {"root": str(root), "files": every_rust_file(root, commit),
                                                  "touched": request, "threshold": threshold})
        groups = groups_of(answer["pairs"])
        print(f"repeats: {answer['touched']} touched functions against {answer['forms']}, {len(answer['pairs'])} "
              f"pairs at or above {threshold} in {len(groups)} groups; {answer['tables']} pairs of two match tables "
              f"passed over")
        for group in groups:
            scores = f"{group['high']:.2f}" if group["high"] == group["low"] else f"{group['low']:.2f}-{group['high']:.2f}"
            print(f"  {scores}  {len(group['members'])} functions, {group['pairs']} pairs")
            for member in group["members"]:
                print(f"      {where(member)}")
        findings += len(groups)

    python, why = venv_python("QYMCAD_CRAPPER")
    if python is None:
        print(f"complexity: PASSED OVER - {why}")
    else:
        product = {p: touch for p, touch in request.items() if is_product(p)}
        lcov = str(cover(settings["specs"])) if settings["specs"] else None
        rows = in_tool(python, "--crapper-side", {"root": str(root), "touched": product, "lcov": lcov})["rows"]
        judged = "crap" if lcov else "cc"
        over = [r for r in rows if (r[judged] or 0) > mark]
        order = {"logic": 0, "chain": 1, "table": 2}
        over.sort(key=lambda r: (order[r["kind"]], -(r[judged] or 0), r["path"], r["first"]))
        kinds = {kind: sum(1 for r in over if r["kind"] == kind) for kind in order}
        print(f"complexity: {len(rows)} touched functions of product code, {len(over)} above {mark} by "
              f"{'CRAP' if lcov else 'CC alone (no --coverage)'}: {kinds['logic']} logic, {kinds['chain']} chain, "
              f"{kinds['table']} table")
        for r in over:
            covered = "" if r["coverage"] is None else f"  covered {r['coverage']:.0f}%  CRAP {r['crap']:.1f}"
            print(f"  {r['kind']:<5}  {r['path']}:{r['first']}-{r['last']} {r['fn']}  CC {r['cc']}{covered}")
        findings += len(over)
    return 1 if findings else 0


# ---- the self-test ----

SAMPLE = """\
fn tone(k: K) -> T {
    match k {
        K::A => Look::of(1, 0.5),
        K::B => Look::of(2, 0.5),
        K::C => Look::of(3, 0.9),
    }
}
fn hue(k: K) -> H {
    match k {
        K::A => Look::of(4, 0.1),
        K::B => Look::of(5, 0.1),
        K::C => Look::of(6, 0.3),
    }
}
fn side(k: Turn) -> Side {
    match k {
        Turn::Left => Side::Left,
        Turn::Right => Side::Right,
    }
}
fn way(k: Pull) -> Way {
    match k {
        Pull::Up => Way::Up,
        Pull::Down => Way::Down,
    }
}
fn sign(k: Turn) -> f64 {
    match k {
        Turn::Left => 1.0,
        Turn::Right => -1.0,
    }
}
fn flip(k: Pull) -> f64 {
    match k {
        Pull::Up => 1.0,
        Pull::Down => -1.0,
    }
}
fn label(k: Turn) -> Key {
    match k {
        Turn::Left => key!("turn-left"),
        Turn::Right => key!("turn-right"),
    }
}
fn named(k: Pull) -> Key {
    match k {
        Pull::Up => key!("pull-up"),
        Pull::Down => key!("pull-down"),
    }
}
fn both(k: K) -> T {
    join(Size::Small, match k {
        K::A => T::One(Size::Small),
        K::B => T::Two(Size::Small),
        K::C => T::Three(Size::Large),
    })
}
fn either(k: K) -> T {
    join(Size::Large, match k {
        K::A => T::One(Size::Large),
        K::B => T::Two(Size::Large),
        K::C => T::Three(Size::Small),
    })
}
fn holder() -> u32 {
    fn nested(self) -> Result<u32, E> {
        let mut total = 0;
        for x in self.items() { total += x.size(); }
        if total > 9 { return Err(E::Big); }
        Ok(total)
    }
    let shown = Shown::of(Scene::empty(), View::top());
    let picked = shown.picked().into_iter().filter(|p| p.is_face()).count();
    let named = shown.named().len() + shown.hidden().len() * 2;
    named + picked + shown.layers().iter().map(|l| l.depth()).sum::<u32>()
}
fn said(k: K) -> Phrase {
    Phrase::new(match k {
        K::A => key!("a"),
        K::B => {
            key!("b-with-a-name-long-enough-that-rustfmt-wraps-it")
        }
        K::C => key!("c"),
        K::D => key!("d"),
    })
}
fn told(k: K) -> Phrase {
    Phrase::new(match k {
        K::A => key!("e"),
        K::B => {
            key!("f-with-a-name-long-enough-that-rustfmt-wraps-it")
        }
        K::C => key!("g"),
        K::D => key!("h"),
    })
}
fn walk(k: K) -> u32 {
    match k {
        K::A => { let a = f(1); a + 1 }
        K::B => { let b = f(2); b + 2 }
        _ => 0,
    }
}
fn step(k: K) -> u32 {
    match k {
        K::A => { let a = f(1); a + 1 }
        K::B => { let b = f(2); b + 2 }
        _ => 0,
    }
}
struct Probe;
impl Serialize for Probe {
    fn end(self) -> Result<u32, E> {
        let mut total = 0;
        for x in self.items() { total += x.size(); }
        if total > 9 { return Err(E::Big); }
        Ok(total)
    }
}
impl Probe {
    fn sum(self) -> Result<u32, E> {
        let mut total = 0;
        for x in self.items() { total += x.size(); }
        if total > 9 { return Err(E::Big); }
        Ok(total)
    }
}
trait Look {
    fn seen(self) -> Result<u32, E> {
        let mut total = 0;
        for x in self.items() { total += x.size(); }
        if total > 9 { return Err(E::Big); }
        Ok(total)
    }
}
fn pick(found: Option<Body>) -> Axis {
    match found {
        Some(body) => body.axis_of(Turn::Whole).normalised(),
        None => Axis::along(Direction::Z, Point::origin()),
    }
}
fn choose(found: Option<Part>) -> Axis {
    match found {
        Some(part) => part.axis_of(Turn::Half).normalised(),
        None => Axis::along(Direction::X, Point::origin()),
    }
}
proptest! {
    #![proptest_config(config())]

    #[test]
    fn a_first_check(x in 0..10u32) {
        let mut total = 0;
        for y in 0..x { total += y * 3; }
        prop_assert!(total >= x);
        prop_assert_eq!(total % 1, 0);
    }

    #[test]
    fn a_second_check(x in 0..10u32) {
        let mut total = 0;
        for y in 0..x { total += y * 3; }
        prop_assert!(total >= x);
        prop_assert_eq!(total % 1, 0);
    }
}
"""

COMPLEX = """\
fn logic(a: u32, b: u32) -> u32 {
    if a > 1 && b > 1 { return 1; }
    for x in 0..a { a += x; }
    while a > b { return 2; }
    0
}
fn three(a: u32, b: u32) -> u32 {
    if a > 1 { return 1; }
    for x in 0..a { a += x; }
    while a > b { return 2; }
    0
}
fn lookup(p: &P, k: K) -> Result<u32, E> {
    Ok(match k {
        K::A => p.a()?,
        K::B => p.b()?,
        K::C => p.c()?,
        K::D => 4,
        K::E => 5,
        K::F => 6,
    })
}
fn tried(p: &P) -> Result<u32, E> {
    let a = p.a()?;
    let b = p.b()?;
    let c = p.c()?;
    Ok(a + b + c)
}
fn even(p: &P, k: K) -> Result<u32, E> {
    Ok(match k {
        K::A => p.a()?,
        K::B => p.b()?,
        K::C => p.c()?,
    })
}
fn chain(p: &P) -> Result<u32, E> {
    let a = p.a()?;
    let b = p.b()?;
    let c = p.c()?;
    let d = p.d()?;
    if a > b { return Ok(c); }
    Ok(d)
}
fn table(k: K) -> u32 {
    match k {
        K::A => 1,
        K::B => 2,
        K::C => 3,
        K::D => 4,
    }
}
"""


def lines_of(text, name):
    """The first and the last line of `fn name` in a sample: from its `fn` line to the next `}` at its own indent."""
    lines = text.splitlines()
    first = next(n for n, line in enumerate(lines, start=1) if re.match(rf"\s*fn {name}\(", line))
    indent = len(lines[first - 1]) - len(lines[first - 1].lstrip())
    last = next(n for n in range(first + 1, len(lines) + 1) if lines[n - 1] == " " * indent + "}")
    return first, last


def self_test():
    diff = (
        "+++ b/crates/a/src/x.rs\n@@ -3,0 +4,2 @@\n+a\n+b\n@@ -10 +12 @@\n-c\n+d\n@@ -20,3 +21,0 @@\n-x\n-y\n-z\n"
        "+++ /dev/null\n@@ -1,3 +0,0 @@\n-gone\n"
    )
    got = changed_lines(diff)
    assert got == {"crates/a/src/x.rs": {"lines": {4, 5, 12}, "cuts": {21}}}, got
    cut = got["crates/a/src/x.rs"]
    assert touches(cut, 18, 25) and not touches(cut, 1, 3) and not touches(cut, 22, 30) and not touches(cut, 15, 21), (
        "lines cut from inside a function touch it, cut beside it do not")
    assert in_trees("crates/a/tests/t.rs") and in_trees("examples/p/src/lib.rs")
    assert not in_trees("tools/gate.py") and not in_trees("docs/x.rs")
    for path, product in (
        ("crates/qymcad-doc/src/edit.rs", True), ("examples/plugin-box/src/lib.rs", True),
        ("crates/qymcad-doc/tests/history.rs", False), ("crates/qymcad-sketch/src/measure/ties/tests.rs", False),
        ("crates/qymcad-doc/src/tests/fixture.rs", False), ("crates/qymcad-session/examples/speed/main.rs", False),
        ("crates/qymcad-occt/build.rs", False), ("crates/qymcad-occt/build/link.rs", False),
        ("crates/qymcad-doc/benches/b.rs", False),
    ):
        assert is_product(path) == product, f"{path} is product: {product}"
    assert right_end("a..b") == "b" and right_end("a...b") == "b" and right_end("origin/main..") == "HEAD"
    for argv, wrong in ((["--range"], True), (["--threshold", "x"], True), (["--crap", "--range", "a..b"], True),
                        (["--what"], True), (["--range", "HEAD"], True), (["--threshold", "0.9"], False),
                        (["--threshold", "0"], True), (["--threshold", "1.5"], True), (["--crap", "-1"], True),
                        (["--coverage", "--test kept_layout"], False), (["--range", "a..b", "--crap", "12"], False),
                        (["--crap", "nan"], True), (["--crap", "inf"], True), (["--threshold", "nan"], True),
                        (["--range", "a..b", "--range", "c..d"], True)):
        try:
            parse_args(argv)
            raised = False
        except ArgError:
            raised = True
        assert raised == wrong, f"{argv} is refused: {wrong}"
    with contextlib.redirect_stdout(io.StringIO()) as said:
        helped = run(["--help"])
    assert parse_args(["--help"]) is None and helped == 0 and said.getvalue() == __doc__ + "\n", "--help is no failure"
    pairs = [{"score": 1.0, "left": {"path": "a", "first": 1, "last": 5, "fn": "x"},
              "right": {"path": "b", "first": 1, "last": 5, "fn": "y"}},
             {"score": 0.9, "left": {"path": "b", "first": 1, "last": 5, "fn": "y"},
              "right": {"path": "c", "first": 1, "last": 5, "fn": "z"}},
             {"score": 0.85, "left": {"path": "d", "first": 1, "last": 5, "fn": "u"},
              "right": {"path": "e", "first": 1, "last": 5, "fn": "v"}}]
    grouped = groups_of(pairs)
    assert [[m["fn"] for m in g["members"]] for g in grouped] == [["x", "y", "z"], ["u", "v"]], grouped
    assert (grouped[0]["low"], grouped[0]["high"], grouped[0]["pairs"]) == (0.9, 1.0, 2), grouped[0]

    try:
        older = git("rev-parse", "--verify", "--quiet", "HEAD~1^{commit}").strip()
    except RuntimeError:
        older = ""
    if not older:
        print("self-test: the tree of an earlier commit PASSED OVER (no commit before HEAD in this clone)")
    else:
        folder, commit = tree_at(f"{older}..{older}")
        again, _ = tree_at(f"HEAD~1..{older}")
        named = next(p for p in git("ls-tree", "-r", "--name-only", older, "--", "crates").splitlines()
                     if p.endswith(".rs"))
        assert commit == older and again == folder and folder.name == f"at-{older}", (commit, folder, again)
        assert (folder / named).read_text(encoding="utf-8") == git("show", f"{older}:{named}"), (
            f"a range is read as its right end stands: {named}")
        assert every_rust_file(folder, commit) == sorted(
            p for p in git("ls-tree", "-r", "--name-only", older, "--", *TREES).splitlines() if p.endswith(".rs"))
        # the trees kept are the last used: the tree read is marked used, and an older use falls out; a layout a dead
        # run left goes, one of a living run stays
        review = folder.parent
        gone = subprocess.Popen(["true"])
        gone.wait()
        left, living = review / f"laying-{older}-{gone.pid}", review / f"laying-{older}-{os.getpid()}"
        left.mkdir(exist_ok=True)
        living.mkdir(exist_ok=True)
        stale = [review / f"at-self-test-{n}" for n in range(KEPT_TREES)]
        for tree in stale:
            tree.mkdir(exist_ok=True)
            os.utime(tree, (time.time() - 500,) * 2)
        os.utime(folder, (time.time() - 1000,) * 2)
        tree_at(f"{older}..{older}")
        assert folder.stat().st_mtime > time.time() - 100, "the tree read is marked used"
        stale.append(review / f"at-self-test-{KEPT_TREES}")
        stale[-1].mkdir(exist_ok=True)
        os.utime(stale[-1], (time.time() - 800,) * 2)
        os.utime(stale[0])
        tree_at(f"{older}..{older}")
        kept_trees = sorted(p.name for p in review.glob("at-*") if p != folder)
        assert not left.exists() and living.is_dir(), "a layout of a dead run is taken away, one of a living run stays"
        assert stale[-1].name not in kept_trees and stale[0].name in kept_trees and len(kept_trees) == KEPT_TREES, (
            kept_trees)
        for tree in [*stale, living]:
            shutil.rmtree(tree, ignore_errors=True)
        # a run that cannot give coverage at another commit says so before it lays that commit out
        fresh = target_dir() / "review" / f"at-{git('rev-parse', 'HEAD~1~0').strip()}"
        shutil.rmtree(fresh, ignore_errors=True)
        try:
            run(["--range", f"{older}..{older}", "--coverage", "-p none"])
            refused = False
        except ArgError:
            refused = True
        assert refused and not fresh.exists(), "--coverage at another commit is refused before the layout"
        tree_at(f"{older}..{older}")
    head, at = tree_at("HEAD~0..HEAD") if not git("status", "--porcelain", "--", *TREES).strip() else (ROOT, None)
    assert (head, at) == (ROOT, None), "a range ending at a clean HEAD is read in the working tree"

    scratch = target_dir() / "review" / "self-test"
    scratch.mkdir(parents=True, exist_ok=True)
    python, _ = venv_python("QYMCAD_DRYER")
    if python is None:
        print("self-test: the repeats PASSED OVER (QYMCAD_DRYER)")
    else:
        (scratch / "sample.rs").write_text(SAMPLE, encoding="utf-8")
        rel = "sample.rs"

        def found(keep_tables, exhaustive=False, files=(rel,), touched=None, root=scratch):
            touched = touched or {rel: {"lines": list(range(1, SAMPLE.count("\n") + 2)), "cuts": []}}
            answer = in_tool(python, "--dryer-side", {"root": str(root), "files": list(files), "touched": touched,
                                                      "threshold": REPEAT_THRESHOLD, "keep_tables": keep_tables,
                                                      "exhaustive": exhaustive, "quiet": True})
            return answer, sorted(tuple(sorted((p["left"]["fn"], p["right"]["fn"]))) for p in answer["pairs"])

        raw_answer, raw = found(True)
        kept_answer, kept = found(False)
        shared = [("<Probe as Serialize>::end", "Look::seen"), ("<Probe as Serialize>::end", "Probe::sum"),
                  ("Look::seen", "Probe::sum"), ("a_first_check", "a_second_check")]
        repeats = [("both", "either"), ("choose", "pick"), ("step", "walk")]
        tables = [("flip", "sign"), ("hue", "tone"), ("label", "named"), ("said", "told"), ("side", "way")]
        assert raw == sorted(shared + repeats + tables), f"every pair is a repeat by shape: {raw}"
        assert kept == sorted(shared + repeats), (
            f"tables of three arms, also in a call of one argument or with an arm in braces, and two-arm tables of "
            f"bare paths are passed over; two-arm calls, a call of two arguments and nested functions are not: {kept}")
        assert kept_answer["tables"] == len(tables), f"the tables passed over are counted: {kept_answer['tables']}"
        checks = {side["fn"]: side["first"] for p in raw_answer["pairs"] for side in (p["left"], p["right"])}
        assert all(checks[name] == lines_of(SAMPLE, name)[0] for name in ("a_first_check", "a_second_check")), (
            f"the functions of a proptest body stand on their own lines: {checks}")
        # the bound on the sizes of the sets keeps every pair the exhaustive comparison finds, over files of the tree
        # that hold repeats near the threshold
        tree = sorted(p.relative_to(ROOT).as_posix() for p in (ROOT / "crates" / "qymcad-part" / "src").rglob("*.rs"))
        every = {p: {"lines": list(range(1, 100000)), "cuts": []} for p in tree}
        pruned, pruned_pairs = found(False, files=tree, touched=every, root=ROOT)
        whole, whole_pairs = found(False, exhaustive=True, files=tree, touched=every, root=ROOT)
        assert pruned_pairs and min(p["score"] for p in whole["pairs"]) < 0.9, "the files hold pairs near the threshold"
        assert pruned_pairs == whole_pairs and pruned["tables"] == whole["tables"], "the bound loses no pair"
        assert pruned["compared"] < whole["compared"], (pruned["compared"], whole["compared"])
        each_once = pruned["touched"] * (pruned["touched"] - 1) // 2
        assert whole["compared"] == each_once, f"a pair of two touched functions is compared once: {whole['compared']}"

    python, _ = venv_python("QYMCAD_CRAPPER")
    if python is None:
        print("self-test: the kinds of complexity PASSED OVER (QYMCAD_CRAPPER)")
    else:
        (scratch / "complex.rs").write_text(COMPLEX, encoding="utf-8")

        def rows_of(touch):
            return in_tool(python, "--crapper-side", {"root": str(scratch), "lcov": None,
                                                      "touched": {"complex.rs": touch}})["rows"]

        every = rows_of({"lines": list(range(1, COMPLEX.count("\n") + 2)), "cuts": []})
        assert [(r["fn"], r["kind"], r["first"], r["last"]) for r in every] == [
            (name, kind, *lines_of(COMPLEX, name)) for name, kind in (
                ("logic", "logic"), ("three", "table"), ("lookup", "table"), ("tried", "chain"), ("even", "chain"),
                ("chain", "chain"), ("table", "table"))
        ], f"four branches are logic, three are not; three ? are a chain, as many ? as arms too: {every}"
        first, _ = lines_of(COMPLEX, "chain")
        cut = rows_of({"lines": [], "cuts": [first + 1]})
        assert [r["fn"] for r in cut] == ["chain"], f"lines cut from inside a function touch it alone: {cut}"
    shutil.rmtree(scratch, ignore_errors=True)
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
    except (RuntimeError, ArgError) as error:
        print(f"review: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
