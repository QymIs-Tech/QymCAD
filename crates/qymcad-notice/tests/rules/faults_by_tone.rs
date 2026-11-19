//! EVERY FAULT IS COUNTED BY ITS TONE AND SAYS WHERE IT COMES FROM: the list `faults` gives is what the badges of the
//! status line count and the faults window shows, so a formula with no value counts as one error, what opening the
//! file left out as one warning, each row with its source; a mended fault leaves the list on the next ask, and the
//! words of a fault said on the line outlive the words of stepping into its place.
//!
//! The badges, the window, the click and the row scrolled into view are the window's.

use qymcad_doc::{OpName, ValueInput, add_param};
use qymcad_notice::{FaultCache, FaultRow, FaultSource, Notice, NoticeBoard, Source, faults};
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_rebuild::Derived;
use qymcad_value::Ident;

use crate::{Plain, document, with_value_fault};

/// How many rows of the list say each tone that a badge counts.
#[derive(Debug, Default, PartialEq, Eq)]
struct Badges {
    errors: usize,
    warnings: usize,
}

impl Badges {
    fn of(tones: impl Iterator<Item = Tone>) -> Badges {
        let mut badges = Badges::default();
        for tone in tones {
            match tone {
                Tone::Error | Tone::Refusal => badges.errors += 1,
                Tone::Warning => badges.warnings += 1,
                Tone::Info | Tone::Done => {}
            }
        }
        badges
    }
}

/// What opening the file left out, as the session hands it on: a parameter named as a constant of formulas.
fn left_out() -> Notice {
    Notice { tone: Tone::Warning, phrase: Phrase::new(key!("test-left-out-on-opening")) }
}

/// A FORMULA WITH NO VALUE IS ONE ERROR AND WHAT OPENING LEFT OUT ONE WARNING, each with its source, heaviest first;
/// the formula mended, its row goes and the warning stays.
#[test]
fn every_fault_is_counted_by_its_tone_with_its_source_and_a_mended_one_goes() {
    let first = document("faults");
    let audit = Badges::of(first.audit().iter().map(Said::tone));
    let mut history = with_value_fault(first);
    let derived = Derived::empty();
    let opened = [left_out()];
    let mut cache = FaultCache::default();
    let rows = faults(history.head(), &derived, &opened, &mut cache);

    let mut failures = Vec::new();
    let want = Badges { errors: audit.errors + 1, warnings: audit.warnings + 1 };
    let counted = Badges::of(rows.iter().map(|r| r.notice.tone));
    if counted != want {
        failures.push(format!("the badges count {counted:?}, want {want:?}: {rows:#?}"));
    }
    let values: Vec<&FaultRow> = rows.iter().filter(|r| matches!(r.source, FaultSource::Value { .. })).collect();
    if values.len() != 1 || values.iter().any(|r| r.notice.tone != Tone::Error) {
        failures.push(format!("the formula with no value is one error row: {values:#?}"));
    }
    let opened_rows: Vec<&FaultRow> = rows.iter().filter(|r| r.source == FaultSource::Opened).collect();
    if opened_rows.iter().map(|r| &r.notice).collect::<Vec<&Notice>>() != [&left_out()] {
        failures.push(format!("what opening left out is one warning row of the opening: {opened_rows:#?}"));
    }
    if rows.windows(2).any(|pair| pair[0].notice.tone < pair[1].notice.tone) {
        failures.push(format!("the list is not heaviest first: {rows:#?}"));
    }

    // the name the formula reads comes back: the value has its number and its row goes on the next ask
    history
        .run(OpName::new(Phrase::new(key!("op-test"))), &Plain, &mut |edit| {
            add_param(edit, Ident::new("a").expect("a name"), ValueInput::Literal(3.0), &Plain).map(|_| ())
        })
        .expect("the name the formula reads added again");
    let mended = faults(history.head(), &derived, &opened, &mut cache);
    if mended.iter().any(|r| matches!(r.source, FaultSource::Value { .. })) {
        failures.push(format!("the mended formula is still listed: {mended:#?}"));
    }
    let want = Badges { errors: audit.errors, warnings: audit.warnings + 1 };
    let counted = Badges::of(mended.iter().map(|r| r.notice.tone));
    if counted != want {
        failures.push(format!("after the mend the badges count {counted:?}, want {want:?}"));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// THE WORDS OF A FAULT STAY AFTER STEPPING INTO ITS PLACE: a click on a fault says it and steps into the part it is
/// in, the step saying which part is now the context; the fault's words keep the line through that action and through
/// the actions after it that say nothing. Reported behaviour: the line said "Context: Part 1" after the click, the
/// words of the fault gone a frame later.
#[test]
fn the_words_of_a_fault_stay_on_the_line_after_stepping_into_its_place() {
    let history = with_value_fault(document("stepping"));
    let mut cache = FaultCache::default();
    let rows = faults(history.head(), &Derived::empty(), &[], &mut cache);
    let fault = rows
        .iter()
        .find(|r| matches!(r.source, FaultSource::Value { .. }))
        .map(|r| r.notice.clone())
        .expect("the formula with no value is listed");
    let context = Notice { tone: Tone::Info, phrase: Phrase::new(key!("test-context-part")) };
    let mut board = NoticeBoard::new();
    board.new_event();
    board.say(fault.clone(), Source::Window);
    board.say(context.clone(), Source::Document);
    let after_the_click = board.status().cloned();
    board.new_event();
    board.new_event();
    let frames_later = board.status().cloned();
    assert!(
        after_the_click.as_ref() == Some(&fault) && frames_later.as_ref() == Some(&fault),
        "the line after the click says {after_the_click:?}, two quiet actions later {frames_later:?}; want the \
         fault {fault:?}, not the context {context:?}"
    );
}
