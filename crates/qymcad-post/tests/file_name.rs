//! THE NAME OF A FILE AS ITS CONTROLLER TAKES IT, over every built-in controller: any title is left as it stands where
//! any name is taken; a Sinumerik gets letters, digits and `_` alone, two letters first, at most 24 characters.

#[expect(dead_code, reason = "each probe of the post takes what it needs of the shared reference part")]
mod common;

use common::controller;
use proptest::prelude::*;
use qymcad_post::built_in_controllers;

/// The built-in controllers that take an identifier alone.
const IDENTIFIER: [&str; 2] = ["sinumerik", "sinumerik-iso"];

/// The most characters of a name of a program of a Sinumerik.
const MOST: usize = 24;

/// One title and the name a Sinumerik keeps it by.
struct Named {
    /// The title.
    title: &'static str,
    /// The name.
    name: &'static str,
}

const NAMED: &[Named] = &[
    Named { title: "01_Contour 1", name: "OP01_Contour_1" },
    // "Contour 1" in Russian, by its sounds
    Named { title: "01_\u{41a}\u{43e}\u{43d}\u{442}\u{443}\u{440} 1", name: "OP01_Kontur_1" },
    Named { title: "02_Pocket (deep), 3.5", name: "OP02_Pocket__deep___3_5" },
    Named { title: "12_The long name of an operation", name: "OP12_The_long_name_of_an" },
    Named { title: "03_\u{4e2d}", name: "OP03__" },
];

#[test]
fn a_sinumerik_keeps_a_program_by_two_letters_and_latin_letters_digits_and_underscores() {
    for id in IDENTIFIER {
        let controller = controller(id);
        for row in NAMED {
            assert_eq!(controller.file_name(row.title), row.name, "{id}: {}", row.title);
        }
    }
}

proptest! {
    #[test]
    fn a_name_of_any_title_is_one_the_controller_takes(title in "[0-9]{2}_\\PC{0,40}") {
        for built_in in built_in_controllers() {
            let id = built_in.name.as_str();
            let name = controller(id).file_name(&title);
            if !IDENTIFIER.contains(&id) {
                prop_assert_eq!(&name, &title, "{} takes any name", id);
                continue;
            }
            prop_assert!(name.chars().count() <= MOST, "{}: {}", id, name);
            prop_assert!(name.chars().take(2).all(|one| one.is_ascii_alphabetic()), "{}: {}", id, name);
            prop_assert!(name.chars().all(|one| one.is_ascii_alphanumeric() || one == '_'), "{}: {}", id, name);
            // the place of the operation stands in every name: two operations of one program are never named alike
            let place: String = title.chars().take(2).collect();
            let kept: String = name.chars().skip(2).take(2).collect();
            prop_assert_eq!(kept, place, "{}: {}", id, name);
        }
    }
}
