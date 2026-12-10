//! The record of the site and what it means: parse table, comparison by the date in a tag, the unfit mark, the rule of
//! when to ask, the install table and the signature.

use std::path::PathBuf;

use qymcad_home::{Platform, UnixSecs};
use qymcad_phrase::{MessageKey, Said};
use qymcad_settings::{Choice, UpdateEvery};
use qymcad_update::{
    AnswerFault, CheckClock, Due, Fetch, FetchFailure, Fitness, HttpFetch, Install, InstallFacts, ReleaseTag, Sandbox,
    UserAgent, due, parse,
};

fn tag(text: &str) -> ReleaseTag {
    ReleaseTag::new(text)
}

#[test]
fn absent_null_and_empty_fields_are_one_case() {
    let full = parse(
        r#"{"latest":"v0.2.0-dev.20260920","url":"https://example.invalid/r","published":"2026-09-20",
            "notes":"fixes","notice":"read this","broken_below":"v0.1.0-dev.20260901"}"#,
    )
    .unwrap();
    assert_eq!(full.latest, tag("v0.2.0-dev.20260920"));
    assert_eq!(full.notice.as_deref(), Some("read this"));
    let bare = parse(r#"{"latest":"v0.2.0-dev.20260920","url":"https://example.invalid/r"}"#).unwrap();
    let nulls = parse(r#"{"latest":"v0.2.0-dev.20260920","url":"https://example.invalid/r","notes":null}"#).unwrap();
    let blank = parse(r#"{"latest":" v0.2.0-dev.20260920 ","url":"https://example.invalid/r","notes":"  "}"#).unwrap();
    assert_eq!(bare, nulls);
    assert_eq!(bare, blank);
    assert_eq!(bare.notes, None);
    // every optional field absent, null, empty and blank reads as the bare record
    let head = r#""latest":"v0.2.0-dev.20260920","url":"https://example.invalid/r""#;
    let rows = [
        format!(r#"{{{head},"notes":null,"notice":null,"broken_below":null,"published":null}}"#),
        format!(r#"{{{head},"notes":"","notice":"","broken_below":"","published":""}}"#),
        format!(r#"{{{head},"notes":"   ","notice":"   ","broken_below":" ","published":"  "}}"#),
    ];
    let faults: Vec<String> = rows.iter().filter(|body| parse(body).as_ref() != Ok(&bare)).cloned().collect();
    assert!(faults.is_empty(), "an empty field reached the record:\n{}", faults.join("\n"));
    assert_eq!(bare.published, None);
}

/// A body and how it must be refused.
struct Refused {
    body: &'static str,
    fault: AnswerFault,
}

#[test]
fn what_is_not_the_record_is_refused() {
    let rows = [
        Refused { body: "<!doctype html><title>500</title>", fault: AnswerFault::NotJson },
        Refused { body: "", fault: AnswerFault::NotJson },
        Refused { body: "[1,2,3]", fault: AnswerFault::NotJson },
        Refused { body: r#"{"url":"https://example.invalid/r"}"#, fault: AnswerFault::NoTag },
        Refused { body: r#"{"latest":"","url":"https://example.invalid/r"}"#, fault: AnswerFault::NoTag },
        Refused { body: r#"{"latest":"v0.2.0-dev.20260920"}"#, fault: AnswerFault::NoPage },
        // what a web server answers on a bad day: a proxy's own text, a captive network's login form, a bare value
        Refused { body: "502 Bad Gateway", fault: AnswerFault::NotJson },
        Refused {
            body: r#"<html><body><form action="/login"><input name="user"><input name="pass"></form></body></html>"#,
            fault: AnswerFault::NotJson,
        },
        Refused { body: r#""v0.2.0-dev.20260920""#, fault: AnswerFault::NotJson },
        Refused { body: "null", fault: AnswerFault::NotJson },
        Refused { body: "20260920", fault: AnswerFault::NotJson },
        Refused { body: r#"{"latest":null,"url":"https://example.invalid/r"}"#, fault: AnswerFault::NoTag },
        Refused { body: r#"{"latest":20260920,"url":"https://example.invalid/r"}"#, fault: AnswerFault::NoTag },
        Refused { body: r#"{"latest":"v0.2.0-dev.20260920","url":"   "}"#, fault: AnswerFault::NoPage },
    ];
    for row in rows {
        assert_eq!(parse(row.body), Err(row.fault), "{}", row.body);
    }
}

/// Two tags and whether the first is newer.
struct Pair {
    theirs: &'static str,
    ours: &'static str,
    newer: bool,
}

#[test]
fn the_date_in_the_tag_decides_what_is_newer() {
    let rows = [
        Pair { theirs: "v0.1.0-dev.20260909", ours: "v0.1.0-dev.20260828", newer: true },
        Pair { theirs: "v0.1.0-dev.20260828", ours: "v0.1.0-dev.20260909", newer: false },
        Pair { theirs: "v0.1.0-dev.20260828", ours: "v0.1.0-dev.20260828", newer: false },
        Pair { theirs: "v0.2.0-beta.20261001", ours: "v0.1.0-dev.20260909", newer: true },
        Pair { theirs: "v0.2.0", ours: "v0.1.0-dev.20260909", newer: false },
        Pair { theirs: "v0.1.0-dev.20260909", ours: "0.1.0", newer: false },
        Pair { theirs: "nonsense", ours: "v0.1.0-dev.20260909", newer: false },
        Pair { theirs: "v0.1.0-dev.2026092", ours: "v0.1.0-dev.20200101", newer: false },
        // a channel renamed still compares by its date
        Pair { theirs: "v0.2.0-alpha.20260910", ours: "v0.1.0-dev.20260909", newer: true },
        Pair { theirs: "v0.1.0-dev.20260909", ours: "v0.2.0-alpha.20260910", newer: false },
    ];
    for row in rows {
        assert_eq!(tag(row.theirs).is_newer_than(&tag(row.ours)), row.newer, "{} over {}", row.theirs, row.ours);
    }
    assert_eq!(tag("v0.1.0-dev.20260920").date(), Some(20_260_920));
    assert_eq!(tag("v0.1.0").date(), None);
    assert_eq!(tag("v0.1.0-dev.2026092").date(), None, "seven digits were read as a date");
}

#[test]
fn a_release_can_be_declared_unfit() {
    let with_mark = |mark: Option<&str>| {
        let mut latest = parse(r#"{"latest":"v0.2.0-dev.20261001","url":"https://example.invalid/r"}"#).unwrap();
        latest.broken_below = mark.map(tag);
        latest
    };
    assert_eq!(with_mark(Some("v0.1.0-dev.20260901")).fitness_of(&tag("v0.1.0-dev.20260828")), Fitness::Unfit);
    assert_eq!(with_mark(Some("v0.1.0-dev.20260901")).fitness_of(&tag("v0.1.0-dev.20260902")), Fitness::Fit);
    assert_eq!(with_mark(None).fitness_of(&tag("v0.1.0-dev.20260828")), Fitness::Fit);
    assert_eq!(with_mark(Some("")).fitness_of(&tag("v0.1.0-dev.20260828")), Fitness::Fit);
    assert_eq!(with_mark(Some("v0.1.0-dev.20260901")).fitness_of(&tag("0.1.0")), Fitness::Fit);
}

/// A choice, the clock, and the verdict.
struct When {
    every: UpdateEvery,
    last: Option<u64>,
    now: u64,
    due: Due,
}

#[test]
fn the_rule_of_when_to_ask_holds_for_every_choice_and_a_clock_gone_back() {
    const DAY: u64 = 86_400;
    const NOW: u64 = 1_800_000_000;
    let rows = [
        When { every: UpdateEvery::AtStart, last: Some(NOW), now: NOW, due: Due::Now },
        When { every: UpdateEvery::Daily, last: None, now: NOW, due: Due::Now },
        When { every: UpdateEvery::Daily, last: Some(NOW - DAY + 1), now: NOW, due: Due::Later },
        When { every: UpdateEvery::Daily, last: Some(NOW - DAY), now: NOW, due: Due::Now },
        When { every: UpdateEvery::Weekly, last: Some(NOW - 6 * DAY), now: NOW, due: Due::Later },
        When { every: UpdateEvery::Weekly, last: Some(NOW - 7 * DAY), now: NOW, due: Due::Now },
        When { every: UpdateEvery::Monthly, last: Some(NOW - 29 * DAY), now: NOW, due: Due::Later },
        When { every: UpdateEvery::Monthly, last: Some(NOW - 30 * DAY), now: NOW, due: Due::Now },
        When { every: UpdateEvery::Never, last: None, now: NOW, due: Due::Later },
        // the clock went back: a "last" in the future asks now rather than never again
        When { every: UpdateEvery::Monthly, last: Some(NOW + DAY), now: NOW, due: Due::Now },
    ];
    for row in rows {
        let clock = CheckClock { last_checked: row.last.map(UnixSecs), now: UnixSecs(row.now) };
        assert_eq!(due(row.every, clock), row.due, "{:?} {:?}", row.every, row.last);
    }
}

/// Facts of an environment and the install they mean.
struct Facts {
    appimage: Option<&'static str>,
    sandbox: Sandbox,
    exe: Option<&'static str>,
    os: Platform,
    install: Install,
}

#[test]
fn the_install_is_told_from_what_is_there() {
    let rows = [
        Facts {
            appimage: Some("/x/a.AppImage"),
            sandbox: Sandbox::Flatpak,
            exe: None,
            os: Platform::Linux,
            install: Install::Flatpak,
        },
        Facts {
            appimage: Some("/media/a.AppImage"),
            sandbox: Sandbox::Plain,
            exe: Some("/tmp/.mount/usr/bin/q"),
            os: Platform::Linux,
            install: Install::AppImage,
        },
        Facts {
            appimage: Some(""),
            sandbox: Sandbox::Plain,
            exe: Some("/media/apps/q"),
            os: Platform::Linux,
            install: Install::Portable,
        },
        Facts {
            appimage: None,
            sandbox: Sandbox::Plain,
            exe: Some("/usr/bin/q"),
            os: Platform::Linux,
            install: Install::System,
        },
        Facts {
            appimage: None,
            sandbox: Sandbox::Plain,
            exe: Some("/opt/q/q"),
            os: Platform::Linux,
            install: Install::System,
        },
        Facts {
            appimage: None,
            sandbox: Sandbox::Plain,
            exe: Some("C:\\Program Files\\Q\\q.exe"),
            os: Platform::Windows,
            install: Install::Msi,
        },
        Facts {
            appimage: None,
            sandbox: Sandbox::Plain,
            exe: Some("D:\\Downloads\\q\\q.exe"),
            os: Platform::Windows,
            install: Install::Portable,
        },
        Facts {
            appimage: None,
            sandbox: Sandbox::Plain,
            exe: Some("/Applications/Q.app/Contents/MacOS/q"),
            os: Platform::Mac,
            install: Install::App,
        },
        Facts { appimage: None, sandbox: Sandbox::Plain, exe: None, os: Platform::Linux, install: Install::Portable },
        // the sandbox alone, the sandbox over an AppImage, a Linux program outside /usr and /opt
        Facts { appimage: None, sandbox: Sandbox::Flatpak, exe: None, os: Platform::Linux, install: Install::Flatpak },
        Facts {
            appimage: Some("/x/QymCAD.AppImage"),
            sandbox: Sandbox::Flatpak,
            exe: Some("/app/bin/qymcad"),
            os: Platform::Linux,
            install: Install::Flatpak,
        },
        Facts {
            appimage: None,
            sandbox: Sandbox::Plain,
            exe: Some("/media/apps/Downloads/qymcad"),
            os: Platform::Linux,
            install: Install::Portable,
        },
    ];
    for row in rows {
        let facts = InstallFacts {
            appimage: row.appimage.map(str::to_owned),
            sandbox: row.sandbox,
            exe: row.exe.map(PathBuf::from),
            os: row.os,
        };
        assert_eq!(Install::from_facts(&facts), row.install, "{:?}", row.exe);
    }
    assert_eq!(Install::ALL.iter().filter(|kind| kind.may_ask()).count(), 5, "who may ask changed");
    assert!(!Install::Flatpak.may_ask());
}

#[test]
fn the_signature_reads_the_same_every_time() {
    for kind in Install::ALL {
        let agent = UserAgent::new(&tag("v0.2.0-dev.20260920"), *kind);
        let text = agent.as_str();
        assert!(text.starts_with("QymCAD/v0.2.0-dev.20260920 ("), "{text}");
        assert!(text.ends_with(&format!("; {})", kind.word())), "{text}");
        assert!(text.is_ascii() && !text.contains("  "), "{text}");
    }
}

#[test]
fn every_fetch_failure_is_said_with_its_key() {
    let all = [
        FetchFailure::Timeout,
        FetchFailure::TooBig,
        FetchFailure::NotOurRecord,
        FetchFailure::Http { status: 500 },
        FetchFailure::Unreachable,
        FetchFailure::NotInThisInstall,
        FetchFailure::NoThread,
    ];
    for failure in all {
        assert_eq!(failure.phrase().key, MessageKey::Builtin(failure.key()), "{failure:?}");
    }
    for every in <UpdateEvery as Choice>::ALL {
        assert!(every.label().as_str().starts_with("settings-updates-"));
    }
}

/// The facts of this process are the ones its environment holds, so the kind of install is read and never guessed.
#[test]
fn the_facts_of_this_process_are_read_from_its_environment() {
    let facts = InstallFacts::of_this_process();
    assert_eq!(facts.appimage, std::env::var("APPIMAGE").ok());
    assert_eq!(facts.exe, std::env::current_exe().ok());
    assert_eq!(facts.os, Platform::current());
    let in_flatpak = std::path::Path::new("/.flatpak-info").exists();
    assert_eq!(facts.sandbox == Sandbox::Flatpak, in_flatpak);
}

/// THE SITE ANSWERS WHAT THE RECORD PROMISES, asked over the network as a copy handed out asks it: the record parses,
/// its release carries a date and is newer than an ancient build, and its page is an https address. The record is
/// filled in by a person through a form, and the names of its fields are a contract between that form and the parser:
/// a field renamed there is no error here - it is a program that stops noticing releases. Run by hand:
/// `cargo test -p qymcad-update --test answers -- --ignored`.
#[test]
#[ignore = "asks cad.qymis.tech over the network; run by hand"]
fn the_site_answers_what_the_record_promises() {
    let ancient = tag("v0.0.0-dev.20200101");
    let body = HttpFetch.latest(&UserAgent::new(&ancient, Install::Portable)).expect("the site answers");
    let latest = parse(&body).expect("the answer is our record");
    println!("latest={} url={} published={:?}", latest.latest.as_str(), latest.url, latest.published);
    assert!(latest.latest.date().is_some(), "the release carries no date: {}", latest.latest.as_str());
    assert!(latest.latest.is_newer_than(&ancient), "the release is not newer than an ancient build");
    assert!(latest.url.starts_with("https://"), "the page is no https address: {}", latest.url);
}
