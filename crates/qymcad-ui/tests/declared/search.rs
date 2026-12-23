//! A list with a search over it, ticks on its items and a carry out of it: what is typed leaves the items found and
//! those over them however they were folded, and says so where nothing is found; Esc takes it away first; a tick
//! pressed answers its item and is drawn as declared; an item let go outside the list answers where, inside it
//! nothing.
//!
//! A module of `tests/declared.rs`: it draws a card of one list in the window of that target ([`Bench`]).

use qymcad_doc::{BodyRef, BodySlot};
use qymcad_phrase::Arg;
use qymcad_tool::{ItemPlace, ItemTick};
use qymcad_ui::ItemLetGo;

use super::*;

/// The card of one list searched: 1 over 2 over 3, folded at 1, and 4 over none, each with its tick.
fn searched() -> Bench {
    let folded = ItemPlace { under: qymcad_tool::ItemUnder::Items(Fold::Folded), ..ItemPlace::over(0) };
    let places = [folded, ItemPlace::over(1), ItemPlace::at(2), ItemPlace::at(0)];
    let ticks = [ItemTick::Partly, ItemTick::On, ItemTick::Off, ItemTick::Absent];
    let items = places.into_iter().zip(ticks).zip(1_u32..).map(|((place, tick), number)| ListItem {
        id: row(&format!("item-{number}")),
        text: Phrase::new(key!("tree-item")).with("n", Arg::count(number)),
        icon: None,
        about: None,
        delete: ItemDelete::Kept,
        lit: ItemLit::Plain,
        extras: ItemExtras { place, tick, ..ItemExtras::default() },
    });
    let list = ListRow {
        id: row("tree"),
        items: items.collect(),
        picks: Vec::new(),
        carry: ListCarry::OntoView,
        search: Some(key!("gear-make")),
        heads: None,
    };
    let mut bench = Bench::new();
    bench.card = DeclaredCard { title: Phrase::new(key!("card-title")), rows: vec![UiRow::List(list)] };
    bench
}

/// The item `number` of the list, as an event names it.
fn item(number: u32) -> ListPicked {
    ListPicked { row: row("tree"), item: row(&format!("item-{number}")) }
}

/// `text` typed into the field of the search, empty before.
fn search(bench: &mut Bench, text: &str) {
    let _focused = bench.click_on("Make the gear");
    let _typed = bench.frame(vec![Event::Text(text.to_owned())]);
}

/// Esc pressed and let go.
fn escape(bench: &mut Bench) {
    for pressed in [true, false] {
        let key =
            Event::Key { key: Key::Escape, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
        let _answered = bench.frame(vec![key]);
    }
}

#[test]
fn what_is_typed_leaves_the_items_found_under_those_over_them_and_esc_brings_the_list_back() {
    let mut bench = searched();
    assert_eq!(bench.items_drawn(), ["1", "4"], "GUARD: the first item stands folded");
    search(&mut bench, "item 3");
    assert_eq!(bench.items_drawn(), ["1", "2", "3"], "an item found under a folded one is not shown");
    escape(&mut bench);
    assert_eq!(bench.items_drawn(), ["1", "4"], "Esc in the field did not take the search away");
    search(&mut bench, "bolt");
    assert_eq!(bench.items_drawn(), Vec::<String>::new());
    assert!(bench.shows("Nothing like it"), "nothing found is not said");
}

#[test]
fn a_tick_pressed_answers_its_item_and_an_item_with_none_has_no_box() {
    let mut bench = searched();
    search(&mut bench, "item");
    for number in 1..=4 {
        let words = bench.at(&format!("Item {number}")).expect("the item is drawn");
        let line = bench.texts.iter().find(|painted| painted.text == format!("Item {number}")).expect("drawn").rect;
        // the box stands right before the words
        let events = bench.click(Pos2::new(line.left() - 16.0, words.y));
        let ticked = DeclaredEvent::Row(UiEvent::ListTicked(item(number)));
        assert_eq!(events.contains(&ticked), number != 4, "the box before item {number} answered {events:?}");
    }
}

#[test]
fn an_item_with_no_tick_stands_level_with_its_neighbours_that_have_one() {
    let mut bench = searched();
    let UiRow::List(list) = &mut bench.card.rows[0] else { panic!("the card holds its list") };
    for item in &mut list.items {
        item.extras.place = ItemPlace::at(0);
    }
    assert_eq!(bench.items_drawn().len(), 4, "GUARD: four items of one depth");
    let lefts: Vec<f32> =
        bench.texts.iter().filter(|painted| painted.text.starts_with("Item ")).map(|p| p.rect.left()).collect();
    for left in &lefts {
        assert!((left - lefts[0]).abs() < 0.5, "the words of the items do not stand level: {lefts:?}");
    }
}

#[test]
fn an_item_let_go_outside_the_list_answers_where_and_inside_it_or_given_up_nothing() {
    // the list has the whole window: past its right edge is out of it, under its last item is not
    let out = Pos2::new(SCREEN.x + 60.0, 300.0);
    let under = Pos2::new(300.0, 500.0);
    let over = searched().at("Item 1").expect("the item is drawn");
    for (to, esc) in [(out, Esc::NotPressed), (out, Esc::Pressed), (under, Esc::NotPressed), (over, Esc::NotPressed)] {
        let mut bench = searched();
        let from = bench.at("Item 4").expect("the item is drawn");
        let events = bench.drag(Way { from, to }, esc);
        let gone = DeclaredEvent::LetGo(ItemLetGo { picked: item(4), at: to });
        let wanted = to == out && esc == Esc::NotPressed;
        assert_eq!(events.contains(&gone), wanted, "let go at {to:?}: {events:?}");
    }
}

#[test]
fn a_list_of_a_thousand_bodies_asks_the_pictures_of_those_in_sight_alone() {
    let mut bench = searched();
    let UiRow::List(list) = &mut bench.card.rows[0] else { panic!("the card holds its list") };
    let shape = list.items[3].clone();
    let mut ids = IdAlloc::past(1, None);
    list.items = (1..=1000_u32)
        .map(|number| {
            let body = BodyRef { node: ids.fresh(), slot: BodySlot { index: 0 } };
            let text = Phrase::new(key!("tree-item")).with("n", Arg::count(number));
            let extras = ItemExtras { picture: Some(qymcad_tool::PictureOf::Body(body)), ..ItemExtras::default() };
            ListItem { id: row(&format!("body-{number}")), text, extras, ..shape.clone() }
        })
        .collect();
    let laid = bench.items_drawn().len();
    let asked = bench.asked.of.borrow().len();
    assert!((10..=20).contains(&laid), "{laid} items of 36 points are laid out in a window of 600");
    // the last one laid may have its words under the edge of the window
    assert!((laid..=laid + 1).contains(&asked), "{asked} pictures are asked for {laid} items in sight");
}
