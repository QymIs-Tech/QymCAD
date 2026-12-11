//! THE LIFE OF THE BOX OF A SHAPE JUST DRAWN, as the released window lived it (stand
//! `the_life_of_the_box_of_a_rectangle`): the keyboard in its first field, Esc, and a new click of the tool.

use qymcad_doc::ConstraintKind;
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_tool::{Aim, ChoiceKey, Code, FieldKey, Keyboard, ModeIs, ModeKey, code};

use super::{box_stands, curve_count, open_sketch};
use crate::{start, undo_steps};

/// A shape of the table: its tool and the clicks that draw it, clear of the line of the fixture.
struct Shape {
    /// The drawing tool.
    tool: Code,
    /// The way chosen on the bar of a tool that draws more than one way.
    way: Option<Code>,
    /// The clicks on the sheet.
    clicks: Vec<Point2>,
}

/// Every shape whose box comes up when it is drawn.
fn every_shape() -> Vec<Shape> {
    let at = |x, y| Point2 { x, y };
    let shape = |tool, clicks| Shape { tool, way: None, clicks };
    vec![
        shape(code!("rect"), vec![at(10.0, 40.0), at(50.0, 70.0)]),
        shape(code!("circle"), vec![at(30.0, 55.0), at(40.0, 55.0)]),
        shape(code!("arc"), vec![at(30.0, 55.0), at(40.0, 55.0), at(30.0, 65.0)]),
        shape(code!("ellipse"), vec![at(30.0, 55.0), at(50.0, 55.0), at(30.0, 65.0)]),
        shape(code!("slot"), vec![at(10.0, 55.0), at(50.0, 55.0), at(30.0, 60.0)]),
        shape(code!("polygon"), vec![at(30.0, 55.0), at(45.0, 55.0)]),
        Shape { way: Some(code!("segment")), ..shape(code!("line"), vec![at(10.0, 55.0), at(50.0, 55.0)]) },
    ]
}

/// The program with the tool of `shape` in hand and the shape drawn by its clicks.
fn drawn(shape: &Shape) -> Driver {
    let mut driver = start("box-life");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", shape.tool.clone()).expect("the tool");
    driver.take(&tool).expect("taken");
    if let Some(way) = &shape.way {
        crate::part_dress::choose(
            &mut driver,
            &ModeIs { group: ModeKey::of(code!("way")), choice: ChoiceKey::of(way.clone()) },
        );
    }
    for at in &shape.clicks {
        driver.click_aim(&Aim::Sheet(*at)).expect("a click of the shape");
    }
    driver.settle().expect("settled");
    driver
}

/// What the box of the tool in hand shows: where the keyboard is, and what its first field holds as a number.
#[derive(Debug, PartialEq)]
struct BoxNow {
    /// Where the keyboard is.
    keyboard: Keyboard,
    /// The number the first field of the box holds; `None` with no box or a field holding no number.
    first: Option<f64>,
}

/// The box of the tool in hand; `None` with nothing in hand.
fn box_now(driver: &Driver) -> Option<BoxNow> {
    driver.harness().held(|held| {
        let first = qymcad_tool::box_order(held.spec, held.state, held.derived).first().map(|field| field.key.clone());
        BoxNow { keyboard: held.keyboard.clone(), first: first.and_then(|key| held.state.input(&key)?.plain_number()) }
    })
}

/// The lengths the open sketch holds, as their numbers.
fn lengths(driver: &mut Driver) -> Vec<f64> {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch)?;
            Some(
                held.constraints
                    .iter()
                    .filter(|c| matches!(c.kind, ConstraintKind::Distance { .. }))
                    .filter_map(|c| c.dimension()?.value.input().plain_number())
                    .collect(),
            )
        })
        .flatten()
        .unwrap_or_default()
}

/// A NUMBER TYPED RIGHT AFTER A SHAPE IS DRAWN STANDS IN ITS FIRST FIELD: the box of every shape comes up holding the
/// keyboard in its first field with the value selected, so 24 typed after the last click replaces that value; Enter in
/// the box of the rectangle then lays its width 24 and its height 30 and keeps the tool. Measured on the released
/// window: 55 typed at once after a 40 x 30 rectangle was drawn stood in its Width, and Enter laid 55 and 30 in one undo
/// step with the tool kept. Red before: the box came up with the keyboard free and the 24 typed went nowhere.
/// Reported behaviour: a line laid one segment at a time opened its length with the keyboard outside the field.
#[test]
fn a_number_typed_right_after_a_shape_is_drawn_stands_in_its_first_field() {
    let mut faults = Vec::new();
    for shape in every_shape() {
        let mut driver = drawn(&shape);
        let opened = box_now(&driver);
        if !opened.as_ref().is_some_and(|now| matches!(now.keyboard, Keyboard::InField(_))) {
            faults.push(format!("{}: the box came up as {opened:?}, the keyboard not in its first field", shape.tool));
        }
        driver.type_text("24").expect("typed");
        let typed = box_now(&driver);
        if typed.as_ref().and_then(|now| now.first) != Some(24.0) {
            faults.push(format!("{}: 24 typed, the box holds {typed:?}", shape.tool));
        }
        if shape.tool == code!("rect") {
            driver.enter().expect("Enter");
            driver.settle().expect("settled");
            let laid = lengths(&mut driver);
            let held = driver.harness().held(|held| held.spec.id.tool.clone());
            if laid != vec![24.0, 30.0] || held != Some(code!("rect")) {
                faults.push(format!("rect: Enter laid {laid:?} with {held:?} in hand, wanted [24, 30] and the tool"));
            }
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "the box of a shape just drawn:\n{}", faults.join("\n"));
}

/// ESC IN THE BOX OF A SHAPE WALKS THE ONE LADDER (list -> field -> step back -> tool): with 55 typed
/// in the first field, the first Esc gives the keyboard up and the box stays; the second closes the box with nothing
/// laid and the tool in hand; the third puts the tool down. The released box closed at the first Esc (stand
/// `the_life_of_the_box_of_a_rectangle`, "55 Esc"); the ladder is the same for every tool here.
#[test]
fn esc_in_the_box_of_a_shape_gives_the_keyboard_up_then_closes_the_box_then_puts_the_tool_down() {
    let shape = every_shape().into_iter().next().expect("the rectangle");
    let mut driver = drawn(&shape);
    driver.type_text("55").expect("typed");
    let mut steps = Vec::new();
    for _ in 0..3 {
        driver.escape().expect("Esc");
        driver.settle().expect("settled");
        let tool = driver.harness().held(|held| held.spec.id.tool.clone());
        let now = box_now(&driver);
        let boxed = now.as_ref().is_some_and(|now| now.first.is_some());
        let keyboard = now.map(|now| now.keyboard);
        steps.push(format!("{tool:?} box {boxed} keyboard {keyboard:?} lengths {:?}", lengths(&mut driver)));
    }
    driver.quit();
    let wanted = vec![
        "Some(Code(\"rect\")) box true keyboard Some(Free) lengths [55.0, 30.0]".to_owned(),
        "Some(Code(\"rect\")) box false keyboard Some(Free) lengths []".to_owned(),
        "None box false keyboard None lengths []".to_owned(),
    ];
    assert_eq!(steps, wanted, "three Esc in the box of a rectangle with 55 typed");
}

/// A NEW CLICK OF THE DRAWING TOOL CLOSES THE BOX OF THE SHAPE BEFORE IT, nothing laid: 55 typed in the box of a
/// rectangle and a click on an empty place of the sheet lay no length and draw nothing yet; the next click draws a
/// second rectangle whose own box comes up with the keyboard. Measured on the released window: the same clicks left
/// no length and four curves, then eight curves and the box of a 20 x 20 rectangle.
#[test]
fn a_new_click_of_the_drawing_tool_closes_the_box_before_it_and_lays_nothing() {
    let shape = every_shape().into_iter().next().expect("the rectangle");
    let mut driver = drawn(&shape);
    driver.type_text("55").expect("typed");
    driver.click_aim(&Aim::Sheet(Point2 { x: 70.0, y: 80.0 })).expect("a click");
    driver.settle().expect("settled");
    let after_click = (box_now(&driver).and_then(|now| now.first), lengths(&mut driver));
    driver.click_aim(&Aim::Sheet(Point2 { x: 90.0, y: 100.0 })).expect("a click");
    driver.settle().expect("settled");
    let second = box_now(&driver);
    let laid = lengths(&mut driver);
    driver.quit();
    assert_eq!(after_click, (None, Vec::new()), "a click after 55 typed: the box and the lengths");
    assert!(
        second.as_ref().is_some_and(|now| now.first == Some(20.0) && matches!(now.keyboard, Keyboard::InField(_))),
        "the second rectangle's box: {second:?}"
    );
    assert!(laid.is_empty(), "the second rectangle drawn laid {laid:?}");
}

/// A CLICK WHILE THE BOX HOLDS A VALUE IT CANNOT TAKE IS REFUSED: 0 typed as the width of a rectangle, Enter refused,
/// then a click on an empty place of the sheet - the box stays holding the 0, nothing is drawn or laid, and the status
/// line says to fix the value first. Measured on the released window: the same steps left four curves and no length,
/// the box standing, and said "Fix the value in the tool bar first: the shape is not made with it". Red before: the
/// click closed the box and started the next rectangle.
#[test]
fn a_click_while_the_box_holds_a_value_it_cannot_take_is_refused_and_draws_nothing() {
    let shape = every_shape().into_iter().next().expect("the rectangle");
    let mut driver = drawn(&shape);
    let before = curve_count(&mut driver);
    driver.type_text("0").expect("typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.click_aim(&Aim::Sheet(Point2 { x: 70.0, y: 80.0 })).expect("a click");
    driver.settle().expect("settled");
    let now = box_now(&driver);
    let said = driver.harness().told().last().map(|told| told.words.clone());
    let fix = driver.say(qymcad_phrase::key!("sk-fix-bar-field"));
    let after = curve_count(&mut driver);
    let laid = lengths(&mut driver);
    driver.click_aim(&Aim::Sheet(Point2 { x: 90.0, y: 100.0 })).expect("a second click");
    driver.settle().expect("settled");
    let still = curve_count(&mut driver);
    driver.quit();
    assert_eq!(now.and_then(|now| now.first), Some(0.0), "the box after the click");
    assert_eq!(said, Some(fix), "the words of the click");
    assert_eq!((after, still), (before, before), "the curves after the click and after a second one");
    assert!(laid.is_empty(), "the click laid {laid:?}");
}

/// A ZERO IN THE WIDTH OF A RECTANGLE IS PAST THE LIMITS, in the released words: under the row and at Enter the box
/// says "past the limits: from 0.01 to 10000", as the released box said it (2.2.22). Red before: "zero is no value
/// here".
#[test]
fn a_zero_in_the_width_of_a_rectangle_is_said_past_the_limits_from_0_01_to_10000() {
    let shape = every_shape().into_iter().next().expect("the rectangle");
    let mut driver = drawn(&shape);
    let past = driver.harness().say(
        &qymcad_phrase::Phrase::new(qymcad_phrase::key!("cmd-value-out-of-range"))
            .with("lo", qymcad_phrase::Arg::Text("0.01".to_owned()))
            .with("hi", qymcad_phrase::Arg::Text("10000".to_owned())),
    );
    let count = driver.harness().told_count();
    driver.type_text("0").expect("typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let told: Vec<String> = driver.harness().words_since(count);
    let shown: Vec<String> = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter_map(|node| qymcad_harness::words_of(node).map(str::to_owned))
        .collect();
    driver.quit();
    assert!(told.iter().any(|said| said.contains(&past)), "Enter said {told:?}, not {past:?}");
    assert!(shown.iter().any(|words| words.contains(&past)), "the box does not show {past:?}: {shown:?}");
}

/// A FORMULA TYPED IN THE BOX OF A SHAPE SAYS UNDER ITS ROW WHAT IT COMES TO, no unit, its digits by the one display
/// of a number at its factory two decimals: 10*3+0.12345 typed as the width of a rectangle shows "= 30.12" (the
/// released box showed three digits, "= 30.123"; one precision serves every place). Red before: "= 30.1
/// mm".
#[test]
fn a_formula_typed_in_the_box_of_a_shape_says_what_it_comes_to_by_the_one_display() {
    let shape = every_shape().into_iter().next().expect("the rectangle");
    let mut driver = drawn(&shape);
    driver.type_text("10*3+0.12345").expect("typed");
    let mut shown: Vec<String> = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.role == "Label")
        .filter_map(|node| qymcad_harness::words_of(node).filter(|words| words.starts_with("= ")).map(str::to_owned))
        .collect();
    driver.quit();
    // the caption is one label read twice by the tree of the toolkit (its text run and itself)
    shown.dedup();
    assert_eq!(shown, vec!["= 30.12".to_owned()], "the captions under the rows");
}

/// CTRL+Z IN THE BOX OF A SHAPE JUST DRAWN TAKES THE SHAPE AWAY AND CLOSES ITS BOX, the tool kept: the shape is in the
/// document already, so the key is meant for it, not for the text of the field.
/// Every shape drawn, 55 typed in its box, then Ctrl+Z with the keyboard in the field, and
/// again with the keyboard let go by Esc - one step fewer, no box, the tool in hand. Red before: the box stayed and the
/// shape with it.
#[test]
fn ctrl_z_in_the_box_of_a_shape_just_drawn_takes_the_shape_away_and_closes_the_box() {
    let mut faults = Vec::new();
    for shape in every_shape() {
        // no Esc: the keyboard in the field; one Esc: the keyboard let go, the box standing
        for escapes in [0, 1] {
            let mut driver = drawn(&shape);
            let drawn_steps = undo_steps(&driver);
            driver.type_text("55").expect("typed");
            for _ in 0..escapes {
                driver.escape().expect("Esc");
            }
            driver.key_with(egui::Key::Z, egui::Modifiers::COMMAND).expect("Ctrl+Z");
            driver.settle().expect("settled");
            let boxed = box_stands(&driver);
            let steps = undo_steps(&driver);
            let tool = driver.harness().held(|held| held.spec.id.tool.clone());
            driver.quit();
            if boxed || steps + 1 != drawn_steps || tool.as_ref() != Some(&shape.tool) {
                faults.push(format!(
                    "{} after {escapes} Esc: box {boxed}, steps {drawn_steps} -> {steps}, tool {tool:?}",
                    shape.tool
                ));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// CTRL+Z PAST THE BOX OF A CORNER IS THE FIELD'S OR THE DOCUMENT'S, the box of a corner not being one Undo is meant
/// for: the corner of the fixture
/// clicked with the fillet in hand and 4 typed in its radius - Ctrl+Z with the keyboard in the field leaves the steps
/// and the box as they were and the keyboard in the field; with the keyboard let go by Esc, one step fewer. Coverage
/// of an equal outcome; the rule the tools declare (`Derived::box_undo`) leaves every other box as it was.
#[test]
fn ctrl_z_past_the_box_of_a_corner_is_the_fields_or_the_documents() {
    let radius = FieldKey::of(code!("radius"));
    let mut faults = Vec::new();
    for escapes in [0, 1] {
        let mut driver = start("ctrl-z-past-a-corner");
        Fixture::CornerInSketch.build(&mut driver).expect("a corner");
        let before = undo_steps(&driver);
        let tool = driver.tool("sketch", code!("corner")).expect("the fillet");
        driver.take(&tool).expect("taken");
        driver.click_aim(&Aim::Sheet(Point2 { x: 2.0, y: 0.0 })).expect("the corner clicked");
        driver.type_field(&radius, "4").expect("4 typed in the radius");
        for _ in 0..escapes {
            driver.escape().expect("Esc");
        }
        driver.key_with(egui::Key::Z, egui::Modifiers::COMMAND).expect("Ctrl+Z");
        driver.settle().expect("settled");
        let boxed = box_stands(&driver);
        let steps = undo_steps(&driver);
        let in_field = driver.harness().held(|held| *held.keyboard == Keyboard::InField(radius.clone()));
        driver.quit();
        let wanted = if escapes == 0 { before } else { before - 1 };
        if steps != wanted || !boxed || (escapes == 0 && in_field != Some(true)) {
            faults.push(format!(
                "after {escapes} Esc: steps {before} -> {steps}, box {boxed}, in the field {in_field:?}"
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE BOX OF A TURN TAKES THE KEYBOARD AS IT COMES UP, as the released box of the angle took the focus once the centre
/// was set (`rot.focus`): the line of the fixture selected, rotate taken, the centre clicked at the origin - the
/// keyboard in the angle, so 90 typed and Enter turn the line upright. Red before: the box came up with the keyboard
/// free and the 90 typed went nowhere.
#[test]
fn the_box_of_a_turn_takes_the_keyboard_as_it_comes_up() {
    let mut driver = start("turn-box-keyboard");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 0.0 })).expect("the line selected");
    let tool = driver.tool("sketch", code!("rotate")).expect("rotate");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2::ORIGIN)).expect("the centre");
    let keyboard = box_now(&driver).map(|now| now.keyboard);
    driver.type_text("90").expect("typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let ends = super::line_ends(&mut driver);
    driver.quit();
    assert!(matches!(keyboard, Some(Keyboard::InField(_))), "the box of the turn came up with {keyboard:?}");
    let upright = ends.iter().any(|[a, b]| (a.x).abs() < 1e-6 && (b.x).abs() < 1e-6);
    assert!(upright, "90 typed and Enter left the line {ends:?}");
}

/// What a turn of the line of the fixture by an angle typed and Enter came to: the steps of undo it made, and whether
/// the line stands upright after it.
struct Turned {
    steps: usize,
    upright: bool,
}

/// The line of the fixture turned by `angle` typed and Enter.
fn turned_by(angle: &str) -> Turned {
    let mut driver = start(&format!("turn-limit-{}", angle.replace('-', "minus")));
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 0.0 })).expect("the line selected");
    let tool = driver.tool("sketch", code!("rotate")).expect("rotate");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2::ORIGIN)).expect("the centre");
    let before = undo_steps(&driver);
    driver.type_text(angle).expect("typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let steps = undo_steps(&driver) - before;
    let ends = super::line_ends(&mut driver);
    driver.quit();
    let upright = ends.iter().any(|[a, b]| a.x.abs() < 1e-6 && b.x.abs() < 1e-6);
    Turned { steps, upright }
}

/// An angle typed at the bound of a turn and the steps it makes.
struct TurnBound {
    angle: &'static str,
    steps: usize,
}

/// A TURN GOES UP TO TEN WHOLE TURNS EITHER WAY, as the released box of the angle took it (`turn_field`: from -3600 to
/// 3600 deg, no turn refused): 450 and -450 typed turn the line upright, one step each; 3600 is taken, one step; 3700
/// is refused, no step. Red before: past one whole turn the angle was refused.
#[test]
fn a_turn_goes_up_to_ten_whole_turns_either_way() {
    let mut faults = Vec::new();
    for angle in ["450", "-450"] {
        let turned = turned_by(angle);
        if turned.steps != 1 || !turned.upright {
            faults.push(format!("{angle}: {} steps, upright {}", turned.steps, turned.upright));
        }
    }
    let bounds = [TurnBound { angle: "3600", steps: 1 }, TurnBound { angle: "3700", steps: 0 }];
    for TurnBound { angle, steps } in bounds {
        let turned = turned_by(angle);
        if turned.steps != steps {
            faults.push(format!("{angle}: {} steps, not {steps}", turned.steps));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A FORMULA TYPED IN THE BOX OF A RECTANGLE IS KEPT BY ITS DIMENSION AND COMES BACK TYPED, as the released rectangle
/// gave its dependency the formula and its reopen showed the text: a rectangle drawn from (10, 40) to (50, 70), `2*20`
/// typed in its first field and Enter - a dimension of it holds the formula `2*20`; the tool put down and the bottom
/// side double-clicked - the first field of the box reopened reads `2*20` on the screen, and says under it the
/// number it comes to, "= 40", by the one display of a number.
#[test]
fn a_formula_typed_in_the_box_of_a_rectangle_is_kept_and_comes_back_typed() {
    let at = |x, y| Point2 { x, y };
    let mut driver = drawn(&Shape { tool: code!("rect"), way: None, clicks: vec![at(10.0, 40.0), at(50.0, 70.0)] });
    driver.type_text("2*20").expect("typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let inputs = super::dimension_inputs(&mut driver);
    driver.put_down().expect("put down");
    let side = driver.sheet_on_screen(at(30.0, 40.0)).expect("a sketch").expect("in view");
    driver.double_click(side).expect("the bottom side double-clicked");
    driver.settle().expect("settled");
    // the first field of the box read off the screen, by its caption, and the number it comes to under it
    let caption = driver
        .harness()
        .held(|held| {
            qymcad_tool::box_order(held.spec, held.state, held.derived).first().map(|f| held.derived.field_words(f))
        })
        .flatten();
    let words = caption.map(|caption| driver.harness().say(&caption)).unwrap_or_default();
    let first = driver.field_at_geometry(&words).and_then(|node| node.value);
    let mut comes_to: Vec<String> = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.role == "Label")
        .filter_map(|node| qymcad_harness::words_of(node).filter(|words| words.starts_with("= ")).map(str::to_owned))
        .collect();
    // the caption is one label read twice by the tree of the toolkit (its text run and itself)
    comes_to.dedup();
    let digits =
        qymcad_value::format_value(&qymcad_value::NumberStyle::default(), qymcad_value::Quantity::Length, 40.0)
            .expect("a finite number")
            .digits;
    driver.quit();
    assert!(inputs.iter().any(|input| input == "2*20"), "the dimensions of the rectangle hold {inputs:?}");
    assert_eq!(first.as_deref(), Some("2*20"), "the box of the rectangle reopened reads {first:?}");
    assert_eq!(comes_to, vec![format!("= {digits}")], "the captions under the rows of the box reopened");
}

/// THE WORDS OF A VALUE REFUSED IN A BOX STAND UNDER ITS ROW: the rectangle drawn and "1-" typed for its width, the
/// words of why stand under the row of the width, wrapped within the box at most, not in the column of the field.
/// Reported behaviour: the error of a field of a box was squeezed under the field, a word a line.
#[test]
fn the_words_of_a_value_refused_in_a_box_stand_under_its_row() {
    let mut driver = start("box-refused-one-line");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", code!("rect")).expect("the rectangle tool");
    driver.take(&tool).expect("taken");
    for at in [Point2 { x: 0.0, y: 20.0 }, Point2 { x: 40.0, y: 50.0 }] {
        driver.click_aim(&Aim::Sheet(at)).expect("a corner");
    }
    driver.type_field(&FieldKey::of(code!("width")), "1-").expect("1- typed");
    let caption = driver
        .harness()
        .held(|held| {
            held.shown_fields().iter().find(|f| f.key.as_str() == "width").map(|f| held.derived.field_words(f))
        })
        .flatten()
        .map(|caption| driver.harness().say(&caption))
        .unwrap_or_default();
    let field = driver.field_at_geometry(&caption).and_then(|node| node.bounds).expect("the field of the width");
    let under: Vec<super::Painted> = super::painted(&driver)
        .into_iter()
        // under the field: lower than it and starting no further right than it ends, not words of a panel beside the box
        .filter(|run| run.bottom > field.bottom() && run.bottom < field.bottom() + 40.0 && run.left <= field.right())
        .filter(|run| run.words.len() > 12)
        .collect();
    driver.quit();
    assert!(!under.is_empty(), "words of the refusal under the field of the width");
    // wrapped within the box at most, never in the column of the field
    let squeezed: Vec<&super::Painted> =
        under.iter().filter(|run| run.lines > 1 && run.right - run.left <= field.width()).collect();
    assert!(squeezed.is_empty(), "the words wrapped in the column of the field: {squeezed:?}");
}

/// THE WORDS OF A VALUE REFUSED IN A BOX KEEP WITHIN THE BOX: the rectangle drawn and "1.,6" typed for its width, the
/// words of why - longer than the box is wide - wrap under the row and end no further right than the buttons of the
/// box. Reported behaviour: the refusal of a field ran past the right edge of its box.
#[test]
fn the_words_of_a_value_refused_in_a_box_keep_within_the_box() {
    let mut driver = start("box-refused-within");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", code!("rect")).expect("the rectangle tool");
    driver.take(&tool).expect("taken");
    for at in [Point2 { x: 0.0, y: 20.0 }, Point2 { x: 40.0, y: 50.0 }] {
        driver.click_aim(&Aim::Sheet(at)).expect("a corner");
    }
    driver.type_field(&FieldKey::of(code!("width")), "1.,6").expect("1.,6 typed");
    let caption = driver
        .harness()
        .held(|held| {
            held.shown_fields().iter().find(|f| f.key.as_str() == "width").map(|f| held.derived.field_words(f))
        })
        .flatten()
        .map(|caption| driver.harness().say(&caption))
        .unwrap_or_default();
    let field = driver.field_at_geometry(&caption).and_then(|node| node.bounds).expect("the field of the width");
    // the frame of the box: the smallest rectangle painted round the field and its caption, wider than the field
    let edge = super::frames_round(&driver, field)
        .into_iter()
        .filter(|frame| frame.left() < field.left() - 20.0)
        .min_by(|a, b| a.area().total_cmp(&b.area()))
        .map_or(f32::NEG_INFINITY, |frame| frame.right());
    let under: Vec<super::Painted> = super::painted(&driver)
        .into_iter()
        .filter(|run| run.bottom > field.bottom() && run.bottom < field.bottom() + 60.0 && run.left <= field.right())
        .filter(|run| run.words.len() > 12)
        .collect();
    driver.quit();
    assert!(edge.is_finite(), "GUARD: a frame is painted round the field");
    assert!(!under.is_empty(), "GUARD: words of the refusal under the field of the width");
    let past: Vec<&super::Painted> = under.iter().filter(|run| run.right > edge + 2.0).collect();
    assert!(past.is_empty(), "words past the box, its right edge at {edge}: {past:?}");
}
