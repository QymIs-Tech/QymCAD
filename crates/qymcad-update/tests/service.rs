//! The service with a fetcher that needs no network: each answer becomes its outcome, an ask while asking starts no
//! second thread, a tick never waits, and an install that cannot ask says so.

use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};

use qymcad_update::{
    Asked, Fetch, FetchFailure, Fitness, Install, ReleaseTag, UpdateOutcome, UpdateService, UserAgent,
};

/// A fetcher that answers what it was given, after the test lets it.
struct Canned {
    body: Result<String, FetchFailure>,
    gate: Mutex<Receiver<()>>,
}

impl Fetch for Canned {
    fn latest(&self, _agent: &UserAgent) -> Result<String, FetchFailure> {
        let _released = self.gate.lock().unwrap().recv();
        self.body.clone()
    }
}

/// A service and the switch that lets its fetcher answer.
struct Rig {
    service: UpdateService,
    open: Sender<()>,
}

fn rig(body: Result<String, FetchFailure>, install: Install) -> Rig {
    let (open, gate) = channel();
    Rig { service: UpdateService::new(Box::new(Canned { body, gate: Mutex::new(gate) }), install), open }
}

/// Tick until the answer arrives; the thread is let go only once, so the loop ends.
fn settled(service: &mut UpdateService) -> UpdateOutcome {
    loop {
        let outcome = service.tick();
        if outcome != UpdateOutcome::Asking {
            return outcome;
        }
        std::thread::yield_now();
    }
}

const OURS: &str = "v0.1.0-dev.20260828";
const RECORD: &str =
    r#"{"latest":"v0.2.0-dev.20260920","url":"https://example.invalid/r","broken_below":"v0.1.0-dev.20260901"}"#;

#[test]
fn each_answer_becomes_its_outcome() {
    let ours = ReleaseTag::new(OURS);

    let mut found = rig(Ok(RECORD.to_owned()), Install::Portable);
    assert_eq!(found.service.tick(), UpdateOutcome::Idle, "a service that asked nothing claims to know something");
    assert_eq!(found.service.ask(&ours), Asked::Started);
    assert_eq!(found.service.tick(), UpdateOutcome::Asking, "the tick waited for the network");
    found.open.send(()).unwrap();
    let outcome = settled(&mut found.service);
    let UpdateOutcome::Found(newer) = &outcome else { panic!("a newer release was not found: {outcome:?}") };
    assert_eq!(newer.latest.latest, ReleaseTag::new("v0.2.0-dev.20260920"));
    assert_eq!(newer.ours, Fitness::Unfit);

    let mut same = rig(Ok(RECORD.to_owned()), Install::Portable);
    same.service.ask(&ReleaseTag::new("v0.2.0-dev.20260920"));
    same.open.send(()).unwrap();
    assert_eq!(settled(&mut same.service), UpdateOutcome::UpToDate, "our own version was taken for an update");

    let mut lost = rig(Err(FetchFailure::Timeout), Install::Portable);
    lost.service.ask(&ours);
    lost.open.send(()).unwrap();
    assert_eq!(settled(&mut lost.service), UpdateOutcome::Unreachable { why: FetchFailure::Timeout });

    let mut page = rig(Ok("<html>500</html>".to_owned()), Install::Portable);
    page.service.ask(&ours);
    page.open.send(()).unwrap();
    assert_eq!(
        settled(&mut page.service),
        UpdateOutcome::Unreachable { why: FetchFailure::NotOurRecord },
        "an error page passed for good news"
    );
}

#[test]
fn leaning_on_the_menu_item_asks_once_and_the_service_asks_again_after() {
    let ours = ReleaseTag::new(OURS);
    let mut checker = rig(Ok(RECORD.to_owned()), Install::System);
    assert_eq!(checker.service.ask(&ours), Asked::Started);
    assert_eq!(checker.service.ask(&ours), Asked::AlreadyAsking, "a second thread was started");
    checker.open.send(()).unwrap();
    assert!(matches!(settled(&mut checker.service), UpdateOutcome::Found(_)));
    assert_eq!(checker.service.ask(&ours), Asked::Started, "the fetcher did not come back for the next ask");
    checker.open.send(()).unwrap();
    assert!(matches!(settled(&mut checker.service), UpdateOutcome::Found(_)));
}

#[test]
fn a_flatpak_copy_never_asks_and_says_so() {
    let mut sandboxed = rig(Ok(RECORD.to_owned()), Install::Flatpak);
    assert_eq!(sandboxed.service.ask(&ReleaseTag::new(OURS)), Asked::NotInThisInstall);
    assert_eq!(sandboxed.service.tick(), UpdateOutcome::Unreachable { why: FetchFailure::NotInThisInstall });
}

#[test]
fn every_outcome_but_idle_has_status_words() {
    assert_eq!(UpdateOutcome::Idle.key(), None);
    for outcome in
        [UpdateOutcome::Asking, UpdateOutcome::UpToDate, UpdateOutcome::Unreachable { why: FetchFailure::Unreachable }]
    {
        assert!(outcome.key().is_some(), "{outcome:?}");
    }
}

/// A fetcher whose asking thread unwinds before it sends anything: the only way the service's channel is closed with
/// no answer in it, which is what a thread killed by the system looks like from the frame.
struct Dies;

impl Fetch for Dies {
    fn latest(&self, _agent: &UserAgent) -> Result<String, FetchFailure> {
        panic!("the asking thread dies before it answers");
    }
}

/// A site whose
/// newest release is older than the running one (20260101 against 20260828) answers "up to date", not a failure.
#[test]
fn an_older_release_on_the_site_is_up_to_date_and_not_a_failure() {
    let older = r#"{"latest":"v0.1.0-dev.20260101","url":"https://example.invalid/r"}"#;
    let mut checker = rig(Ok(older.to_owned()), Install::Portable);
    assert_eq!(checker.service.ask(&ReleaseTag::new(OURS)), Asked::Started);
    checker.open.send(()).unwrap();
    assert_eq!(settled(&mut checker.service), UpdateOutcome::UpToDate, "an older release was taken for news");
}

/// The asking thread goes away without
/// sending, and the tick reports the same news as not reaching the site. The released check started a fresh thread
/// at the next press; a person pressing "check for updates" again is owed a second try.
#[test]
fn a_thread_that_dies_without_answering_is_not_reaching_the_site_and_the_next_ask_starts() {
    let ours = ReleaseTag::new(OURS);
    let mut service = UpdateService::new(Box::new(Dies), Install::Portable);
    assert_eq!(service.ask(&ours), Asked::Started);
    assert_eq!(settled(&mut service), UpdateOutcome::Unreachable { why: FetchFailure::NoThread });
    assert_eq!(service.ask(&ours), Asked::Started, "after a thread died the check never asks again this session");
}
