//! The value field driven through real frames of the toolkit: keys, text and pointer events in `RawInput`, the
//! field's state kept by the check as a caller keeps it, a commit written back as the caller writes it.
//!
//! One table holds what a person does and what they must meet: typing, Enter, Escape, Tab and a click elsewhere, a
//! refusal that keeps the text and the caret, the completion list (opened by typing a name or by Ctrl+Space, eight rows,
//! the arrows, the insertion at the caret that keeps the rest of the formula), and the selection of what the field
//! holds when it takes the focus.

#[path = "common/words.rs"]
mod english;

use english::english_words;

use std::collections::BTreeMap;

use egui::epaint::{ClippedShape, Shape};
use egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};
use qymcad_doc::{
    AnyId, AutoName, ComponentKind, ComponentRec, Document, DriverPath, DriverRow, DriverStep, Grounding, Id, IdAlloc,
    Name, NameKind, ValueInput, ValueKey, Visibility,
};
use qymcad_math::Placement;
use qymcad_notice::Notice;
use qymcad_phrase::{Phrase, key};
use qymcad_scheme::{Palette, dark};
use qymcad_tool::NumberEmpty;
use qymcad_ui::{
    Completion, Drivers, FieldContext, FieldEvent, FieldState, Focus, Judged, ListRow, ListState, NumberEvent,
    NumberGiven, NumberView, Step as NumberStep, expr_field, number_field,
};
use qymcad_value::{Ident, NumberKind, Quantity, Range, ValueSpec, ZeroRule};
use qymcad_words::Words;

#[path = "field/completion_cases.rs"]
mod completion_cases;

/// The words the checks read on screen.
const ENGLISH: &str = "language-name = English
field-comes-to = = { $value }{ $unit }
unit-mm-suffix = { \" mm\" }
unit-deg-suffix = { \" deg\" }
par-more = and { $n } more
par-no-value = no value
sk-expr-placeholder = expression
f-number-or-expr = 50 or w/2
field-path-join = { $outer }.{ $inner }
free-words = { $text }
name-auto-assembly = Assembly { $ordinal }
name-assembly = Assembly
";

/// The width of the field in the checks, in points.
const WIDTH: f32 = 160.0;

fn words() -> Words {
    english_words(ENGLISH)
}

/// The value the checks' field edits: a length from 0 to 1000 mm.
fn length_spec() -> ValueSpec {
    ValueSpec {
        quantity: Quantity::Length,
        range: Range::new(0.0..=1000.0).expect("a range"),
        number: NumberKind::Real,
        zero: ZeroRule::Takes,
    }
}

/// The named values a formula may read.
#[derive(Clone, Copy)]
enum Named {
    /// `len` 10, `length` 12, `width` 4.
    Few,
    /// `a0` .. `a9`, each worth its number: more than the list shows.
    Many,
    /// `span` a length of 12.5 mm, `spin` an angle of 30 deg.
    Measured,
    /// `depth` 3, living in the top assembly; its path step carries a typed name the assembly does not hold.
    Placed,
}

fn drivers_of(named: Named) -> Vec<DriverRow> {
    let mut ids = IdAlloc::past(1, None);
    let length = |name: &str, value: f64| Driver {
        name: name.to_owned(),
        value,
        quantity: Quantity::Length,
        path: DriverPath::default(),
    };
    let pairs: Vec<Driver> = match named {
        Named::Few => vec![length("len", 10.0), length("length", 12.0), length("width", 4.0)],
        Named::Many => (0..10).map(|n| length(&format!("a{n}"), f64::from(n))).collect(),
        Named::Measured => {
            let spin = Driver { quantity: Quantity::Angle, ..length("spin", 30.0) };
            vec![length("span", 12.5), spin]
        }
        Named::Placed => {
            let step = DriverStep { item: AnyId::Component(top()), name: Name::Given("Old".to_owned()) };
            vec![Driver { path: DriverPath { steps: vec![step] }, ..length("depth", 3.0) }]
        }
    };
    pairs
        .into_iter()
        .map(|driver| DriverRow {
            name: Ident::new(&driver.name).expect("a name"),
            key: ValueKey::Param(ids.fresh()),
            path: driver.path,
            value: Ok(driver.value),
            quantity: driver.quantity,
        })
        .collect()
}

/// A named value of the checks.
struct Driver {
    name: String,
    value: f64,
    quantity: Quantity,
    path: DriverPath,
}

/// The id of the top assembly of the checks' document.
fn top() -> Id<ComponentRec> {
    IdAlloc::past(1, None).fresh()
}

/// The document the rows are read in: its root assembly only, under the name the program made for it.
fn document() -> Document {
    let root = ComponentRec {
        id: top(),
        name: Name::Auto(AutoName { kind: NameKind::Assembly, ordinal: 1 }),
        kind: ComponentKind::Assembly,
        parent: None,
        order: 0,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: Grounding::Grounded,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    };
    Document::new(root).expect("a root assembly")
}

/// The judge a caller builds over the document's check: the formula over the named values, then the spec.
fn judge(text: &str, rows: &[DriverRow]) -> Judged {
    let mut scope: BTreeMap<Ident, f64> = BTreeMap::new();
    for row in rows {
        if let Ok(value) = row.value {
            scope.insert(row.name.clone(), value);
        }
    }
    let number = match ValueInput::of_text(text) {
        Err(error) => return Judged::refused(Notice::of(&error)),
        Ok(ValueInput::Literal(number)) => Ok(number),
        Ok(ValueInput::Formula(formula)) => formula.eval(&scope),
    };
    match number {
        Err(error) => Judged::refused(Notice::of(&error)),
        Ok(number) => match length_spec().judge(number) {
            Ok(taken) => Judged::Number(taken),
            Err(limit) => Judged::refused(Notice::of(&limit)),
        },
    }
}

/// A field on a screen, kept by the check as a caller keeps it.
struct Bench {
    ctx: Context,
    state: FieldState,
    stored: String,
    rows: Vec<DriverRow>,
    doc: Document,
    words: Words,
    palette: Palette,
    /// The commits and cancels the field answered, in order.
    answers: Vec<FieldEvent>,
}

/// What a frame drew: the texts painted.
struct Drawn {
    texts: Vec<String>,
}

impl Bench {
    fn new(stored: &str, named: Named) -> Bench {
        Bench {
            ctx: Context::default(),
            state: FieldState::new(egui::Id::new("the field of the check")),
            stored: stored.to_owned(),
            rows: drivers_of(named),
            doc: document(),
            words: words(),
            palette: dark(),
            answers: Vec::new(),
        }
    }

    /// One frame with these events; the field takes the keyboard on it when `focus` says so.
    fn frame(&mut self, events: Vec<Event>, focus: Focus) -> Drawn {
        let input = RawInput {
            events,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 600.0))),
            ..RawInput::default()
        };
        let rows = self.rows.clone();
        let judge_text = |text: &str| judge(text, &rows);
        let hint = Phrase::new(key!("sk-expr-placeholder"));
        let mut answered = FieldEvent::None;
        let output = self.ctx.run_ui(input, |ui| {
            let ctx = FieldContext {
                stored: &self.stored,
                judge: &judge_text,
                completion: Completion::Offered(Drivers { rows: &rows, view: self.doc.view() }),
                focus,
                width: WIDTH,
                hint: &hint,
                quantity: Quantity::Length,
                words: &self.words,
                palette: &self.palette,
                said: qymcad_ui::SaidAt::UnderField,
            };
            answered = expr_field(ui, &self.state, &ctx);
        });
        self.state.follow(&answered);
        match &answered {
            FieldEvent::Commit(text) => {
                self.stored.clone_from(text);
                self.answers.push(answered.clone());
            }
            FieldEvent::Cancel | FieldEvent::Escaped => self.answers.push(answered.clone()),
            FieldEvent::None | FieldEvent::Typing(_) => {}
        }
        Drawn { texts: texts_of(&output.shapes) }
    }

    fn focused(&self) -> bool {
        self.ctx.memory(|memory| memory.has_focus(self.state.id()))
    }
}

/// Every text painted in a frame.
fn texts_of(shapes: &[ClippedShape]) -> Vec<String> {
    let mut texts = Vec::new();
    for clipped in shapes {
        collect(&clipped.shape, &mut texts);
    }
    texts
}

fn collect(shape: &Shape, texts: &mut Vec<String>) {
    if let Shape::Text(text) = shape {
        texts.push(text.galley.text().to_owned());
    }
    if let Shape::Vec(inner) = shape {
        for shape in inner {
            collect(shape, texts);
        }
    }
}

/// A key pressed and the modifiers held.
#[derive(Clone, Copy)]
struct Chord {
    key: Key,
    modifiers: Modifiers,
}

/// A key pressed several times in one frame.
#[derive(Clone, Copy)]
struct Repeated {
    key: Key,
    times: usize,
}

/// Where a click lands.
#[derive(Clone, Copy)]
enum Spot {
    /// On the field's text box (the field is the first widget, at the top left).
    Field,
    /// Far from every widget.
    Away,
}

/// What the person does, one frame each (a click is two: press, then release).
#[derive(Clone, Copy)]
enum Step {
    /// The field opens and takes the keyboard, as a tool's first field does.
    Open,
    /// Text typed.
    Type(&'static str),
    /// A key pressed alone.
    Press(Key),
    /// A key pressed with modifiers.
    Chord(Chord),
    /// A key pressed several times in one frame.
    Repeat(Repeated),
    /// A click of the primary button.
    Click(Spot),
}

impl Bench {
    fn run(&mut self, step: Step) {
        let key = |chord: Chord| Event::Key {
            key: chord.key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: chord.modifiers,
        };
        match step {
            Step::Open => {
                self.frame(Vec::new(), Focus::Takes);
            }
            Step::Type(text) => {
                self.frame(vec![Event::Text(text.to_owned())], Focus::Waits);
            }
            Step::Press(pressed) => {
                self.frame(vec![key(Chord { key: pressed, modifiers: Modifiers::NONE })], Focus::Waits);
            }
            Step::Chord(chord) => {
                self.frame(vec![key(chord)], Focus::Waits);
            }
            Step::Repeat(repeated) => {
                let one = key(Chord { key: repeated.key, modifiers: Modifiers::NONE });
                self.frame(vec![one; repeated.times], Focus::Waits);
            }
            Step::Click(spot) => {
                let pos = match spot {
                    Spot::Field => Pos2::new(20.0, 8.0),
                    Spot::Away => Pos2::new(700.0, 500.0),
                };
                let button = |pressed| Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                // As a person's click comes: the field is on screen, the pointer comes over it, the button goes down,
                // the button comes up - each in a frame of its own. The toolkit finds what is under a press among the
                // widgets the frame before laid, so a press in the first frame of the field meets nothing.
                self.frame(Vec::new(), Focus::Waits);
                self.frame(vec![Event::PointerMoved(pos)], Focus::Waits);
                self.frame(vec![button(true)], Focus::Waits);
                self.frame(vec![button(false)], Focus::Waits);
            }
        }
    }
}

/// What the field answered last of a commit and a cancel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    Commit(&'static str),
    Cancel,
    Nothing,
}

/// Whether the completion list is open at the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Listed {
    Open,
    Closed,
}

/// Where the keyboard is at the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Keyboard {
    InField,
    Elsewhere,
}

/// What the person meets at the end of a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct End {
    answered: Answer,
    /// The text being typed; none when the field shows what the document holds.
    typed: Option<&'static str>,
    list: Listed,
    keyboard: Keyboard,
}

/// A row of the behaviour table.
struct Row {
    why: &'static str,
    stored: &'static str,
    named: Named,
    steps: &'static [Step],
    end: End,
}

const fn editing(typed: &'static str, list: Listed) -> End {
    End { answered: Answer::Nothing, typed: Some(typed), list, keyboard: Keyboard::InField }
}

const fn answered(answer: Answer) -> End {
    End { answered: answer, typed: None, list: Listed::Closed, keyboard: Keyboard::Elsewhere }
}

const CTRL_SPACE: Step = Step::Chord(Chord { key: Key::Space, modifiers: Modifiers::COMMAND });

/// What a person does to a field and what they must meet.
const ROWS: &[Row] = &[
    Row {
        why: "focusing selects what the field holds: typing replaces it",
        stored: "5",
        named: Named::Few,
        steps: &[Step::Open, Step::Type("7")],
        end: editing("7", Listed::Closed),
    },
    Row {
        why: "a click into the field selects what it holds",
        stored: "12.5",
        named: Named::Few,
        steps: &[Step::Click(Spot::Field), Step::Type("7")],
        end: editing("7", Listed::Closed),
    },
    Row {
        why: "Enter commits what was typed",
        stored: "5",
        named: Named::Few,
        steps: &[Step::Open, Step::Type("7"), Step::Press(Key::Enter)],
        end: answered(Answer::Commit("7")),
    },
    Row {
        why: "Tab commits what was typed",
        stored: "5",
        named: Named::Few,
        steps: &[Step::Open, Step::Type("7"), Step::Press(Key::Tab)],
        end: answered(Answer::Commit("7")),
    },
    Row {
        why: "a click elsewhere commits what was typed",
        stored: "5",
        named: Named::Few,
        steps: &[Step::Open, Step::Type("7"), Step::Click(Spot::Away)],
        end: answered(Answer::Commit("7")),
    },
    Row {
        why: "Escape gives back what the document holds",
        stored: "5",
        named: Named::Few,
        steps: &[Step::Open, Step::Type("7"), Step::Press(Key::Escape)],
        end: answered(Answer::Cancel),
    },
    Row {
        why: "leaving with nothing typed commits nothing",
        stored: "5",
        named: Named::Few,
        steps: &[Step::Open, Step::Press(Key::Enter)],
        end: answered(Answer::Cancel),
    },
    Row {
        why: "a refused text keeps its letters and the caret stays in the field",
        stored: "5",
        named: Named::Few,
        steps: &[Step::Open, Step::Type("-3"), Step::Press(Key::Enter), Step::Type("")],
        end: editing("-3", Listed::Closed),
    },
    Row {
        why: "a refused text is still given back by Escape",
        stored: "5",
        named: Named::Few,
        steps: &[Step::Open, Step::Type("-3"), Step::Press(Key::Enter), Step::Press(Key::Escape)],
        end: answered(Answer::Cancel),
    },
    Row {
        why: "a formula over a value is committed as typed",
        stored: "5",
        named: Named::Few,
        steps: &[Step::Open, Step::Type("width*2"), Step::Press(Key::Enter)],
        end: answered(Answer::Commit("width*2")),
    },
    Row {
        why: "typing a name opens the list",
        stored: "",
        named: Named::Few,
        steps: &[Step::Open, Step::Type("w")],
        end: editing("w", Listed::Open),
    },
    Row {
        why: "typing a number does not open the list: a number has no name to be finished into",
        stored: "",
        named: Named::Few,
        steps: &[Step::Open, Step::Type("2")],
        end: editing("2", Listed::Closed),
    },
    Row {
        why: "the first Escape closes the list and the field stays",
        stored: "",
        named: Named::Few,
        steps: &[Step::Open, Step::Type("le"), Step::Press(Key::Escape)],
        end: editing("le", Listed::Closed),
    },
    Row {
        why: "the second Escape gives the text back",
        stored: "5",
        named: Named::Few,
        steps: &[Step::Open, Step::Type("le"), Step::Press(Key::Escape), Step::Press(Key::Escape)],
        end: answered(Answer::Cancel),
    },
    Row {
        why: "Enter puts the first row in place of the word at the caret",
        stored: "",
        named: Named::Few,
        steps: &[Step::Open, Step::Type("10+le"), Step::Press(Key::Enter)],
        end: editing("10+len", Listed::Closed),
    },
    Row {
        why: "Tab puts the first row in place of the word at the caret",
        stored: "",
        named: Named::Few,
        steps: &[Step::Open, Step::Type("wi"), Step::Press(Key::Tab)],
        end: editing("width", Listed::Closed),
    },
    Row {
        why: "after the insertion Enter commits the formula",
        stored: "",
        named: Named::Few,
        steps: &[Step::Open, Step::Type("10+le"), Step::Press(Key::Enter), Step::Press(Key::Enter)],
        end: answered(Answer::Commit("10+len")),
    },
    Row {
        why: "a name typed in full is committed by one Enter",
        stored: "",
        named: Named::Few,
        steps: &[Step::Open, Step::Type("len"), Step::Press(Key::Enter)],
        end: answered(Answer::Commit("len")),
    },
    Row {
        why: "Ctrl+Space opens the list in the middle of a formula; the insertion keeps the rest and the caret \
                  lands after the name",
        stored: "",
        named: Named::Few,
        steps: &[
            Step::Open,
            Step::Type("10+le*2"),
            Step::Press(Key::ArrowLeft),
            Step::Press(Key::ArrowLeft),
            CTRL_SPACE,
            Step::Press(Key::Enter),
            Step::Type("0"),
        ],
        end: editing("10+len0*2", Listed::Closed),
    },
    Row {
        why: "the arrows choose a row and stop at the eighth, the last the list shows",
        stored: "",
        named: Named::Many,
        steps: &[
            Step::Open,
            Step::Type("a"),
            Step::Repeat(Repeated { key: Key::ArrowDown, times: 9 }),
            Step::Press(Key::Enter),
        ],
        end: editing("a7", Listed::Closed),
    },
    Row {
        why: "the arrow up comes back to the row above",
        stored: "",
        named: Named::Many,
        steps: &[
            Step::Open,
            Step::Type("a"),
            Step::Repeat(Repeated { key: Key::ArrowDown, times: 3 }),
            Step::Press(Key::ArrowUp),
            Step::Press(Key::Enter),
        ],
        end: editing("a2", Listed::Closed),
    },
];

#[test]
fn every_row_of_the_field_behaviour_table_meets_the_person_as_it_says() {
    let mut failures = Vec::new();
    for row in ROWS {
        let mut bench = Bench::new(row.stored, row.named);
        for step in row.steps {
            bench.run(*step);
        }
        let met = Met {
            answered: match bench.answers.last() {
                Some(FieldEvent::Commit(text)) => format!("commit {text}"),
                Some(FieldEvent::Cancel | FieldEvent::Escaped) => "cancel".to_owned(),
                Some(FieldEvent::None | FieldEvent::Typing(_)) | None => "nothing".to_owned(),
            },
            typed: bench.state.editing().map(str::to_owned),
            list: match bench.state.list() {
                ListState::Open(_) => Listed::Open,
                ListState::Closed => Listed::Closed,
            },
            keyboard: if bench.focused() { Keyboard::InField } else { Keyboard::Elsewhere },
        };
        let want = Met::of(&row.end);
        if met != want {
            failures.push(format!("{}:\n  met  {met:?}\n  want {want:?}", row.why));
        }
    }
    assert!(failures.is_empty(), "{} rows failed:\n{}", failures.len(), failures.join("\n"));
}

/// What a row met, in words a failure prints.
#[derive(Debug, PartialEq, Eq)]
struct Met {
    answered: String,
    typed: Option<String>,
    list: Listed,
    keyboard: Keyboard,
}

impl Met {
    fn of(end: &End) -> Met {
        Met {
            answered: match end.answered {
                Answer::Commit(text) => format!("commit {text}"),
                Answer::Cancel => "cancel".to_owned(),
                Answer::Nothing => "nothing".to_owned(),
            },
            typed: end.typed.map(str::to_owned),
            list: end.list,
            keyboard: end.keyboard,
        }
    }
}

/// The box writes what a formula comes to once, with no unit (the unit stands beside the field), its digits by the
/// one display of a number: trailing zeros left out, "= 20" under `len*2` at a `len` of 10.
#[test]
fn a_formula_shows_the_number_it_comes_to_once_through_the_one_display() {
    let mut bench = Bench::new("len*2", Named::Few);
    let drawn = bench.frame(Vec::new(), Focus::Waits);
    let captions: Vec<&String> = drawn.texts.iter().filter(|text| text.starts_with('=')).collect();
    assert_eq!(captions, vec!["= 20"], "texts painted: {:?}", drawn.texts);
}

#[test]
fn a_completion_row_shows_its_number_with_the_digits_and_unit_of_its_quantity() {
    let mut bench = Bench::new("", Named::Measured);
    bench.run(Step::Open);
    bench.run(Step::Type("sp"));
    let drawn = bench.frame(Vec::new(), Focus::Waits);
    assert_eq!(bench.state.list(), ListState::Open(ListRow::First), "typing a name opens the list");
    for wanted in ["12.5 mm", "30 deg"] {
        assert!(drawn.texts.iter().any(|text| text == wanted), "{wanted} not painted: {:?}", drawn.texts);
    }
}

#[test]
fn a_completion_row_names_the_records_of_its_path_as_the_document_shows_them() {
    let mut bench = Bench::new("", Named::Placed);
    bench.run(Step::Open);
    bench.run(Step::Type("de"));
    let drawn = bench.frame(Vec::new(), Focus::Waits);
    assert_eq!(bench.state.list(), ListState::Open(ListRow::First), "typing a name opens the list");
    // the root is the document itself: unnamed, it reads the word of an assembly with no ordinal
    assert!(drawn.texts.iter().any(|text| text == "Assembly"), "the path not painted: {:?}", drawn.texts);
    assert!(drawn.texts.iter().all(|text| text != "Old"), "the path painted a name the record does not hold");
}

#[test]
fn a_plain_number_has_no_caption_and_a_refused_text_says_why_once_under_the_field() {
    let mut bench = Bench::new("12.5", Named::Few);
    let drawn = bench.frame(Vec::new(), Focus::Waits);
    assert!(drawn.texts.iter().all(|text| !text.starts_with('=')), "texts painted: {:?}", drawn.texts);

    let mut bench = Bench::new("-3", Named::Few);
    let drawn = bench.frame(Vec::new(), Focus::Waits);
    let reasons = drawn.texts.iter().filter(|text| text.contains("cmd-value-out-of-range")).count();
    assert_eq!(reasons, 1, "texts painted: {:?}", drawn.texts);
}

#[test]
fn a_number_field_sets_the_number_a_formula_comes_to_refuses_one_out_of_range_and_empties_only_an_unknown_one() {
    /// A text typed over the number held (an empty one erases it) and what the field answers.
    struct Typed {
        text: &'static str,
        held: Option<f64>,
        empty: NumberEmpty,
        want: NumberEvent,
    }
    let typed = |text, empty, want| Typed { text, held: Some(5.0), empty, want };
    let rows = [
        typed("30*2", NumberEmpty::Refused, NumberEvent::Set(60.0)),
        typed("2000", NumberEmpty::Refused, NumberEvent::None),
        typed("", NumberEmpty::Refused, NumberEvent::None),
        typed("", NumberEmpty::Unknown, NumberEvent::Emptied),
        typed("30*2", NumberEmpty::Unknown, NumberEvent::Set(60.0)),
        Typed { text: "7", held: None, empty: NumberEmpty::Unknown, want: NumberEvent::Set(7.0) },
    ];
    let words = words();
    let palette = dark();
    for row in rows {
        let ctx = Context::default();
        let mut state = FieldState::new(egui::Id::new("a number of the check"));
        let mut last = NumberEvent::None;
        // the field on screen, the pointer over it, the button down, the button up: each a frame, as a click comes
        let frames = [
            Vec::new(),
            vec![Event::PointerMoved(Pos2::new(20.0, 8.0))],
            vec![click(Button::Down)],
            vec![click(Button::Up)],
        ]
        .into_iter()
        .chain([erased_or_typed(row.text), vec![press(Key::Enter)]]);
        for events in frames {
            let input = RawInput { events, ..RawInput::default() };
            let mut event = NumberEvent::None;
            let _output = ctx.run_ui(input, |ui| {
                let view = NumberView {
                    field: &state,
                    value: row.held,
                    spec: length_spec(),
                    empty: row.empty,
                    step: NumberStep::None,
                    width: WIDTH,
                    words: &words,
                    palette: &palette,
                };
                event = number_field(ui, &view);
            });
            match &event {
                NumberEvent::Typing(next) => state.clone_from(next),
                NumberEvent::Set(_) | NumberEvent::Emptied | NumberEvent::Cancel => state.follow(&FieldEvent::Cancel),
                NumberEvent::None => {}
            }
            last = event;
        }
        let refused_typing = matches!(&last, NumberEvent::None | NumberEvent::Typing(_));
        let given = match row.want {
            NumberEvent::Set(value) => Some(NumberGiven::Number(value)),
            NumberEvent::Emptied => Some(NumberGiven::Unknown),
            NumberEvent::None | NumberEvent::Typing(_) | NumberEvent::Cancel => None,
        };
        assert_eq!(last.clone().followed(&mut state.clone()), given, "{:?}: what is given", row.text);
        match row.want {
            NumberEvent::Set(_) | NumberEvent::Emptied => assert_eq!(last, row.want, "{}", row.text),
            NumberEvent::None | NumberEvent::Typing(_) | NumberEvent::Cancel => {
                assert!(refused_typing, "{}: {last:?}", row.text);
                assert_eq!(state.editing(), Some(row.text), "{}: the refused text is kept", row.text);
            }
        }
    }
}

/// The events of a text typed into a field: an empty text is the one character of the number held erased.
fn erased_or_typed(text: &str) -> Vec<Event> {
    if text.is_empty() {
        return vec![press(Key::Backspace)];
    }
    vec![Event::Text(text.to_owned())]
}

/// A move of the primary button.
#[derive(Clone, Copy)]
enum Button {
    Down,
    Up,
}

/// The primary button pressed or released over the field.
fn click(button: Button) -> Event {
    Event::PointerButton {
        pos: Pos2::new(20.0, 8.0),
        button: PointerButton::Primary,
        pressed: matches!(button, Button::Down),
        modifiers: Modifiers::NONE,
    }
}

fn press(key: Key) -> Event {
    Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }
}

/// A length stored in millimetres reads in millimetres, the unit standing beside the field; the field focused and left
/// with nothing typed, or with the very digits it shows typed again, changes nothing, and a number typed is committed
/// as typed, in millimetres.
#[test]
fn a_stored_length_reads_and_is_typed_in_millimetres() {
    let mut bench = Bench::new("25.4", Named::Few);
    let drawn = bench.frame(Vec::new(), Focus::Waits);
    assert!(drawn.texts.iter().any(|text| text == "25.4"), "25.4 mm reads 25.4: {:?}", drawn.texts);

    bench.run(Step::Open);
    bench.run(Step::Press(Key::Enter));
    assert_eq!(bench.answers.last(), Some(&FieldEvent::Cancel), "focused and left: {:?}", bench.answers);
    assert_eq!(bench.stored, "25.4", "the value stands");

    bench.run(Step::Click(Spot::Field));
    bench.run(Step::Type("25.4"));
    bench.run(Step::Press(Key::Enter));
    assert_eq!(bench.answers.last(), Some(&FieldEvent::Cancel), "the digits shown typed again: {:?}", bench.answers);
    assert_eq!(bench.stored, "25.4", "the value stands");

    bench.run(Step::Click(Spot::Field));
    bench.run(Step::Type("2"));
    bench.run(Step::Press(Key::Enter));
    assert_eq!(bench.answers.last(), Some(&FieldEvent::Commit("2".to_owned())), "{:?}", bench.answers);
    let drawn = bench.frame(Vec::new(), Focus::Waits);
    assert!(drawn.texts.iter().any(|text| text == "2"), "2 mm reads 2: {:?}", drawn.texts);
}
