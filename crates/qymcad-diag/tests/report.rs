//! Reports and the problem form: the shape of a report (home masked, the system once, every section), names that do
//! not collide, a report shown once, the issue address within its budget, and the gathered folder.

use std::path::PathBuf;

use qymcad_diag::{
    Attachment, BuildStamp, CommitStamp, CrashCause, CrashReport, DiagnosticBlock, DocumentPaths, HomeMask,
    JournalEvent, OperationName, OsLine, ProblemDraft, ReportFacts, ReportSources, Trail, Tree, UrlBudget,
    collect_report, issue_url,
};
use qymcad_home::{Home, UnixSecs};

#[path = "report/report_more.rs"]
mod report_more;

fn home(name: &str) -> Home {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("qymcad-checks")
        .join(format!("report-{name}-{}", std::process::id()));
    let _fresh = std::fs::remove_dir_all(&root);
    Home::under(root)
}

fn block() -> DiagnosticBlock {
    let build = BuildStamp {
        version: "0.2.0".to_owned(),
        commit: Some(CommitStamp { hash: "a8f629971".to_owned(), date: Some("2026-09-20".to_owned()) }),
        release: Some("v0.2.0-dev.20260920".to_owned()),
        tree: Tree::Committed,
    };
    DiagnosticBlock::new(build, OsLine::new("Testix 1 (linux x86_64)"))
}

fn facts(cause: CrashCause) -> ReportFacts {
    let mut trail = Trail::default();
    for name in ["op-extrude", "op-extrude", "op-fillet"] {
        trail.push(OperationName(name.to_owned()));
    }
    ReportFacts {
        block: block(),
        cause,
        trail,
        documents: DocumentPaths { document: Some(PathBuf::from("/home/someone/parts/bracket.qcad")), autosave: None },
        at: UnixSecs(1_800_000_000),
        mask: HomeMask::new("/home/someone"),
    }
}

#[test]
fn a_report_answers_the_questions_of_a_crash_and_names_no_person() {
    let text = CrashReport::compose(&facts(CrashCause::Panic {
        message: "a wall fell over in /home/someone/x".to_owned(),
        place: Some("src/a.rs:1:2".to_owned()),
        backtrace: "0: main at /home/someone/src/main.rs".to_owned(),
    }))
    .0;
    assert!(text.starts_with("QymCAD v0.2.0-dev.20260920 (a8f629971, 2026-09-20)"), "{text}");
    assert_eq!(text.matches("Testix").count(), 1, "the system is written more than once:\n{text}");
    for needle in
        ["System: ", "Graphics: ", "Time: 2027-01-15T08:00:00Z", "Panic: a wall fell over", "At: src/a.rs:1:2"]
    {
        assert!(text.contains(needle), "missing {needle:?}:\n{text}");
    }
    assert!(text.contains("~/parts/bracket.qcad"), "the document path was lost, not masked:\n{text}");
    assert!(!text.contains("/home/someone"), "a home folder reached the report:\n{text}");
    let extrude = text.find("- op-extrude").unwrap();
    let fillet = text.find("- op-fillet").unwrap();
    assert!(extrude < fillet, "the trail is out of order");
    assert_eq!(text.matches("- op-extrude").count(), 1, "a repeated operation filled the trail");
    assert!(text.contains("Backtrace:"));
}

#[test]
fn a_silent_death_carries_its_journal_last_line_last() {
    let last = vec![JournalEvent::FirstFrame, JournalEvent::Operation { name: OperationName("op-cut".to_owned()) }];
    let text = CrashReport::compose(&facts(CrashCause::StoppedWithoutAWord { last })).0;
    assert!(text.contains("Stopped without a word"));
    let frame = text.find("the first frame is drawn").unwrap();
    let cut = text.find("operation: op-cut").unwrap();
    assert!(frame < cut, "the journal is out of order:\n{text}");
}

#[test]
fn two_reports_in_one_second_get_two_files_and_each_is_shown_once() {
    let home = home("names");
    let first = CrashReport::write(&home, &facts(CrashCause::FailedStart { reason: "no adapter".to_owned() })).unwrap();
    let second = CrashReport::write(&home, &facts(CrashCause::DeviceLost { reason: "reset".to_owned() })).unwrap();
    assert_ne!(first.file, second.file, "two reports of one second shared a name");
    assert_eq!(CrashReport::unseen(&home).len(), 2);
    let seen = first.mark_seen().unwrap();
    assert!(seen.file.exists(), "marking a report seen deleted it");
    assert_eq!(CrashReport::unseen(&home), vec![second], "a shown report is offered again");
}

#[test]
fn the_issue_address_fits_its_budget_and_keeps_its_head() {
    let mut draft = ProblemDraft {
        what: "Скругление не берёт ребро\nподробности".repeat(400),
        ..ProblemDraft::default()
    };
    let budget = UrlBudget::default();
    let url = issue_url(&draft, &block(), budget).0;
    assert!(url.starts_with("https://github.com/QymIs-Tech/QymCAD/issues/new?template=bug.yml&title="), "{url}");
    assert!(url.contains("&what-happened="));
    let body = url.split("&what-happened=").nth(1).unwrap();
    assert!(body.len() <= budget.encoded_chars, "the body is over budget: {}", body.len());
    assert!(url.is_ascii(), "an address with raw letters");
    draft.what = "short".to_owned();
    draft.attach.remove(&Attachment::Environment);
    let short = issue_url(&draft, &block(), budget).0;
    assert!(!short.contains("Environment"), "the environment travelled unticked");
}

#[test]
fn a_report_folder_gathers_what_it_can_and_names_the_rest() {
    let home = home("folder");
    let refused = collect_report(&home, &ProblemDraft::default(), &block(), &ReportSources::default());
    assert!(refused.is_err(), "a report with nothing said was gathered");
    let mut draft = ProblemDraft { what: "it broke".to_owned(), ..ProblemDraft::default() };
    draft.attach.insert(Attachment::Document);
    let sources = ReportSources { screenshot: Some(vec![137, 80, 78, 71]), last_crash: None, document: None };
    let gathered = collect_report(&home, &draft, &block(), &sources).unwrap();
    assert!(gathered.folder.join("report.md").exists());
    assert!(gathered.folder.join("environment.txt").exists());
    assert!(gathered.folder.join("screenshot.png").exists());
    assert_eq!(gathered.missing.len(), 2, "the crash and the document were not named as missing");
}
