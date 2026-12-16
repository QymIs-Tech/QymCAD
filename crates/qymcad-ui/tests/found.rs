//! What a search over rows drawn as a tree keeps, on every tree of up to six rows with every choice of the rows found
//! in it: the rows found and those each of them stands under, and nothing else; nothing searched, every row.

#[path = "common/words.rs"]
mod english;

use qymcad_phrase::DisplayName;
use qymcad_ui::{FoundName, FoundRow, Kept, kept_rows};

/// The most rows of a tree of the checks.
const MOST: usize = 6;

/// Every tree of `rows` rows, as the depths of its rows top to bottom: the first at the root, each next at most one
/// deeper than the one before.
fn trees(rows: usize) -> Vec<Vec<u16>> {
    let mut trees = vec![vec![0]];
    for _ in 1..rows {
        trees = trees
            .iter()
            .flat_map(|tree| {
                let last = tree.last().copied().unwrap_or_default();
                (0..=last + 1).map(|depth| tree.iter().copied().chain([depth]).collect())
            })
            .collect();
    }
    trees
}

/// The rows the row at `at` stands under: going up, each first one shallower than the last.
fn above(tree: &[u16], at: usize) -> Vec<usize> {
    let mut depth = tree[at];
    let mut over = Vec::new();
    for row in (0..at).rev() {
        if tree[row] < depth {
            depth = tree[row];
            over.push(row);
        }
    }
    over
}

/// The two names of the rows of a tree.
struct Names {
    found: DisplayName,
    other: DisplayName,
}

/// The rows of `tree`, those `found` takes named as found, the rest otherwise.
fn named<'a>(tree: &[u16], found: &[bool], names: &'a Names) -> Vec<FoundRow<'a>> {
    let name = |found: bool| FoundName::Record(if found { &names.found } else { &names.other });
    tree.iter().zip(found).map(|(depth, found)| FoundRow { depth: *depth, name: name(*found), also: None }).collect()
}

#[test]
fn a_search_keeps_the_rows_found_and_every_row_above_them_and_no_other() {
    let words = english::english_words("language-name = English\n");
    let names = Names { found: DisplayName::Given("Bracket".into()), other: DisplayName::Given("Plate".into()) };
    let mut trees_seen = 0;
    for tree in (1..=MOST).flat_map(trees) {
        trees_seen += 1;
        for mask in 0..(1_u32 << tree.len()) {
            let found: Vec<bool> = (0..tree.len()).map(|row| mask & (1 << row) != 0).collect();
            let mut wanted = vec![Kept::Hidden; tree.len()];
            for row in (0..tree.len()).filter(|row| found[*row]) {
                wanted[row] = Kept::Shown;
                for over in above(&tree, row) {
                    wanted[over] = Kept::Shown;
                }
            }
            let rows = named(&tree, &found, &names);
            assert_eq!(kept_rows(rows.iter().copied(), "rACK", &words), wanted, "{tree:?} with {found:?} found");
            let all = vec![Kept::Shown; tree.len()];
            assert_eq!(kept_rows(rows.into_iter(), "  ", &words), all, "spaces alone hide a row of {tree:?}");
        }
    }
    assert_eq!(trees_seen, 1 + 2 + 5 + 14 + 42 + 132, "GUARD: every tree is tried once");
}
