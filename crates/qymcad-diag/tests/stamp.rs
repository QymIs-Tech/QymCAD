//! The build line and the block of facts over every kind of build and every moment of a start: a release names its
//! tag and a build between releases its manifest version, the commit and the modified tree are said exactly when they
//! are so, the crash report opens with the same line; and the block written before a window exists says so, each
//! fact on one line, written once, filled in as the start learns it.

use qymcad_diag::{
    AdapterOffer, BuildStamp, CommitStamp, CrashCause, CrashReport, DeviceKind, DiagnosticBlock, DocumentPaths, Draws,
    GraphicsPlan, HomeMask, OsLine, PlannedAdapter, ReportFacts, Trail, Tree, WindowSize,
};
use qymcad_home::UnixSecs;
use qymcad_phrase::LanguageCode;
use qymcad_settings::{Backend, GraphicsStep, Samples};

#[path = "stamp/stamp_more.rs"]
mod stamp_more;

/// Every kind of build: release or not, x commit with a date, without, none, x clean or modified tree.
fn stamps() -> Vec<BuildStamp> {
    let mut stamps = Vec::new();
    for release in [Some("v0.2.0-dev.20260920".to_owned()), None] {
        for commit in [
            Some(CommitStamp { hash: "a8f629971".to_owned(), date: Some("2026-09-20".to_owned()) }),
            Some(CommitStamp { hash: "a8f629971".to_owned(), date: None }),
            None,
        ] {
            for tree in [Tree::Committed, Tree::Modified] {
                stamps.push(BuildStamp {
                    version: "0.2.0".to_owned(),
                    commit: commit.clone(),
                    release: release.clone(),
                    tree,
                });
            }
        }
    }
    stamps
}

#[test]
fn every_kind_of_build_names_its_release_or_version_its_commit_and_its_tree_in_one_line() {
    let mut failures = Vec::new();
    for stamp in stamps() {
        let head = stamp.report_head();
        let name = stamp.release.as_deref().unwrap_or("0.2.0");
        let mut fault = |what: &str| failures.push(format!("{stamp:?}: {what}: {head:?}"));
        if !head.starts_with(&format!("QymCAD {name}")) {
            fault("does not open with the release tag, or the version of a build between releases");
        }
        if stamp.release.is_some() && head.contains("QymCAD 0.2.0") {
            fault("a release is named by its manifest version");
        }
        if head.contains("a8f629971") != stamp.commit.is_some() {
            fault("the commit is said when it is not, or not when it is");
        }
        let dated = stamp.commit.as_ref().is_some_and(|commit| commit.date.is_some());
        if head.contains("2026-09-20") != dated {
            fault("the commit date is said when it is not, or not when it is");
        }
        if head.contains("built without git") != stamp.commit.is_none() {
            fault("a build without git is not said as one");
        }
        if head.ends_with("MODIFIED") != (stamp.tree == Tree::Modified) {
            fault("the modified tree is said when it is not, or not when it is");
        }
        if head.lines().count() != 1 {
            fault("more than one line");
        }
        let report = CrashReport::compose(&ReportFacts {
            block: DiagnosticBlock::new(stamp.clone(), OsLine::new("Testix 1")),
            cause: CrashCause::FailedStart { reason: "no window".to_owned() },
            trail: Trail::default(),
            documents: DocumentPaths { document: None, autosave: None },
            at: UnixSecs(1_800_000_000),
            mask: HomeMask::new("/home/someone"),
        })
        .0;
        if !report.starts_with(&head) || report.matches(&head).count() != 1 {
            fault("the report does not open with the build line once");
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A moment of a start and the lines the block must hold then.
struct Moment {
    why: &'static str,
    graphics: &'static str,
    window: bool,
    language: &'static str,
}

#[test]
fn the_block_says_what_the_start_knows_at_every_moment_each_fact_on_one_line_written_once() {
    let mut block = DiagnosticBlock::new(stamps().swap_remove(0), OsLine::new("Testix 1 (linux x86_64)"));
    let offer = AdapterOffer {
        name: "Card".to_owned(),
        kind: DeviceKind::Discrete,
        backend: Backend::Vulkan,
        draws: Draws::Yes,
        samples: [Samples::Off, Samples::Four].into_iter().collect(),
    };
    let moments = [
        Moment {
            why: "before a window",
            graphics: "Graphics: (the window has not started)",
            window: false,
            language: "und",
        },
        Moment {
            why: "words chosen",
            graphics: "Graphics: (the window has not started)",
            window: false,
            language: "ru",
        },
        Moment { why: "nothing offered", graphics: "Graphics: none offered", window: false, language: "ru" },
        Moment {
            why: "a card planned",
            graphics: "Graphics: Vulkan, Card (Discrete), 4 sample(s)",
            window: false,
            language: "ru",
        },
        Moment {
            why: "the first frame",
            graphics: "Graphics: Vulkan, Card (Discrete), 4 sample(s)",
            window: true,
            language: "ru",
        },
    ];
    let mut failures = Vec::new();
    for (n, moment) in moments.iter().enumerate() {
        match n {
            1 => block.language = LanguageCode::parse("ru"),
            2 => {
                block.graphics = Some(GraphicsPlan {
                    adapter: PlannedAdapter::NoneOffered,
                    samples: Samples::Off,
                    step: GraphicsStep::AsChosen,
                });
            }
            3 => {
                block.offers = vec![offer.clone()];
                block.graphics = Some(GraphicsPlan {
                    adapter: PlannedAdapter::Offer(offer.clone()),
                    samples: Samples::Four,
                    step: GraphicsStep::AsChosen,
                });
            }
            4 => block.window = Some(WindowSize { width: 1280, height: 800, scale: 1.5 }),
            _ => {}
        }
        let text = block.text();
        let mut fault = |what: String| failures.push(format!("{}: {what}:\n{text}", moment.why));
        for once in ["QymCAD ", "System: ", "Graphics: ", "Language: "] {
            if text.matches(once).count() != 1 {
                fault(format!("{once:?} is not written exactly once"));
            }
        }
        if !text.lines().any(|line| line.starts_with(moment.graphics)) {
            fault(format!("no line {:?}", moment.graphics));
        }
        if text.contains("Window: ") != moment.window {
            fault("the window is said before it exists, or not after".to_owned());
        }
        if !text.contains(&format!("Language: {}\n", moment.language)) {
            fault(format!("the language is not {}", moment.language));
        }
        if text.contains("Adapters offered: ") != (n >= 3) {
            fault("the adapters are said when none were offered, or not when they were".to_owned());
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
