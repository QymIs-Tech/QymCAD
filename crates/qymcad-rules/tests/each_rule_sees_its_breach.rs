//! Every rule finds the breach it exists for: a small tree with one breach of each rule is written into the test's
//! scratch folder and every rule must name its breach there. Without this a rule whose check returned nothing would
//! pass over the real tree too. The breaching code is held in string literals, which the rules over the real tree do
//! not read.

use std::fs;
use std::path::{Path, PathBuf};

use qymcad_rules::{
    BuildWatchesItsInputs, CatalogueKeys, DependencyTable, FileLength, Findings, MintSites, NamedParameters,
    NoColourAsANumber, NoPanics, NoRootedWalk, NoRussianLiterals, NoTestHooks, NoTuples, NoWorkDocuments,
    OneDeclaration, OneDoorForChecks, OneThreadBudget, OwnTools, PhraseArguments, Place, Rule, SourceTree,
    UnsafeInItsPlace, run,
};

const BREACHING_LIB: &str = r#"
pub fn pair(a: f64, b: f64) -> (f64, f64) { (a, b) }
pub fn flag(on: bool) {}
fn many(a: u8, b: u16, c: u32, d: u64, e: i8, f: i16) {}
fn boom(x: Option<u8>) -> u8 { x.unwrap() }
fn later() { std::thread::spawn(|| {}); }
#[cfg(test)]
fn hidden_for_test() {}
fn words() { let _ = vec![key!("no-such-key")]; }
fn raw() { unsafe { core::hint::unreachable_unchecked() } }
#[cfg(test)]
mod tests;
fn runtime() { tokio::runtime::Builder::new_multi_thread(); }
fn said() -> Phrase { Phrase::new(key!("said-count")).with("what", Arg::Count(1)) }
fn chosen() -> Key { key!("said-count") }
fn fine() -> Phrase { Phrase::new(key!("said-count")).with("count", Arg::Count(1)) }
fn build(key: Key) -> Phrase { Phrase::new(key).with("count", Arg::Count(1)) }
fn built() -> Phrase { build(key!("said-count")) }
fn built_wrong() -> Phrase { build(key!("known-key")).with("count", Arg::Count(2)) }
fn kept() { let mut p = Phrase::new(key!("said-count")); }
fn later() -> Phrase { let p = Phrase::new(key!("said-count")); p.with("count", Arg::Count(1)) }
fn forked(a: u8) -> Phrase { if a == 0 { Phrase::new(key!("said-count")) } else { Phrase::new(key!("known-key")) }.with("count", Arg::Count(1)) }
struct Pair(u8, u16);
struct Meters(f64);
enum Way { Both(u8, u16), One(u8) }
"#;

/// A test module may unwrap: it is test code although it lies in `src/`.
const TEST_MODULE: &str = "fn free() { Some(1).unwrap(); }\n";

const BREACHING_MANIFEST: &str = "[package]\nname = \"qymcad-math\"\n\n[dependencies]\nqymcad-ui.workspace = true\n";

const WORDS_LIB: &str = "static EMBEDDED: Dir<'static> = include_dir!(\"$CARGO_MANIFEST_DIR/i18n\");\n";

const WORDS_MANIFEST: &str = "[package]\nname = \"qymcad-words\"\n";

const CATALOGUE: &str = "known-key = Known\nsaid-count = { $count } said\n";

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().expect("a file has a folder")).expect("the folder is made");
    fs::write(path, text).expect("the file is written");
}

/// An empty scratch folder of its own for one test, since the tests run side by side.
fn fresh_root(folder: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(folder);
    if root.exists() {
        fs::remove_dir_all(&root).expect("the old tree is removed");
    }
    root
}

/// Writes the tree into a folder of its own per test.
fn breaching_tree(folder: &str) -> PathBuf {
    let root = fresh_root(folder);
    let math = root.join("crates/qymcad-math");
    write(&math.join("Cargo.toml"), BREACHING_MANIFEST);
    write(&math.join("src/lib.rs"), BREACHING_LIB);
    write(&math.join("src/tests.rs"), TEST_MODULE);
    write(&math.join("src/long.rs"), &"//\n".repeat(801));
    let words = root.join("crates/qymcad-words");
    write(&words.join("Cargo.toml"), WORDS_MANIFEST);
    write(&words.join("src/lib.rs"), WORDS_LIB);
    write(&words.join("i18n/en/main.ftl"), CATALOGUE);
    root
}

/// One rule and the breaches it must report, each as the file, the line and a piece of its message.
struct Case {
    rule: &'static dyn Rule,
    expected: &'static [Expected],
}

/// A breach a tree must show: the file, the line and a piece of its words.
#[derive(Clone, Copy)]
struct Expected {
    file: &'static str,
    line: usize,
    says: &'static str,
}

const LIB: &str = "crates/qymcad-math/src/lib.rs";

const CASES: [Case; 10] = [
    Case {
        rule: &NoTuples,
        expected: &[
            Expected { file: LIB, line: 2, says: "tuple type `(f64 , f64)`" },
            Expected { file: LIB, line: 23, says: "struct `Pair` holds 2 unnamed fields" },
            Expected { file: LIB, line: 25, says: "variant `Both` holds 2 unnamed fields" },
        ],
    },
    Case {
        rule: &NamedParameters,
        expected: &[
            Expected { file: LIB, line: 2, says: "two neighbouring parameters of type `f64`" },
            Expected { file: LIB, line: 3, says: "`bool` parameter" },
            Expected { file: LIB, line: 4, says: "takes 6 parameters" },
        ],
    },
    Case { rule: &NoPanics, expected: &[Expected { file: LIB, line: 5, says: "`.unwrap()`" }] },
    Case {
        rule: &OneThreadBudget,
        expected: &[
            Expected { file: LIB, line: 6, says: "`thread::spawn`" },
            Expected { file: LIB, line: 13, says: "`tokio::runtime` starts threads outside the budget" },
        ],
    },
    Case {
        rule: &DependencyTable,
        expected: &[Expected {
            file: "crates/qymcad-math/Cargo.toml",
            line: 5,
            says: "depends on `qymcad-ui` (layer 9)",
        }],
    },
    Case {
        rule: &FileLength,
        expected: &[Expected { file: "crates/qymcad-math/src/long.rs", line: 0, says: "801 lines" }],
    },
    Case {
        rule: &NoTestHooks,
        expected: &[
            Expected { file: LIB, line: 7, says: "`#[cfg(test)]` on product code" },
            Expected { file: LIB, line: 8, says: "fn `hidden_for_test`" },
        ],
    },
    Case { rule: &CatalogueKeys, expected: &[Expected { file: LIB, line: 9, says: "key `no-such-key`" }] },
    Case {
        rule: &PhraseArguments,
        expected: &[
            Expected {
                file: LIB,
                line: 14,
                says: "key `said-count` passes `what`, which its English entry does not name",
            },
            Expected { file: LIB, line: 14, says: "does not pass `count`" },
            Expected { file: LIB, line: 19, says: "key `known-key` passes `count` twice; passes `count`, which" },
        ],
    },
    Case {
        rule: &UnsafeInItsPlace,
        expected: &[
            Expected { file: LIB, line: 10, says: "`unsafe` block outside" },
            Expected { file: LIB, line: 10, says: "without a `// SAFETY:` comment" },
        ],
    },
];

#[test]
fn every_rule_names_the_breach_it_exists_for() {
    let tree = SourceTree::load(&breaching_tree("every-rule")).expect("the breaching tree reads");
    let mut missed = Vec::new();
    for case in &CASES {
        let findings = run(case.rule, &tree);
        for expected in case.expected {
            let seen = findings.breaches().iter().any(|breach| {
                breach.path == Path::new(expected.file)
                    && breach.line == expected.line
                    && breach.what.contains(expected.says)
            });
            if !seen {
                missed.push(format!(
                    "{}: {}:{} `{}`\n{findings}",
                    case.rule.name(),
                    expected.file,
                    expected.line,
                    expected.says
                ));
            }
        }
    }
    assert!(missed.is_empty(), "{}", missed.join("\n"));
}

#[test]
fn a_test_module_of_src_is_free_to_unwrap() {
    let tree = SourceTree::load(&breaching_tree("test-module")).expect("the breaching tree reads");
    let findings = run(&NoPanics, &tree);
    assert!(
        findings.breaches().iter().all(|breach| !breach.path.ends_with("tests.rs")),
        "the test module was read as product code:\n{findings}"
    );
}

/// A workbench depending on the session, the values, the notices and another workbench: one row per dependency, each
/// with whether the table lets it through.
const WORKBENCH_MANIFEST: &str = "[package]\nname = \"qymcad-part\"\n\n[dependencies]\nqymcad-session.workspace = \
                                  true\nqymcad-value.workspace = true\nqymcad-notice.workspace = true\nqymcad-sketch.\
                                  workspace = true\n";

/// One dependency of the workbench and whether it is refused.
struct Sight {
    dep: &'static str,
    line: usize,
    refused: Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refused {
    Yes,
    No,
}

const SIGHT: [Sight; 4] = [
    Sight { dep: "qymcad-session", line: 5, refused: Refused::Yes },
    Sight { dep: "qymcad-value", line: 6, refused: Refused::No },
    Sight { dep: "qymcad-notice", line: 7, refused: Refused::No },
    Sight { dep: "qymcad-sketch", line: 8, refused: Refused::Yes },
];

#[test]
fn a_workbench_sees_every_module_below_it_but_the_session() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("workbench-sight");
    if root.exists() {
        fs::remove_dir_all(&root).expect("the old tree is removed");
    }
    write(&root.join("crates/qymcad-part/Cargo.toml"), WORKBENCH_MANIFEST);
    write(&root.join("crates/qymcad-part/src/lib.rs"), "//! A workbench.\n");
    let tree = SourceTree::load(&root).expect("the tree reads");
    let findings = run(&DependencyTable, &tree);
    let mut wrong = Vec::new();
    for row in &SIGHT {
        let seen = findings.breaches().iter().any(|breach| breach.line == row.line && breach.what.contains(row.dep));
        let refused = if seen { Refused::Yes } else { Refused::No };
        if refused != row.refused {
            wrong.push(format!("`{}`: wanted refused {:?}, got {refused:?}", row.dep, row.refused));
        }
    }
    assert!(wrong.is_empty(), "{}\n{findings}", wrong.join("\n"));
}

#[test]
fn the_rule_of_arguments_passes_a_whole_site_and_lists_what_it_cannot_see() {
    let tree = SourceTree::load(&breaching_tree("phrase-arguments")).expect("the breaching tree reads");
    let findings = run(&PhraseArguments, &tree);
    let lines: Vec<usize> = findings.breaches().iter().map(|breach| breach.line).collect();
    assert_eq!(lines, [14, 19, 22], "only the wrong sites are breaches:\n{findings}");
    assert!(findings.breaches()[2].what.contains("key `known-key`"), "the wrong branch is named:\n{findings}");
    let unseen: Vec<String> =
        PhraseArguments.unseen(&tree).iter().map(|breach| format!("{}: {}", breach.line, breach.what)).collect();
    assert_eq!(
        unseen,
        [
            "15: key `said-count` reaches its phrase through code the rule does not follow",
            "20: key `said-count`: bound to a mutable variable: names may be added later",
        ],
        "what the rule cannot see"
    );
}

/// One file planted into a scratch tree: its path from the root (`crates/<crate>/...`) and its text.
struct Planted {
    path: &'static str,
    text: &'static str,
}

/// The scratch tree of one test with the planted files, in a folder of its own since the tests run side by side.
fn planted_tree(folder: &str, files: &[Planted]) -> SourceTree {
    let root = fresh_root(&format!("planted/{folder}"));
    for file in files {
        write(&root.join(file.path), file.text);
    }
    SourceTree::load(&root).expect("the planted tree reads")
}

/// What a run over a planted tree missed of `expected`, and a line when it found more breaches than expected.
fn exactly(findings: &Findings, expected: &[Expected]) -> Vec<String> {
    let breaches = findings.breaches();
    let met = |want: &Expected| {
        breaches.iter().any(|breach| {
            breach.path == Path::new(want.file) && breach.line == want.line && breach.what.contains(want.says)
        })
    };
    let mut wrong: Vec<String> = expected
        .iter()
        .filter(|want| !met(want))
        .map(|want| format!("missed {}:{} `{}`", want.file, want.line, want.says))
        .collect();
    if breaches.len() != expected.len() {
        wrong.push(format!("{} breaches, wanted {}", breaches.len(), expected.len()));
    }
    wrong
}

const BAKED_WORDS_LIB: &str = "static EMBEDDED: Dir<'static> = include_dir!(\"$CARGO_MANIFEST_DIR/../../i18n\");\n";
const BAKED_WORDS_BUILD: &str = "fn main() {\n    println!(\"cargo:rerun-if-changed=../../i18n\");\n}\n";
const BAKED_HELP_LIB: &str = "static EMBEDDED: Dir<'static> = include_dir!(\"$CARGO_MANIFEST_DIR/../../docs/help\");\n";
const BAKED_HELP_BUILD: &str = "fn main() {\n    println!(\"cargo:rerun-if-changed=../../docs\");\n}\n";
const BAKED_ICONS_LIB: &str = "static THEMES: Dir<'static> = include_dir!(\"$CARGO_MANIFEST_DIR/themes\");\n";
const BAKED_DIAG_LIB: &str =
    "static SUPPORT: Dir<'static> = include_dir!(\"$CARGO_MANIFEST_DIR/../../assets/support\");\n";
const BAKED_DIAG_BUILD: &str = concat!(
    "fn main() {\n",
    "    println!(\"cargo:rerun-if-changed={head}\");\n",
    "    if let Ok(tag) = std::env::var(\"QYMCAD_VERSION\") {\n",
    "        println!(\"cargo:rustc-env=QYMCAD_RELEASE={tag}\");\n",
    "    }\n",
    "}\n",
);

const BUILD_EXPECTED: [Expected; 3] = [
    Expected {
        file: "crates/qymcad-icons/src/lib.rs",
        line: 1,
        says: "`themes` is baked in and the crate has no build script",
    },
    Expected {
        file: "crates/qymcad-diag/src/lib.rs",
        line: 1,
        says: "`../../assets/support` is baked in and its build",
    },
    Expected { file: "crates/qymcad-diag/build.rs", line: 0, says: "does not rebuild when it changes" },
];

/// A build script that stamps the tag from a variable the release run does not set, and watches it.
const BAKED_OTHER_STAMP: &str = concat!(
    "fn main() {\n",
    "    // QYMCAD_VERSION is the variable of the release run\n",
    "    println!(\"cargo:rerun-if-env-changed=TAG\");\n",
    "    println!(\"cargo:rustc-env=QYMCAD_RELEASE={}\", std::env::var(\"TAG\").unwrap_or_default());\n",
    "}\n",
);

#[test]
fn an_unwatched_folder_and_an_unwatched_tag_are_caught_and_watched_ones_are_not() {
    let tree = planted_tree(
        "build-inputs",
        &[
            Planted { path: "crates/qymcad-words/src/lib.rs", text: BAKED_WORDS_LIB },
            Planted { path: "crates/qymcad-words/build.rs", text: BAKED_WORDS_BUILD },
            Planted { path: "crates/qymcad-help/src/lib.rs", text: BAKED_HELP_LIB },
            Planted { path: "crates/qymcad-help/build.rs", text: BAKED_HELP_BUILD },
            Planted { path: "crates/qymcad-icons/src/lib.rs", text: BAKED_ICONS_LIB },
            Planted { path: "crates/qymcad-diag/src/lib.rs", text: BAKED_DIAG_LIB },
            Planted { path: "crates/qymcad-diag/build.rs", text: BAKED_DIAG_BUILD },
        ],
    );
    let mut wrong = exactly(&run(&BuildWatchesItsInputs, &tree), &BUILD_EXPECTED);
    // a tag stamped from another variable: the comment naming the release variable is no reading of it
    let other =
        planted_tree("build-other-stamp", &[Planted { path: "crates/qymcad-diag/build.rs", text: BAKED_OTHER_STAMP }]);
    let said = "stamps the release tag from another variable";
    let expected = [Expected { file: "crates/qymcad-diag/build.rs", line: 0, says: said }];
    wrong.extend(exactly(&run(&BuildWatchesItsInputs, &other), &expected));
    // no build script stamps the tag at all
    let none =
        planted_tree("build-no-stamp", &[Planted { path: "crates/qymcad-words/build.rs", text: BAKED_WORDS_BUILD }]);
    let expected = [Expected { file: "Cargo.toml", line: 0, says: "no build script stamps the release tag" }];
    wrong.extend(exactly(&run(&BuildWatchesItsInputs, &none), &expected));
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

const PLANTED_PANEL: &str = "
fn warn() -> Color32 { Color32::from_rgb(200, 40, 40) }
fn veil() -> Color32 { egui::Color32::from_black_alpha(120) }
fn pixel(p: Rgba) -> Color32 { Color32::from_rgba_premultiplied(p.r, p.g, p.b, p.a) }
fn shown() { let _ = vec![Color32::from_gray(26)]; }
// fn in_a_comment() -> Color32 { Color32::from_rgb(1, 2, 3) }
";

/// The panel the colours are planted in.
const PANEL: &str = "crates/qymcad-ui/src/lib.rs";

const PLANTED_SCHEME: &str = "fn dark() -> Color32 { Color32::from_gray(26) }\n";

const PLANTED_TEST: &str = "fn t() -> Color32 { Color32::from_rgb(1, 2, 3) }\n";

#[test]
fn a_colour_written_as_a_number_is_caught_and_a_conversion_is_not() {
    let tree = planted_tree(
        "colour-as-a-number",
        &[
            Planted { path: PANEL, text: PLANTED_PANEL },
            Planted { path: "crates/qymcad-scheme/src/lib.rs", text: PLANTED_SCHEME },
            Planted { path: "crates/qymcad-ui/tests/look.rs", text: PLANTED_TEST },
        ],
    );
    let findings = run(&NoColourAsANumber, &tree);
    let says = "a colour written as a number";
    let expected = [2, 3, 5].map(|line| Expected { file: PANEL, line, says });
    let wrong = exactly(&findings, &expected);
    assert!(wrong.is_empty(), "{}\n{findings}", wrong.join("\n"));
}

const OWN_PART: &str = "
fn row() -> Key { key!(\"sk-line\") }
pub(crate) const BENCH: &str = \"sketch\";
fn own() -> Key { key!(\"wb-part\") }
fn shared() -> Key { key!(\"cmd-undo\") }
fn listed() -> Vec<Key> { vec![key!(\"jt-rigid\")] }
// fn in_a_comment() -> Key { key!(\"sk-arc\") }
";

const OWN_SKETCH: &str = "fn row() -> Key { key!(\"sk-line\") }\npub(crate) const BENCH: &str = \"sketch\";\n";

const OWN_PART_TEST: &str = "fn t() -> Key { key!(\"sk-line\") }\n";

const OWN_MODULE: &str = "fn row() -> Key { key!(\"sk-line\") }\n";

const PART_LIB: &str = "crates/qymcad-part/src/lib.rs";

const PART_EXPECTED: [Expected; 3] = [
    Expected { file: PART_LIB, line: 2, says: "key `sk-line` is a word of the workbench `sketch`" },
    Expected { file: PART_LIB, line: 3, says: "under the workbench `sketch`, not `part`" },
    Expected { file: PART_LIB, line: 6, says: "key `jt-rigid` is a word of the workbench `assembly`" },
];

#[test]
fn a_word_of_another_workbench_is_caught_and_its_own_words_are_not() {
    let tree = planted_tree(
        "own-tools",
        &[
            Planted { path: PART_LIB, text: OWN_PART },
            Planted { path: "crates/qymcad-sketch/src/lib.rs", text: OWN_SKETCH },
            Planted { path: "crates/qymcad-part/tests/flow.rs", text: OWN_PART_TEST },
            Planted { path: "crates/qymcad-tool/src/lib.rs", text: OWN_MODULE },
        ],
    );
    let findings = run(&OwnTools, &tree);
    let wrong = exactly(&findings, &PART_EXPECTED);
    assert!(wrong.is_empty(), "{}\n{findings}", wrong.join("\n"));
}

const DOOR_HARNESS: &str = "
use qymcad::harness::Harness;
use qymcad::{StartFailure, program::Program};
use qymcad::*;
fn drive() { qymcad::window::run(); }
fn fine() { let _ = qymcad::harness::Harness::start; }
// fn in_a_comment() { qymcad::window::run(); }
fn said() { let _ = format!(\"{}\", qymcad::said::AppSaid::default()); }
fn rooted() { ::qymcad::window::run(); }
use qymcad as program;
";

const DOOR_PROGRAM_TEST: &str = "use qymcad::scene::Scene;\n";

const DOOR_PROGRAM_SOURCE: &str = "fn own() { let _ = qymcad::window::run; }\n";

const DOOR_MODULE: &str = "use qymcad::scene::Scene;\n";

const HARNESS_LIB: &str = "crates/qymcad-harness/src/lib.rs";

const DOOR_EXPECTED: [Expected; 7] = [
    Expected { file: HARNESS_LIB, line: 3, says: "`qymcad::program`" },
    Expected { file: HARNESS_LIB, line: 4, says: "`qymcad::*`" },
    Expected { file: HARNESS_LIB, line: 5, says: "`qymcad::window`" },
    Expected { file: HARNESS_LIB, line: 8, says: "`qymcad::said`" },
    Expected { file: HARNESS_LIB, line: 9, says: "`qymcad::window`" },
    Expected { file: HARNESS_LIB, line: 10, says: "`qymcad` renamed `program`" },
    Expected { file: "crates/qymcad/tests/flow.rs", line: 1, says: "`qymcad::scene`" },
];

#[test]
fn every_way_around_the_door_is_caught_and_nothing_else() {
    let tree = planted_tree(
        "one-door",
        &[
            Planted { path: HARNESS_LIB, text: DOOR_HARNESS },
            Planted { path: "crates/qymcad/tests/flow.rs", text: DOOR_PROGRAM_TEST },
            Planted { path: "crates/qymcad/src/lib.rs", text: DOOR_PROGRAM_SOURCE },
            Planted { path: "crates/qymcad-ui/src/lib.rs", text: DOOR_MODULE },
        ],
    );
    let findings = run(&OneDoorForChecks, &tree);
    let wrong = exactly(&findings, &DOOR_EXPECTED);
    assert!(wrong.is_empty(), "{}\n{findings}", wrong.join("\n"));
}

/// A planted file and the place the tree must give it.
struct PlaceOf {
    path: &'static str,
    place: Place,
}

const PLACES: [PlaceOf; 9] = [
    PlaceOf { path: "crates/qymcad-math/src/lib.rs", place: Place::Product },
    PlaceOf { path: "crates/qymcad-math/src/tests.rs", place: Place::Test },
    PlaceOf { path: "crates/qymcad-math/src/tests/solids.rs", place: Place::Test },
    PlaceOf { path: "crates/qymcad-math/src/shapes.rs", place: Place::Product },
    PlaceOf { path: "crates/qymcad-math/src/shapes/tests.rs", place: Place::Test },
    PlaceOf { path: "crates/qymcad-math/src/shapes/tests/flow.rs", place: Place::Test },
    PlaceOf { path: "crates/qymcad-math/src/shapes/round.rs", place: Place::Product },
    PlaceOf { path: "crates/qymcad-math/tests/command_flow/shaft.rs", place: Place::Test },
    PlaceOf { path: "crates/qymcad-math/build.rs", place: Place::Build },
];

#[test]
fn a_module_of_checks_is_test_code_and_working_code_is_not() {
    let lib = "mod shapes;\n#[cfg(test)]\nmod tests;\n";
    let shapes = "mod round;\n#[cfg(test)]\nmod tests;\n";
    let mut planted: Vec<Planted> =
        PLACES.iter().map(|row| Planted { path: row.path, text: "//! A file.\n" }).collect();
    planted[0].text = lib;
    planted[3].text = shapes;
    let tree = planted_tree("places", &planted);
    let mut wrong: Vec<String> = Vec::new();
    for row in &PLACES {
        let place =
            tree.files().iter().find(|file| file.path() == Path::new(row.path)).map(qymcad_rules::SourceFile::place);
        if place != Some(row.place) {
            wrong.push(format!("{}: {place:?}, wanted {:?}", row.path, row.place));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

const MARKS_LIB: &str = concat!(
    "\nstruct Pair(u8, u8);\nstruct Wrap(u8);\nstruct Named { a: u8, b: u8 }\n",
    "fn root() -> PathBuf { Path::new(env!(\"CARGO_MANIFEST_DIR\")).join(\"src\") }\n",
    "// see docs/PARALLEL_REBUILD_PLAN.",
    "md, step three\n",
    "/// written down in docs/",
    "archive/UI_SWEEP\n",
    "fn caption() -> &'static str { \"\u{412}\u{44b}\u{434}\u{430}\u{432}\u{438}\u{442}\u{44c}\" }\n",
    "fn english() -> &'static str { \"Extrude\" }\n",
    "// the build is described in README.",
    "md, the help in docs/help/en/sketch/01-line.",
    "md\n",
    "// the bridge is told in docs/FFI.",
    "md\n",
);

/// A test file of the same crate: it may name Russian, as the checks of the catalogue do.
const MARKS_TEST: &str = "fn ru() -> &'static str { \"\u{412}\u{44b}\" }\n";

const MARKS_MATH_MANIFEST: &str =
    "[package]\nname = \"qymcad-math\"\n\n[dependencies]\nserde = \"1\"\nron.workspace = true\n";

const MARKS_VALUE_MANIFEST: &str = concat!(
    "[package]\nname = \"qymcad-value\"\n\n[dependencies]\nserde.workspace = true\n\n",
    "[dependencies.ron]\nworkspace = true\n"
);

const MARK_CASES: [Case; 5] = [
    Case {
        rule: &NoRootedWalk,
        expected: &[Expected { file: LIB, line: 5, says: "rooted at the `src` of its own crate" }],
    },
    Case { rule: &NoWorkDocuments, expected: &[Expected { file: LIB, line: 6, says: "names the document of work" }] },
    Case { rule: &NoWorkDocuments, expected: &[Expected { file: LIB, line: 7, says: "archive`" }] },
    Case { rule: &NoRussianLiterals, expected: &[Expected { file: LIB, line: 8, says: "a Russian literal" }] },
    Case {
        rule: &OneDeclaration,
        expected: &[Expected {
            file: "crates/qymcad-math/Cargo.toml",
            line: 5,
            says: "`serde` has a version of its own",
        }],
    },
];

#[test]
fn every_rule_here_names_the_breach_it_exists_for_and_nothing_else() {
    let tree = planted_tree(
        "marks-at-zero",
        &[
            Planted { path: LIB, text: MARKS_LIB },
            Planted { path: "crates/qymcad-math/tests/flow.rs", text: MARKS_TEST },
            Planted { path: "crates/qymcad-math/Cargo.toml", text: MARKS_MATH_MANIFEST },
            Planted { path: "crates/qymcad-math/docs/FFI.md", text: "# The bridge\n" },
            Planted { path: "crates/qymcad-value/Cargo.toml", text: MARKS_VALUE_MANIFEST },
            Planted { path: "crates/qymcad-value/src/lib.rs", text: "//! Values.\n" },
        ],
    );
    let mut wrong: Vec<String> = Vec::new();
    for case in &MARK_CASES {
        let findings = run(case.rule, &tree);
        let rows = MARK_CASES.iter().filter(|other| other.rule.name() == case.rule.name());
        let expected: Vec<Expected> = rows.flat_map(|row| row.expected.iter().copied()).collect();
        wrong.extend(exactly(&findings, &expected).into_iter().map(|what| format!("{}: {what}", case.rule.name())));
    }
    wrong.dedup();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

const MINT_LIB: &str = "
fn lay_my_tool(table: &mut NameTable) { let _ = table.intern(&made); }
fn shown(held: &[NewName]) -> NameTable { NameTable::holding(held) }
fn landed(pass: &mut Pass) { let _ = Arc::make_mut(&mut pass.names).land(&named, &live); }
fn other(rebuilder: &mut Rebuilder) { rebuilder.land(id, landing); }
// fn in_a_comment(table: &mut NameTable) { table.intern(&made); }
fn inside() { let _ = vec![table.intern(&made)]; }
";

const MINT_TEST: &str = "fn t(table: &mut NameTable) { table.intern(&made); }\n";

const MINT_LISTED: &str =
    "impl Derived {\n    pub fn shown_until_rebuilt(held: &[NewName]) { let names = NameTable::holding(held); }\n}\n";

const MINT_FILE: &str = "crates/qymcad-math/src/lib.rs";

const CAUGHT: [Expected; 4] = [
    Expected { file: MINT_FILE, line: 2, says: "`.intern(..)` in `lay_my_tool`" },
    Expected { file: MINT_FILE, line: 3, says: "`NameTable::holding` in `shown`" },
    Expected { file: MINT_FILE, line: 4, says: "`.land(..)` in `landed`" },
    Expected { file: MINT_FILE, line: 7, says: "`.intern(..)` in `inside`" },
];

#[test]
fn the_rule_tells_a_new_place_from_a_test_a_listed_place_and_another_land() {
    let tree = planted_tree(
        "names-minted",
        &[
            Planted { path: MINT_FILE, text: MINT_LIB },
            Planted { path: "crates/qymcad-math/tests/flow.rs", text: MINT_TEST },
            Planted { path: "crates/qymcad-rebuild/src/opened.rs", text: MINT_LISTED },
        ],
    );
    let findings = run(&MintSites, &tree);
    let wrong = exactly(&findings, &CAUGHT);
    assert!(wrong.is_empty(), "{}\n{findings}", wrong.join("\n"));
}

/// A KEY ASKED IN A TEST MODULE WRITTEN INSIDE A PRODUCT FILE IS NOT COUNTED: a product file of the breaching tree
/// holds a `#[cfg(test)]` module asking a key the catalogue lacks; the rule of catalogue keys names no breach for it,
/// as it names none for a test module of a file of its own.
#[test]
fn a_key_asked_in_an_inline_test_module_is_not_counted() {
    let root = breaching_tree("inline-test-keys");
    write(
        &root.join("crates/qymcad-math/src/inline.rs"),
        "pub fn shown() {}\n#[cfg(test)]\nmod tests {\n    fn asked() { let _ = key!(\"a-key-of-a-test\"); }\n}\n",
    );
    let tree = SourceTree::load(&root).expect("the breaching tree reads");
    let findings = run(&CatalogueKeys, &tree);
    let counted: Vec<_> = findings.breaches().iter().filter(|breach| breach.what.contains("a-key-of-a-test")).collect();
    assert!(counted.is_empty(), "a key of an inline test module was counted: {counted:?}");
}
