//! THE NUMBER OF A PROGRAM AS ITS FILE CARRIES IT, over every built-in controller and the ends of its range: the word
//! the controller gives a number is the one at the head of the file, zeros and all; a controller that gives none
//! writes none.

#[expect(dead_code, reason = "each probe of the post takes what it needs of the shared reference part")]
mod common;

use common::{CatalogueNames, Operation, controller};

use qymcad_post::{Job, ProgramInfo, built_in_controllers, emit};

/// The word of a program number at the head of `text`: a letter O and digits, the first word of a line.
fn head_of(text: &str) -> Option<&str> {
    text.lines().filter_map(|line| line.split_whitespace().next()).find(|word| {
        word.strip_prefix('O').is_some_and(|digits| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
    })
}

#[test]
fn the_word_of_a_program_number_is_the_one_its_file_carries_and_none_where_the_file_carries_none() {
    let names = CatalogueNames::english();
    let program = Operation::Contour.program();
    let mut faults = Vec::new();
    let mut numbering = 0_usize;
    for built_in in built_in_controllers() {
        let id = built_in.name.as_str();
        let controller = controller(id);
        for number in [1, 42, 1001, 9999] {
            let info = ProgramInfo { number, ..Operation::Contour.info() };
            let code = emit(Job { program: &program, info: &info, names: &names }, &controller)
                .unwrap_or_else(|refusal| panic!("{id} {number}: {refusal:?}"));
            let said = controller.number_word(number);
            if said.as_deref() != head_of(code.text()) {
                faults.push(format!("{id} {number}: {said:?}, the file carries {:?}", head_of(code.text())));
            }
            numbering += usize::from(said.is_some());
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
    assert_eq!(numbering, 8, "GUARD: Fanuc and Haas number their programs, no other built-in controller does");
}
