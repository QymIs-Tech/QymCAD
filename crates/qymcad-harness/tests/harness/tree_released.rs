//! The tree of a shipped example, opened through the program's own door and walked by double clicks on the rows of
//! the components, says what the released tree said: at the root and in every component of the cooler, Filter-v2, the
//! propeller and the case, the same headings, rows and counts in the same order, word for word. The released tree was
//! read from the released program on the same files (`tests/data/released_trees.txt`: each run of words of its panel,
//! where it stood and its colour); this check holds the words and their order, as the window around the tree is laid
//! out anew.

use std::path::PathBuf;

use qymcad_doc::{AnyId, ComponentRec, Id};
use qymcad_harness::{Driver, words_of};
use qymcad_phrase::key;

use crate::{TREE_RIGHT, start};

/// What the released tree drew for the shipped examples, at the root and in each component.
const RELEASED: &str = include_str!("../data/released_trees.txt");

/// How far left of the tree's title a widget of the tree stands at most, points: the fold of a heading. The bar of the
/// tools stands left of it.
const TREE_GUTTER: f32 = 4.0;

/// A DIFFERENCE FROM THE RELEASED TREE kept on purpose: the file, the component worked in, the words the released tree
/// wrote and ours in their place. "Boss with a sketch": the released program kept the made name of the node's first
/// kind after the node became a cut or an intersection, and showed the stale name; the node is named by what it does.
struct Named {
    file: &'static str,
    context: u64,
    released: &'static str,
    ours: &'static str,
}

/// Every place the tree differs from the released tree on the examples, each a fault of the released program.
const NAMED: &[Named] = &[
    Named { file: "propeller.qcad", context: 3, released: "Boss with a sketch", ours: "Intersect h=42.63" },
    Named { file: "QymBoxPc-Case.qcad", context: 4860, released: "Boss with a sketch", ours: "Cut h=6" },
    Named { file: "QymBoxPc-Case.qcad", context: 5181, released: "Boss with a sketch", ours: "Cut h=3" },
];

/// A DATUM'S ROW BEARS ITS NUMBERED NAME, kept on purpose: the released tree wrote the kind of a datum alone ("Plane")
/// where its card wrote the name it is told by ("Plane 2"), so two planes of a part read alike in the tree; ours writes
/// the card's name. Ours is the released caption and a number.
fn numbered_datum(row: Captions<'_>) -> bool {
    let Captions { released, ours } = row;
    ["Plane", "Axis", "Point"].contains(&released)
        && ours.strip_prefix(released).and_then(|rest| rest.strip_prefix(' ')).is_some_and(|n| n.parse::<u32>().is_ok())
}

/// The caption of one row of the tree, as the released tree wrote it and as ours does.
#[derive(Clone, Copy)]
struct Captions<'a> {
    released: &'a str,
    ours: &'a str,
}

/// The words of a line with the icons dropped: an icon of the icon font is a letter of the private range.
fn plain(line: &str) -> String {
    line.chars().filter(|c| !('\u{e000}'..='\u{f8ff}').contains(c)).collect::<String>().trim().to_owned()
}

/// Where the released tree was read: an example file and the context in it ("root" or "in N").
struct ReadAt<'a> {
    file: &'a str,
    context: &'a str,
}

/// The released tree read `at` a context of a file: its runs of words, the empty ones and the search field's hint
/// left out, as words alone.
fn released(at: &ReadAt<'_>) -> Vec<String> {
    let head = format!("== {} {}", at.file, at.context);
    let mut lines = RELEASED.lines().skip_while(|line| *line != head);
    let _head = lines.next();
    lines
        .take_while(|line| !line.starts_with("== "))
        .map(|line| plain(line.rsplitn(3, ' ').nth(2).unwrap_or_default()))
        .filter(|words| !words.is_empty())
        .collect()
}

/// The contexts the released tree was read in for `file`: "root", then "in N" for each component of raw id N.
fn contexts(file: &str) -> Vec<String> {
    let lead = format!("== {file} ");
    RELEASED.lines().filter_map(|line| line.strip_prefix(&lead)).map(str::to_owned).collect()
}

/// The words of a widget and where it stands.
struct Placed {
    rect: egui::Rect,
    words: String,
}

/// What the tree panel of the program writes now: the words of every widget standing in it, top to bottom and left
/// to right, the icons dropped, the field of the search and the words of no widget left out.
fn ours(driver: &Driver) -> Vec<String> {
    let title = driver.say(key!("tree-title"));
    let seen = driver.harness().seen();
    let Some(top) = seen.nodes.iter().filter(|node| words_of(node) == Some(title.as_str())).find_map(|n| n.bounds)
    else {
        return Vec::new();
    };
    let mut nodes: Vec<Placed> = seen
        .nodes
        .iter()
        .filter(|node| node.role != qymcad_harness::TEXT_INPUT)
        .filter(|node| node.role != "TextRun")
        .filter_map(|node| Some(Placed { rect: node.bounds?, words: plain(words_of(node)?) }))
        .filter(|placed| !placed.words.is_empty() && placed.rect.top() >= top.top() && placed.rect.left() < TREE_RIGHT)
        .filter(|placed| placed.rect.left() >= top.left() - TREE_GUTTER)
        .collect();
    nodes.sort_by(|a, b| a.rect.top().total_cmp(&b.rect.top()).then(a.rect.left().total_cmp(&b.rect.left())));
    nodes.dedup_by(|a, b| a.words == b.words && (a.rect.top() - b.rect.top()).abs() < 1.0);
    nodes.into_iter().map(|placed| placed.words).collect()
}

/// A copy of the shipped example `name` in the home of the check.
pub(crate) fn example(driver: &Driver, name: &str) -> PathBuf {
    let shipped = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(name);
    let copy = driver.home().file(name);
    if let Some(folder) = copy.parent() {
        std::fs::create_dir_all(folder).expect("the folder of the check");
    }
    let _bytes = std::fs::copy(shipped, &copy).expect("a copy of the example");
    copy
}

/// The components from the root down to the one of raw id `raw`, the root left out; none when there is no such one.
pub(crate) fn path_to(driver: &Driver, raw: u64) -> Option<Vec<Id<ComponentRec>>> {
    driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let found = doc.components().store().ids().find(|id| id.raw() == raw)?;
            Some(qymcad_ops::ContextPath::to_component(doc, found).components().to_vec())
        })
        .flatten()
}

/// How many components deep the program stands.
fn depth(driver: &Driver) -> usize {
    driver.harness().read(|read| read.context().components().len()).unwrap_or(0)
}

/// THE TREE OF AN EXAMPLE IS THE RELEASED TREE: at the root and in every component the released tree was read in, the
/// words of the panel stand in the released order, apart from the differences named in `NAMED`.
#[test]
fn the_tree_of_an_example_says_what_the_released_tree_said() {
    let mut faults = Vec::new();
    for file in ["cooler.qcad", "Filter-v2.qcad", "propeller.qcad", "QymBoxPc-Case.qcad"] {
        let mut driver = start(&format!("tree-released-{file}"));
        let path = example(&driver, file);
        driver.open(&path).expect("the example opens");
        driver.settle().expect("the example is read");
        for context in contexts(file) {
            while depth(&driver) > 0 {
                driver.finish_open().expect("one level up");
                driver.settle().expect("the program comes to rest");
            }
            let raw = context.strip_prefix("in ").and_then(|raw| raw.parse::<u64>().ok());
            let Some(path) = raw.map_or(Some(Vec::new()), |raw| path_to(&driver, raw)) else {
                faults.push(format!("{file} {context}: no such component"));
                continue;
            };
            for component in path {
                driver.open_row(AnyId::Component(component)).expect("the component's row is double-clicked");
                driver.settle().expect("the component is entered");
            }
            let hint = driver.say(key!("tree-search"));
            let theirs: Vec<String> =
                released(&ReadAt { file, context: &context }).into_iter().filter(|words| *words != hint).collect();
            let ours = ours(&driver);
            if ours.len() != theirs.len() {
                faults.push(format!(
                    "{file} {context}: {} runs of words, the released tree {}:\n  ours {ours:?}\n  released {theirs:?}",
                    ours.len(),
                    theirs.len()
                ));
                continue;
            }
            for (o, t) in ours.iter().zip(&theirs) {
                let named = NAMED.iter().any(|n| {
                    n.file == file && raw == Some(n.context) && n.released == t.as_str() && n.ours == o.as_str()
                });
                if o != t && !named && !numbered_datum(Captions { released: t, ours: o }) {
                    faults.push(format!("{file} {context}: the released tree wrote `{t}`, ours `{o}`"));
                }
            }
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "the trees differ from the released trees: {faults:#?}");
}
