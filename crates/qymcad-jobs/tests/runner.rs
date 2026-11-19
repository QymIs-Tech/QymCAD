//! Jobs land once with their typed result, on threads and inline alike; a stop is heard; a panic is a typed end; the
//! end of the program waits for every kind and hands back what landed while it waited.

use std::time::{Duration, Instant};

use qymcad_jobs::{
    Advance, Ending, Job, JobDone, JobEnd, JobKind, JobRunner, JobSpec, JobWatch, Landed, Presence, RunMode,
    StopRefused, StopState, Stoppable, Unfinished,
};
use qymcad_phrase::{MessageKey, Phrase, Said, Tone, key};
use qymcad_threads::{Closed, ThreadCount, ThreadPool};

/// How long a check waits before it calls a job lost.
const PATIENCE: Duration = Duration::from_secs(20);

/// A spec of `kind`.
fn spec(kind: JobKind, stoppable: Stoppable) -> JobSpec {
    JobSpec { kind, presence: Presence::Quiet, label: Phrase::new(key!("job-kind-rebuild")), stoppable }
}

/// A job that works a little and answers its own kind.
fn short(kind: JobKind) -> Box<dyn Job<JobKind>> {
    Box::new(move |watch: &JobWatch<'_>| {
        watch.progress.advanced(Advance { done: 1, total: 1 });
        std::thread::sleep(Duration::from_millis(15));
        JobEnd::Finished(kind)
    })
}

/// A job that runs until its stop is asked, then says it stopped.
fn until_stopped() -> Box<dyn Job<JobKind>> {
    Box::new(|watch: &JobWatch<'_>| {
        let until = Instant::now() + PATIENCE;
        let mut done = 0;
        while !watch.stop.asked() && Instant::now() < until {
            done += 1;
            watch.progress.advanced(Advance { done, total: 0 });
            std::thread::sleep(Duration::from_millis(1));
        }
        if watch.stop.asked() { JobEnd::Stopped } else { JobEnd::Finished(JobKind::Rebuild) }
    })
}

/// Poll once per frame until something lands or the patience runs out.
fn poll(runner: &mut JobRunner<JobKind>) -> Vec<Landed<JobKind>> {
    let until = Instant::now() + PATIENCE;
    loop {
        let landed = runner.landed();
        if !landed.is_empty() || Instant::now() >= until {
            return landed;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn wait_all_waits_for_a_job_of_every_kind_and_hands_back_what_landed() {
    let pool = ThreadPool::start(ThreadCount::new(3)).unwrap();
    let mut runner = JobRunner::new(RunMode::Threads { budget: pool.budget() });
    let ids: Vec<_> = JobKind::ALL.iter().map(|kind| runner.spawn(spec(*kind, Stoppable::No), short(*kind))).collect();
    assert_eq!(runner.running().len(), JobKind::ALL.len());
    let waited = runner.wait_all(PATIENCE, Ending::LetAllFinish);
    assert!(waited.left.is_empty(), "jobs left running: {:?}", waited.left);
    assert_eq!(waited.landed.len(), JobKind::ALL.len());
    for (landed, (id, kind)) in waited.landed.iter().zip(ids.iter().zip(JobKind::ALL)) {
        assert_eq!(landed.id, *id);
        assert_eq!(landed.done, JobDone::Finished { kind, output: kind });
    }
    assert!(runner.running().is_empty(), "jobs still running: {:?}", runner.running());
    assert!(runner.landed().is_empty(), "a job landed twice");
    assert_eq!(pool.close(PATIENCE), Closed::AllJoined);
}

#[test]
fn a_stop_is_heard_and_the_job_lands_as_stopped() {
    let pool = ThreadPool::start(ThreadCount::new(2)).unwrap();
    let mut runner = JobRunner::new(RunMode::Threads { budget: pool.budget() });
    let id = runner.spawn(spec(JobKind::Rebuild, Stoppable::Yes), until_stopped());
    let until = Instant::now() + PATIENCE;
    while runner.running()[0].progress.done == 0 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(runner.running()[0].progress.done > 0, "the progress the job wrote was not seen");
    assert_eq!(runner.running()[0].stop, StopState::NotAsked);
    runner.stop(id).unwrap();
    assert_eq!(runner.running().first().map(|view| view.stop), Some(StopState::Asked));
    let landed = poll(&mut runner);
    assert_eq!(landed, vec![Landed { id, done: JobDone::Unfinished(Unfinished::Stopped { kind: JobKind::Rebuild }) }]);
    assert_eq!(runner.stop(id), Err(StopRefused::NotRunning));
    assert_eq!(pool.close(PATIENCE), Closed::AllJoined);
}

#[test]
fn an_all_or_nothing_job_refuses_a_stop_and_finishes() {
    let pool = ThreadPool::start(ThreadCount::ONE).unwrap();
    let mut runner = JobRunner::new(RunMode::Threads { budget: pool.budget() });
    let id = runner.spawn(spec(JobKind::Save, Stoppable::No), short(JobKind::Save));
    assert_eq!(runner.stop(id), Err(StopRefused::NotStoppable { kind: JobKind::Save }));
    let landed = poll(&mut runner);
    assert_eq!(landed, vec![Landed { id, done: JobDone::Finished { kind: JobKind::Save, output: JobKind::Save } }]);
    assert_eq!(pool.close(PATIENCE), Closed::AllJoined);
}

#[test]
fn the_end_of_the_program_stops_what_may_stop_and_lets_a_save_finish() {
    let pool = ThreadPool::start(ThreadCount::new(2)).unwrap();
    let mut runner = JobRunner::new(RunMode::Threads { budget: pool.budget() });
    let rebuild = runner.spawn(spec(JobKind::Rebuild, Stoppable::Yes), until_stopped());
    let save = runner.spawn(spec(JobKind::Save, Stoppable::No), short(JobKind::Save));
    let waited = runner.wait_all(PATIENCE, Ending::StopWhatMayStop);
    assert!(waited.left.is_empty(), "jobs left running: {:?}", waited.left);
    assert_eq!(
        waited.landed,
        vec![
            Landed { id: rebuild, done: JobDone::Unfinished(Unfinished::Stopped { kind: JobKind::Rebuild }) },
            Landed { id: save, done: JobDone::Finished { kind: JobKind::Save, output: JobKind::Save } },
        ]
    );
    assert_eq!(pool.close(PATIENCE), Closed::AllJoined);
}

#[test]
fn a_job_that_unwinds_lands_as_panicked_on_threads_and_inline() {
    let panicking = || -> Box<dyn Job<JobKind>> {
        Box::new(|_: &JobWatch<'_>| -> JobEnd<JobKind> { panic!("a job that unwinds") })
    };
    let pool = ThreadPool::start(ThreadCount::ONE).unwrap();
    let mut threaded = JobRunner::new(RunMode::Threads { budget: pool.budget() });
    let id = threaded.spawn(spec(JobKind::Import, Stoppable::No), panicking());
    assert_eq!(
        poll(&mut threaded),
        vec![Landed { id, done: JobDone::Unfinished(Unfinished::Panicked { kind: JobKind::Import }) }]
    );
    let mut inline = JobRunner::new(RunMode::Inline);
    let id = inline.spawn(spec(JobKind::Import, Stoppable::No), panicking());
    assert_eq!(
        inline.landed(),
        vec![Landed { id, done: JobDone::Unfinished(Unfinished::Panicked { kind: JobKind::Import }) }]
    );
    assert_eq!(pool.close(PATIENCE), Closed::AllJoined);
}

#[test]
fn an_inline_runner_lands_the_same_results_as_threads() {
    let pool = ThreadPool::start(ThreadCount::new(2)).unwrap();
    let mut threaded = JobRunner::new(RunMode::Threads { budget: pool.budget() });
    let mut inline = JobRunner::new(RunMode::Inline);
    for kind in JobKind::ALL {
        threaded.spawn(spec(kind, Stoppable::No), short(kind));
        inline.spawn(spec(kind, Stoppable::No), short(kind));
    }
    assert!(inline.running().is_empty(), "an inline job is still running after spawn");
    let from_threads = threaded.wait_all(PATIENCE, Ending::LetAllFinish).landed;
    let from_inline = inline.landed();
    assert_eq!(from_threads, from_inline);
    assert_eq!(pool.close(PATIENCE), Closed::AllJoined);
}

#[test]
fn every_unfinished_end_every_refused_stop_and_every_kind_has_its_own_key() {
    let mut said: Vec<Box<dyn Said>> = vec![Box::new(StopRefused::NotRunning)];
    for kind in JobKind::ALL {
        said.push(Box::new(Unfinished::Stopped { kind }));
        said.push(Box::new(Unfinished::Panicked { kind }));
        said.push(Box::new(Unfinished::NotRun { kind }));
        said.push(Box::new(StopRefused::NotStoppable { kind }));
    }
    for one in &said {
        let MessageKey::Builtin(key) = one.phrase().key else { panic!("a plugin key for a built-in end") };
        assert!(key.as_str().starts_with("job-"), "{}", key.as_str());
    }
    assert_eq!(Unfinished::Stopped { kind: JobKind::Rebuild }.tone(), Tone::Info);
    assert_eq!(Unfinished::Panicked { kind: JobKind::Rebuild }.tone(), Tone::Error);
    assert_eq!(StopRefused::NotRunning.tone(), Tone::Refusal);
    let mut kinds: Vec<&str> = JobKind::ALL.iter().map(|kind| kind.key().as_str()).collect();
    kinds.sort_unstable();
    kinds.dedup();
    assert_eq!(kinds.len(), JobKind::ALL.len(), "two kinds share a name");
}

/// A RUNNER MOVED ONTO ANOTHER BUDGET keeps the job it has running on the first and lands it, and runs the next job on
/// the new one: a pool started again with another size loses no job of the window.
#[test]
fn a_runner_moved_onto_another_budget_lands_the_job_of_the_first() {
    let first = ThreadPool::start(ThreadCount::new(1)).unwrap();
    let mut runner = JobRunner::new(RunMode::Threads { budget: first.budget() });
    let old = runner.spawn(spec(JobKind::Save, Stoppable::No), short(JobKind::Save));
    let second = ThreadPool::start(ThreadCount::new(2)).unwrap();
    runner.run_on(RunMode::Threads { budget: second.budget() });
    let new = runner.spawn(spec(JobKind::Load, Stoppable::No), short(JobKind::Load));
    let waited = runner.wait_all(PATIENCE, Ending::LetAllFinish);
    let landed: Vec<_> = waited.landed.iter().map(|l| (l.id, &l.done)).collect();
    assert_eq!(
        landed,
        [
            (old, &JobDone::Finished { kind: JobKind::Save, output: JobKind::Save }),
            (new, &JobDone::Finished { kind: JobKind::Load, output: JobKind::Load })
        ]
    );
    let inline_after = {
        runner.run_on(RunMode::Inline);
        runner.spawn(spec(JobKind::Export, Stoppable::No), short(JobKind::Export))
    };
    assert_eq!(
        runner.landed().into_iter().map(|l| l.id).collect::<Vec<_>>(),
        [inline_after],
        "a job run in place after the move lands at the next poll"
    );
    assert_eq!(first.close(PATIENCE), Closed::AllJoined);
    assert_eq!(second.close(PATIENCE), Closed::AllJoined);
}

#[test]
fn a_job_waited_for_lands_on_its_ticket_and_leaves_the_others_to_the_poll() {
    let pool = ThreadPool::start(ThreadCount::new(2)).unwrap();
    let mut runner = JobRunner::new(RunMode::Threads { budget: pool.budget() });
    let stopped = runner.spawn(spec(JobKind::Rebuild, Stoppable::Yes), until_stopped());
    let saved = runner.spawn(spec(JobKind::Save, Stoppable::No), short(JobKind::Save));
    assert_eq!(runner.wait(saved, PATIENCE), Some(JobDone::Finished { kind: JobKind::Save, output: JobKind::Save }));
    assert_eq!(runner.wait(saved, PATIENCE), None, "a job waited for landed twice");
    assert_eq!(runner.wait(stopped, Duration::from_millis(30)), None, "a job still running was taken");
    assert_eq!(runner.running().iter().map(|r| r.id).collect::<Vec<_>>(), [stopped]);
    runner.stop(stopped).unwrap();
    assert_eq!(
        runner.wait(stopped, PATIENCE),
        Some(JobDone::Unfinished(Unfinished::Stopped { kind: JobKind::Rebuild }))
    );
    let mut inline = JobRunner::new(RunMode::Inline);
    let now = inline.spawn(spec(JobKind::Load, Stoppable::No), short(JobKind::Load));
    assert_eq!(
        inline.wait(now, Duration::ZERO),
        Some(JobDone::Finished { kind: JobKind::Load, output: JobKind::Load }),
        "a job run in place is there at once"
    );
    assert!(inline.landed().is_empty(), "a job waited for landed again at the poll");
    assert_eq!(pool.close(PATIENCE), Closed::AllJoined);
}
