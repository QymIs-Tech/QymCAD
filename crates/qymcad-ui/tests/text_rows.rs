//! The rows of a window that works on a text, through real frames of the toolkit: a text typed into answers the whole
//! text at every key, another thing named by the row shows its own text and undoes its own edits alone, words of many
//! lines lay out the lines in sight alone, the line at fault alone is washed, the parts beside each other keep the
//! shares of the width they declare, and a part taller than the window scrolls under the wheel where it is declared
//! to.

#[path = "common/words.rs"]
mod english;

use std::num::NonZeroU8;
use std::sync::Arc;

use egui::epaint::Shape;
use egui::{Context, Event, Id, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use qymcad_doc::ValueKey;
use qymcad_phrase::{Phrase, key};
use qymcad_scheme::{Palette, dark};
use qymcad_tool::{
    CodeRow, Column, ColumnHeight, ColumnsRow, DeclaredPanel, IconRef, RowCode, TextGiven, TextRow, UiEvent, UiRow,
};
use qymcad_ui::{
    ButtonIcon, Completion, DeclaredEvent, DeclaredLook, DeclaredState, DeclaredValues, Judged, ToolIcons,
    declared_panel,
};
use qymcad_value::{Ident, Quantity};
use qymcad_words::Words;

const SCREEN: egui::Vec2 = vec2(900.0, 400.0);

/// No values and no icons: these rows show none.
struct Nothing;

impl DeclaredValues for Nothing {
    fn stored(&self, _key: &ValueKey) -> String {
        String::new()
    }
    fn judge(&self, _key: &ValueKey, _text: &str) -> Judged {
        Judged::Taken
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

impl ToolIcons for Nothing {
    fn icon(&self, _icon: &IconRef) -> Option<ButtonIcon<'_>> {
        None
    }
    fn themed(&self, _icon: &IconRef) -> Option<ButtonIcon<'_>> {
        None
    }
}

/// The window of the checks.
struct Screen {
    ctx: Context,
    words: Words,
    palette: Palette,
    state: DeclaredState,
}

/// What a frame answered and drew.
struct Frame {
    events: Vec<DeclaredEvent>,
    words: Vec<Drawn>,
}

/// Words drawn at a place.
struct Drawn {
    text: String,
    at: Pos2,
    /// The pieces of it laid over a colour.
    washed: Vec<String>,
}

impl Screen {
    fn new() -> Screen {
        let words = english::english_words("language-name = English\nleft-part = Left\nright-part = Right\n");
        Screen { ctx: Context::default(), words, palette: dark(), state: DeclaredState::new(Id::new("check")) }
    }

    /// One frame of `rows` with `events`.
    fn frame(&mut self, rows: Vec<UiRow>, events: Vec<Event>) -> Frame {
        let input =
            RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)), events, ..RawInput::default() };
        let panel = DeclaredPanel { rows };
        let mut answered = Vec::new();
        let Screen { ctx, words, palette, state } = self;
        let output = ctx.run_ui(input, |ui| {
            let look = DeclaredLook {
                words,
                palette,
                values: &Nothing,
                completion: Completion::Not,
                icons: &Nothing,
                pointed: None,
                selected: &[],
                renaming: None,
                pictures: None,
            };
            answered.extend(declared_panel(ui, &panel, &look, state));
        });
        let drawn = output.shapes.iter().filter_map(|clipped| {
            let Shape::Text(text) = &clipped.shape else { return None };
            let job = &text.galley.job;
            let coloured =
                job.sections.iter().filter(|section| section.format.background != egui::Color32::TRANSPARENT);
            let washed = coloured
                .filter_map(|section| job.text.get(section.byte_range.start.0..section.byte_range.end.0))
                .map(str::to_owned);
            Some(Drawn { text: text.galley.text().to_owned(), at: text.pos, washed: washed.collect() })
        });
        Frame { events: answered, words: drawn.collect() }
    }
}

fn row(code: &str) -> RowCode {
    RowCode::new(code).expect("a code")
}

/// A text and the thing it is of.
struct Of<'a> {
    of: &'a str,
    text: &'a str,
}

/// A text row of a thing holding its text.
fn text_of(held: &Of<'_>) -> UiRow {
    UiRow::Text(TextRow { id: row("text"), of: held.of.to_owned(), text: Arc::from(held.text), fault: None })
}

/// A click at `at`: the pointer moved, pressed and let go.
fn click(at: Pos2) -> Vec<Event> {
    let press =
        |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    vec![Event::PointerMoved(at), press(true), press(false)]
}

/// The text a frame answered, if it answered one.
fn given(frame: &Frame) -> Option<&TextGiven> {
    frame.events.iter().find_map(|event| {
        let DeclaredEvent::Row(UiEvent::TextGiven(given)) = event else { return None };
        Some(given)
    })
}

#[test]
fn every_key_typed_into_a_text_answers_the_whole_text_of_the_thing_it_is_of() {
    let mut screen = Screen::new();
    let mut held = "one\ntwo".to_owned();
    let place = screen.frame(vec![text_of(&Of { of: "a", text: &held })], Vec::new());
    let at = place.words.iter().find(|drawn| drawn.text == held).expect("the text is drawn").at + vec2(2.0, 4.0);
    let _clicked = screen.frame(vec![text_of(&Of { of: "a", text: &held })], click(at));
    let enter =
        Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    for typed in [Event::Text("x".to_owned()), enter, Event::Text("y".to_owned())] {
        let frame = screen.frame(vec![text_of(&Of { of: "a", text: &held })], vec![typed.clone()]);
        let given = given(&frame).unwrap_or_else(|| panic!("{typed:?} answered nothing"));
        assert_eq!(given.of, "a");
        assert_eq!(given.row.as_str(), "text");
        assert_eq!(given.text.len(), held.len() + 1, "{typed:?} gave {:?}", given.text);
        held.clone_from(&given.text);
    }
    assert!(held.contains("x\ny"), "the keys went elsewhere: {held:?}");
}

/// Each line of a text named at fault in turn, and none: that line alone is washed.
#[test]
fn the_line_at_fault_alone_is_washed() {
    let mut screen = Screen::new();
    for fault in [None, Some(1), Some(2), Some(3)] {
        let text = TextRow { id: row("text"), of: "a".to_owned(), text: Arc::from("one\ntwo\nthree"), fault };
        let frame = screen.frame(vec![UiRow::Text(text)], Vec::new());
        let washed: Vec<&str> =
            frame.words.iter().flat_map(|drawn| &drawn.washed).map(|line| line.trim_end()).collect();
        let expected: Vec<&str> =
            fault.and_then(|line| ["one", "two", "three"].get(line - 1).copied()).into_iter().collect();
        assert_eq!(washed, expected, "the fault of line {fault:?}");
    }
}

/// Another file shown in the row while the keyboard is in it shows its own text, and an undo there never brings back
/// the text of the one before.
#[test]
fn another_thing_shows_its_own_text_at_once_and_undoes_no_edit_of_the_one_before() {
    let mut screen = Screen::new();
    let first = screen.frame(vec![text_of(&Of { of: "a", text: "alpha" })], Vec::new());
    let at = first.words.iter().find(|drawn| drawn.text == "alpha").expect("the text is drawn").at + vec2(2.0, 4.0);
    let _clicked = screen.frame(vec![text_of(&Of { of: "a", text: "alpha" })], click(at));
    let typed = screen.frame(vec![text_of(&Of { of: "a", text: "alpha" })], vec![Event::Text("x".to_owned())]);
    assert!(given(&typed).is_some(), "GUARD: the first text takes the key");
    let other = screen.frame(vec![text_of(&Of { of: "b", text: "beta" })], Vec::new());
    assert!(other.words.iter().any(|drawn| drawn.text == "beta"), "the second text is not shown at once");
    let _clicked = screen.frame(vec![text_of(&Of { of: "b", text: "beta" })], click(at));
    let undo =
        Event::Key { key: Key::Z, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND };
    let undone = screen.frame(vec![text_of(&Of { of: "b", text: "beta" })], vec![undo]);
    assert!(given(&undone).is_none_or(|given| given.text == "beta"), "the undo brought another text");
    assert!(undone.words.iter().all(|drawn| !drawn.text.contains("alpha")), "the first text came back");
}

/// Only the lines in sight of words of a hundred thousand lines are drawn, each beside its own number.
#[test]
fn only_the_lines_in_sight_of_long_words_are_laid_out() {
    let mut screen = Screen::new();
    let lines: Arc<[String]> = (1..=100_000).map(|line| format!("G1 X{line}")).collect();
    let code = || vec![UiRow::Code(CodeRow { id: row("code"), lines: Arc::clone(&lines) })];
    let _first = screen.frame(code(), Vec::new());
    let frame = screen.frame(code(), Vec::new());
    let shown: Vec<&Drawn> = frame.words.iter().filter(|drawn| drawn.text.starts_with("G1 ")).collect();
    let last = shown.iter().map(|drawn| drawn.at.y).fold(0.0_f32, f32::max);
    assert!((10..200).contains(&shown.len()), "{} lines are laid out", shown.len());
    assert!(last > SCREEN.y * 0.8, "the lines end at {last}, short of the height they have");
    let first = shown.first().expect("a line");
    let number = frame.words.iter().find(|drawn| drawn.text.trim() == "1").expect("the number of the first line");
    assert!(
        (number.at.y - first.at.y).abs() < 2.0 && number.at.x < first.at.x,
        "the number stands apart from its line"
    );
}

/// Parts of the shares 1 and 3: the second begins a quarter of the width in, however wide the words of the first are.
#[test]
fn parts_beside_each_other_keep_their_shares_whatever_they_hold() {
    let share = |of| NonZeroU8::new(of).expect("a share");
    let mut begins = Vec::new();
    for wide in ["G1", "G1 X1.000 Y2.000 Z3.000 F1000 ; a comment far wider than the part that holds it"] {
        let mut screen = Screen::new();
        let left = UiRow::Code(CodeRow { id: row("code"), lines: Arc::from([wide.to_owned()]) });
        let columns = vec![
            Column { share: share(1), rows: vec![left], height: ColumnHeight::Held },
            Column {
                share: share(3),
                rows: vec![UiRow::Note(Phrase::new(key!("right-part")))],
                height: ColumnHeight::Scrolled,
            },
        ];
        let rows = vec![UiRow::Columns(ColumnsRow { id: row("columns"), columns })];
        let frame = screen.frame(rows, Vec::new());
        let right = frame.words.iter().find(|drawn| drawn.text == "Right").expect("the second part is drawn");
        begins.push(right.at.x);
    }
    let [narrow, wide] = begins[..] else { panic!("two windows") };
    assert!((narrow - wide).abs() < 0.5, "the words of the first part moved the second: {narrow} -> {wide}");
    assert!((narrow / SCREEN.x - 0.25).abs() < 0.03, "the second part begins at {narrow}");
}

/// A part of forty notes and a last one, taller than the window, wheeled down over it: the last note comes into the
/// window where the part scrolls, and stays below it where its rows hold the height themselves.
#[test]
fn a_part_taller_than_the_window_scrolls_to_its_last_row_where_it_is_declared_to() {
    let share = NonZeroU8::new(1).expect("a share");
    let mut reached = Vec::new();
    for height in [ColumnHeight::Scrolled, ColumnHeight::Held] {
        let mut screen = Screen::new();
        let notes = std::iter::repeat_n(key!("right-part"), 40).chain([key!("left-part")]);
        let rows = notes.map(|note| UiRow::Note(Phrase::new(note))).collect();
        let columns = || {
            let column = Column { share, rows: Vec::clone(&rows), height };
            vec![UiRow::Columns(ColumnsRow { id: row("columns"), columns: vec![column] })]
        };
        let over = Pos2::new(SCREEN.x / 2.0, SCREEN.y / 2.0);
        let _moved = screen.frame(columns(), vec![Event::PointerMoved(over)]);
        let wheel = || Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: vec2(0.0, -20.0),
            modifiers: Modifiers::NONE,
            phase: egui::TouchPhase::Move,
        };
        for _turn in 0..10 {
            let _wheeled = screen.frame(columns(), vec![wheel()]);
        }
        let frame = screen.frame(columns(), Vec::new());
        let last = frame.words.iter().find(|drawn| drawn.text == "Left").map(|drawn| drawn.at.y);
        reached.push(last.is_some_and(|y| y < SCREEN.y));
    }
    assert_eq!(reached, [true, false], "the last note reached where the part scrolls, and only there");
}
