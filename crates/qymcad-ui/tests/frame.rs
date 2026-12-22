//! The frame of the tool in hand driven through real frames of the toolkit: keys, text and pointer events in
//! `RawInput`, the tool's read side built as the host builds it ([`ToolView`]), the events the drawing answers handed
//! to a stand-in of the host that keeps the fields, the keyboard and the slots as the host does.
//!
//! Contracts: typing into the box answers the text typed, Enter applies, Tab and Shift+Tab are the host's and leave the
//! toolkit's focus where it was, the first Esc gives the keyboard up; every option of the bar answers its own event and
//! a shut Apply answers nothing; the plate says what stands; the box is laid by the one rule; a field anchored at a
//! handle stands beside the handle the view laid; a refusal standing at a field is said under it; the name row of a
//! field answers the name typed; a field of words lists the rows of its list that hold what is typed and types a row
//! clicked; the words a tool offers are said every frame.

#[path = "common/words.rs"]
mod english;

use english::english_words;

use egui::epaint::{ClippedShape, Shape};
use egui::{Context, Event, Id, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use qymcad_doc::{
    ComponentKind, ComponentRec, Document, FeatureCode, FeatureField, Grounding, IdAlloc, Name, Refusal, RefusalCode,
    RefusalPlace, Visibility,
};
use qymcad_math::{Placement, Point3};
use qymcad_notice::Notice;
use qymcad_phrase::{Phrase, Tone, key};
use qymcad_pick::{HitShape, PickScope, PlaceKind, ScreenSegment, WantKind, Wants};
use qymcad_scheme::{Palette, dark};
use qymcad_settings::hotkeys::Focus;
use qymcad_tool::kit::builtin;
use qymcad_tool::{
    AfterApply, ArticleRef, BoxLayout, BoxPlace, ChoiceKey, Code, Derived, Drives, Ends, FieldAnchor, FieldDefault,
    FieldEntry, FieldKey, FieldNamed, FieldOrigin, FieldSpec, FieldValue, Flow, Follow, HandleKey, HandleKind,
    HandleSpec, IconId, IconRef, InputRef, Keyboard, Lit, ModeChoice, ModeGroup, ModeIs, ModeKey, NameReach, Naming,
    Need, OpField, OpKind, PreviewKind, ProductKind, Remember, Reset, Shown, SlotFill, SlotKey, SlotSpec, SlotValue,
    SpacePoint, Stage, SwitchIs, SwitchKey, SwitchSpec, TabWay, Takes, TakesBefore, ToolEvent, ToolHead, ToolId,
    ToolSpec, ToolState, ToolView, Wanted, WorkbenchId,
};
use qymcad_ui::{
    BarLook, BoxLook, BoxPlacing, Completion, HandleOnScreen, Laying, NoPressTips, NoToolIcons, PlateLook, Side, Spot,
    Tally, ToolFrameState, draw_bar, draw_box, draw_plate, place_box, plate_words, tool_keys,
};
use qymcad_value::Ident;
use qymcad_view::ScreenPoint;
use qymcad_words::Words;

/// The words the checks read on screen.
#[path = "frame/words.rs"]
mod words;

/// The plate of the tool's words, and the box that keeps off it.
#[path = "frame/plate.rs"]
mod plate;
use plate::{PlateLaid, plate_look};

/// The box laid out in sections, rows of tagged fields, a foot.
#[path = "frame/layout.rs"]
mod layout;

/// The numbers of the box as the host holds them, in millimetres.
#[path = "frame/units.rs"]
mod units;

/// A field of the box: a refusal said under it, its name row, what it says under the pointer.
#[path = "frame/fields.rs"]
mod fields;

/// The box of the tool and the field at its arrow in a view too small for both.
#[path = "frame/aside.rs"]
mod aside;

#[path = "frame/frame_cases.rs"]
mod frame_cases;

const ENGLISH: &str = "language-name = English
sk-enter-apply-expr = Enter applies it, a formula is taken
cmd-box = Box
cmd-add = Join
cmd-intersect = Intersect
cmd-flip = Flip
cmd-apply-enter = Apply (Enter)
cmd-cancel-esc = Cancel (Esc)
cmd-close-esc = Close (Esc)
cmd-reset = Reset
cmd-trial-checking = Checking whether this value builds
pick-a-point = Pick a point
picked-n = Picked: { $n }
f-length-x = Length
f-width-y = Width
f-number-or-expr = 50 or w/2
field-comes-to = = { $value }{ $unit }
unit-mm-suffix = { \" mm\" }
sk-driver-label = Name
sk-driver-name-hint = A name a formula reads the value by
sk-name-placeholder = name
width-too-wide = The width is wider than the part
box-recess = Recess
box-direction-n = Direction { $n }
dir-x = X
dir-y = Y
sk-ref-short = ref.
sk-driven-hint = A reference only shows the value
cmd-keep-surface-hint = Unticked, the whole blend rolls along the edges it runs off if it builds so
";

/// The size of the window of the checks, in points.
const SCREEN: egui::Vec2 = vec2(800.0, 600.0);

fn words() -> Words {
    english_words(ENGLISH)
}

fn width() -> FieldKey {
    FieldKey::new("width").expect("a key")
}

fn depth() -> FieldKey {
    FieldKey::new("depth").expect("a key")
}

fn at() -> SlotKey {
    SlotKey::new("at").expect("a key")
}

fn combine() -> ModeKey {
    ModeKey::new("combine").expect("a key")
}

fn join() -> ChoiceKey {
    ChoiceKey::new("join").expect("a key")
}

fn intersect() -> ChoiceKey {
    ChoiceKey::new("intersect").expect("a key")
}

fn flip() -> SwitchKey {
    SwitchKey::new("flip").expect("a key")
}

fn arrow() -> HandleKey {
    HandleKey::new("width-arrow").expect("a key")
}

fn length(key: FieldKey, caption: qymcad_phrase::Key, field: FeatureField) -> FieldSpec {
    FieldSpec {
        key,
        caption: builtin(caption),
        value: FieldValue::Op(OpField::Feature { kind: FeatureCode::Primitive, field }),
        default: FieldDefault::Number(20.0),
        anchor: FieldAnchor::InBox,
        naming: Naming::Plain,
        shown: Shown::Always,
    }
}

/// The tool of the checks: a box placed at a point, two sizes, a mode, a switch, an arrow driving the width.
fn spec() -> ToolSpec {
    ToolSpec {
        id: ToolId { bench: WorkbenchId::new("part").expect("a bench"), tool: Code::new("box").expect("a code") },
        head: ToolHead {
            name: builtin(key!("cmd-box")),
            icon: IconRef::Builtin(IconId::PartBox),
            help: ArticleRef::Builtin(qymcad_help::ArticleId::new("part/box").expect("an article")),
        },
        flow: Flow::Command,
        modes: vec![ModeGroup::plain(
            combine(),
            vec![
                ModeChoice { key: join(), word: builtin(key!("cmd-add")), icon: None, hint: None },
                ModeChoice { key: intersect(), word: builtin(key!("cmd-intersect")), icon: None, hint: None },
            ],
            join(),
        )],
        switches: vec![SwitchSpec {
            look: qymcad_tool::SwitchLook::Tick,
            key: flip(),
            word: builtin(key!("cmd-flip")),
            default: Lit::Off,
            shown: Shown::Always,
            hint: None,
        }],
        presses: Vec::new(),
        slots: vec![SlotSpec {
            key: at(),
            ask: builtin(key!("pick-a-point")),
            readout: builtin(key!("picked-n")),
            wants: Wants {
                kinds: vec![WantKind::DatumPoint, WantKind::Place(PlaceKind::Space)],
                scope: PickScope::AnyVisible,
            },
            rows: Vec::new(),
            takes: Takes::One,
            need: Need::Required,
            before: TakesBefore::FromSelection,
            reset: Reset::Offered,
            shown: Shown::Always,
            picks: Shown::Always,
        }],
        fields: vec![
            length(width(), key!("f-length-x"), FeatureField::Width),
            length(depth(), key!("f-width-y"), FeatureField::Depth),
        ],
        handles: vec![HandleSpec::of_command(&arrow(), HandleKind::Arrow, Drives::Field(width()))],
        ends: Ends::ApplyCancel,
        after_apply: AfterApply::PutDown,
        product: ProductKind::Operation(OpKind::Feature(FeatureCode::Primitive)),
        reopens: Vec::new(),
        remembers: Remember::Nothing,
        box_place: BoxPlace::ViewCorner,
        preview: PreviewKind::OfOperation,
        layout: BoxLayout::default(),
    }
}

/// A refusal of the checks, said in words of its own.
fn refusal() -> Refusal {
    let cause = Notice { phrase: Phrase::new(key!("cmd-flip")), tone: Tone::Refusal };
    Refusal { cause: RefusalCode::Said(cause), at: RefusalPlace::Whole }
}

/// A refusal standing at the width, said in words no other place of the frame says.
fn too_wide() -> Refusal {
    let cause = Notice { phrase: Phrase::new(key!("width-too-wide")), tone: Tone::Refusal };
    Refusal { cause: RefusalCode::Said(cause), at: RefusalPlace::Whole }
}

/// A document holding its root assembly only: the fields of the checks read their specs from the kinds' tables.
fn document() -> Document {
    let root = ComponentRec {
        id: IdAlloc::past(1, None).fresh(),
        name: Name::Given("Top".to_owned()),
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

/// What the host holds of the tool in hand, kept by the check and changed as the host changes it.
struct Held {
    spec: ToolSpec,
    state: ToolState,
    stage: Stage,
    keyboard: Keyboard,
    derived: Derived,
    follow: Follow,
    told: Vec<Notice>,
    in_hand: qymcad_tool::HeldAs,
}

impl Held {
    fn new() -> Held {
        let mut state = ToolState::empty();
        for field in [width(), depth()] {
            let _was = state.fields.insert(field, FieldEntry::typed("20", FieldOrigin::Default, None));
        }
        let _was = state.modes.insert(combine(), join());
        Held {
            spec: spec(),
            state,
            stage: Stage::Ready { preview: None },
            keyboard: Keyboard::Free,
            derived: Derived::default(),
            follow: Follow::Nothing,
            told: Vec::new(),
            in_hand: qymcad_tool::HeldAs::InHand,
        }
    }

    fn view(&self) -> ToolView<'_> {
        ToolView {
            spec: &self.spec,
            state: &self.state,
            stage: &self.stage,
            keyboard: &self.keyboard,
            derived: &self.derived,
            follow: &self.follow,
            told: &self.told,
            preview: None,
            ghost: None,
            legs: None,
            pointed_row: None,
            draft: None,
            preset: None,
            held_as: self.in_hand,
            dragged: None,
            steps_back: true,
        }
    }

    /// What the host does with the events of the frame that the next frame is drawn from: the text typed, the
    /// keyboard taken and given up, Tab round the fields, a section folded, a switch set.
    fn take(&mut self, events: &[ToolEvent]) {
        for event in events {
            if let ToolEvent::Typed(typed) = event {
                let entry = FieldEntry::typed(&typed.text, FieldOrigin::Typed, None);
                let _was = self.state.fields.insert(typed.field.clone(), entry);
            } else if let ToolEvent::Focused(field) = event {
                self.keyboard = Keyboard::InField(field.clone());
            } else if let ToolEvent::LeftField(field) = event {
                if self.keyboard == Keyboard::InField(field.clone()) {
                    self.keyboard = Keyboard::Free;
                }
            } else if let ToolEvent::Tab(way) = event {
                self.keyboard = Keyboard::InField(tabbed(&self.keyboard, *way));
            } else if let ToolEvent::Folded(fold) = event {
                let _was = self.state.folds.insert(fold.section, fold.fold);
            } else if let ToolEvent::Switched(switch) = event {
                let _was = self.state.switches.insert(switch.key.clone(), switch.is);
            } else if let ToolEvent::Named(named) = event
                && let Some(entry) = self.state.fields.get_mut(&named.field)
            {
                entry.name = qymcad_tool::NameEntry::Typed { text: named.text.clone() };
            }
        }
    }
}

/// The field Tab or Shift+Tab takes the keyboard to, round the two fields of the checks.
fn tabbed(keyboard: &Keyboard, way: TabWay) -> FieldKey {
    let order = [width(), depth()];
    let now = match keyboard {
        Keyboard::InField(field) => order.iter().position(|f| f == field),
        Keyboard::Free => None,
    };
    let next = match (way, now) {
        (TabWay::Forward, Some(n)) => (n + 1) % order.len(),
        (TabWay::Back, Some(n)) => (n + order.len() - 1) % order.len(),
        (TabWay::Forward, None) => 0,
        (TabWay::Back, None) => order.len() - 1,
    };
    order[next].clone()
}

/// A window with the tool in hand.
struct Bench {
    ctx: Context,
    held: Held,
    frame: ToolFrameState,
    words: Words,
    palette: Palette,
    document: Document,
    /// The handles as the view laid them.
    handles: Vec<HandleOnScreen>,
    /// The texts painted in the last frame, with where they stand.
    texts: Vec<Painted>,
    /// Whether the frame lays the plate.
    plate: PlateLaid,
}

/// A text painted, where, and in the colour of its first run.
struct Painted {
    text: String,
    rect: Rect,
    colour: egui::Color32,
}

impl Bench {
    fn new() -> Bench {
        Bench {
            ctx: Context::default(),
            held: Held::new(),
            frame: ToolFrameState::new(Id::new("the frame of the checks")),
            words: words(),
            palette: dark(),
            document: document(),
            handles: Vec::new(),
            texts: Vec::new(),
            plate: PlateLaid::Not,
        }
    }

    /// One frame with these events: the keys of the frame, then the drawing; the host takes the events after it.
    fn frame(&mut self, events: Vec<Event>) -> Vec<ToolEvent> {
        let input =
            RawInput { events, screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)), ..RawInput::default() };
        let mut answered = Vec::new();
        let scope: std::collections::BTreeMap<Ident, f64> = std::collections::BTreeMap::new();
        let output = self.ctx.run_ui(input, |ui| {
            let view = self.held.view();
            // the keys see a field holding the keyboard as the program's frame does
            let focus = if ui.ctx().egui_wants_keyboard_input() { Focus::Field } else { Focus::Free };
            answered.extend(tool_keys(ui.ctx(), &view, focus));
            let bar = BarLook {
                words: &self.words,
                palette: &self.palette,
                icons: &NoToolIcons,
                tally: Tally::Nothing,
                tips: &NoPressTips,
            };
            answered.extend(draw_bar(ui, &view, &bar));
            let placing = BoxPlacing {
                view: Rect::from_min_size(Pos2::ZERO, SCREEN),
                slots: &[],
                sheet: None,
                handles: &self.handles,
                kept: &[],
                avoid: &[],
                model: None,
            };
            let look = BoxLook {
                words: &self.words,
                palette: &self.palette,
                doc: self.document.view(),
                scope: &scope,
                completion: Completion::Not,
                tips: &NoPressTips,
                bar: None,
            };
            answered.extend(draw_box(ui, &view, &placing, &look, &mut self.frame));
            if self.plate == PlateLaid::AfterTheBox && view.held_as == qymcad_tool::HeldAs::InHand {
                let look = plate_look(&self.words, &self.palette);
                draw_plate(ui.ctx(), &view, &look, &mut self.frame);
            }
        });
        self.texts = painted(&output.shapes);
        self.held.take(&answered);
        answered
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) -> Vec<ToolEvent> {
        self.frame(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }])
    }

    /// A click as a person makes it: the pointer comes, the button goes down, the button comes up.
    fn click(&mut self, at: Pos2) -> Vec<ToolEvent> {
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

    /// A click on the text painted that holds `words`.
    fn click_on(&mut self, words: &str) -> Vec<ToolEvent> {
        let _settle = self.frame(Vec::new());
        let at = self
            .texts
            .iter()
            .find(|painted| painted.text.contains(words))
            .map_or_else(|| panic!("`{words}` is not on the screen"), |painted| painted.rect.center());
        self.click(at)
    }

    /// The list of the bench's mode group opened, by a press of the choice it shows (Join).
    fn open_list(&mut self) {
        let _opened = self.click_on("Join");
        let _settle = self.frame(Vec::new());
    }

    /// The choice `words` of the bench's mode group chosen as a person chooses it: the list of the group opened by a
    /// press of the choice it shows (Join), then `words` pressed in the open list - the last place they are drawn.
    fn choose(&mut self, words: &str) -> Vec<ToolEvent> {
        self.open_list();
        let at = self
            .texts
            .iter()
            .rev()
            .find(|painted| painted.text.contains(words))
            .map_or_else(|| panic!("`{words}` is not in the open list"), |painted| painted.rect.center());
        self.click(at)
    }

    fn focused(&self, field: &FieldKey) -> bool {
        let id = self.frame.field(field).map(qymcad_ui::FieldState::id);
        id.is_some_and(|id| self.ctx.memory(|memory| memory.has_focus(id)))
    }
}

fn painted(shapes: &[ClippedShape]) -> Vec<Painted> {
    let mut texts = Vec::new();
    for clipped in shapes {
        collect(&clipped.shape, &mut texts);
    }
    texts
}

fn collect(shape: &Shape, texts: &mut Vec<Painted>) {
    if let Shape::Text(text) = shape {
        let colour = text.galley.job.sections.first().map_or(text.fallback_color, |section| section.format.color);
        texts.push(Painted {
            text: text.galley.text().to_owned(),
            rect: text.galley.rect.translate(text.pos.to_vec2()),
            colour,
        });
    }
    if let Shape::Vec(inner) = shape {
        for shape in inner {
            collect(shape, texts);
        }
    }
}

fn typed(field: FieldKey, text: &str) -> ToolEvent {
    ToolEvent::Typed(qymcad_tool::FieldTyped { field, text: text.to_owned() })
}

#[test]
fn typing_into_the_box_answers_the_text_and_enter_in_the_field_applies() {
    let mut bench = Bench::new();
    bench.held.keyboard = Keyboard::InField(width());
    let mut opened = bench.frame(Vec::new());
    opened.extend(bench.frame(Vec::new()));
    assert!(
        opened.contains(&ToolEvent::Focused(width())),
        "the field the host holds the keyboard in takes it: {opened:?}"
    );
    assert!(bench.focused(&width()));

    let typing = bench.frame(vec![Event::Text("35".to_owned())]);
    assert!(typing.contains(&typed(width(), "35")), "what is typed replaces the value selected: {typing:?}");
    assert_eq!(bench.held.state.entry(&width()).map(|e| e.text.as_str()), Some("35"));

    let entered = bench.key(Key::Enter, Modifiers::NONE);
    assert!(entered.contains(&ToolEvent::Enter), "Enter in a field applies: {entered:?}");
    assert!(entered.contains(&ToolEvent::LeftField(width())), "Enter gives the keyboard up: {entered:?}");
    assert_eq!(entered.iter().filter(|e| **e == ToolEvent::Enter).count(), 1, "Enter is answered once: {entered:?}");
}

#[test]
fn tab_and_shift_tab_go_to_the_host_and_the_focus_follows_the_host() {
    let mut bench = Bench::new();
    bench.held.keyboard = Keyboard::InField(width());
    let _open = bench.frame(Vec::new());
    let _settled = bench.frame(Vec::new());
    assert!(bench.focused(&width()));

    let tabbed = bench.key(Key::Tab, Modifiers::NONE);
    assert!(tabbed.contains(&ToolEvent::Tab(TabWay::Forward)), "Tab is the host's: {tabbed:?}");
    assert_eq!(bench.held.keyboard, Keyboard::InField(depth()));
    let _follow = bench.frame(Vec::new());
    let _settle = bench.frame(Vec::new());
    assert!(bench.focused(&depth()), "the keyboard goes where the host took it");

    let back = bench.key(Key::Tab, Modifiers::SHIFT);
    assert!(back.contains(&ToolEvent::Tab(TabWay::Back)), "Shift+Tab goes back: {back:?}");
    assert!(!back.contains(&ToolEvent::Tab(TabWay::Forward)), "Shift+Tab is not also Tab: {back:?}");
}

#[test]
fn the_first_esc_gives_the_keyboard_up_and_the_next_one_is_the_tools() {
    let mut bench = Bench::new();
    bench.held.keyboard = Keyboard::InField(width());
    let _open = bench.frame(Vec::new());
    let _settled = bench.frame(Vec::new());

    let first = bench.key(Key::Escape, Modifiers::NONE);
    assert!(first.contains(&ToolEvent::LeftField(width())), "the field takes the first Esc: {first:?}");
    assert!(!first.contains(&ToolEvent::Esc), "the first Esc does not step the tool back: {first:?}");
    assert_eq!(bench.held.keyboard, Keyboard::Free);

    let _quiet = bench.frame(Vec::new());
    let second = bench.key(Key::Escape, Modifiers::NONE);
    assert!(second.contains(&ToolEvent::Esc), "with no field holding the keyboard Esc is the tool's: {second:?}");
    let enter = bench.key(Key::Enter, Modifiers::NONE);
    assert!(enter.contains(&ToolEvent::Enter), "Enter with no field applies through the gate: {enter:?}");
}

/// A row of the bar's table: what is clicked, and the event it must answer.
struct BarRow {
    clicked: &'static str,
    answers: ToolEvent,
}

#[test]
fn every_option_of_the_bar_answers_its_own_event() {
    let rows = [
        BarRow { clicked: "Intersect", answers: ToolEvent::Chose(ModeIs { group: combine(), choice: intersect() }) },
        BarRow { clicked: "Flip", answers: ToolEvent::Switched(SwitchIs { key: flip(), is: Lit::On }) },
        BarRow { clicked: egui_phosphor::regular::X, answers: ToolEvent::ResetSlot(at()) },
        BarRow { clicked: "Apply (Enter)", answers: ToolEvent::ApplyButton },
        BarRow { clicked: "Cancel (Esc)", answers: ToolEvent::CancelButton },
    ];
    let mut failures = Vec::new();
    for row in rows {
        let mut bench = Bench::new();
        let point = SpacePoint { at: Point3 { x: 0.0, y: 0.0, z: 0.0 }, on: None, frame: None };
        let _was = bench.held.state.slots.insert(at(), SlotFill::of(vec![SlotValue::Space(point)]));
        let events = if row.clicked == egui_phosphor::regular::X {
            let _settle = bench.frame(Vec::new());
            let reset = bench.texts.iter().find(|p| p.text == egui_phosphor::regular::X).map(|p| p.rect.center());
            reset.map_or_else(Vec::new, |at| bench.click(at))
        } else if row.clicked == "Intersect" {
            bench.choose(row.clicked)
        } else {
            bench.click_on(row.clicked)
        };
        if !events.contains(&row.answers) {
            failures.push(format!("`{}` answered {events:?}, not {:?}", row.clicked, row.answers));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn a_choice_the_tool_cannot_take_now_is_drawn_dimmed_and_a_press_of_it_answers_nothing() {
    let intersecting = ModeIs { group: combine(), choice: intersect() };
    let mut bench = Bench::new();
    bench.held.derived.unavailable = vec![intersecting.clone()];
    let events = bench.choose("Intersect");
    assert!(!events.contains(&ToolEvent::Chose(intersecting)), "a dimmed choice was chosen: {events:?}");
    let mut open = Bench::new();
    let joined = open.choose("Join");
    assert!(
        joined.contains(&ToolEvent::Chose(ModeIs { group: combine(), choice: join() })),
        "GUARD: a choice not dimmed answers its press: {joined:?}"
    );
}

#[test]
fn apply_is_green_and_pressed_as_enter_in_every_stage_and_an_empty_slot_reads_what_it_asks_for() {
    let confirm = qymcad_ui::colour(dark().colour(qymcad_scheme::Role::Confirm));
    let stages = [
        Stage::Waiting { wanted: Wanted::Slot(at()) },
        Stage::Refused { refusal: refusal(), at: InputRef::Whole },
        Stage::Checking { ticket: qymcad_tool::PreviewTicket { number: 1 } },
        Stage::Ready { preview: None },
    ];
    let mut failures = Vec::new();
    for stage in stages {
        let mut bench = Bench::new();
        bench.held.stage = stage.clone();
        let events = bench.click_on("Apply (Enter)");
        if !events.contains(&ToolEvent::ApplyButton) {
            failures.push(format!("{stage:?}: Apply answered {events:?}, not the press Enter answers"));
        }
        let green = bench.texts.iter().filter(|p| p.text.contains("Apply (Enter)")).all(|p| p.colour == confirm);
        if !green {
            failures.push(format!("{stage:?}: Apply is not drawn in the colour of confirming"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
    let mut bench = Bench::new();
    bench.held.stage = Stage::Waiting { wanted: Wanted::Slot(at()) };
    let _frame = bench.frame(Vec::new());
    assert!(bench.texts.iter().any(|p| p.text.contains("Pick a point")), "the empty slot says what it asks for");
    assert!(!bench.texts.iter().any(|p| p.text.contains("Picked")), "an empty slot has no readout");
}

/// A row of the plate's table: the preview of the tool, the stage and the last event's words, and what the plate must
/// say.
struct PlateRow {
    why: &'static str,
    preview: PreviewKind,
    stage: Stage,
    told: Vec<Notice>,
    says: Vec<Notice>,
}

#[test]
fn the_plate_says_what_stands_once_in_its_order() {
    let enter_refused = Notice { tone: Tone::Refusal, phrase: Phrase::new(key!("pick-a-point")) };
    let checking = Notice { tone: Tone::Info, phrase: Phrase::new(key!("cmd-trial-checking")) };
    let rows = vec![
        PlateRow {
            why: "ready and quiet",
            preview: PreviewKind::OfOperation,
            stage: Stage::Ready { preview: None },
            told: Vec::new(),
            says: Vec::new(),
        },
        PlateRow {
            why: "waiting says nothing until Enter is refused",
            preview: PreviewKind::OfOperation,
            stage: Stage::Waiting { wanted: Wanted::Slot(at()) },
            told: Vec::new(),
            says: Vec::new(),
        },
        PlateRow {
            why: "Enter refused is said",
            preview: PreviewKind::OfOperation,
            stage: Stage::Waiting { wanted: Wanted::Slot(at()) },
            told: vec![enter_refused.clone()],
            says: vec![enter_refused.clone()],
        },
        PlateRow {
            why: "a trial build running is said before Enter",
            preview: PreviewKind::Trial,
            stage: Stage::Checking { ticket: qymcad_tool::PreviewTicket { number: 1 } },
            told: Vec::new(),
            says: vec![checking],
        },
        PlateRow {
            why: "a light preview being worked out says nothing: Enter applies through it",
            preview: PreviewKind::OfOperation,
            stage: Stage::Checking { ticket: qymcad_tool::PreviewTicket { number: 1 } },
            told: Vec::new(),
            says: Vec::new(),
        },
        PlateRow {
            why: "a refusal standing is said first, and a repeat of it once",
            preview: PreviewKind::OfOperation,
            stage: Stage::Refused { refusal: refusal(), at: InputRef::Field(width()) },
            told: vec![Notice::of(&refusal()), enter_refused.clone()],
            says: vec![Notice::of(&refusal()), enter_refused],
        },
    ];
    let mut failures = Vec::new();
    for row in rows {
        let mut held = Held::new();
        held.spec.preview = row.preview;
        held.stage = row.stage;
        held.told = row.told;
        let said = plate_words(&held.view());
        if said != row.says {
            failures.push(format!("{}: said {said:?}", row.why));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A row of the rule's table: where the box stands by, the side it stood on, and the side it must take.
struct PlaceRow {
    why: &'static str,
    by: Pos2,
    was: Option<Side>,
    side: Side,
}

#[test]
fn the_box_stands_beside_what_it_sizes_by_the_one_rule() {
    let view = Rect::from_min_size(Pos2::ZERO, SCREEN);
    let rows = [
        PlaceRow { why: "room on the right", by: Pos2::new(200.0, 300.0), was: None, side: Side::Right },
        PlaceRow { why: "the right edge too near", by: Pos2::new(700.0, 300.0), was: None, side: Side::Left },
        PlaceRow {
            why: "the side of the frame before asked first",
            by: Pos2::new(400.0, 300.0),
            was: Some(Side::Left),
            side: Side::Left,
        },
        PlaceRow { why: "no room left or right", by: Pos2::new(400.0, 100.0), was: None, side: Side::Below },
    ];
    let wide = vec2(380.0, 140.0);
    let mut failures = Vec::new();
    for row in rows {
        let size = if row.why == "no room left or right" { wide } else { qymcad_ui::FIRST_SIZE };
        let laid = place_box(&Laying {
            spot: Spot { at: row.by, subject: Rect::NOTHING },
            size,
            view,
            kept: &[],
            avoid: &[],
            model: None,
            clicked: None,
            was: row.was,
        });
        let the_box = Rect::from_min_size(laid.at, size);
        if laid.side != row.side || !view.contains_rect(the_box) || the_box.contains(row.by) {
            failures.push(format!("{}: laid {laid:?}", row.why));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Where the painted text holding `words` stands; the check fails when it is not on the screen.
fn text_rect(bench: &Bench, words: &str) -> Rect {
    bench
        .texts
        .iter()
        .find(|painted| painted.text.contains(words))
        .map_or_else(|| panic!("`{words}` is not on the screen"), |painted| painted.rect)
}

#[test]
fn a_field_anchored_at_a_handle_stands_beside_the_tip_the_view_laid() {
    let mut bench = Bench::new();
    bench.held.spec.fields[0].anchor = FieldAnchor::AtHandle(arrow());
    // The view laid the arrow from the middle of the screen straight up, its tip 60 points over its base.
    let segment = ScreenSegment { from: ScreenPoint { x: 400.0, y: 300.0 }, to: ScreenPoint { x: 400.0, y: 240.0 } };
    bench.handles =
        vec![HandleOnScreen { handle: arrow(), shape: HitShape::Segment(segment), foot: Some(segment.from) }];
    let _open = bench.frame(Vec::new());
    let _sized = bench.frame(Vec::new());
    let at_tip = text_rect(&bench, "Length");
    let in_box = text_rect(&bench, "Width");
    assert!(at_tip.left() > 400.0, "the field at the handle stands right of the arrow, clear of it: {at_tip:?}");
    assert!((at_tip.center().y - 240.0).abs() < 40.0, "level with the tip of the arrow: {at_tip:?}");
    // the box of the tool stands where the rule lays it, beside the tool's place: a field of it is not at the handle
    assert!(!in_box.intersects(at_tip), "a field in the box stays in the box, apart from the handle: {in_box:?}");

    bench.handles.clear();
    let _gone = bench.frame(Vec::new());
    let _settled = bench.frame(Vec::new());
    let no_handle = text_rect(&bench, "Length");
    let width_now = text_rect(&bench, "Width");
    assert!(
        (no_handle.left() - width_now.left()).abs() < 1.0,
        "with its handle off the screen the field stands in the box, under the other: {no_handle:?} {width_now:?}"
    );
}
