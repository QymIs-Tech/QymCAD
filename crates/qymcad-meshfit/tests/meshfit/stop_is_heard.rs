//! A stop is heard wherever it is asked: told yes at its k-th question - for every k a whole recognition asks, so in
//! every phase - the recognition ends with `Stopped` and asks nothing more. Growing and joining regions is most of a
//! recognition (11 s of 14 s on a 160 000-triangle ball in a debug build), and a part deleted or Cancel pressed under
//! it leaves nobody to wait for the rest.

use qymcad_meshfit::{RecogniseRefusal, RecogniseSettings, Stopped, classify, recognise};
use qymcad_phrase::{MessageKey, Said, Tone};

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
