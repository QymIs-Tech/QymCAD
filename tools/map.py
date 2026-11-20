#!/usr/bin/env python3
"""THE MAP OF THE REPOSITORY, generated: `MAP.md` is written from each crate's `README.md` (what it owns, its doors, what it
must not do) and its sources (each module with the first line of its `//!` comment, its public types and functions);
`crates/<crate>/MAP.md`, the inventory of a crate, from its sources alone: every module, every function with what it
takes and gives and the first sentence of its doc, every type and constant. Neither is edited by hand.

    python3 tools/map.py           writes MAP.md
    python3 tools/map.py --check   exits 1 when MAP.md is not what the crates and sources make, or a crate has no
                                   README.md holding the sections below

A crate's README.md:

    # <crate name>

    Layer: <number or `dev`> <name of the layer>

    ## Owns
    <a paragraph>

    ## Doors
    - `<door>` - <what it does>

    ## Must not
    - <what the crate must not do>
"""

import pathlib
import re
import sys

NEXT = pathlib.Path(__file__).resolve().parent.parent
CRATES = NEXT / "crates"
MAP = NEXT / "MAP.md"
SECTIONS = ("Owns", "Doors", "Must not")
PUBLIC = re.compile(r"^\s*pub (?:const |async |unsafe )*(fn|struct|enum|trait|type) ([A-Za-z_][A-Za-z0-9_]*)", re.M)
LAYER = re.compile(r"^Layer: *(\S+)(.*)$", re.M)


def is_product(relative: str) -> bool:
    """Whether a `.rs` file, named from the root of the repository, is product code: under `src/` of a crate of
    `crates/` or of a plugin of `examples/`, outside a `tests.rs` or `tests/` module (the tree declares a test module
    only as `#[cfg(test)] mod tests;`). A build script, `tests/`, `benches/` and `examples/` of a crate are not. The
    inventory lists these files alone, and `tools/review.py` judges their complexity."""
    parts = pathlib.PurePosixPath(relative).parts
    if len(parts) < 4 or parts[0] not in ("crates", "examples") or parts[2] != "src":
        return False
    return not any(part in ("tests", "tests.rs") for part in parts[3:])


class Fault(Exception):
    """A crate whose README.md the map cannot be made from."""


def readme(crate: pathlib.Path) -> dict:
    """The parts of a crate's README.md, by section; a fault when one is missing."""
    path = crate / "README.md"
    if not path.is_file():
        raise Fault(f"{crate.name}: no README.md")
    text = path.read_text(encoding="utf-8")
    if not text.startswith(f"# {crate.name}\n"):
        raise Fault(f"{crate.name}: README.md does not start with '# {crate.name}'")
    layer = LAYER.search(text)
    if layer is None:
        raise Fault(f"{crate.name}: README.md names no 'Layer:'")
    parts = {"layer": layer.group(1), "layer_name": layer.group(2).strip()}
    for name in SECTIONS:
        found = re.search(rf"^## {re.escape(name)}\n(.*?)(?=^## |\Z)", text, re.M | re.S)
        if found is None or not found.group(1).strip():
            raise Fault(f"{crate.name}: README.md has no section '## {name}'")
        parts[name] = found.group(1).strip()
    return parts


def module_of(crate: pathlib.Path, file: pathlib.Path) -> str:
    """The path of the module a source file holds, as `crate::a::b`."""
    rel = file.relative_to(crate / "src").with_suffix("")
    names = [p for p in rel.parts if p not in ("lib", "main", "mod")]
    return "::".join([crate.name.replace("-", "_")] + names)


def first_line(text: str) -> str:
    """The first line of a module's `//!` comment, its pipes escaped for a table."""
    for line in text.splitlines():
        if line.startswith("//!"):
            return line[3:].strip().replace("|", "\\|")
    return ""


def modules(crate: pathlib.Path) -> list:
    """Every module of the crate's sources with its first line, its public types and functions."""
    rows = []
    for file in sorted((crate / "src").rglob("*.rs")):
        text = file.read_text(encoding="utf-8")
        items = PUBLIC.findall(text)
        types = sorted({name for kind, name in items if kind != "fn"})
        fns = sorted({name for kind, name in items if kind == "fn"})
        rows.append((module_of(crate, file), first_line(text), types, fns))
    return rows


ITEM = re.compile(
    r"^(?P<indent>[ ]*)(?P<vis>pub(?:\([^)]*\))? )?(?P<quals>(?:const |async |unsafe |extern \"C\" )*)"
    r"(?P<kind>fn|struct|enum|trait|type|const|static) (?P<name>[A-Za-z_][A-Za-z0-9_]*)"
)
IMPL = re.compile(r"^(?:unsafe )?impl\b")


def doc_above(lines: list, at: int) -> str:
    """The first sentence of the `///` comment above line `at`, past its attributes; empty when there is none."""
    k = at - 1
    while k >= 0 and lines[k].strip().startswith("#["):
        k -= 1
    doc = []
    while k >= 0 and lines[k].strip().startswith("///"):
        doc.insert(0, lines[k].strip()[3:].strip())
        k -= 1
    paragraph = []
    for line in doc:
        if not line:
            break
        paragraph.append(line)
    text = " ".join(paragraph)
    cut = re.search(r"(?<=[a-z0-9)`\]])\. ", text)
    text = text[: cut.start() + 1] if cut else text
    return text.replace("|", "\\|")


def signature(lines: list, at: int) -> str:
    """The signature of the function whose `fn` stands on line `at`, on one line, up to its body or its `;`."""
    depth, out = 0, []
    for line in lines[at:]:
        code = re.sub(r'"(?:[^"\\]|\\.)*"', '""', line.split("//")[0])
        for i, ch in enumerate(code):
            if ch in "(<[":
                depth += 1
            elif ch in ")>]" and not (ch == ">" and i > 0 and code[i - 1] == "-"):
                depth -= 1
            elif ch in "{;" and depth <= 0:
                out.append(code[:i])
                text = " ".join(" ".join(out).split())
                return re.sub(r",\s*\)", ")", re.sub(r"\(\s+", "(", text)).strip().rstrip(",")
        out.append(code)
    return " ".join(" ".join(out).split())


def inventory(file: pathlib.Path) -> list:
    """Every item of a source file outside its tests: `(where, line)` rows - a free item, or a method under its impl."""
    lines = file.read_text(encoding="utf-8").splitlines()
    rows, impl, skip = [], None, False
    for at, line in enumerate(lines):
        if skip:
            skip = line != "}"
            continue
        if line.startswith("mod tests") or (line.startswith("mod ") and at > 0 and "cfg(test)" in lines[at - 1]):
            skip = not line.rstrip().endswith(";")
            continue
        if IMPL.match(line):
            impl = signature(lines, at)
            continue
        if line == "}":
            impl = None
            continue
        found = ITEM.match(line)
        if found is None or (found.group("indent") and impl is None):
            continue
        vis = (found.group("vis") or "").strip() or "private"
        kind, name = found.group("kind"), found.group("name")
        if kind == "fn":
            shown = signature(lines, at)
        elif kind in ("const", "static"):
            shown = " ".join(line.split("=")[0].split()).rstrip(";")
        else:
            shown = f"{vis} {kind} {name}" if vis != "private" else f"{kind} {name}"
        rows.append({"impl": impl if found.group("indent") else None, "shown": shown, "doc": doc_above(lines, at)})
    return rows


def crate_map(crate: pathlib.Path) -> str:
    """The inventory of a crate: every module, its first line, and every item in it with its doc's first sentence."""
    out = [
        f"# The inventory of `{crate.name}`",
        "",
        "Generated by `python3 tools/map.py` from the sources; never edited by hand. What the crate owns, its doors and "
        "what it must not do: `README.md`. Every function is listed with what it takes and gives, tests left out.",
    ]
    for file in sorted((crate / "src").rglob("*.rs")):
        if not is_product(file.relative_to(NEXT).as_posix()):
            continue
        text = file.read_text(encoding="utf-8")
        rows = inventory(file)
        if not rows:
            continue
        out += ["", f"## `{module_of(crate, file)}`", ""]
        line = first_line(text)
        if line:
            out += [line, ""]
        impl = None
        for row in rows:
            if row["impl"] != impl and row["impl"] is not None:
                out.append(f"- `{row['impl']}`")
            impl = row["impl"]
            indent = "  " if row["impl"] else ""
            doc = f" - {row['doc']}" if row["doc"] else ""
            out.append(f"{indent}- `{row['shown']}`{doc}")
    return "\n".join(out) + "\n"


def layer_order(layer: str) -> tuple:
    """Crates in the order of their layers, the dev crates last."""
    return (0, int(layer)) if layer.isdigit() else (1, 0)


def made() -> str:
    """The map as the crates and sources make it."""
    crates = [c for c in sorted(CRATES.iterdir()) if (c / "Cargo.toml").is_file()]
    faults, parts = [], {}
    for crate in crates:
        try:
            parts[crate.name] = readme(crate)
        except Fault as fault:
            faults.append(str(fault))
    if faults:
        raise Fault("\n".join(faults))
    out = [
        "# The map of the repository",
        "",
        "Generated by `python3 tools/map.py` from each crate's `README.md` and its sources; never edited by hand. "
        "The law the map follows is `ARCHITECTURE.md`.",
        "",
        "| Crate | Layer | Owns |",
        "|---|---|---|",
    ]
    ordered = sorted(crates, key=lambda c: (layer_order(parts[c.name]["layer"]), c.name))
    for crate in ordered:
        p = parts[crate.name]
        owns = " ".join(p["Owns"].split()).replace("|", "\\|")
        out.append(f"| [`{crate.name}`](#{crate.name}) | {p['layer']} {p['layer_name']} | {owns} |")
    for crate in ordered:
        p = parts[crate.name]
        out += ["", f"## {crate.name}", "", f"Layer {p['layer']} {p['layer_name']}.", "", p["Owns"], ""]
        out += [f"Inventory of every function, with what it takes and gives: [`crates/{crate.name}/MAP.md`]"
                f"(crates/{crate.name}/MAP.md).", ""]
        out += ["Doors:", "", p["Doors"], "", "Must not:", "", p["Must not"], ""]
        out += ["| Module | Holds | Types | Functions |", "|---|---|---|---|"]
        for module, line, types, fns in modules(crate):
            out.append(
                f"| `{module}` | {line} | {', '.join(f'`{t}`' for t in types)} | {', '.join(f'`{f}`' for f in fns)} |"
            )
    return "\n".join(out) + "\n"


def main() -> int:
    try:
        text = made()
    except Fault as fault:
        print(f"the map cannot be made:\n{fault}", file=sys.stderr)
        return 1
    crates = [c for c in sorted(CRATES.iterdir()) if (c / "Cargo.toml").is_file()]
    maps = {crate / "MAP.md": crate_map(crate) for crate in crates}
    maps[MAP] = text
    if "--check" in sys.argv[1:]:
        stale = [str(path.relative_to(NEXT)) for path, made_text in maps.items()
                 if not path.is_file() or path.read_text(encoding="utf-8") != made_text]
        if stale:
            print("not what the crates make: run `python3 tools/map.py` and commit it:\n" + "\n".join(stale),
                  file=sys.stderr)
            return 1
        return 0
    for path, made_text in maps.items():
        path.write_text(made_text, encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
