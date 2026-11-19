//! The fonts a person can write with: a face found by the name inside its file, not the file name. The list narrowed
//! by family and by style is the window's (`qymcad/src/panels/font_window.rs`).
//!
//! Adds to `tests/shelf.rs` and `tests/folders.rs` the cases of the released probes they do not hold. Held already:
//! `the_places_to_look_include_the_ones_a_sandbox_uses` by
//! `folders.rs::every_machine_of_the_table_lists_its_font_folders`; `one_font_lying_in_two_places_is_shown_once` and
//! `two_files_with_the_same_name_are_told_apart_in_the_list` by
//! `shelf.rs::copies_are_one_row_namesakes_carry_their_file_and_other_files_are_passed_over`.

use qymcad_fonts::{FontFace, FontShelf, FontSource, LABEL_FONT};

// the scratch folder of `tests/shelf.rs`, private there
use crate::Scratch;

#[test]
fn the_walk_finds_a_font_by_its_own_name_and_ignores_what_is_not_one() {
    let scratch = Scratch::new("own-name");
    let ours = scratch.put("deeper/Ours.ttf", LABEL_FONT);
    scratch.put("notes.txt", b"not a font");
    scratch.put("broken.ttf", b"neither is this");
    let shelf = FontShelf::scan(std::slice::from_ref(&scratch.root));
    let want = FontFace {
        family: "Liberation Sans".to_owned(),
        style: "Bold".to_owned(),
        source: FontSource::File { path: ours },
        index: 0,
        note: None,
    };
    assert_eq!(shelf.faces(), [want], "one font lies there, named inside the file, not by the file name");
}
