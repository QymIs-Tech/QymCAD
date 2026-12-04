#!/usr/bin/env python3
"""Refresh the list of the released versions of the direct dependencies.

THE NETWORK LIVES HERE, NOT IN THE RUN. A test that goes to the network turns red on a train and on a plane,
and it is the first to be silenced. So this script asks crates.io - on command - and the guard
(`crates/qymcad/src/dependency_ratchet.rs`) checks against what is written here.

    python3 tools/check_deps.py            # show the gap
    python3 tools/check_deps.py --refresh  # ask crates.io and write tools/deps.toml again

The note "what it does in the program" is written by a person: it is for whoever decides whether to raise a
version. A new dependency with no note fails the guard - on purpose.
"""

import json
import re
import sys
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEPS = ROOT / "tools" / "deps.toml"


def declared() -> dict[str, str]:
    """The direct dependencies of every manifest: name -> the version declared."""
    out: dict[str, str] = {}
    for manifest in [ROOT / "Cargo.toml", *sorted((ROOT / "crates").glob("*/Cargo.toml"))]:
        text = manifest.read_text(encoding="utf-8")
        # ANY section whose name ends in `dependencies]` - those tied to a system included
        # (`[target.'cfg(windows)'.build-dependencies]`): three names alone miss winresource, which embeds the
        # icon in the .exe on Windows.
        for block in re.findall(r"^\[[^\]]*dependencies\]\n(.*?)(?=^\[|\Z)", text, re.S | re.M):
            for line in block.splitlines():
                line = line.split("#")[0].strip()
                m = re.match(r'^([a-zA-Z0-9_-]+)\s*=\s*(.+)$', line)
                if not m:
                    continue
                name, rhs = m.group(1), m.group(2)
                if "path =" in rhs or "workspace = true" in rhs or "workspace.dependencies" in rhs:
                    continue  # our own crates and inherited versions are not for this list
                v = re.search(r'version\s*=\s*"([^"]+)"', rhs) or re.match(r'^"([^"]+)"', rhs)
                if v:
                    out[name] = v.group(1)
    return out


def read_notes() -> dict[str, dict]:
    """tools/deps.toml read with no outside library: it is simple on purpose."""
    if not DEPS.exists():
        return {}
    notes, cur = {}, None
    for line in DEPS.read_text(encoding="utf-8").splitlines():
        line = line.split("#")[0].strip() if line.strip().startswith("#") else line
        m = re.match(r'^\[([a-zA-Z0-9_-]+)\]$', line.strip())
        if m:
            cur = m.group(1)
            notes[cur] = {}
            continue
        m = re.match(r'^([a-z_]+)\s*=\s*"(.*)"$', line.strip())
        if m and cur:
            notes[cur][m.group(1)] = m.group(2)
    return notes


def latest(name: str) -> str | None:
    url = f"https://crates.io/api/v1/crates/{name}"
    req = urllib.request.Request(url, headers={"User-Agent": "qymcad-dep-check (github.com/QymIs-Tech/QymCAD)"})
    try:
        with urllib.request.urlopen(req, timeout=20) as r:
            return json.load(r)["crate"]["max_stable_version"]
    except Exception as e:  # the network need not work
        print(f"  !! {name}: {e}", file=sys.stderr)
        return None


def gap(declared_v: str, latest_v: str) -> int:
    """How many releases behind.

    For `0.x` versions a release is the SECOND number: 0.29 -> 0.36 is seven releases, not zero. That is how
    the Rust community counts, and counting otherwise hides the largest gaps.
    """
    d = [int(x) for x in re.findall(r"\d+", declared_v)[:2]] or [0]
    l = [int(x) for x in re.findall(r"\d+", latest_v)[:2]] or [0]
    d += [0] * (2 - len(d))
    l += [0] * (2 - len(l))
    if d[0] == 0 and l[0] == 0:
        return max(0, l[1] - d[1])
    return max(0, l[0] - d[0])


def main() -> int:
    refresh = "--refresh" in sys.argv
    have, notes = declared(), read_notes()

    if refresh:
        print(">>> asking crates.io")
        lines = [
            "# WHAT IS RELEASED OUT THERE - a snapshot refreshed by `python3 tools/check_deps.py --refresh`.",
            "#",
            "# The guard `dependency_ratchet` checks against this file, not the network: a test that goes to the network turns red",
            "# on a train and on a plane, and it is the first to be silenced.",
            "#",
            "# `what` is written by a PERSON and the refresh leaves it alone. The note is for whoever decides",
            "# whether to raise a version: a gap of seven releases in the renderer and in the parser of font names are",
            "# different conversations.",
            "",
        ]
        for name in sorted(have):
            v = latest(name)
            what = notes.get(name, {}).get("what", "")
            lines.append(f"[{name}]")
            lines.append(f'latest = "{v or notes.get(name, {}).get("latest", "?")}"')
            lines.append(f'what = "{what}"')
            lines.append("")
        DEPS.write_text("\n".join(lines), encoding="utf-8")
        print(f">>> written to {DEPS.relative_to(ROOT)}")
        notes = read_notes()

    rows, total = [], 0
    for name in sorted(have):
        note = notes.get(name, {})
        lv = note.get("latest", "?")
        g = gap(have[name], lv) if lv != "?" else 0
        total += g
        rows.append((g, name, have[name], lv, note.get("what", "")))
    rows.sort(reverse=True)

    print(f"\n{'gap':>7}  {'package':<22} {'ours':<10} {'out':<10} what it does")
    for g, name, d, l, what in rows:
        mark = f"{g}" if g else "."
        print(f"{mark:>7}  {name:<22} {d:<10} {l:<10} {what}")
    print(f"\nreleases behind in all: {total}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
