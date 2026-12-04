#!/usr/bin/env python3
"""TRANSLATION CATALOGUE TOOL: check coverage, find untranslated keys, and generate stubs.

English (`i18n/en`) is the reference language. Other languages live in `i18n/<lang_code>`
and must provide translations for all keys defined in the reference.

Usage:
    tools/i18n.py                  Summary of translation coverage across all languages
    tools/i18n.py <lang>           List missing keys for a specific language with English reference
    tools/i18n.py --stub <lang>    Append missing translation stubs to i18n/<lang>/*.ftl
    tools/i18n.py --export <lang>  Print missing translation stubs to stdout
    tools/i18n.py --check [lang]   Exit with code 1 if any keys are missing or extra (for CI/hooks)
    tools/i18n.py --stale <lang>   List keys whose English lines were changed after their translation's lines
    tools/i18n.py --self-test      Check the reading of messages and of blame
"""
import argparse
import datetime
import os
import re
import signal
import subprocess
import sys
from pathlib import Path

# Clean exit on broken pipes (e.g. `tools/i18n.py | head`)
if hasattr(signal, "SIGPIPE"):
    signal.signal(signal.SIGPIPE, signal.SIG_DFL)

ROOT = Path(__file__).resolve().parent.parent
I18N_DIR = ROOT / "i18n"
REFERENCE_LANG = "en"

# BCP-47 tag format (e.g. de, uk, zh-CN, pt-BR)
LANG_CODE_RE = re.compile(r"^[a-z]{2,3}(-[A-Z]{2})?$")


def validate_lang_code(lang: str) -> None:
    """Validate that language code matches standard BCP-47 tag format to prevent path traversal."""
    if not LANG_CODE_RE.match(lang):
        print(red(f"Error: invalid language code '{lang}'. Expected format like 'de', 'uk', or 'zh-CN'."), file=sys.stderr)
        sys.exit(1)

# Support colored output if running in a terminal
USE_COLOR = sys.stdout.isatty() and not os.environ.get("NO_COLOR")


def color(text: str, code: str) -> str:
    if not USE_COLOR:
        return text
    return f"\033[{code}m{text}\033[0m"


def green(text: str) -> str:
    return color(text, "32")


def red(text: str) -> str:
    return color(text, "31")


def yellow(text: str) -> str:
    return color(text, "33")


def cyan(text: str) -> str:
    return color(text, "36")


def bold(text: str) -> str:
    return color(text, "1")


def dim(text: str) -> str:
    return color(text, "2")


PLACEHOLDER_RE = re.compile(r"\{\s*\$([a-zA-Z0-9_-]+)\s*\}")
# A message of Fluent: its id, `=`, and its value on the same line or starting on the next ("key =" alone). Matched
# by " = " instead, a message whose value starts on the next line was not seen, and its lines went to the message
# before it: `par-name-taken` was missing from English and "extra" in the language that wrote it on one line.
MESSAGE_RE = re.compile(r"^([A-Za-z][A-Za-z0-9_-]*)\s*=(.*)$")


def parse_ftl(path: Path) -> dict:
    """Parse a Fluent (.ftl) file into a dict of key -> {value, line, comments, placeholders}."""
    entries = {}
    if not path.is_file():
        return entries

    comments = []
    cur_key = None
    cur_val = []
    cur_line = 0

    with open(path, "r", encoding="utf-8") as f:
        for line_no, raw_line in enumerate(f, 1):
            line = raw_line.rstrip("\r\n")
            trimmed = line.strip()

            if not trimmed:
                comments = []
                continue

            if trimmed.startswith("#"):
                comments.append(trimmed)
                continue

            if line.startswith((" ", "\t")):
                if cur_key is not None:
                    cur_val.append(trimmed)
            elif MESSAGE_RE.match(line):
                if cur_key is not None:
                    val_str = " ".join(cur_val)
                    entries[cur_key] = {
                        "value": val_str,
                        "line": cur_line,
                        "comments": comments,
                        "placeholders": sorted(set(PLACEHOLDER_RE.findall(val_str))),
                    }
                    comments = []

                m = MESSAGE_RE.match(line)
                cur_key = m.group(1)
                cur_val = [m.group(2).strip()] if m.group(2).strip() else []
                cur_line = line_no

    if cur_key is not None:
        val_str = " ".join(cur_val)
        entries[cur_key] = {
            "value": val_str,
            "line": cur_line,
            "comments": comments,
            "placeholders": sorted(set(PLACEHOLDER_RE.findall(val_str))),
        }

    return entries


def entry_lines(path: Path) -> dict:
    """The lines of each message of a Fluent file: key -> the numbers of its first line and of its continuations."""
    spans = {}
    key = None
    with open(path, "r", encoding="utf-8") as f:
        for line_no, raw_line in enumerate(f, 1):
            line = raw_line.rstrip("\r\n")
            m = MESSAGE_RE.match(line)
            if m and not line.startswith((" ", "\t")):
                key = m.group(1)
                spans[key] = [line_no]
            elif key is not None and line.startswith((" ", "\t", "}")):
                spans[key].append(line_no)
            else:
                key = None
    return spans


def blamed_times(path: Path) -> dict:
    """When each line of a file was last changed, by `git blame`: line number -> the committer time, seconds."""
    out = subprocess.run(
        ["git", "blame", "--line-porcelain", "--", str(path.relative_to(ROOT))],
        cwd=ROOT, capture_output=True, text=True, check=True,
    ).stdout
    return porcelain_times(out)


def porcelain_times(out: str) -> dict:
    """The committer time of each line of a `git blame --line-porcelain` output: line number -> seconds."""
    times = {}
    commit_time = {}
    sha = None
    line_no = None
    for row in out.split("\n"):
        head = re.match(r"^([0-9a-f]{40}) \d+ (\d+)", row)
        if head:
            sha, line_no = head.group(1), int(head.group(2))
        elif row.startswith("committer-time "):
            commit_time[sha] = int(row.split()[1])
        elif row.startswith("\t") and line_no is not None:
            times[line_no] = commit_time.get(sha, 0)
    return times


def key_times(path: Path) -> dict:
    """When each message of a file was last changed: key -> the latest time of its lines."""
    return latest_of(entry_lines(path), blamed_times(path))


def latest_of(spans: dict, times: dict) -> dict:
    """The latest time of the lines of each message: key -> seconds."""
    return {key: max(times.get(n, 0) for n in lines) for key, lines in spans.items()}


def self_test() -> int:
    """The lines of a message, a message of several lines among them, and the times blame gives them, read as meant."""
    import tempfile
    bad = []
    ftl = "# a comment\none = One\nmany = { $n ->\n    [one] a thing\n   *[other] things\n}\n\nlast = Last\n"
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / "t.ftl"
        path.write_text(ftl, encoding="utf-8")
        spans = entry_lines(path)
    if spans != {"one": [2], "many": [3, 4, 5, 6], "last": [8]}:
        bad.append(f"the lines of the messages: {spans}")
    sha_a, sha_b = "a" * 40, "b" * 40
    porcelain = "\n".join([
        f"{sha_a} 1 1 1", "committer-time 100", "\tone = One",
        f"{sha_b} 2 2 1", "committer-time 300", "\tmany = { $n ->",
        f"{sha_a} 3 3 1", "\t    [one] a thing",
    ])
    times = porcelain_times(porcelain)
    if times != {1: 100, 2: 300, 3: 100}:
        bad.append(f"the times of the lines: {times}")
    latest = latest_of({"one": [1], "many": [2, 3]}, times)
    if latest != {"one": 100, "many": 300}:
        bad.append(f"the latest time of a message of several lines: {latest}")
    for line in bad:
        print(red(line))
    print("self-test: " + ("ok" if not bad else f"{len(bad)} wrong"))
    return 1 if bad else 0


def stale_keys(lang: str) -> list:
    """The keys of `lang` whose English lines were changed after the lines of the translation: (file, key, English
    time, translation time), by file and key."""
    stale = []
    for en_path in sorted((I18N_DIR / REFERENCE_LANG).glob("*.ftl")):
        own = I18N_DIR / lang / en_path.name
        if not own.is_file():
            continue
        english = key_times(en_path)
        translated = key_times(own)
        for key in sorted(english):
            if key in translated and english[key] > translated[key]:
                stale.append((en_path.name, key, english[key], translated[key]))
    return stale


def day_of(seconds: int) -> str:
    """The day of a time in seconds, as YYYY-MM-DD."""
    return datetime.date.fromtimestamp(seconds).isoformat()


def print_stale(ref_files: dict, lang: str) -> int:
    """Print the stale keys of `lang` with their English values; how many."""
    stale = stale_keys(lang)
    for name, key, en_time, own_time in stale:
        value = ref_files.get(name, {}).get(key, {}).get("value", "")
        print(f"[{name}] {bold(key)}  en {day_of(en_time)} > {lang} {day_of(own_time)}")
        print(f"    en: {dim(value)}")
    print(f"{len(stale)} stale in {lang}")
    return len(stale)


def load_language(lang_code: str) -> dict:
    """Load all .ftl files for a language: returns {rel_filename: {key: entry}}."""
    lang_dir = I18N_DIR / lang_code
    if not lang_dir.is_dir():
        return {}

    files = {}
    for p in sorted(lang_dir.glob("*.ftl")):
        files[p.name] = parse_ftl(p)
    return files


def all_languages() -> list:
    """List all available language codes in i18n/ matching BCP-47 pattern."""
    if not I18N_DIR.is_dir():
        return []
    langs = []
    for d in sorted(I18N_DIR.iterdir()):
        if d.is_dir() and not d.name.startswith(".") and LANG_CODE_RE.match(d.name):
            langs.append(d.name)
    return langs


def get_native_name(files: dict, fallback: str) -> str:
    """Extract native language name from key `language-name` if present."""
    for entries in files.values():
        if "language-name" in entries:
            return entries["language-name"]["value"]
    return fallback


def print_summary(ref_files: dict, langs: list):
    """Print overall summary table of coverage across all languages."""
    ref_total = sum(len(entries) for entries in ref_files.values())
    file_names = ", ".join(ref_files.keys())

    print(f"\n{bold('QymCAD Translation Catalogue')}")
    print(f"Reference language: {bold(REFERENCE_LANG)} ({ref_total} keys across {file_names})\n")

    header = f"{'Language':<24} {'Coverage':<22} {'Missing':<10} {'Extra':<8} {'Status'}"
    print(bold(header))
    print("-" * len(header))

    for lang in langs:
        lang_files = load_language(lang)
        native = get_native_name(lang_files, lang)
        display_name = f"{lang} ({native})"

        all_lang_keys = set()
        for entries in lang_files.values():
            all_lang_keys.update(entries.keys())

        all_ref_keys = set()
        for entries in ref_files.values():
            all_ref_keys.update(entries.keys())

        have = len(all_lang_keys & all_ref_keys)
        missing = len(all_ref_keys - all_lang_keys)
        extra = len(all_lang_keys - all_ref_keys)
        pct = (have / ref_total * 100.0) if ref_total else 100.0

        lang_col = f"{display_name:<24}"
        cov_col = f"{have}/{ref_total} ({pct:5.1f}%)"
        cov_col_padded = f"{cov_col:<22}"
        miss_col = f"{missing:<10}"
        extra_col = f"{extra:<8}"

        if lang == REFERENCE_LANG:
            status = dim("[reference]")
            miss_col = dim(miss_col)
            extra_col = dim(extra_col)
        elif missing == 0 and extra == 0:
            status = green("complete")
            miss_col = green(miss_col)
            extra_col = dim(extra_col)
        elif missing == 0:
            status = yellow(f"{extra} extra")
            extra_col = yellow(extra_col)
        else:
            status = red(f"{missing} missing")
            miss_col = red(miss_col)
            if extra:
                extra_col = yellow(extra_col)

        print(f"{lang_col} {cov_col_padded} {miss_col} {extra_col} {status}")

    print("\nRun " + cyan("tools/i18n.py <lang>") + " to inspect missing keys for a specific language.")
    print("Run " + cyan("tools/i18n.py --stub <lang>") + " to generate translation stubs.\n")


def inspect_language(ref_files: dict, lang: str, as_stubs: bool = False, append_to_files: bool = False) -> int:
    """Inspect or generate stubs for a specific language. Returns number of missing keys."""
    lang_files = load_language(lang)
    lang_dir = I18N_DIR / lang

    all_lang_keys = set()
    for entries in lang_files.values():
        all_lang_keys.update(entries.keys())

    all_ref_keys = set()
    for entries in ref_files.values():
        all_ref_keys.update(entries.keys())

    missing_keys = all_ref_keys - all_lang_keys
    extra_keys = all_lang_keys - all_ref_keys

    ref_total = len(all_ref_keys)
    have = len(all_lang_keys & all_ref_keys)
    pct = (have / ref_total * 100.0) if ref_total else 100.0
    native = get_native_name(lang_files, lang)

    if not as_stubs and not append_to_files:
        print(f"\n{bold(f'Language: {lang} ({native})')}")
        print(f"Coverage: {have}/{ref_total} ({pct:.1f}%), Missing: {len(missing_keys)}, Extra: {len(extra_keys)}\n")

    if append_to_files and not lang_dir.is_dir():
        lang_dir.mkdir(parents=True, exist_ok=True)
        print(f"Created new language directory: {lang_dir}")

    total_added = 0

    for fname, ref_entries in ref_files.items():
        curr_entries = lang_files.get(fname, {})
        missing_in_file = [k for k in ref_entries.keys() if k not in curr_entries]

        if not missing_in_file:
            continue

        if append_to_files:
            target_path = lang_dir / fname
            is_new = not target_path.exists()
            with open(target_path, "a", encoding="utf-8") as out:
                if is_new or target_path.stat().st_size == 0:
                    if fname == "main.ftl":
                        out.write(f"# Language name in itself\nlanguage-name = {lang}\n\n")
                out.write(f"\n# ── Missing translations ({len(missing_in_file)} keys) ──\n")
                for k in missing_in_file:
                    ref_info = ref_entries[k]
                    ref_val = ref_info["value"]
                    out.write(f"\n# en: {ref_val}\n")
                    if ref_info["placeholders"]:
                        vars_str = ", ".join(f"{{ ${p} }}" for p in ref_info["placeholders"])
                        out.write(f"# variables: {vars_str}\n")
                    out.write(f"{k} = \n")
            print(f"Added {bold(str(len(missing_in_file)))} stubs to {target_path}")
            total_added += len(missing_in_file)

        elif as_stubs:
            print(f"\n# ── {fname} ({len(missing_in_file)} keys) ──")
            for k in missing_in_file:
                ref_info = ref_entries[k]
                ref_val = ref_info["value"]
                print(f"\n# en: {ref_val}")
                if ref_info["placeholders"]:
                    vars_str = ", ".join(f"{{ ${p} }}" for p in ref_info["placeholders"])
                    print(f"# variables: {vars_str}")
                print(f"{k} = ")

        else:
            print(bold(f"[{fname}]") + f" — {len(missing_in_file)} missing:")
            for k in missing_in_file:
                ref_info = ref_entries[k]
                ref_val = ref_info["value"]
                line_info = f" (line {ref_info['line']})"
                print(f"  • {cyan(k)}{dim(line_info)}")
                print(f"    en: \"{ref_val}\"")
                if ref_info["placeholders"]:
                    vars_str = ", ".join(f"${p}" for p in ref_info["placeholders"])
                    print(f"    vars: {yellow(vars_str)}")
            print()

    if extra_keys and not as_stubs and not append_to_files:
        print(bold(yellow(f"Orphaned / extra keys in {lang} ({len(extra_keys)}):")))
        print(dim("These keys no longer exist in reference English and should be removed:"))
        for k in sorted(extra_keys):
            print(f"  • {yellow(k)}")
        print()

    if append_to_files:
        print(f"\n{green('Done!')} Generated {total_added} translation stubs in {lang_dir}/")
        print(f"Edit the files and fill in the translated strings right of the '=' sign.\n")
    elif not missing_keys and not extra_keys and not as_stubs:
        print(green(f"All {ref_total} keys are fully translated in {lang}! No missing or extra keys.\n"))

    return len(missing_keys) + len(extra_keys)


def main():
    try:
        parser = argparse.ArgumentParser(
            description="QymCAD Translation Catalogue Tool",
            formatter_class=argparse.RawDescriptionHelpFormatter,
            epilog=__doc__,
        )
        parser.add_argument("lang", nargs="?", default="", help="Language code to inspect (e.g. uk, ru, de)")
        parser.add_argument("--stub", metavar="LANG", help="Append missing translation stubs to i18n/<lang>/*.ftl")
        parser.add_argument("--export", metavar="LANG", help="Print missing translation stubs for <lang> to stdout")
        parser.add_argument("--check", nargs="?", const="ALL", default=None, help="Check that language(s) are 100%% complete")
        parser.add_argument("--stale", metavar="LANG", help="List keys whose English changed after their translation")
        parser.add_argument("--self-test", action="store_true", help="Check the reading of messages and of blame")

        args = parser.parse_args()

        ref_files = load_language(REFERENCE_LANG)
        if not ref_files:
            print(red(f"Error: reference language '{REFERENCE_LANG}' not found in {I18N_DIR}"), file=sys.stderr)
            sys.exit(1)

        if args.self_test:
            sys.exit(self_test())

        # 0. Stale translations
        if args.stale:
            validate_lang_code(args.stale)
            print_stale(ref_files, args.stale)
            sys.exit(0)

        # 1. Stub generation mode
        if args.stub:
            validate_lang_code(args.stub)
            inspect_language(ref_files, args.stub, append_to_files=True)
            sys.exit(0)

        # 2. Export stubs to stdout
        if args.export:
            validate_lang_code(args.export)
            inspect_language(ref_files, args.export, as_stubs=True)
            sys.exit(0)

        # 3. Check mode (CI / exit code)
        if args.check is not None:
            target_lang = args.check
            if target_lang == "ALL":
                langs = [l for l in all_languages() if l != REFERENCE_LANG]
                total_issues = 0
                for l in langs:
                    issues = inspect_language(ref_files, l)
                    total_issues += issues
                sys.exit(1 if total_issues > 0 else 0)
            else:
                validate_lang_code(target_lang)
                issues = inspect_language(ref_files, target_lang)
                sys.exit(1 if issues > 0 else 0)

        # 4. Specific language inspection
        if args.lang:
            validate_lang_code(args.lang)
            inspect_language(ref_files, args.lang)
            sys.exit(0)

        # 5. Default: summary table
        langs = all_languages()
        print_summary(ref_files, langs)
    except (BrokenPipeError, KeyboardInterrupt):
        sys.exit(0)


if __name__ == "__main__":
    main()

