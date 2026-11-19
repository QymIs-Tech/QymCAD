//! HOW FAR BEHIND THE WORLD THE DEPENDENCIES ARE, said out loud. The guard decides nothing: it puts the gap in front
//! of a person - which package, how many releases behind, what that package does in the program - so whether to raise
//! a version is decided together and deliberately; a version raised quietly and shipped means the trouble reaches
//! people while the one answering for the release knows nothing about it.
//!
//! It reads `tools/deps.toml`, not the network: a check that reaches for the network goes red on a train and is the
//! first one silenced. The snapshot is written by `python3 tools/check_deps.py --refresh`, the notes by a person.

use std::fs;
use std::path::{Path, PathBuf};

/// The releases behind, summed over every direct dependency: a mark held by equality, growth red and slack red - under
/// a ceiling nobody lowers a whole stack ages in silence. 22 at the first count of the new architecture: `usvg` 5
/// (0.45 -> 0.50), `egui`, `eframe` and `egui_extras` 2 each (0.35 -> 0.37: `egui-phosphor` and `egui_dock` hold
/// them), and one each for `zip`, `wgpu`, `syn`, `signal-hook`, `sha2`, `rfd`, `quick-xml`, `pollster`, `num-dual` and
/// `egui_dock`.
const MARK: usize = 22;

/// The root of the repository.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// One version of a package one manifest declares.
struct Declaration {
    /// The folder of the manifest: a crate, or the repository for the workspace's own.
    manifest: String,
    name: String,
    version: String,
}

/// What the snapshot holds of a package: the latest release and what it does here.
struct Snapshot {
    name: String,
    latest: String,
    what: String,
}

/// A direct dependency, the version declared, the latest release and the note.
struct Dependency {
    name: String,
    declared: String,
    latest: String,
    what: String,
}

/// Every manifest of the workspace: its own, then every crate's and every example's, by name.
fn manifests() -> Vec<PathBuf> {
    let mut out = vec![root().join("Cargo.toml")];
    for folder in ["crates", "examples"] {
        let Ok(entries) = fs::read_dir(root().join(folder)) else { continue };
        let mut found: Vec<PathBuf> =
            entries.flatten().map(|e| e.path().join("Cargo.toml")).filter(|p| p.is_file()).collect();
        found.sort();
        out.extend(found);
    }
    out
}

/// The version on the right of `name = ...`: `"1.2"` or `{ version = "1.2", ... }`; `None` for a path, a dependency
/// the workspace gives, or a line of no version.
fn version_of(declared: &str) -> Option<String> {
    if declared.contains("path =") || declared.contains("workspace = true") {
        return None;
    }
    let quoted = declared.split_once("version = \"").map(|(_, v)| v).or_else(|| declared.trim().strip_prefix('"'));
    quoted.and_then(|v| v.split('"').next()).map(str::to_owned)
}

/// Every direct dependency line of every manifest, any table whose name ends in `dependencies]`.
fn declarations() -> Vec<Declaration> {
    let mut out = Vec::new();
    for path in manifests() {
        let text = fs::read_to_string(&path).expect("a manifest reads");
        let manifest = path.parent().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned());
        let manifest = manifest.unwrap_or_default();
        let mut in_dependencies = false;
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('[') {
                in_dependencies = line.ends_with("dependencies]");
                continue;
            }
            if !in_dependencies || line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((name, declared)) = line.split_once('=') else { continue };
            if let Some(version) = version_of(declared) {
                let name = name.trim().trim_end_matches(".workspace").to_owned();
                out.push(Declaration { manifest: manifest.clone(), name, version });
            }
        }
    }
    out
}

/// The snapshot of the releases, with what each package does here.
fn snapshot() -> Vec<Snapshot> {
    let text = fs::read_to_string(root().join("tools/deps.toml")).expect("tools/deps.toml reads");
    let mut out: Vec<Snapshot> = Vec::new();
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            out.push(Snapshot { name: name.to_owned(), latest: String::new(), what: String::new() });
        } else if let Some(entry) = out.last_mut() {
            if let Some(v) = line.strip_prefix("latest = \"").and_then(|s| s.strip_suffix('"')) {
                v.clone_into(&mut entry.latest);
            } else if let Some(v) = line.strip_prefix("what = \"").and_then(|s| s.strip_suffix('"')) {
                v.clone_into(&mut entry.what);
            }
        }
    }
    out
}

/// The first and second numbers of a version.
struct Release {
    major: u64,
    minor: u64,
}

impl Release {
    fn of(version: &str) -> Release {
        let mut numbers = version.split(['.', '-']).filter_map(|p| p.trim_start_matches('=').parse::<u64>().ok());
        Release { major: numbers.next().unwrap_or(0), minor: numbers.next().unwrap_or(0) }
    }
}

/// How many releases `dependency` is behind: for a `0.x` version the second number is the release - 0.29 -> 0.36 is
/// seven, as Rust itself reads them.
fn gap(dependency: &Dependency) -> usize {
    let declared = Release::of(&dependency.declared);
    let latest = Release::of(&dependency.latest);
    let behind = if declared.major == 0 && latest.major == 0 {
        latest.minor.saturating_sub(declared.minor)
    } else {
        latest.major.saturating_sub(declared.major)
    };
    usize::try_from(behind).unwrap_or(usize::MAX)
}

/// Every direct dependency once, by the first version declared, with what the snapshot says of it.
fn dependencies() -> Vec<Dependency> {
    let snapshot = snapshot();
    let mut out: Vec<Dependency> = Vec::new();
    for d in declarations() {
        if out.iter().any(|known| known.name == d.name) {
            continue;
        }
        let entry = snapshot.iter().find(|s| s.name == d.name);
        out.push(Dependency {
            latest: entry.map(|s| s.latest.clone()).unwrap_or_default(),
            what: entry.map(|s| s.what.clone()).unwrap_or_default(),
            name: d.name,
            declared: d.version,
        });
    }
    out
}

/// EVERY DIRECT DEPENDENCY IS WATCHED, and every one says what it is for: a package added without a note is one
/// nobody can weigh when the day comes.
#[test]
fn every_direct_dependency_is_in_the_snapshot_with_a_note() {
    let all = dependencies();
    assert!(all.len() > 15, "suspiciously few direct dependencies found: {}", all.len());
    let unknown: Vec<&str> = all.iter().filter(|d| d.latest.is_empty()).map(|d| d.name.as_str()).collect();
    assert!(
        unknown.is_empty(),
        "not in tools/deps.toml: {unknown:?} - run `python3 tools/check_deps.py --refresh` and write what each does"
    );
    let mute: Vec<&str> = all.iter().filter(|d| d.what.is_empty()).map(|d| d.name.as_str()).collect();
    assert!(mute.is_empty(), "no note saying what they do here: {mute:?}");
}

/// THE DISTANCE FROM THE WORLD IS KNOWN: red is no order to upgrade, it says the distance changed and names each
/// package behind with its distance and its job.
#[test]
fn the_releases_behind_stand_at_their_mark() {
    let mut all = dependencies();
    all.sort_by_key(|d| std::cmp::Reverse(gap(d)));
    let total: usize = all.iter().map(gap).sum();
    let mut table = String::new();
    for d in all.iter().filter(|d| gap(d) > 0) {
        let line = format!("  {:>2} behind  {:<20} {} -> {}  ({})\n", gap(d), d.name, d.declared, d.latest, d.what);
        table.push_str(&line);
    }
    assert!(
        total <= MARK,
        "{total} releases behind against a mark of {MARK}: a reason to talk, not to upgrade\n{table}"
    );
    assert_eq!(total, MARK, "{total} releases behind now: set MARK to it, slack is as bad as growth\n{table}");
}

/// ONE PACKAGE, ONE VERSION across every manifest: two versions of one package compile both copies and all the older
/// one pulls in.
#[test]
fn one_package_is_declared_at_one_version() {
    let all = declarations();
    let mut split: Vec<String> = Vec::new();
    for d in &all {
        if split.iter().any(|s| s.starts_with(&format!("{}:", d.name))) {
            continue;
        }
        let same: Vec<&Declaration> = all.iter().filter(|o| o.name == d.name).collect();
        if same.iter().all(|o| o.version == d.version) {
            continue;
        }
        let places: Vec<String> = same.iter().map(|o| format!("{} in {}", o.version, o.manifest)).collect();
        split.push(format!("{}: {}", d.name, places.join(", ")));
    }
    assert!(split.is_empty(), "one package at several versions, several copies compiled:\n  {}", split.join("\n  "));
}
