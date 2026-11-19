//! A service runs its body on a named thread of its own, wakes from a pause the moment its owner asks it to stop, is
//! joined, and tells a body that unwound or did not stop in time; a dropped handle stops its body too.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use qymcad_threads::{Paused, ServiceEnd, ServiceName, service};

/// How long a check waits for a service before it calls it broken.
const PATIENCE: Duration = Duration::from_secs(20);

/// A pace far longer than any check: a body that sleeps it out was never woken by the stop.
const LONG_PACE: Duration = Duration::from_secs(600);

#[test]
fn a_service_runs_on_its_named_thread_until_its_owner_stops_it() {
    let rounds = Arc::new(AtomicUsize::new(0));
    let (told, name) = mpsc::channel();
    let counted = Arc::clone(&rounds);
    let handle = service(ServiceName::new("test-rounds"), move |stop| {
        told.send(std::thread::current().name().map(str::to_owned)).unwrap();
        while stop.pause(Duration::from_millis(1)) == Paused::Elapsed {
            counted.fetch_add(1, Ordering::SeqCst);
        }
    })
    .unwrap();
    assert_eq!(name.recv_timeout(PATIENCE).unwrap().as_deref(), Some("qymcad-test-rounds"));
    let began = Instant::now();
    while rounds.load(Ordering::SeqCst) < 3 {
        assert!(began.elapsed() < PATIENCE, "the body never did a round");
        std::thread::yield_now();
    }
    assert!(!handle.ended(), "the body ended before it was asked to");
    assert_eq!(handle.name(), ServiceName::new("test-rounds"));
    assert_eq!(handle.stop_and_join(PATIENCE), ServiceEnd::Joined);
}

#[test]
fn a_long_pause_ends_the_moment_a_stop_is_asked() {
    let (told, paused) = mpsc::channel();
    let handle = service(ServiceName::new("test-long-pause"), move |stop| {
        told.send(stop.pause(LONG_PACE)).unwrap();
        assert!(stop.asked(), "the pause ended with no stop asked");
    })
    .unwrap();
    let began = Instant::now();
    assert_eq!(handle.stop_and_join(PATIENCE), ServiceEnd::Joined);
    assert!(began.elapsed() < PATIENCE, "the stop waited for the pace");
    assert_eq!(paused.recv_timeout(PATIENCE).unwrap(), Paused::StopAsked);
}

#[test]
fn a_body_that_unwinds_is_told_as_unwound() {
    let handle = service(ServiceName::new("test-unwinds"), |_stop| panic!("the body gave up")).unwrap();
    let began = Instant::now();
    while !handle.ended() {
        assert!(began.elapsed() < PATIENCE, "the unwound body was never marked ended");
        std::thread::yield_now();
    }
    assert_eq!(handle.stop_and_join(PATIENCE), ServiceEnd::Unwound);
}

#[test]
fn a_body_that_does_not_stop_in_time_is_left() {
    let (release, gate) = mpsc::channel::<()>();
    let handle = service(ServiceName::new("test-deaf"), move |_stop| {
        let _released = gate.recv_timeout(PATIENCE);
    })
    .unwrap();
    assert_eq!(handle.stop_and_join(Duration::from_millis(20)), ServiceEnd::Left);
    release.send(()).unwrap();
}

#[test]
fn a_dropped_handle_stops_its_body_and_waits_for_it() {
    let stopped = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&stopped);
    let handle = service(ServiceName::new("test-dropped"), move |stop| {
        if stop.pause(LONG_PACE) == Paused::StopAsked {
            seen.fetch_add(1, Ordering::SeqCst);
        }
    })
    .unwrap();
    drop(handle);
    assert_eq!(stopped.load(Ordering::SeqCst), 1, "the drop returned before the body saw its stop");
}
