//! THE FAULTS OF THE DOCUMENT driven by hand in real frames, as the released line of messages led to them: the badges
//! of the line count the errors and the warnings, a click with one fault goes straight to it, with several the window
//! of faults opens and a row of it goes to its place - into its part, the operation selected.

use qymcad_doc::{AnyId, FeatureCode, ItemRef};
use qymcad_harness::{Driver, Fixture, words_of};
use qymcad_phrase::key;

use crate::start;

/// The words of a widget with the icons dropped: an icon of the icon font is a letter of the private range.
fn plain(words: &str) -> String {
    words.chars().filter(|c| !('\u{e000}'..='\u{f8ff}').contains(c)).collect::<String>().trim().to_owned()
}

/// What is selected.
fn selected(driver: &Driver) -> Vec<ItemRef> {
    driver
        .harness()
        .read(|read| read.selection().items().iter().map(|picked| picked.item).collect())
        .unwrap_or_default()
}

/// Where the badge of the faults counting `count` stands on the line of messages, the lowest widget saying that
/// number alone after the mark of its tone.
fn badge(driver: &Driver, count: usize) -> Option<egui::Pos2> {
    let said = count.to_string();
    driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| words_of(node).is_some_and(|words| words != said && plain(words) == said))
        .filter_map(|node| node.bounds)
        .max_by(|a, b| a.top().total_cmp(&b.top()))
        .map(|rect| rect.center())
}

/// The sketch of `driver`'s document deleted alone, from its row by the key of a delete and the question's yes: the
/// operations built on it stay, red with their reason.
fn sketch_deleted_alone(driver: &mut Driver) {
    let sketch = driver.last_node(Some(FeatureCode::Sketch)).expect("the sketch");
    driver.select_row(sketch).expect("the row of the sketch selected");
    driver.key(egui::Key::Delete).expect("Delete");
    driver.press(key!("confirm-yes")).expect("the question answered yes");
    driver.settle().expect("the program comes to rest");
}

/// ONE FAULT: its badge counts it, and a click on the badge goes straight to it - the operation selected in its part,
/// the fault said on the line, no window.
#[test]
fn one_fault_is_counted_on_the_line_and_its_badge_leads_straight_to_it() {
    let mut driver = start("one-fault-leads");
    Fixture::Block.build(&mut driver).expect("the block");
    let extrusion = driver.last_node(Some(FeatureCode::Prism)).expect("the extrusion");
    sketch_deleted_alone(&mut driver);
    let at = badge(&driver, 1).expect("the line counts one fault");
    driver.escape().expect("the selection let go");
    driver.click(at).expect("the badge clicked");
    let went = selected(&driver);
    let window = driver.harness().dialog_open("faults");
    driver.quit();
    assert_eq!(went, vec![ItemRef::Record(extrusion)], "the click selects the operation that did not build");
    assert!(!window, "one fault opens no window");
}

/// THE WORDS OF THE REBUILD stand on the line after an operation failed to build, and a click on them leads to the
/// fault as the badge does. Reported behaviour: the operation was red in the tree while the line said nothing of it.
#[test]
fn the_line_says_what_the_rebuild_left_and_its_words_lead_to_the_fault() {
    let mut driver = start("fault-words-lead");
    Fixture::Block.build(&mut driver).expect("the block");
    let extrusion = driver.last_node(Some(FeatureCode::Prism)).expect("the extrusion");
    sketch_deleted_alone(&mut driver);
    let said = driver
        .harness()
        .read(|read| read.board().rebuild_line().map(|notice| notice.phrase.clone()))
        .flatten()
        .expect("the rebuild said what it left");
    let words = driver.harness().say(&said);
    let at = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| words_of(node).is_some_and(|seen| plain(seen) == words))
        .find_map(|node| node.bounds)
        .map(|rect| rect.center());
    let Some(at) = at else {
        driver.quit();
        panic!("the line shows the words of the rebuild {words:?}");
    };
    driver.escape().expect("the selection let go");
    driver.click(at).expect("the words clicked");
    let went = selected(&driver);
    driver.quit();
    assert_eq!(went, vec![ItemRef::Record(extrusion)], "the words lead to the operation that did not build");
}

/// SEVERAL FAULTS: the badge opens the window of faults, and a click on the row of one goes to it - into its part,
/// the operation selected.
#[test]
fn several_faults_open_their_window_and_a_row_of_it_leads_to_its_place() {
    let mut driver = start("faults-window");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks in an assembly");
    let parts: Vec<AnyId> = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let root = doc.root();
            doc.components().store().iter().filter(|c| c.parent == Some(root)).map(|c| AnyId::Component(c.id)).collect()
        })
        .unwrap_or_default();
    let mut extrusions = Vec::new();
    for part in &parts {
        driver.open_row(*part).expect("the part stepped into");
        let made = |code: FeatureCode| {
            driver
                .harness()
                .read(|read| {
                    read.doc()
                        .timeline()
                        .in_order()
                        .find(|node| AnyId::Component(node.part) == *part && node.kind.code() == code)
                        .map(|node| AnyId::Node(node.id))
                })
                .flatten()
                .expect("the part's node")
        };
        let sketch = made(FeatureCode::Sketch);
        extrusions.push(made(FeatureCode::Prism));
        driver.select_row(sketch).expect("the row of the sketch selected");
        driver.key(egui::Key::Delete).expect("Delete");
        driver.press(key!("confirm-yes")).expect("the question answered yes");
        driver.settle().expect("the program comes to rest");
        driver.leave_context().expect("out of the part");
    }
    let at = badge(&driver, 2).expect("the line counts two faults");
    driver.click(at).expect("the badge clicked");
    assert!(driver.harness().dialog_open("faults"), "several faults open their window");
    // the path joined as the window of parameters joins a path
    let joined = qymcad_phrase::Phrase::new(key!("field-path-join"))
        .with("outer", qymcad_phrase::Arg::Text(driver.row_words(parts[0]).expect("the program runs")))
        .with("inner", qymcad_phrase::Arg::Text(driver.row_words(extrusions[0]).expect("the program runs")));
    let path = driver.harness().say(&joined);
    let row = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| words_of(node) == Some(path.as_str()))
        .find_map(|node| node.bounds)
        .unwrap_or_else(|| panic!("the window lists the fault at {path:?}"));
    driver.click(row.center()).expect("the row clicked");
    let went = selected(&driver);
    let inside = driver.harness().read(|read| read.context().active().map(AnyId::Component)).flatten();
    driver.quit();
    assert_eq!(inside, Some(parts[0]), "the row steps into the part of the fault");
    assert_eq!(went, vec![ItemRef::Record(extrusions[0])], "the row selects the operation that did not build");
}
