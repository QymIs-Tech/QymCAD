//! A stop is heard wherever it is asked: told yes at its k-th question - for every k a whole recognition asks, so in
//! every phase - the recognition ends with `Stopped` and asks nothing more. Growing and joining regions is most of a
//! recognition (11 s of 14 s on a 160 000-triangle ball in a debug build), and a part deleted or Cancel pressed under
//! it leaves nobody to wait for the rest.

use qymcad_meshfit::{RecogniseRefusal, RecogniseSettings, Stopped, classify, recognise};
use qymcad_phrase::{MessageKey, Said, Tone};

use qymcad_threads::{ThreadCount, ThreadPool};

use crate::shapes::{GridCube, gridded_cube, sheet};
use crate::specimens::{Counting, Exact, Soup, cylinder, torus};

/// The most stops tried on one mesh: spread evenly over its questions, the first and the last always among them, so
/// every phase is told at least once without a whole recognition per question.
const MOST_TRIES: usize = 60;

/// The questions to stop at, out of `asked`.
fn tries(asked: usize) -> Vec<usize> {
    let every = asked.div_ceil(MOST_TRIES).max(1);
    let mut out: Vec<usize> = (1..=asked).step_by(every).collect();
    if out.last() != Some(&asked) && asked > 0 {
        out.push(asked);
    }
    out
}

/// Of the questions of a large mesh, every sixth of [`tries`] is stopped at: a run over it takes the time of ten of a
/// small one.
const TRIES_APART: usize = 6;

/// A mesh to stop.
struct Row {
    name: &'static str,
    soup: Soup,
}

#[test]
fn a_recognition_told_to_stop_at_any_question_stops_there() {
    let mut failures = Vec::new();
    for Row { name, soup } in [Row { name: "cylinder", soup: cylinder(0.1) }, Row { name: "torus", soup: torus(0.1) }] {
        let mesh = soup.mesh().expect("a generated mesh");
        let whole = Counting::never();
        let found = recognise(&mesh, &RecogniseSettings::default(), &Exact, None, &whole)
            .expect("a recognition never told to stop");
        let asked = whole.asks();
        if asked < found.faces.len() {
            failures.push(format!("{name}: {asked} questions for {} faces", found.faces.len()));
        }
        for at in tries(asked) {
            let stop = Counting::at(at);
            let result = recognise(&mesh, &RecogniseSettings::default(), &Exact, None, &stop);
            if result.as_ref().err() != Some(&RecogniseRefusal::Stopped) {
                failures.push(format!("{name}: told to stop at question {at}, it came back with {result:?}"));
            }
            if stop.asks() != at {
                failures.push(format!("{name}: told to stop at question {at}, it asked {}", stop.asks()));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_classification_told_to_stop_at_any_question_stops_there() {
    let mesh = cylinder(0.1).mesh().expect("a generated mesh");
    let whole = Counting::never();
    classify(&mesh, &RecogniseSettings::default(), &whole).expect("a classification never told to stop");
    let mut failures = Vec::new();
    for at in tries(whole.asks()) {
        let stop = Counting::at(at);
        let result = classify(&mesh, &RecogniseSettings::default(), &stop);
        if result.as_ref().err() != Some(&Stopped) || stop.asks() != at {
            failures.push(format!("told to stop at question {at}, it asked {} and gave {result:?}", stop.asks()));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The most triangles of a mesh to one question of its recognition: its preparation alone reads each of them
/// several times and asks at every 4 096 read.
const TRIANGLES_A_QUESTION: usize = 1_000;

/// A MESH OF ONE REGION IS STOPPED WITHIN IT, NOT AFTER IT: a flat sheet, a cube of six flat sides and a wave no
/// primitive holds are asked about at every thousand triangles or oftener, however few their regions, and told to stop
/// at any question they stop there. Reported behaviour: a recognition of a heavy mesh cancelled went on to the end of
/// the step it was in.
#[test]
fn a_mesh_of_few_regions_is_stopped_within_them() {
    let wave = |at: qymcad_math::Point3| 2.0 * (at.x / 8.0).sin() * (at.y / 10.0).cos();
    let rows = [
        Row { name: "a flat sheet", soup: sheet(50.0, 150, &|_| 0.0) },
        Row { name: "a cube", soup: gridded_cube(GridCube { cells: 60, push: 0.0, dent: 0.0 }) },
        Row { name: "a wave", soup: sheet(30.0, 70, &wave) },
    ];
    let mut failures = Vec::new();
    for Row { name, soup } in rows {
        let mesh = soup.mesh().expect("a generated mesh");
        let whole = Counting::never();
        classify(&mesh, &RecogniseSettings::default(), &whole).expect("a classification never told to stop");
        let triangles = mesh.triangles().len();
        if whole.asks() * TRIANGLES_A_QUESTION < triangles {
            failures.push(format!("{name}: {} questions over {triangles} triangles", whole.asks()));
        }
        for at in tries(whole.asks()).into_iter().step_by(TRIES_APART) {
            let stop = Counting::at(at);
            let result = classify(&mesh, &RecogniseSettings::default(), &stop);
            if result.as_ref().err() != Some(&Stopped) || stop.asks() != at {
                failures.push(format!("{name}: told to stop at question {at}, it asked {}", stop.asks()));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The threads the recognition below is spread over.
const THREADS: usize = 4;

/// ON THREADS A STOP IS HEARD BY ALL OF THEM: a recognition told to stop at any question ends as stopped, each of the
/// other threads asking once more at the most, and the next one, never told, comes to what it comes to undisturbed.
#[test]
fn a_recognition_on_threads_told_to_stop_ends_on_all_of_them_and_the_next_is_whole() {
    let pool = ThreadPool::start(ThreadCount::new(THREADS)).expect("a pool");
    let threads = pool.budget();
    let mesh = torus(0.02).mesh().expect("a generated mesh");
    assert!(mesh.triangles().len() > 2_000, "GUARD: a mesh large enough to be spread");
    let settings = RecogniseSettings::default();
    let whole = Counting::never();
    let undisturbed = recognise(&mesh, &settings, &Exact, Some(&threads), &whole).expect("never told to stop");
    let mut failures = Vec::new();
    // the count of questions of a run on threads may differ by a few: the last of them are not told at
    for at in tries(whole.asks() * 9 / 10).into_iter().step_by(TRIES_APART) {
        let stop = Counting::at(at);
        let result = recognise(&mesh, &settings, &Exact, Some(&threads), &stop);
        if result.as_ref().err() != Some(&RecogniseRefusal::Stopped) {
            failures.push(format!("told to stop at question {at}, it came back with a recognition"));
        }
        if stop.asks() > at + THREADS {
            failures.push(format!("told to stop at question {at}, it asked {}", stop.asks()));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    let after = recognise(&mesh, &settings, &Exact, Some(&threads), &Counting::never()).expect("never told to stop");
    assert!(after == undisturbed, "the recognition after the stopped ones came to another");
}

/// Every refusal has words of its own and a tone.
#[test]
fn every_refusal_has_its_own_key_and_tone() {
    let refusals = [RecogniseRefusal::Stopped, RecogniseRefusal::NothingLeft { dropped: 3 }];
    let keys: Vec<MessageKey> = refusals.iter().map(|r| r.phrase().key).collect();
    assert_ne!(keys[0], keys[1], "two refusals share one key");
    assert_eq!(refusals[0].tone(), Tone::Info);
    assert_eq!(refusals[1].tone(), Tone::Refusal);
    assert_eq!(Stopped.phrase().key, keys[0], "a stop says the same whichever door it came through");
    let counted = refusals[1].phrase().args.iter().any(|a| a.name == "dropped");
    assert!(counted, "the count of dropped triangles is not said");
}
