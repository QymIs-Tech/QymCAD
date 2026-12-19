//! The heads of the columns of a list and the buttons that may not be pressed: a click on a head orders the items by
//! it - by the numbers of its cells where they have them, not by their words - a second click the other way, a tree
//! keeps the order of the tree; a button closed answers nothing where the same button open answers its event.
//!
//! A module of `tests/declared.rs`: it draws a card of one list, or of one button, in the window of that target
//! ([`Bench`]).

use qymcad_phrase::Arg;
use qymcad_tool::{ButtonCan, ItemCell, ItemPlace, ItemUnder, ListHeads};

use super::*;

/// The items 1, 2 and 3 and their sizes: told apart by number (2 < 9 < 10) and by words ("10" < "2" < "9") in other
/// orders.
const SIZED: [Sized; 3] = [Sized { number: 1, size: 9 }, Sized { number: 2, size: 10 }, Sized { number: 3, size: 2 }];

/// The card of one list with heads, its items of [`SIZED`]; a tree of item 1 over the others where `tree` says.
fn headed(tree: Shape) -> Bench {
    let items = SIZED.into_iter().map(|Sized { number, size }| {
        let place = match tree {
            Shape::Tree if number == 1 => ItemPlace { under: ItemUnder::Items(Fold::Open), ..ItemPlace::over(0) },
            Shape::Tree => ItemPlace::at(1),
            Shape::Plain => ItemPlace::at(0),
        };
        let cell = ItemCell {
            words: Phrase::new(key!("cell-mm")).with("n", Arg::count(size)),
            hint: None,
            order: Some(f64::from(size)),
        };
        ListItem {
            id: row(&format!("item-{number}")),
            text: Phrase::new(key!("tree-item")).with("n", Arg::count(number)),
            icon: None,
            about: None,
            delete: ItemDelete::Kept,
            lit: ItemLit::Plain,
            extras: ItemExtras { place, cells: vec![cell], ..ItemExtras::default() },
        }
    });
    let list = ListRow {
        id: row("sized"),
        items: items.collect(),
        picks: Vec::new(),
        carry: ListCarry::Fixed,
        search: None,
        heads: Some(ListHeads { name: key!("head-name"), cells: vec![key!("head-size")] }),
    };
    let mut bench = Bench::new();
    bench.card = DeclaredCard { title: Phrase::new(key!("card-title")), rows: vec![UiRow::List(list)] };
    bench
}

/// An item of the list and its size.
struct Sized {
    number: u32,
    size: u32,
}

/// Whether a list is laid as a tree.
#[derive(Clone, Copy)]
enum Shape {
    Plain,
    Tree,
}

/// The heads clicked in turn and the order of the items after the last.
struct Ordered {
    clicks: &'static [&'static str],
    items: [&'static str; 3],
}

#[test]
fn a_click_on_a_head_orders_the_items_by_its_numbers_and_a_second_click_the_other_way() {
    let rows = [
        Ordered { clicks: &[], items: ["1", "2", "3"] },
        Ordered { clicks: &["Size"], items: ["3", "1", "2"] },
        Ordered { clicks: &["Size", "Size"], items: ["2", "1", "3"] },
        Ordered { clicks: &["Size", "Name"], items: ["1", "2", "3"] },
        Ordered { clicks: &["Name", "Name"], items: ["3", "2", "1"] },
    ];
    let mut failures = Vec::new();
    for ordered in rows {
        let mut bench = headed(Shape::Plain);
        for head in ordered.clicks {
            let _clicked = bench.click_on(head);
        }
        let drawn = bench.items_drawn();
        if drawn != ordered.items {
            failures.push(format!("{:?} drew {drawn:?}, not {:?}", ordered.clicks, ordered.items));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn every_head_is_drawn_on_one_line_however_short_its_column_and_its_arrow_too() {
    for clicks in [&[][..], &["Size"][..], &["Name"][..]] {
        let mut bench = headed(Shape::Plain);
        for head in clicks {
            let _clicked = bench.click_on(head);
        }
        let _settle = bench.frame(Vec::new());
        let line = bench.texts.iter().find(|painted| painted.text == "Item 1").map(|item| item.rect.height());
        let line = line.expect("an item drawn");
        for head in ["Name", "Size"] {
            let drawn = bench.texts.iter().find(|painted| painted.text == head).expect("the head drawn");
            let lines = drawn.rect.height() / line;
            assert!(lines < 1.5, "{head} after {clicks:?} is drawn on {lines:.1} lines");
        }
    }
}

#[test]
fn a_tree_keeps_the_order_of_the_tree_whatever_head_is_clicked() {
    let mut bench = headed(Shape::Tree);
    let _clicked = bench.click_on("Size");
    assert_eq!(bench.items_drawn(), ["1", "2", "3"]);
}

/// A button as it may be pressed and what a click on it answers.
struct Answered {
    can: ButtonCan,
    answers: Vec<DeclaredEvent>,
}

#[test]
fn a_closed_button_answers_nothing_where_the_same_button_open_answers_its_event() {
    let cans = [
        Answered { can: ButtonCan::Pressable, answers: vec![DeclaredEvent::Row(UiEvent::Button(row("check")))] },
        Answered { can: ButtonCan::Closed { why: builtin(key!("closed-why")) }, answers: Vec::new() },
    ];
    for answered in cans {
        let button = ButtonRow {
            word: builtin(key!("gear-check")),
            icon: None,
            does: ButtonDoes::Event(row("check")),
            hint: None,
            can: answered.can.clone(),
        };
        let mut bench = Bench::new();
        bench.card = DeclaredCard { title: Phrase::new(key!("card-title")), rows: vec![UiRow::Button(button)] };
        let events = bench.click_on("Check the mesh");
        assert_eq!(events, answered.answers, "{:?}", answered.can);
    }
}
