//! THE SECTIONS OF ADD-ONS: a name of a side file is taken only within its rules; any run of changes on a section puts,
//! drops and keeps exactly the side files each names, against a plain map of names to bytes; two side files of the
//! same bytes carry one digest, of other bytes another.

use std::collections::BTreeMap;
use std::sync::Arc;

use proptest::prelude::*;
use qymcad_doc::{Section, SectionChange, SideFile, SideName, SidePut};

/// Whether a text is taken as a name of a side file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Taken {
    Yes,
    No,
}

/// One row of the table of names.
struct NameRow<'a> {
    text: &'a str,
    taken: Taken,
}

#[test]
fn a_side_name_is_taken_only_within_its_rules() {
    let longest = "a".repeat(64);
    let too_long = "a".repeat(65);
    let row = |text, taken| NameRow { text, taken };
    let table = [
        row("a", Taken::Yes),
        row("part-1.brep", Taken::Yes),
        row("x_y.z-9", Taken::Yes),
        row("0", Taken::Yes),
        row(longest.as_str(), Taken::Yes),
        row("", Taken::No),
        row(too_long.as_str(), Taken::No),
        row(".hidden", Taken::No),
        row("A", Taken::No),
        row("a/b", Taken::No),
        row("a b", Taken::No),
        row("..", Taken::No),
        row("a\\b", Taken::No),
        row("деталь", Taken::No),
    ];
    for NameRow { text, taken } in table {
        let read = SideName::new(text);
        assert_eq!(if read.is_some() { Taken::Yes } else { Taken::No }, taken, "the name {text:?}");
        if let Some(name) = read {
            assert_eq!(name.as_str(), text, "a name keeps its text");
        }
    }
}

/// One change drawn: the main bytes, the files put by the place of their name in [`NAMES`], the names dropped.
#[derive(Clone, Debug)]
struct ChangeDraw {
    main: Vec<u8>,
    put: Vec<PutDraw>,
    drop: Vec<usize>,
}

/// One side file put, by the place of its name.
#[derive(Clone, Debug)]
struct PutDraw {
    name: usize,
    bytes: Vec<u8>,
}

/// The names the drawn changes put and drop: few, so changes meet.
const NAMES: [&str; 4] = ["a", "part-1.brep", "part-2.brep", "notes.ron"];

fn change_draw() -> impl Strategy<Value = ChangeDraw> {
    let put =
        (0..NAMES.len(), prop::collection::vec(any::<u8>(), 0..64)).prop_map(|(name, bytes)| PutDraw { name, bytes });
    (
        prop::collection::vec(any::<u8>(), 0..32),
        prop::collection::vec(put, 0..3),
        prop::collection::vec(0..NAMES.len(), 0..3),
    )
        .prop_map(|(main, put, drop)| ChangeDraw { main, put, drop })
}

/// The name at `place` of [`NAMES`].
fn name(place: usize) -> SideName {
    SideName::new(NAMES[place]).expect("a name of the table")
}

proptest! {
    #[test]
    fn any_run_of_changes_puts_drops_and_keeps_exactly_what_each_names(
        draws in prop::collection::vec(change_draw(), 0..8),
    ) {
        let mut section = Section::default();
        let mut model: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        let mut main: Vec<u8> = Vec::new();
        for draw in &draws {
            let change = SectionChange {
                main: Arc::from(draw.main.clone()),
                put: draw
                    .put
                    .iter()
                    .map(|put| SidePut { name: name(put.name), file: SideFile::new(Arc::from(put.bytes.clone())) })
                    .collect(),
                drop: draw.drop.iter().map(|&place| name(place)).collect(),
            };
            section = section.changed(&change);
            for &place in &draw.drop {
                model.remove(NAMES[place]);
            }
            for put in &draw.put {
                model.insert(NAMES[put.name].to_owned(), put.bytes.clone());
            }
            main.clone_from(&draw.main);
            // the invariant after every step: the section is the model
            prop_assert_eq!(section.main().as_ref(), main.as_slice());
            let held: BTreeMap<String, Vec<u8>> =
                section.sides().map(|side| (side.name.as_str().to_owned(), side.file.bytes().to_vec())).collect();
            prop_assert_eq!(&held, &model);
        }
    }

    #[test]
    fn two_side_files_of_the_same_bytes_carry_one_digest_and_of_other_bytes_another(
        first in prop::collection::vec(any::<u8>(), 0..256),
        second in prop::collection::vec(any::<u8>(), 0..256),
    ) {
        let one = SideFile::new(Arc::from(first.clone()));
        let again = SideFile::new(Arc::from(first.clone()));
        let other = SideFile::new(Arc::from(second.clone()));
        prop_assert_eq!(one.digest(), again.digest());
        prop_assert_eq!(one.digest() == other.digest(), first == second);
    }
}
