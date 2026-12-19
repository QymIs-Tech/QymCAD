//! A list drawn as a tree: an item folded hides what stands under it, however deep, and brings it back; its cells stand
//! in columns at the right edge, past the words of every item; an item that stands for a record of an add-on answers a
//! click with the record and the records shown, and the right button with the menu asked on it.
//!
//! A module of `tests/declared.rs`: it draws a card of one list in the window of that target ([`Bench`]).

use qymcad_doc::LaidRef;
use qymcad_phrase::{Arg, Tone};
use qymcad_tool::{ItemButton, ItemCell, ItemGlyph, ItemPlace, ItemSaid, ItemState, WorkState};
use qymcad_ui::{ItemSelected, MenuPlace};

use super::*;

/// An item of the tree of the checks.
#[derive(Clone, Copy)]
struct Leaf {
    /// Its number, said in its words ("Item 3").
    number: u32,
    place: ItemPlace,
}

/// The record the item `number` stands for.
fn record(number: u32) -> LaidRef {
    LaidRef::new("checks", u64::from(number))
}

/// The card of one list of `leaves`, a cell and a state on each.
fn tree_card(leaves: &[Leaf]) -> DeclaredCard {
    let items = leaves.iter().map(|leaf| ListItem {
        id: row(&format!("item-{}", leaf.number)),
        text: Phrase::new(key!("tree-item")).with("n", Arg::count(leaf.number)),
        icon: None,
        about: None,
        delete: ItemDelete::Kept,
        lit: ItemLit::Plain,
        extras: ItemExtras {
            place: leaf.place,
            state: Some(ItemState { state: WorkState::Ready, said: Phrase::new(key!("gear-second-note")) }),
            cells: vec![ItemCell {
                words: Phrase::new(key!("tree-cell")).with("n", Arg::count(leaf.number)),
                hint: None,
                order: None,
            }],
            selects: Some(record(leaf.number)),
            ..ItemExtras::default()
        },
    });
    let list = ListRow {
        id: row("tree"),
        items: items.collect(),
        picks: Vec::new(),
        carry: ListCarry::BetweenAndInto,
        search: None,
        heads: None,
    };
    DeclaredCard { title: Phrase::new(key!("card-title")), rows: vec![UiRow::List(list)] }
}

/// Two trees: 1 over 2 over 3, and 4 under 1; 5 over 6.
fn leaves() -> Vec<Leaf> {
    [ItemPlace::over(0), ItemPlace::over(1), ItemPlace::at(2), ItemPlace::at(1), ItemPlace::over(0), ItemPlace::at(1)]
        .into_iter()
        .zip(1..)
        .map(|(place, number)| Leaf { number, place })
        .collect()
}

fn bench(leaves: &[Leaf]) -> Bench {
    let mut bench = Bench::new();
    bench.card = tree_card(leaves);
    bench
}

/// The arrow of the item `number` pressed: the caret painted on its line, left of its words.
fn fold(bench: &mut Bench, number: u32) {
    let _settle = bench.frame(Vec::new());
    let words = format!("Item {number}");
    let at = bench.texts.iter().find(|painted| painted.text == words).expect("the item is drawn").rect;
    let carets = [egui_phosphor::regular::CARET_DOWN, egui_phosphor::regular::CARET_RIGHT];
    let caret = bench
        .texts
        .iter()
        .filter(|painted| carets.contains(&painted.text.as_str()) && painted.rect.right() <= at.left())
        .find(|painted| (painted.rect.center().y - at.center().y).abs() < at.height() / 2.0)
        .expect("an item over others has its arrow")
        .rect
        .center();
    let _folded = bench.click(caret);
}

#[test]
fn the_items_under_a_folded_item_are_not_drawn_and_come_back_when_it_opens() {
    let mut bench = bench(&leaves());
    assert_eq!(bench.items_drawn(), ["1", "2", "3", "4", "5", "6"]);
    fold(&mut bench, 2);
    assert_eq!(bench.items_drawn(), ["1", "2", "4", "5", "6"]);
    fold(&mut bench, 1);
    assert_eq!(bench.items_drawn(), ["1", "5", "6"]);
    fold(&mut bench, 5);
    assert_eq!(bench.items_drawn(), ["1", "5"]);
    // an item opened brings back what stood open under it: 2 stays folded, as it was left
    fold(&mut bench, 1);
    assert_eq!(bench.items_drawn(), ["1", "2", "4", "5"]);
    fold(&mut bench, 2);
    fold(&mut bench, 5);
    assert_eq!(bench.items_drawn(), ["1", "2", "3", "4", "5", "6"]);
}

#[test]
fn an_item_is_set_in_by_its_depth_and_one_over_none_stands_level_with_those_that_are() {
    let mut bench = bench(&leaves());
    let _settle = bench.frame(Vec::new());
    let left = |bench: &Bench, number: u32| {
        let words = format!("Item {number}");
        bench.texts.iter().find(|painted| painted.text == words).expect("the item is drawn").rect.left()
    };
    let at: Vec<f32> = (1..=6).map(|number| left(&bench, number)).collect();
    assert!(at[0] < at[1] && at[1] < at[2], "each deeper item stands further in: {at:?}");
    for pair in [[1, 3], [1, 5], [0, 4]] {
        assert!((at[pair[0]] - at[pair[1]]).abs() < 0.5, "items of one depth stand level: {at:?}");
    }
}

/// A TICK TAKES ROOM BEFORE THE ITEMS OF ITS DEPTH ALONE, and while they are shown: the items of the second depth under
/// 1 ticked, the words of both stand past the tick, those of the first depth where they stood; folded, the words of 6,
/// of that depth under 5, stand back.
#[test]
fn a_tick_sets_in_the_items_of_its_depth_alone_and_none_while_it_is_folded_away() {
    let mut bench = bench(&leaves());
    let lefts = |bench: &mut Bench| {
        let _settle = bench.frame(Vec::new());
        let left = |number: u32| {
            let words = format!("Item {number}");
            bench.texts.iter().find(|painted| painted.text == words).map(|painted| painted.rect.left())
        };
        [1, 4, 5, 6].map(left)
    };
    let bare = lefts(&mut bench);
    let UiRow::List(list) = &mut bench.card.rows[0] else { panic!("the card holds its list") };
    for at in [1, 3] {
        list.items[at].extras.tick = qymcad_tool::ItemTick::On;
    }
    let ticked = lefts(&mut bench);
    assert_eq!([ticked[0], ticked[2]], [bare[0], bare[2]], "a tick below sets in the items of the first depth");
    assert!(ticked[1] > bare[1] && ticked[1] == ticked[3], "the words of a depth do not stand level: {ticked:?}");
    fold(&mut bench, 1);
    assert_eq!(lefts(&mut bench), [bare[0], None, bare[2], bare[3]], "a tick folded away keeps its room");
}

#[test]
fn a_list_of_a_thousand_items_in_a_tree_lays_out_only_those_in_sight() {
    let many: Vec<Leaf> = (1..=1000)
        .map(|number| Leaf { number, place: if number % 10 == 1 { ItemPlace::over(0) } else { ItemPlace::at(1) } })
        .collect();
    let mut bench = bench(&many);
    let laid = bench.items_drawn().len();
    assert!((20..60).contains(&laid), "{laid} items of the thousand are laid out in a window of 600 points");
    // folded, the list is as long as what it shows: the last item of it is in reach of the scroll
    for tens in 0..10_u32 {
        fold(&mut bench, 10 * tens + 1);
    }
    let shown = bench.items_drawn();
    assert_eq!(shown[..10], ["1", "11", "21", "31", "41", "51", "61", "71", "81", "91"]);
}

#[test]
fn the_cells_of_a_list_stand_in_one_column_at_the_right_past_the_words_of_every_item() {
    let mut bench = bench(&leaves());
    // a name far wider than the window is cut to the room the columns leave
    let UiRow::List(list) = &mut bench.card.rows[0] else { panic!("the card holds its list") };
    list.items[2].text = Phrase::new(key!("tree-long"));
    let _settle = bench.frame(Vec::new());
    let cells: Vec<Rect> = bench.texts.iter().filter(|p| p.text.starts_with("Cell ")).map(|p| p.rect).collect();
    assert_eq!(cells.len(), 6, "every item has its cell");
    let edge = cells[0].right();
    for cell in &cells {
        assert!((cell.right() - edge).abs() < 0.5 && cell.right() < SCREEN.x, "out of the column: {cells:?}");
    }
    let UiRow::List(list) = &mut bench.card.rows[0] else { panic!("the card holds its list") };
    // what an item bears beside its words and its cells moves no cell of it and is under none
    list.items[0].delete = ItemDelete::Offered;
    list.items[1].extras.button =
        Some(ItemButton { glyph: ItemGlyph::Swap, hint: Phrase::new(key!("gear-second-note")), menu: Vec::new() });
    list.items[2].extras.note = Some(Phrase::new(key!("tree-item")).with("n", Arg::count(77)));
    let long = Notice { tone: Tone::Warning, phrase: Phrase::new(key!("tree-long")) };
    list.items[3].extras.said = vec![ItemSaid { notice: long, hint: None }];
    let _settle = bench.frame(Vec::new());
    let cells: Vec<Rect> = bench.texts.iter().filter(|p| p.text.starts_with("Cell ")).map(|p| p.rect).collect();
    assert_eq!(cells.len(), 6, "every item has its cell");
    for cell in &cells {
        assert!((cell.right() - cells[0].right()).abs() < 0.5 && cell.right() < edge, "out of the column: {cells:?}");
    }
    let crosses = [egui_phosphor::regular::X, egui_phosphor::regular::SWAP];
    for button in bench.texts.iter().filter(|p| crosses.contains(&p.text.as_str())) {
        assert!(button.rect.left() > edge - 40.0 && button.rect.right() < SCREEN.x, "{:?} out of sight", button.rect);
    }
    for painted in bench.texts.iter().filter(|p| p.text.starts_with("Item ") || p.text.starts_with("A name")) {
        let words = &painted.text;
        assert!(painted.rect.right() <= cells[0].left(), "`{words}` at {:?} runs under the cells", painted.rect);
    }
}

/// The words of the items painted whole, and the columns of cells painted, with the window `wide` points wide.
struct Narrow {
    names: usize,
    columns: [usize; 2],
}

fn narrowed(wide: f32) -> Narrow {
    let mut bench = bench(&leaves());
    let UiRow::List(list) = &mut bench.card.rows[0] else { panic!("the card holds its list") };
    for (item, number) in list.items.iter_mut().zip(1_u32..) {
        let second = Phrase::new(key!("tree-item")).with("n", Arg::count(900 + number));
        item.extras.cells.push(ItemCell { words: second, hint: None, order: None });
    }
    bench.screen.x = wide;
    let _settle = bench.frame(Vec::new());
    let _laid = bench.frame(Vec::new());
    let count = |holds: &dyn Fn(&str) -> bool| bench.texts.iter().filter(|painted| holds(&painted.text)).count();
    Narrow {
        names: count(&|text| (1..=6).any(|number| text == format!("Item {number}"))),
        columns: [count(&|text| text.starts_with("Cell ")), count(&|text| text.starts_with("Item 90"))],
    }
}

/// A LIST TOO NARROW FOR ITS WORDS AND ITS COLUMNS KEEPS THE WORDS WHOLE: its columns are let go from the first on, all
/// the items at once, and a list wide enough shows them all.
#[test]
fn the_columns_of_a_narrow_list_give_way_to_the_words_of_its_items() {
    let mut seen = Vec::new();
    for wide in (130_u16..=420).step_by(10) {
        let shown = narrowed(f32::from(wide));
        assert_eq!(shown.names, 6, "a name is cut {wide} points wide, the columns drawn {:?}", shown.columns);
        assert!(matches!(shown.columns, [0, 0 | 6] | [6, 6]), "{wide} points wide: {:?}", shown.columns);
        seen.push(shown.columns);
    }
    seen.dedup();
    assert_eq!(seen, [[0, 0], [0, 6], [6, 6]], "the columns do not come back one by one as the list grows");
}

#[test]
fn a_click_on_an_item_of_a_record_answers_it_among_those_shown_and_the_right_button_asks_its_menu() {
    let mut bench = bench(&leaves());
    fold(&mut bench, 5);
    let shown: Vec<LaidRef> = (1..=5).map(record).collect();
    let clicked = bench.click_on("Item 3");
    assert_eq!(clicked, [DeclaredEvent::Selected(ItemSelected { item: record(3), shown })]);
    let at = bench.at("Item 4").expect("the item is drawn");
    let press = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Secondary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let mut asked = bench.frame(vec![Event::PointerMoved(at)]);
    asked.extend(bench.frame(vec![press(true)]));
    asked.extend(bench.frame(vec![press(false)]));
    assert_eq!(asked, [DeclaredEvent::MenuAsked(MenuPlace { item: record(4), at })]);
}

#[test]
fn an_item_folded_in_one_list_leaves_the_item_of_its_code_in_another_open() {
    let mut bench = bench(&leaves());
    let mut second = bench.card.rows[0].clone();
    if let UiRow::List(list) = &mut second {
        list.id = row("second");
    }
    bench.card.rows.push(second);
    assert_eq!(bench.items_drawn().len(), 12);
    fold(&mut bench, 5);
    assert_eq!(bench.items_drawn().len(), 11, "the fold of one list folds the other");
}
