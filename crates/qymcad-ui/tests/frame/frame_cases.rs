//! The frame of the tool in hand, more of it: Tab keeps the value of the field it leaves; Apply and Cancel are told
//! apart by colour in a dark and a light scheme; the plate says each sentence on a line of its own, apart from the
//! row of the bar, at the size of the bar's words; a box moved by hand stands where it was put until its tool is put
//! down; a box in the corner of the view stands under the bars laid along its top.
//!
//! A module of `tests/frame.rs`: it drives the window of that
//! target ([`Bench`]) and reads what it painted ([`Painted`]).

use egui::Vec2;
use qymcad_scheme::{Role, light};
use qymcad_ui::{PlateLook, colour, draw_plate};

use super::*;

/// TAB GOES ON TO THE NEXT FIELD AND THE FIRST KEEPS ITS VALUE: 35 typed into the width, Tab, 7 typed - the width
/// holds 35 and the depth 7.
#[test]
fn tab_keeps_the_value_typed_and_what_is_typed_next_lands_in_the_next_field() {
    let mut bench = Bench::new();
    bench.held.keyboard = Keyboard::InField(width());
    let _open = bench.frame(Vec::new());
    let _settled = bench.frame(Vec::new());
    let _typed = bench.frame(vec![Event::Text("35".to_owned())]);
    let _tab = bench.key(Key::Tab, Modifiers::NONE);
    let _follow = bench.frame(Vec::new());
    let _settle = bench.frame(Vec::new());
    assert!(bench.focused(&depth()), "GUARD: Tab took the keyboard to the depth");
    let _next = bench.frame(vec![Event::Text("7".to_owned())]);
    let text = |field: &FieldKey| bench.held.state.entry(field).map(|entry| entry.text.clone());
    assert_eq!(text(&width()).as_deref(), Some("35"), "the field Tab left lost what was typed into it");
    assert_eq!(text(&depth()).as_deref(), Some("7"), "what was typed after Tab did not land in the next field");
}

/// APPLY AND CANCEL ARE TOLD APART WITHOUT READING THEM, in a dark and in a light scheme: Apply in the colour of
/// confirming, Cancel in the colour of refusing, the two colours not the same.
#[test]
fn apply_and_cancel_wear_the_colours_of_confirming_and_refusing_in_a_dark_and_a_light_scheme() {
    let mut failures = Vec::new();
    for palette in [dark(), light()] {
        let confirm = colour(palette.colour(Role::Confirm));
        let refuse = colour(palette.colour(Role::Refuse));
        if confirm == refuse {
            failures.push(format!("{}: the scheme gives both answers one colour", palette.id()));
        }
        let mut bench = Bench::new();
        bench.palette = palette.clone();
        let _open = bench.frame(Vec::new());
        let _settled = bench.frame(Vec::new());
        let worn = |words: &str| -> Vec<egui::Color32> {
            bench.texts.iter().filter(|p| p.text.contains(words)).map(|p| p.colour).collect()
        };
        let apply = worn("Apply (Enter)");
        let cancel = worn("Cancel (Esc)");
        if apply.is_empty() || apply.iter().any(|c| *c != confirm) {
            failures.push(format!("{}: Apply is drawn in {apply:?}, not {confirm:?}", palette.id()));
        }
        if cancel.is_empty() || cancel.iter().any(|c| *c != refuse) {
            failures.push(format!("{}: Cancel is drawn in {cancel:?}, not {refuse:?}", palette.id()));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// The id of the plate of the checks.
const PLATE: &str = "the plate of the checks";

/// The bar and the plate of the tool in hand drawn in one frame, as the window draws them; the painted texts kept.
/// The plate lies over the view and is laid unseen in the first frame it shows, so the second frame is read.
fn bar_and_plate(bench: &mut Bench) {
    for _laid in 0..2 {
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)), ..RawInput::default() };
        let output = bench.ctx.run_ui(input, |ui| {
            let view = bench.held.view();
            let bar = BarLook {
                words: &bench.words,
                palette: &bench.palette,
                icons: &NoToolIcons,
                tally: Tally::Nothing,
                tips: &NoPressTips,
            };
            let _events = draw_bar(ui, &view, &bar);
            let plate = PlateLook {
                canvas: Rect::from_min_size(Pos2::new(0.0, 40.0), SCREEN - Vec2::new(0.0, 40.0)),
                id: Id::new(PLATE),
                words: &bench.words,
                palette: &bench.palette,
                hint: None,
            };
            draw_plate(ui.ctx(), &view, &plate);
        });
        bench.texts = painted(&output.shapes);
    }
}

/// How far apart two texts stand in height and still share a line, points.
const ONE_LINE: f32 = 4.0;

/// WHAT THE TOOL SAYS GOES ON LINES OF ITS OWN: two sentences of information and a refusal standing at the width,
/// each on its own line, none on the row of the bar's controls, the refusal on no line of the information, and every
/// sentence written no smaller than the words of the bar.
///
/// The released thread bar laid the errors after the information; the plate leads with the refusal standing
/// ([`plate_words`]), so the order is not asked here.
#[test]
fn the_plate_says_each_sentence_on_its_own_line_apart_from_the_bar_at_the_size_of_its_words() {
    let info = |word| Notice { tone: Tone::Info, phrase: Phrase::new(word) };
    let mut bench = Bench::new();
    bench.held.derived.says = vec![info(key!("sk-driver-name-hint")), info(key!("sk-driven-hint"))];
    bench.held.stage = Stage::Refused { refusal: too_wide(), at: InputRef::Field(width()) };
    bar_and_plate(&mut bench);
    let at = |words: &str| {
        let found = bench.texts.iter().find(|painted| painted.text.contains(words)).map(|painted| painted.rect);
        found.unwrap_or_else(|| panic!("`{words}` is not on the screen"))
    };
    let controls = at("Join");
    let sentences = [
        at("A name a formula reads the value by"),
        at("A reference only shows the value"),
        at("The width is wider than the part"),
    ];
    let shares_a_line = |a: Rect, b: Rect| a.intersects(b) || (a.center().y - b.center().y).abs() < ONE_LINE;
    let mut failures = Vec::new();
    for (n, sentence) in sentences.iter().enumerate() {
        if shares_a_line(*sentence, controls) {
            failures.push(format!("sentence {n} at {sentence:?} shares the row of the controls at {controls:?}"));
        }
        if sentence.height() + 0.5 < controls.height() {
            let high = sentence.height();
            let bar = controls.height();
            failures.push(format!("sentence {n} is {high} high against {bar} of the bar"));
        }
        for (m, other) in sentences.iter().enumerate().skip(n + 1) {
            if shares_a_line(*sentence, *other) {
                failures.push(format!("sentences {n} and {m} share a line: {sentence:?} {other:?}"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Where a drag goes down and where it lets go.
#[derive(Clone, Copy)]
struct Drag {
    from: Pos2,
    to: Pos2,
}

/// The pointer and the primary button as a person drags: down at `from`, moved in two steps, up at `to`, a frame each.
fn drag(bench: &mut Bench, way: Drag) {
    let Drag { from, to } = way;
    let button = |pos: Pos2, pressed: bool| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let _over = bench.frame(vec![Event::PointerMoved(from)]);
    let _down = bench.frame(vec![button(from, true)]);
    let _start = bench.frame(vec![Event::PointerMoved(from + (to - from) / 2.0)]);
    let _moved = bench.frame(vec![Event::PointerMoved(to)]);
    let _up = bench.frame(vec![button(to, false)]);
}

/// How far a box may stand from where it was put or where the rule lays it and still be there, points: the released
/// check took 6.
const STILL_THERE: f32 = 6.0;

/// A BOX MOVED BY A PERSON STANDS WHERE IT WAS PUT: dragged by a caption it goes with the pointer, stays there while
/// the handles move, and once its tool is put down - a frame without it - and taken again it stands by the rule.
#[test]
fn a_box_moved_by_hand_stands_where_it_was_put_until_its_tool_is_put_down() {
    let mut bench = Bench::new();
    let _open = bench.frame(Vec::new());
    let _settled = bench.frame(Vec::new());
    let by_rule = text_rect(&bench, "Width").center();
    let pull = vec2(200.0, 100.0);
    drag(&mut bench, Drag { from: by_rule, to: by_rule + pull });
    let _after = bench.frame(Vec::new());
    let put = text_rect(&bench, "Width").center();
    assert!(
        (put - by_rule - pull).length() < STILL_THERE,
        "the box did not go with the pointer: {by_rule:?} -> {put:?}"
    );
    assert!(bench.frame.moved_to().is_some(), "the frame does not hold the box as moved by hand");

    let segment = ScreenSegment { from: ScreenPoint { x: 600.0, y: 300.0 }, to: ScreenPoint { x: 600.0, y: 240.0 } };
    bench.handles =
        vec![HandleOnScreen { handle: arrow(), shape: HitShape::Segment(segment), foot: Some(segment.from) }];
    let _moved_view = bench.frame(Vec::new());
    let _settle = bench.frame(Vec::new());
    let still = text_rect(&bench, "Width").center();
    assert!((still - put).length() < 1.0, "the box put by hand moved with the handles: {put:?} -> {still:?}");

    bench.handles.clear();
    let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)), ..RawInput::default() };
    let _put_down = bench.ctx.run_ui(input, |_ui| {});
    let _taken = bench.frame(Vec::new());
    let _laid = bench.frame(Vec::new());
    let again = text_rect(&bench, "Width").center();
    assert!(
        (again - by_rule).length() < STILL_THERE,
        "the box taken anew stands where it was put, not by the rule: {again:?}, the rule at {by_rule:?}"
    );
}

/// The top margin of the view a box keeps clear of, points: the bars laid along the top of the view take 32.
const UNDER_THE_BARS: f32 = 32.0;

/// A BOX IN THE CORNER OF THE VIEW STANDS UNDER THE BARS LAID ALONG ITS TOP: a box with nothing to stand by (the
/// corner box of the checks) lays its first row below the top margin of the view.
#[test]
fn a_box_in_the_corner_stands_under_the_bars_along_the_top_of_the_view() {
    let mut bench = Bench::new();
    let _open = bench.frame(Vec::new());
    let _settled = bench.frame(Vec::new());
    let first = text_rect(&bench, "Width");
    assert!(first.top() > UNDER_THE_BARS, "the first row of the corner box stands over the bars: {first:?}");
}
