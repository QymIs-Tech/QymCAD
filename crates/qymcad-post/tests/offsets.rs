//! THE WORK OFFSETS OF EVERY BUILT-IN CONTROLLER: each lists its offsets from `G54` on, one after another with no
//! gap, each by a word of its own; a program of a setup on any offset listed names that word and no other standard
//! one; the offset past the last is refused and named by no word.

#[expect(dead_code, reason = "each probe of the post takes what it needs of the shared reference part")]
mod common;

use common::{CatalogueNames, Operation, controller};

use std::collections::HashSet;

use qymcad_post::{Job, PostRefusal, ProgramInfo, built_in_controllers, emit};
use qymcad_toolpath::WorkOffset;

/// The six standard words most controllers name the offsets by, `G54` first.
const SIX: &[&str] = &["G54", "G55", "G56", "G57", "G58", "G59"];
/// The nine of a controller that holds nine, the last three written with a point.
const NINE: &[&str] = &["G54", "G55", "G56", "G57", "G58", "G59", "G59.1", "G59.2", "G59.3"];

/// A built-in controller, its standard words and how many offsets it has in all.
struct Offsets {
    controller: &'static str,
    standard: &'static [&'static str],
    count: u16,
}

/// Every built-in controller, as its file names its offsets.
const TABLE: &[Offsets] = &[
    Offsets { controller: "grbl", standard: SIX, count: 6 },
    Offsets { controller: "grblhal", standard: SIX, count: 6 },
    Offsets { controller: "linuxcnc", standard: NINE, count: 9 },
    Offsets { controller: "pathpilot", standard: NINE, count: 9 },
    Offsets { controller: "sinumerik-iso", standard: SIX, count: 6 },
    Offsets { controller: "fanuc-0i", standard: SIX, count: 6 + 48 },
    Offsets { controller: "haas-ngc", standard: SIX, count: 6 + 99 },
    Offsets { controller: "mach3", standard: SIX, count: 6 + 248 },
    Offsets { controller: "mach4", standard: SIX, count: 6 + 248 },
    Offsets { controller: "sinumerik", standard: &["G54", "G55", "G56", "G57"], count: 4 + 95 },
];

/// EVERY OFFSET OF EVERY BUILT-IN CONTROLLER, ONE PROGRAM EACH: the list runs from 1 to its count with no gap, its
/// first words the standard ones, every word its own; the program written on an offset names its word, and on a
/// standard one names no other standard word; the offset past the last is refused by the post and named by no word.
#[test]
fn every_offset_of_every_controller_is_written_by_its_own_word_and_the_one_past_the_last_is_refused() {
    let built_in: HashSet<String> =
        built_in_controllers().into_iter().map(|built_in| built_in.name.as_str().to_owned()).collect();
    let tabled: HashSet<String> = TABLE.iter().map(|row| row.controller.to_owned()).collect();
    assert_eq!(built_in, tabled, "a built-in controller out of the table, or one tabled that is not built in");
    let names_of = CatalogueNames::english();
    let program = Operation::Contour.program();
    let mut faults = Vec::new();
    for row in TABLE {
        let controller = controller(row.controller);
        let offsets = controller.offsets();
        let indices: Vec<u16> = offsets.iter().map(|word| word.offset.index()).collect();
        if indices != (1..=row.count).collect::<Vec<u16>>() {
            faults.push(format!("{}: offsets {indices:?}, not 1..={}", row.controller, row.count));
        }
        let words: Vec<&str> = offsets.iter().map(|word| word.word.as_str()).collect();
        if words.iter().take(row.standard.len()).copied().ne(row.standard.iter().copied()) {
            faults.push(format!("{}: the standard words {:?}", row.controller, words.get(..row.standard.len())));
        }
        if words.iter().collect::<HashSet<_>>().len() != words.len() {
            faults.push(format!("{}: a word given twice", row.controller));
        }
        for listed in &offsets {
            let info = ProgramInfo { offset: listed.offset, ..Operation::Contour.info() };
            let text = match emit(Job { program: &program, info: &info, names: &names_of }, &controller) {
                Ok(code) => code.text().to_owned(),
                Err(refusal) => {
                    faults.push(format!("{} {}: {refusal:?}", row.controller, listed.word));
                    continue;
                }
            };
            // a line names the word whole, or as its last words
            let last = format!(" {}", listed.word);
            if !text.lines().any(|line| line == listed.word || line.ends_with(&last)) {
                faults.push(format!("{} {}: not written", row.controller, listed.word));
            }
            if controller.offset_word(listed.offset).as_deref() != Some(listed.word.as_str()) {
                faults.push(format!("{} {}: the view names it otherwise", row.controller, listed.word));
            }
            let standard = usize::from(listed.offset.index()) <= row.standard.len();
            let other = row.standard.iter().find(|word| {
                **word != listed.word && text.lines().any(|line| line.split_whitespace().any(|token| token == **word))
            });
            if let Some(other) = other.filter(|_| standard) {
                faults.push(format!("{} {}: {other} written too", row.controller, listed.word));
            }
        }
        let past = WorkOffset::new(row.count + 1).expect("an offset");
        let info = ProgramInfo { offset: past, ..Operation::Contour.info() };
        match emit(Job { program: &program, info: &info, names: &names_of }, &controller) {
            Err(PostRefusal::OffsetNotWritable { index }) if index == row.count + 1 => {}
            other => {
                let written = other.map(|code| code.text().len());
                faults.push(format!("{} past the last: {written:?}", row.controller));
            }
        }
        if let Some(word) = controller.offset_word(past) {
            faults.push(format!("{} past the last: named {word}", row.controller));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
