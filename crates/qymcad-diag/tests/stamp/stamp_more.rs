//! The build line and the block, the cases `tests/stamp.rs` does not hold: the line a person copies, to the
//! character, for a release, a build between releases, a commit without a date and a build without git, never with a
//! path in it; this binary names itself and, built inside a repository, its commit; the build script stamps the tag
//! and rebuilds when it changes; and the block of this machine names the canvas, the adapter, every adapter offered
//! and drawing on the processor, and no home folder.
//!
//! A module of `tests/stamp.rs` (`#[path = "stamp/stamp_more.rs"] mod stamp_more;`).

use std::path::Path;

use qymcad_diag::{
    AdapterOffer, BuildStamp, CommitStamp, DeviceKind, DiagnosticBlock, Draws, GraphicsPlan, OsLine, PlannedAdapter,
    Tree, WindowSize,
};
use qymcad_settings::{Backend, GraphicsStep, Samples};

/// A stamp and the line a person copies from it.
struct LineRow {
    why: &'static str,
    stamp: BuildStamp,
    line: &'static str,
}

fn stamp(release: Option<&str>, commit: Option<CommitStamp>, tree: Tree) -> BuildStamp {
    BuildStamp { version: "0.1.0".to_owned(), commit, release: release.map(str::to_owned), tree }
}

fn commit(date: Option<&str>) -> CommitStamp {
    CommitStamp { hash: "a8f62997".to_owned(), date: date.map(str::to_owned) }
}

#[test]
fn the_line_names_the_release_or_the_version_with_its_commit_and_carries_no_path() {
    let rows = [
        LineRow {
            why: "a release names its tag",
            stamp: stamp(Some("v0.2.0-dev.20260920"), Some(commit(Some("2026-09-20"))), Tree::Committed),
            line: "v0.2.0-dev.20260920 (a8f62997, 2026-09-20)",
        },
        LineRow {
            why: "a build between releases names the manifest",
            stamp: stamp(None, Some(commit(Some("2026-09-20"))), Tree::Committed),
            line: "0.1.0 (a8f62997, 2026-09-20)",
        },
        LineRow {
            why: "a commit without a date, over edits: the mark of edits is the window's words, not the line's",
            stamp: stamp(None, Some(commit(None)), Tree::Modified),
            line: "0.1.0 (a8f62997)",
        },
        LineRow {
            why: "built without git: the head alone, no empty brackets",
            stamp: stamp(None, None, Tree::Committed),
            line: "0.1.0",
        },
    ];
    let mut failures = Vec::new();
    for row in &rows {
        let line = row.stamp.line();
        if line != row.line {
            failures.push(format!("{}: {line:?}, want {:?}", row.why, row.line));
        }
        if line.contains('/') || line.contains('\\') {
            failures.push(format!("{}: a path in the line {line:?}", row.why));
        }
    }
    assert_ne!(rows[0].stamp.line(), rows[1].stamp.line(), "a release and a build of the same commit look the same");
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn this_build_names_itself_and_inside_a_repository_its_commit() {
    let build = BuildStamp::of_this_build();
    assert!(!build.version.is_empty(), "the version from the manifest is empty");
    let line = build.line();
    assert!(line.starts_with(build.head()), "the line does not start with what the build calls itself: {line:?}");
    assert!(!line.contains('/') && !line.contains('\\'), "the line carries a path: {line:?}");
    // crates/qymcad-diag -> the root of the repository two folders up; `.git` is a file in a worktree
    let in_a_repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.git").exists();
    if in_a_repo {
        let hash = build.commit.map(|commit| commit.hash).unwrap_or_default();
        assert!(hash.len() >= 7, "built inside a repository and the commit is not in the line: {line:?}");
        assert!(hash.chars().all(|c| c.is_ascii_hexdigit()), "the commit is not a hash: {hash:?}");
    }
}

#[test]
fn the_build_script_stamps_the_release_tag_and_rebuilds_when_it_changes() {
    let script = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("build.rs")).unwrap();
    for needle in ["rustc-env=QYMCAD_RELEASE", "env::var(\"QYMCAD_VERSION\")", "rerun-if-env-changed=QYMCAD_VERSION"] {
        assert!(script.contains(needle), "build.rs lost {needle:?}: a tagged build would say no tag, or the last one");
    }
}

fn adapter(name: &str, kind: DeviceKind, backend: Backend) -> AdapterOffer {
    AdapterOffer {
        name: name.to_owned(),
        kind,
        backend,
        draws: Draws::Yes,
        samples: [Samples::Off, Samples::Four].into_iter().collect(),
    }
}

fn planned(offer: AdapterOffer) -> GraphicsPlan {
    GraphicsPlan { adapter: PlannedAdapter::Offer(offer), samples: Samples::Off, step: GraphicsStep::AsChosen }
}

#[test]
fn the_block_of_this_machine_names_the_canvas_the_adapters_and_the_processor_and_no_home() {
    let build = BuildStamp::of_this_build();
    let mut block = DiagnosticBlock::new(build.clone(), OsLine::of_this_machine());
    block.graphics = Some(planned(adapter("NVIDIA GeForce RTX 3060", DeviceKind::Discrete, Backend::Vulkan)));
    block.window = Some(WindowSize { width: 1280, height: 800, scale: 1.5 });
    let card = block.text();
    let mut failures = Vec::new();
    for needle in [
        "QymCAD ",
        build.head(),
        "System: ",
        "Graphics: Vulkan, NVIDIA GeForce RTX 3060 (Discrete)",
        "Window: 1280x800 at 1.50x",
        "Language: ",
    ] {
        if !card.contains(needle) {
            failures.push(format!("the block of a card lacks {needle:?}"));
        }
    }
    if !card.starts_with("QymCAD ") {
        failures.push("the block does not open with the program".to_owned());
    }
    if card.contains("Drawing on the processor") {
        failures.push("a card is said to be the processor".to_owned());
    }
    let llvmpipe = adapter("llvmpipe (LLVM 19.1.7, 256 bits)", DeviceKind::Cpu, Backend::Vulkan);
    block.offers = vec![llvmpipe.clone(), adapter("softpipe", DeviceKind::Other, Backend::Gl)];
    block.graphics = Some(planned(llvmpipe));
    let processor = block.text();
    for needle in ["Adapters offered: ", "llvmpipe", "softpipe", "Drawing on the processor: llvmpipe"] {
        if !processor.contains(needle) {
            failures.push(format!("the block of a machine drawing on the processor lacks {needle:?}"));
        }
    }
    // The block goes into a public tracker: a home folder carries the name of whoever ran the program.
    if let Ok(home) = std::env::var("HOME")
        && home.len() > 1
        && (card.contains(&home) || processor.contains(&home))
    {
        failures.push(format!("the block carries the home folder {home}"));
    }
    assert!(failures.is_empty(), "{failures:#?}\n{card}\n{processor}");
}
