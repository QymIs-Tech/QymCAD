//! THE CHECK OF THE BUILD: the OCCT of this machine turns its own failures and a converted fault into typed reasons, so
//! the factory starts; asked again, it gives the same answer and notes nothing. A refused start is said to the person
//! as a kernel built without exceptions.

use std::sync::{Arc, Mutex};

use qymcad_kernel_port::{Diagnostic, DiagnosticSink, Diagnostics};
use qymcad_occt::{OcctFactory, StartRefusal};
use qymcad_phrase::{MessageKey, Said, Tone};
use qymcad_threads::{ThreadCount, ThreadPool};

/// A sink that keeps what it is told.
#[derive(Default)]
struct Kept {
    /// What it was told.
    notes: Mutex<Vec<Diagnostic>>,
}

impl Diagnostics for Kept {
    fn note(&self, diagnostic: Diagnostic) {
        self.notes.lock().expect("notes").push(diagnostic);
    }
}

#[test]
fn the_kernel_of_this_machine_passes_the_check_of_its_build() {
    let pool = ThreadPool::start(ThreadCount::new(2)).expect("a pool");
    let kept = Arc::new(Kept::default());
    let sink = DiagnosticSink::new(kept.clone());
    let first = OcctFactory::start(&pool.budget(), &sink);
    assert!(first.is_ok(), "the build of OCCT refuses in no words: {first:?}");
    let again = OcctFactory::start(&pool.budget(), &sink);
    assert!(again.is_ok(), "a second start gave another answer: {again:?}");
    let notes = kept.notes.lock().expect("notes");
    assert!(notes.is_empty(), "a start that passed its check noted: {notes:?}");
}

#[test]
fn every_start_refusal_is_said_as_an_error_with_its_own_key() {
    let refusals =
        [StartRefusal::BuiltWithoutExceptions { detail: String::from("OCCT 7.9.3: process/self-test: no words") }];
    for refusal in refusals {
        let key = match refusal.phrase().key {
            MessageKey::Builtin(key) => key.as_str(),
            MessageKey::Plugin(_) => "a plugin key",
        };
        let expected = match refusal {
            StartRefusal::BuiltWithoutExceptions { .. } => "kernel-built-without-exceptions",
        };
        assert_eq!(key, expected, "{refusal:?} is said under another key");
        assert_eq!(refusal.tone(), Tone::Error, "{refusal:?} is not said as an error");
    }
}
