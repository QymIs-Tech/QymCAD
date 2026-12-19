//! A declared card driven through real frames of the toolkit: every row of the card is clicked or typed into as a
//! person does it, and the event it answers is the one its row declares - a toggle its new state, a choice its choice,
//! a button its command or its own event, an item of a list its pick and the cross of an item that offers its delete
//! the delete of that item, a value typed and Entered the document's one
//! request for that value; a group folded hides its rows.

#[path = "common/words.rs"]
mod english;

use english::english_words;

use egui::epaint::Shape;
use egui::{Context, Event, Id, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use qymcad_doc::{IdAlloc, ValueInput, ValueKey};
use qymcad_notice::Notice;
use qymcad_ops::DropZone;
use qymcad_phrase::{Phrase, key};
use qymcad_scheme::{Palette, dark};
use qymcad_tool::kit::builtin;
use qymcad_tool::{
    ButtonDoes, ButtonRow, ChoiceKey, ChoiceMade, ChoiceRow, Code, CommandId, DeclaredCard, Fold, GroupRow, IconId,
    IconRef, ItemDelete, ItemExtras, ItemLit, ListCarried, ListCarry, ListItem, ListPicked, ListRow, Lit, ModeChoice,
    NumberRow, Numbered, RowCode, ToggleRow, Toggled, UiEvent, UiRow, ValueRow, WorkbenchId, value_request,
};
use qymcad_ui::{
    ButtonIcon, Completion, DeclaredEvent, DeclaredLook, DeclaredState, DeclaredValues, Judged, ToolIcons,
    declared_card,
};
use qymcad_value::{Ident, NumberKind, Quantity, Range, ValueSpec, ZeroRule};
use qymcad_words::Words;

#[path = "declared/heads.rs"]
mod heads;

#[path = "declared/icons_painted.rs"]
mod icons_painted;

#[path = "declared/profile.rs"]
mod profile;

#[path = "declared/search.rs"]
mod search;

#[path = "declared/tree.rs"]
mod tree;

const ENGLISH: &str = "language-name = English
card-title = Gear
grid-snap = Snap to the grid
gear-kind = Kind
gear-spur = Spur
gear-helical = Helical
gear-make = Make the gear
gear-check = Check the mesh
gear-teeth = Teeth
gear-place = Place
gear-group = More
gear-hidden = Hidden inside
gear-first = First item
gear-second = Second item
gear-second-note = held twice
gear-second-stuck = cannot hold
tree-item = Item { $n }
tree-cell = Cell { $n }
head-name = Name
head-size = Size
cell-mm = { $n } mm
closed-why = Nothing is changed
tree-long = A name of an item A name of an item A name of an item A name of an item A name of an item A name of an item A name of an item A name of an item A name of an item A name of an item A name of an item A name of an item 
props-delete = Delete
settings-search-empty = Nothing like it
tree-search-clear = Clear
f-number-or-expr = 50 or w/2
";

const SCREEN: egui::Vec2 = vec2(800.0, 600.0);

fn words() -> Words {
    english_words(ENGLISH)
}

fn row(code: &str) -> RowCode {
    RowCode::new(code).expect("a row code")
}

fn choice(code: &str) -> ChoiceKey {
    ChoiceKey::new(code).expect("a choice")
}

fn command() -> CommandId {
    CommandId { bench: WorkbenchId::new("gears").expect("a bench"), command: Code::new("make").expect("a code") }
}

fn teeth() -> ValueKey {
    ValueKey::Param(IdAlloc::past(1, None).fresh())
}

/// The card of the checks: one row of every kind that answers something, and a folded group.
fn card() -> DeclaredCard {
    DeclaredCard {
        title: Phrase::new(key!("card-title")),
        rows: vec![
            UiRow::Toggle(ToggleRow { id: row("snap"), word: builtin(key!("grid-snap")), is: Lit::Off, hint: None }),
            UiRow::Choice(ChoiceRow {
                id: row("kind"),
                caption: builtin(key!("gear-kind")),
                choices: vec![
                    ModeChoice { key: choice("spur"), word: builtin(key!("gear-spur")), icon: None, hint: None },
                    ModeChoice { key: choice("helical"), word: builtin(key!("gear-helical")), icon: None, hint: None },
                ],
                chosen: choice("spur"),
                look: qymcad_tool::ChoiceLook::List,
            }),
            UiRow::Button(ButtonRow {
                word: builtin(key!("gear-make")),
                icon: Some(IconRef::Builtin(IconId::PartBox)),
                does: ButtonDoes::Command(command()),
                hint: None,
                can: qymcad_tool::ButtonCan::Pressable,
            }),
            UiRow::Button(ButtonRow {
                word: builtin(key!("gear-check")),
                icon: None,
                does: ButtonDoes::Event(row("check")),
                hint: None,
                can: qymcad_tool::ButtonCan::Pressable,
            }),
            UiRow::Value(ValueRow { key: teeth(), caption: builtin(key!("gear-teeth")) }),
            UiRow::Number(NumberRow {
                id: row("place"),
                caption: builtin(key!("gear-place")),
                value: Some(7.0),
                empty: qymcad_tool::NumberEmpty::Refused,
                spec: ValueSpec {
                    quantity: Quantity::Count,
                    range: Range::new(1.0..=99.0).expect("a range"),
                    number: NumberKind::Whole,
                    zero: ZeroRule::Refused,
                },
            }),
            UiRow::Group(GroupRow {
                id: row("more"),
                title: Phrase::new(key!("gear-group")),
                fold: Fold::Folded,
                rows: vec![UiRow::Heading(Phrase::new(key!("gear-hidden")))],
            }),
            UiRow::List(ListRow {
                id: row("items"),
                items: vec![
                    ListItem {
                        id: row("first"),
                        text: Phrase::new(key!("gear-first")),
                        icon: None,
                        about: None,
                        delete: ItemDelete::Kept,
                        lit: ItemLit::Plain,
                        extras: ItemExtras::default(),
                    },
                    ListItem {
                        id: row("second"),
                        text: Phrase::new(key!("gear-second")),
                        icon: None,
                        about: None,
                        delete: ItemDelete::Offered,
                        lit: ItemLit::Plain,
                        extras: ItemExtras {
                            note: Some(Phrase::new(key!("gear-second-note"))),
                            said: vec![qymcad_tool::ItemSaid {
                                notice: Notice {
                                    tone: qymcad_phrase::Tone::Error,
                                    phrase: Phrase::new(key!("gear-second-stuck")),
                                },
                                hint: None,
                            }],
                            ..ItemExtras::default()
                        },
                    },
                ],
                picks: Vec::new(),
                carry: ListCarry::Fixed,
                search: None,
                heads: None,
            }),
        ],
    }
}

/// The values of the checks: the number of teeth is 20, a whole number of 3 or more.
struct Values;

impl DeclaredValues for Values {
    fn stored(&self, _key: &ValueKey) -> String {
        "20".to_owned()
    }

    fn judge(&self, _key: &ValueKey, text: &str) -> Judged {
        match ValueInput::of_text(text) {
            Ok(ValueInput::Literal(number)) if number >= 3.0 => Judged::Number(number),
            Ok(_) => {
                Judged::refused(Notice { tone: qymcad_phrase::Tone::Refusal, phrase: Phrase::new(key!("gear-teeth")) })
            }
            Err(error) => Judged::refused(Notice::of(&error)),
        }
    }

    fn quantity(&self, _key: &ValueKey) -> Quantity {
        Quantity::Count
    }

    fn name(&self, _key: &ValueKey) -> Option<Ident> {
        None
    }

    fn judge_name(&self, _key: &ValueKey, _text: &str) -> Judged {
        Judged::Taken
    }
}

/// The icons of the checks: every icon declared resolves to the glyph of a gear.
struct GearIcons;

/// The glyph every icon of the checks resolves to.
const GEAR: &str = egui_phosphor::regular::GEAR;

/// The cross of an item of a list that offers its delete.
const CROSS: &str = egui_phosphor::regular::X;

impl ToolIcons for GearIcons {
    fn themed(&self, _icon: &IconRef) -> Option<ButtonIcon<'_>> {
        Some(ButtonIcon::Glyph(GEAR))
    }
}

/// The bodies whose pictures were asked, none of them drawn yet.
#[derive(Default)]
struct PicturesAsked {
    of: std::cell::RefCell<std::collections::BTreeSet<qymcad_doc::BodyRef>>,
}

impl qymcad_ui::BodyPictures for PicturesAsked {
    fn body(&self, _ctx: &Context, ask: qymcad_ui::PictureAsk) -> Option<egui::TextureId> {
        let _new = self.of.borrow_mut().insert(ask.body);
        None
    }
}

/// A text typed over the one a field shows.
struct Typed<'a> {
    shown: &'a str,
    text: &'a str,
}

struct Bench {
    ctx: Context,
    card: DeclaredCard,
    state: DeclaredState,
    words: Words,
    palette: Palette,
    texts: Vec<Painted>,
    /// How large the window is.
    screen: egui::Vec2,
    /// The bodies whose pictures were asked.
    asked: PicturesAsked,
}

/// Where a drag starts and ends.
#[derive(Clone, Copy)]
struct Way {
    from: Pos2,
    to: Pos2,
}

/// Whether Esc is pressed while a row is carried.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Esc {
    Pressed,
    NotPressed,
}

/// The card of the checks with its list carried as `carry` says.
fn carried_card(carry: ListCarry) -> DeclaredCard {
    let mut card = card();
    for row in &mut card.rows {
        if let UiRow::List(list) = row {
            list.carry = carry;
        }
    }
    card
}

struct Painted {
    text: String,
    rect: Rect,
}

impl Bench {
    fn new() -> Bench {
        Bench {
            ctx: Context::default(),
            card: card(),
            state: DeclaredState::new(Id::new("the card of the checks")),
            words: words(),
            palette: dark(),
            texts: Vec::new(),
            screen: SCREEN,
            asked: PicturesAsked::default(),
        }
    }

    /// The numbers of the items of the tree drawn, top to bottom.
    fn items_drawn(&mut self) -> Vec<String> {
        let _settle = self.frame(Vec::new());
        self.texts.iter().filter_map(|painted| painted.text.strip_prefix("Item ")).map(str::to_owned).collect()
    }

    fn frame(&mut self, events: Vec<Event>) -> Vec<DeclaredEvent> {
        let input =
            RawInput { events, screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.screen)), ..RawInput::default() };
        let mut answered = Vec::new();
        let output = self.ctx.run_ui(input, |ui| {
            let look = DeclaredLook {
                words: &self.words,
                palette: &self.palette,
                values: &Values,
                completion: Completion::Not,
                icons: &GearIcons,
                pointed: None,
                selected: &[],
                renaming: None,
                pictures: Some(&self.asked),
            };
            answered.extend(declared_card(ui, &self.card, &look, &mut self.state));
        });
        self.texts = Vec::new();
        for clipped in &output.shapes {
            collect(&clipped.shape, &mut self.texts);
        }
        answered
    }

    fn click(&mut self, at: Pos2) -> Vec<DeclaredEvent> {
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let mut events = self.frame(vec![Event::PointerMoved(at)]);
        events.extend(self.frame(vec![button(true)]));
        events.extend(self.frame(vec![button(false)]));
        events
    }

    /// The button pressed at `way.from`, the pointer carried to `way.to` in steps of frames of their own, and let go;
    /// Esc pressed before the release where `esc` says so.
    fn drag(&mut self, way: Way, esc: Esc) -> Vec<DeclaredEvent> {
        let Way { from, to } = way;
        let button = |at, pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let mut events = self.frame(vec![Event::PointerMoved(from)]);
        events.extend(self.frame(vec![button(from, true)]));
        for step in 1..=8_u8 {
            let at = from + (to - from) * (f32::from(step) / 8.0);
            events.extend(self.frame(vec![Event::PointerMoved(at)]));
        }
        if esc == Esc::Pressed {
            let key = |pressed| Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            };
            events.extend(self.frame(vec![key(true)]));
            events.extend(self.frame(vec![key(false)]));
        }
        events.extend(self.frame(vec![button(to, false)]));
        events
    }

    fn at(&mut self, words: &str) -> Option<Pos2> {
        let _settle = self.frame(Vec::new());
        self.texts.iter().find(|p| p.text.contains(words)).map(|p| p.rect.center())
    }

    fn click_on(&mut self, words: &str) -> Vec<DeclaredEvent> {
        let at = self.at(words).unwrap_or_else(|| panic!("`{words}` is not on the screen"));
        self.click(at)
    }

    /// The field clicked, the text typed over what it shows and Enter: what it answers.
    fn typed_over(&mut self, typed: &Typed<'_>) -> Vec<DeclaredEvent> {
        let _focused = self.click_on(typed.shown);
        let _typed = self.frame(vec![Event::Text(typed.text.to_owned())]);
        self.frame(vec![Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }])
    }

    fn shows(&mut self, words: &str) -> bool {
        self.at(words).is_some()
    }
}

fn collect(shape: &Shape, texts: &mut Vec<Painted>) {
    if let Shape::Text(text) = shape {
        texts.push(Painted {
            text: text.galley.text().to_owned(),
            rect: text.galley.rect.translate(text.pos.to_vec2()),
        });
    }
    if let Shape::Vec(inner) = shape {
        for shape in inner {
            collect(shape, texts);
        }
    }
}

/// A row of the card's table: what is clicked, and the event it must answer.
struct CardRow {
    clicked: &'static str,
    answers: DeclaredEvent,
}

#[test]
fn every_row_of_a_card_answers_the_event_its_row_declares() {
    let rows = [
        CardRow {
            clicked: "Snap to the grid",
            answers: DeclaredEvent::Row(UiEvent::Toggled(Toggled { row: row("snap"), is: Lit::On })),
        },
        CardRow { clicked: "Make the gear", answers: DeclaredEvent::Command(command()) },
        CardRow { clicked: "Check the mesh", answers: DeclaredEvent::Row(UiEvent::Button(row("check"))) },
        CardRow {
            clicked: "First item",
            answers: DeclaredEvent::Row(UiEvent::ListPicked(ListPicked { row: row("items"), item: row("first") })),
        },
        CardRow {
            clicked: "Second item",
            answers: DeclaredEvent::Row(UiEvent::ListPicked(ListPicked { row: row("items"), item: row("second") })),
        },
        CardRow {
            clicked: CROSS,
            answers: DeclaredEvent::Row(UiEvent::ListDeleted(ListPicked { row: row("items"), item: row("second") })),
        },
    ];
    let mut failures = Vec::new();
    for row in rows {
        let mut bench = Bench::new();
        let events = bench.click_on(row.clicked);
        if !events.contains(&row.answers) {
            failures.push(format!("`{}` answered {events:?}, not {:?}", row.clicked, row.answers));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A DOUBLE CLICK ON AN ITEM OF A LIST OPENS IT, the first click a pick: the released list of joints held a joint
/// clicked once and opened it for editing on a double click; the two clicks answer the pick, then the open.
#[test]
fn a_double_click_on_an_item_of_a_list_answers_its_pick_then_its_open() {
    let mut bench = Bench::new();
    let at = bench.at("First item").expect("the item is shown");
    let first = bench.click(at);
    let second = bench.click(at);
    let item = ListPicked { row: row("items"), item: row("first") };
    let picked = DeclaredEvent::Row(UiEvent::ListPicked(item.clone()));
    let opened = DeclaredEvent::Row(UiEvent::ListOpened(item));
    assert!(
        first.contains(&picked) && second.contains(&opened) && !second.contains(&picked),
        "the first click answered {first:?}, the second {second:?}"
    );
}

#[test]
fn a_choice_made_in_its_list_answers_the_choice() {
    let mut bench = Bench::new();
    let opened = bench.click_on("Spur");
    assert!(opened.is_empty(), "opening the list chooses nothing: {opened:?}");
    let chosen = bench.click_on("Helical");
    let made = DeclaredEvent::Row(UiEvent::ChoiceMade(ChoiceMade { row: row("kind"), choice: choice("helical") }));
    assert!(chosen.contains(&made), "the choice clicked is answered: {chosen:?}");
}

#[test]
fn a_value_typed_and_entered_is_the_documents_one_request_for_the_value() {
    let entered = Bench::new().typed_over(&Typed { shown: "20", text: "36" });
    let request = value_request(teeth(), ValueInput::Literal(36.0));
    assert!(
        entered.contains(&DeclaredEvent::Operation(Box::new(request))),
        "the value goes through its one door: {entered:?}"
    );
}

#[test]
fn a_number_typed_into_its_row_is_answered_once_it_is_another_the_row_takes() {
    let answer = |text| Bench::new().typed_over(&Typed { shown: "7", text });
    let given = |value| DeclaredEvent::Row(UiEvent::Numbered(Numbered { row: row("place"), value: Some(value) }));
    assert_eq!(answer("36"), vec![given(36.0)], "the number typed");
    for text in ["7", "0", "100", "2.5", "many"] {
        assert_eq!(answer(text), Vec::new(), "`{text}` typed");
    }
}

#[test]
fn a_group_folded_hides_its_rows_until_it_is_opened() {
    let mut bench = Bench::new();
    assert!(!bench.shows("Hidden inside"), "a folded group shows its title only");
    let opened = bench.click_on("More");
    assert!(opened.is_empty(), "folding answers no event: {opened:?}");
    assert!(bench.shows("Hidden inside"), "an opened group shows its rows");
    assert_eq!(bench.state.fold(&row("more")), Some(Fold::Open));
}

#[test]
fn a_button_shows_the_icon_its_row_declares_and_a_button_without_one_shows_words_alone() {
    let mut bench = Bench::new();
    let _drawn = bench.frame(Vec::new());
    let make = bench.texts.iter().find(|p| p.text.contains("Make the gear")).map(|p| p.text.clone());
    assert_eq!(make, Some(format!("{GEAR} Make the gear")), "the declared icon stands before the words");
    let check = bench.texts.iter().find(|p| p.text.contains("Check the mesh")).map(|p| p.text.clone());
    assert_eq!(check.as_deref(), Some("Check the mesh"), "a row with no icon draws none");
}

#[test]
fn only_an_item_that_offers_its_delete_draws_a_cross() {
    let mut bench = Bench::new();
    let _drawn = bench.frame(Vec::new());
    let crosses = bench.texts.iter().filter(|p| p.text.contains(CROSS)).count();
    assert_eq!(crosses, 1, "one item of the two offers its delete");
}

/// AN ITEM'S NOTE AND ITS STATE ARE DRAWN AFTER ITS WORDS, apart from them: the words stay the item's label, the note a
/// text of its own on the same line to their right, the state after the note, as the released rows of joints wrote the
/// kind and parts after the name and the fault after them.
#[test]
fn an_items_note_and_state_are_drawn_after_its_words_apart_from_them() {
    let mut bench = Bench::new();
    let _drawn = bench.frame(Vec::new());
    let words = bench.texts.iter().find(|p| p.text == "Second item").map(|p| p.rect);
    let note = bench.texts.iter().find(|p| p.text == "held twice").map(|p| p.rect);
    let said = bench.texts.iter().find(|p| p.text.contains("cannot hold")).map(|p| p.rect);
    match (words, note, said) {
        (Some(words), Some(note), Some(said)) => {
            let same_line = |rect: Rect| (rect.center().y - words.center().y).abs() < words.height();
            assert!(note.left() >= words.right() && same_line(note), "the note {note:?} after {words:?}");
            assert!(said.left() >= note.right() && same_line(said), "the state {said:?} after the note {note:?}");
        }
        other => panic!("the item's words, its note and its state drawn apart: {other:?}"),
    }
}

/// AN ITEM OF A CARRIED LIST let go on the lower half of another answers it carried after that one; the same drag on a
/// list whose items are not carried answers no carry; Esc during the carry gives it up in words and moves nothing.
#[test]
fn an_item_of_a_carried_list_let_go_on_another_answers_list_carried_and_a_fixed_list_never() {
    let carried = DeclaredEvent::Row(UiEvent::ListCarried(ListCarried {
        row: row("items"),
        item: row("first"),
        onto: row("second"),
        zone: DropZone::After,
    }));
    let is_carry = |event: &DeclaredEvent| matches!(event, DeclaredEvent::Row(UiEvent::ListCarried(_)));
    for carry in [ListCarry::Between, ListCarry::BetweenAndInto] {
        let mut bench = Bench::new();
        bench.card = carried_card(carry);
        let from = bench.at("First item").expect("the first item");
        let second = bench.at("Second item").expect("the second item");
        let to = second + vec2(0.0, 6.0);
        let events = bench.drag(Way { from, to }, Esc::NotPressed);
        assert!(events.contains(&carried), "{carry:?}: the first item carried after the second: {events:?}");
        let mut bench = Bench::new();
        bench.card = carried_card(carry);
        let events = bench.drag(Way { from, to }, Esc::Pressed);
        assert!(!events.iter().any(is_carry), "{carry:?}: Esc moves nothing: {events:?}");
        assert!(events.iter().any(|event| matches!(event, DeclaredEvent::Said(_))), "{carry:?}: Esc is said");
    }
    let mut bench = Bench::new();
    let from = bench.at("First item").expect("the first item");
    let to = bench.at("Second item").expect("the second item") + vec2(0.0, 6.0);
    let events = bench.drag(Way { from, to }, Esc::NotPressed);
    assert!(!events.iter().any(is_carry), "a fixed list carries nothing: {events:?}");
}

/// A CARRY LET GO WHERE IT LANDS NOWHERE moves nothing: let go beside the list at the height of an item, or let go in
/// a frame the list was not drawn in, after which a click on an item is a pick and no carry.
#[test]
fn a_carry_let_go_beside_the_list_or_while_it_was_not_drawn_moves_nothing() {
    let is_carry = |event: &DeclaredEvent| matches!(event, DeclaredEvent::Row(UiEvent::ListCarried(_)));
    let mut bench = Bench::new();
    bench.card = carried_card(ListCarry::Between);
    let from = bench.at("First item").expect("the first item");
    let second = bench.at("Second item").expect("the second item");
    let beside = egui::pos2(SCREEN.x + 40.0, second.y + 6.0);
    let events = bench.drag(Way { from, to: beside }, Esc::NotPressed);
    assert!(!events.iter().any(is_carry), "let go beside the list: {events:?}");
    let let_go = |event: &DeclaredEvent| matches!(event, DeclaredEvent::LetGo(_));
    assert!(!events.iter().any(let_go), "a list whose rows are not carried onto the view says one was: {events:?}");

    let mut bench = Bench::new();
    bench.card = carried_card(ListCarry::Between);
    let to = second + vec2(0.0, 6.0);
    let press = |at, pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let _moved = bench.frame(vec![Event::PointerMoved(from)]);
    let _pressed = bench.frame(vec![press(from, true)]);
    for step in 1..=8_u8 {
        let _carried = bench.frame(vec![Event::PointerMoved(from + (to - from) * (f32::from(step) / 8.0))]);
    }
    // the release in a frame of an empty card: the list is not drawn
    let empty = DeclaredCard { rows: Vec::new(), ..bench.card.clone() };
    let card = std::mem::replace(&mut bench.card, empty);
    let _let_go = bench.frame(vec![press(to, false)]);
    bench.card = card;
    let events = bench.click(to);
    assert!(!events.iter().any(is_carry), "a carry let go unseen ends with nothing: {events:?}");
    assert!(
        events
            .contains(&DeclaredEvent::Row(UiEvent::ListPicked(ListPicked { row: row("items"), item: row("second") }))),
        "the click after it is a pick: {events:?}"
    );
}
