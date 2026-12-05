//! EVERY BUILD OF THE KERNEL KEEPS ITS EXCEPTIONS, AND IS OF THE ONE VERSION THE BRIDGE IS WRITTEN AGAINST.
//!
//! OCCT built in Release switches its own checks off unless told otherwise: `BUILD_RELEASE_DISABLE_EXCEPTIONS`
//! defaults to ON in OCCT's CMakeLists.txt, which defines `No_Exception` and compiles every
//! `Standard_ConstructionError_Raise_if` and its kin to nothing. The bridge turns a thrown `Standard_Failure` into a
//! refusal; with nothing thrown, a degenerate input goes on into the algorithm.
//!
//! Reported behaviour: the first CI run, on a kernel built from source with the defaults, went red at
//! `degenerate_geometry_returns_none_not_abort` - "a zero height gives None" - while the developer's machine, whose
//! kernel is built with the checks on, was green. The packages people download were built with the same defaults as
//! that runner.
//!
//! The version: the bridge stands on behaviour of OCCT measured on one kernel - our fork of OCCT at one tag, its version
//! written in `crates/qymcad-occt/build/link.rs` (`OCCT_VERSION`). An instruction that builds another one builds a
//! kernel nobody has tested the program on, and nothing says so. A fork adds its commit: `packaging/occt.env` names it
//! once, and every build reads it there and fetches the archive of that commit - a tag moved under an unchanged name
//! left a cache keyed by the name holding the kernel of the commit before.
//!
//! Flatpak is not published; its manifest is not checked.

use std::path::Path;

use crate::common::{read, root, tracked};

/// The flag that keeps OCCT's checks compiled in.
const FLAG: &str = "BUILD_RELEASE_DISABLE_EXCEPTIONS=OFF";

/// What every build of the kernel switches off, and so how one is told in a file.
const BUILDS: &str = "BUILD_MODULE_Draw=OFF";

/// The files a build of the kernel is not checked in: the Flatpak manifest, put off with the channel.
const PUT_OFF: &str = "packaging/flatpak/";

/// The instructions a person building the kernel reads, and the notice of what the packages carry.
const INSTRUCTIONS: [&str; 6] = [
    "README.md",
    "README.ru.md",
    "CONTRIBUTING.md",
    "CONTRIBUTING.ru.md",
    "packaging/README.md",
    "THIRD-PARTY-NOTICES.md",
];

/// The version of OCCT the bridge is written against, as the build of the bridge writes it.
fn version() -> String {
    let link = read("crates/qymcad-occt/build/link.rs");
    let at = link.find("OCCT_VERSION: &str = \"").expect("the build of the bridge names its version of OCCT");
    let rest = &link[at + "OCCT_VERSION: &str = \"".len()..];
    rest[..rest.find('"').expect("the version closes")].to_string()
}

/// The one place the kernel is named.
const KERNEL: &str = "packaging/occt.env";

/// The value of `name` in the one place the kernel is named.
fn kernel(name: &str) -> String {
    let text = read(KERNEL);
    let line = text
        .lines()
        .find_map(|line| line.strip_prefix(&format!("{name}=")))
        .unwrap_or_else(|| panic!("{KERNEL} names {name}"));
    line.trim().to_string()
}

/// How a build fetches the archive of the commit it reads from the one place: a workflow by the outputs of the step
/// that reads the file, the Linux image by its build arguments, the instructions by the shell variables of bash and
/// of PowerShell.
const FETCHES: [&str; 3] = [
    "https://github.com/${{ steps.kernel.outputs.OCCT_REPO }}/archive/${{ steps.kernel.outputs.OCCT_COMMIT }}.tar.gz",
    "https://github.com/${OCCT_REPO}/archive/${OCCT_COMMIT}.tar.gz",
    "https://github.com/$env:OCCT_REPO/archive/$env:OCCT_COMMIT.tar.gz",
];

/// Every tracked file that is no check, with its text: the files a build or an instruction can be in.
struct Text {
    path: String,
    text: String,
}

/// The tracked files a build of the kernel can be in, the put-off ones left out.
fn texts() -> Vec<Text> {
    let root = root();
    tracked()
        .into_iter()
        .filter(|path| Path::new(path).extension().is_none_or(|x| x != "rs") && !path.starts_with(PUT_OFF))
        .filter_map(|path| std::fs::read_to_string(root.join(&path)).ok().map(|text| Text { path, text }))
        .collect()
}

/// EVERY VERSION OF OCCT A TEXT NAMES: a number `7.x.y`, `8.x.y` or `7_x_y`, `8_x_y` standing alone (the tag
/// `V8_0_1-qymcad-1`, the folder `OCCT-8_0_1-qymcad-1`, the key of a cache `occt-V8_0_1-...`), and a lower bound
/// `OCCT 7.x+`.
fn versions_named(text: &str) -> Vec<String> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    for (at, _) in text.match_indices(['7', '8']) {
        if at > 0 && (b[at - 1].is_ascii_digit() || b[at - 1] == b'.') {
            continue;
        }
        let rest = &text[at..];
        let len = rest.find(|c: char| !c.is_ascii_digit() && c != '.' && c != '_' && c != '+').unwrap_or(rest.len());
        let word = rest[..len].trim_end_matches(['.', '_']);
        let parts: Vec<&str> = word.trim_end_matches('+').split(['.', '_']).collect();
        let bound = word.ends_with('+') && parts.len() == 2 && text[..at].ends_with("OCCT ");
        if (parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))) || bound {
            out.push(word.replace('_', "."));
        }
    }
    out
}

/// Every tracked file that configures a build of the kernel, and every instruction, names the version the bridge is
/// written against and no other.
#[test]
fn every_build_of_the_kernel_is_of_the_one_version() {
    let want = version();
    let mut bad = Vec::new();
    for Text { path, text } in texts() {
        if !text.contains(BUILDS) && !INSTRUCTIONS.contains(&path.as_str()) {
            continue;
        }
        let named = versions_named(&text);
        if !named.contains(&want) {
            bad.push(format!("{path}: does not name OCCT {want}"));
        }
        let other: Vec<&String> = named.iter().filter(|v| **v != want).collect();
        if !other.is_empty() {
            bad.push(format!("{path}: names {other:?}"));
        }
    }
    assert!(bad.is_empty(), "a build or an instruction of the kernel is not of OCCT {want}:\n  {}", bad.join("\n  "));
}

/// EVERY BUILD OF THE KERNEL FETCHES THE ONE COMMIT `packaging/occt.env` NAMES: every tracked file that configures a
/// build of the kernel fetches the archive of the commit read from there, as many times as it builds one, and names
/// neither the tag nor the commit itself - a second place to write them is a place left behind when they move.
#[test]
fn every_build_of_the_kernel_fetches_the_one_commit_the_kernel_file_names() {
    let tag = kernel("OCCT_TAG");
    let commit = kernel("OCCT_COMMIT");
    let short = commit.get(..10).unwrap_or(&commit).to_string();
    let mut bad = Vec::new();
    for Text { path, text } in texts() {
        let configured = text.matches(BUILDS).count();
        if configured == 0 {
            continue;
        }
        let fetched: usize = FETCHES.iter().map(|fetch| text.matches(fetch).count()).sum();
        if fetched < configured {
            bad.push(format!("{path}: {configured} build(s) of the kernel, {fetched} fetching the commit of {KERNEL}"));
        }
        for own in [&tag, &short] {
            if text.contains(own.as_str()) {
                bad.push(format!("{path}: names {own} itself, not through {KERNEL}"));
            }
        }
    }
    assert!(commit.len() == 40, "GUARD: {KERNEL} names the whole commit, not {commit}");
    assert!(bad.is_empty(), "a build of the kernel takes it from another place than {KERNEL}:\n  {}", bad.join("\n  "));
}

/// THE NOTE BESIDE A BUILD OF THE KERNEL: the kernel, the flag and the signals, each with its reason, and where the
/// instructions say more. A packager reads the file that builds the kernel, not the checks.
const NOTE: &str = "THE KERNEL IS OUR FORK OF OCCT 8.0.1, built so on purpose (packaging/README.md, \"The kernel\")";

/// Every tracked file that configures a build of the kernel says beside each build why it is built so; the
/// instructions the note points to are the place that says it at length.
#[test]
fn every_build_of_the_kernel_says_why_it_is_built_so() {
    let mut bad = Vec::new();
    for Text { path, text } in texts().into_iter().filter(|t| t.path != "packaging/README.md") {
        let configured = text.matches(BUILDS).count();
        let said = text.matches(NOTE).count();
        if said < configured {
            bad.push(format!("{path}: {configured} build(s) of the kernel, {said} with the note"));
        }
    }
    assert!(NOTE.contains(&version()), "the note names another version than the bridge is written against");
    assert!(bad.is_empty(), "a build of the kernel does not say why it is built so:\n  {}", bad.join("\n  "));
}

/// The reading of versions sees what it is for: the tag, the folder, the key of a cache and a lower bound are read,
/// a version of another program and a number inside a longer one are not.
#[test]
fn the_versions_are_read_where_they_are_written() {
    let text = "V8_0_1-qymcad-1.tar.gz OCCT-7_8_1 occt-7.9.3-msvc OCCT 7.8+ glibc 2.35 rust 1.88 17.7.1 page 7. 28.0.1";
    assert_eq!(versions_named(text), ["8.0.1", "7.8.1", "7.9.3", "7.8+"]);
}

/// Every tracked file that configures a build of the kernel - it switches the Draw module off, as each of them does -
/// must keep the exceptions on as many times as it configures one.
#[test]
fn every_build_of_the_kernel_keeps_its_exceptions() {
    let mut builds = 0;
    let mut bad = Vec::new();
    for Text { path, text } in texts() {
        let configured = text.matches(BUILDS).count();
        if configured == 0 {
            continue;
        }
        builds += configured;
        let kept = text.matches(FLAG).count();
        if kept != configured {
            bad.push(format!("{path}: {configured} build(s) of the kernel, {kept} with {FLAG}"));
        }
    }
    assert!(
        builds >= 4,
        "the builds of the kernel were not found: {builds} (the Linux image, two jobs of the release, the CI setup)"
    );
    assert!(bad.is_empty(), "a kernel built with its checks compiled out:\n  {}", bad.join("\n  "));
}
