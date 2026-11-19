//! THE WORDS OF A SKETCH worked by hand: a text led by a drag of the left button with nothing in hand;
//! a note drawn as its
//! words, reopened by a double click on them and led by a drag; the text tool put
//! down by the one label it places, and taken again with no words of the label before.

use qymcad_doc::{Id, SketchRec};
use qymcad_harness::{Button, DragPath, Driver, Fixture};
use qymcad_math::Point2;
use qymcad_tool::{Aim, FieldKey, code};

use super::{note_on, open_sketch};
use crate::{start, undo_steps};

/// Where the words are laid: clear of the fixture's line along y = 0.
const PLACE: Point2 = Point2 { x: 10.0, y: 20.0 };

/// A text of `words` laid at [`PLACE`] by the text tool, the tool put down by its own placing.
fn lay_text(driver: &mut Driver, words: &str) {
    let tool = driver.tool("sketch", code!("text")).expect("the text tool");
    driver.take(&tool).expect("taken");
    driver.type_field(&FieldKey::of(code!("words")), words).expect("the words typed");
    driver.click_aim(&Aim::Sheet(PLACE)).expect("the words placed");
    driver.settle().expect("settled");
    if driver.tool_in_hand().is_some() {
        driver.put_down().expect("put down");
    }
}

/// A note of `words` laid at [`PLACE`] by the text tool in its mode "Note", the tool put down by its own placing.
fn lay_note(driver: &mut Driver, words: &str) {
    let tool = driver.tool("sketch", code!("text")).expect("the text tool");
    driver.take(&tool).expect("taken");
    driver.set_switch(&note_on()).expect("Note");
    driver.type_field(&FieldKey::of(code!("words")), words).expect("the words typed");
    driver.click_aim(&Aim::Sheet(PLACE)).expect("the note placed");
    driver.settle().expect("settled");
    if driver.tool_in_hand().is_some() {
        driver.put_down().expect("put down");
    }
}

/// A note of the sketch as it stands.
#[derive(Clone, Debug, PartialEq)]
struct NoteAt {
    /// Where it stands.
    at: Point2,
    /// Its words.
    words: String,
}

/// The notes of the sketch.
fn notes(driver: &Driver, sketch: Id<SketchRec>) -> Vec<NoteAt> {
    driver
        .harness()
        .read(|read| {
            read.doc()
                .sketch(sketch)
                .map(|held| held.notes.iter().map(|note| NoteAt { at: note.at, words: note.text.clone() }).collect())
                .unwrap_or_default()
        })
        .expect("the program runs")
}

/// A point on the words of a note standing at `at`: 12 px right of its place and 7 px above it, inside the box the
/// released sheet took a note by (2 px left to 8 px a letter right, 17 px above to 3 px below).
fn on_the_words(driver: &mut Driver, at: Point2) -> egui::Pos2 {
    let place = driver.aim(&Aim::Sheet(at)).expect("on screen");
    egui::pos2(place.x + 12.0, place.y - 7.0)
}

/// Where the texts of the sketch stand.
fn texts(driver: &Driver, sketch: Id<SketchRec>) -> Vec<Point2> {
    driver
        .harness()
        .read(|read| {
            read.doc().sketch(sketch).map(|held| held.texts.iter().map(|text| text.at).collect()).unwrap_or_default()
        })
        .expect("the program runs")
}

/// A TEXT DRAGGED FOLLOWS THE POINTER: pressed on inside the box of its outlines, 1 mm up and along from where it
/// starts, and led 15 mm right and 10 mm up with nothing in hand, it stands 15 and 10 further after the release, one
/// step of undo for the drag.
#[test]
fn a_text_dragged_goes_where_the_pointer_leads_it() {
    let mut driver = start("text-dragged");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    lay_text(&mut driver, "words");
    let sketch = open_sketch(&mut driver);
    let stood = *texts(&driver, sketch).first().expect("a text laid");
    let grip = Point2 { x: stood.x + 1.0, y: stood.y + 1.0 };
    let from = driver.aim(&Aim::Sheet(grip)).expect("on screen");
    let to = driver.aim(&Aim::Sheet(Point2 { x: grip.x + 15.0, y: grip.y + 10.0 })).expect("on screen");
    let was = undo_steps(&driver);
    driver.drag(&DragPath { from, to, button: Button::Primary, steps: Some(12) }).expect("the drag");
    driver.settle().expect("settled");
    let now = texts(&driver, sketch).first().copied();
    let made = undo_steps(&driver) - was;
    driver.quit();
    let went = now.map(|now| (now.x - stood.x, now.y - stood.y));
    assert!(
        went.is_some_and(|(x, y)| (x - 15.0).abs() <= 0.5 && (y - 10.0).abs() <= 0.5),
        "led 15, 10 the text went {went:?}"
    );
    assert_eq!(made, 1, "the drag made {made} steps of undo");
}

/// A PRESS INSIDE THE BOX OF A TEXT TAKES THE TEXT, OVER A POINT STANDING WITHIN IT: the text "words" laid at
/// (10, 20), a point laid 1 mm up and along from where it starts, the point pressed on and led 15 mm right and 10 mm up
/// with nothing in hand - the text stands 15 and 10 further, the point where it was. Red before: the point went, the
/// text stood.
#[test]
fn a_press_inside_the_box_of_a_text_drags_the_text_over_a_point_within_it() {
    let mut driver = start("text-over-point");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    lay_text(&mut driver, "words");
    let sketch = open_sketch(&mut driver);
    let stood = *texts(&driver, sketch).first().expect("a text laid");
    let grip = Point2 { x: stood.x + 1.0, y: stood.y + 1.0 };
    let point = driver.tool("sketch", code!("point")).expect("the point tool");
    driver.take(&point).expect("taken");
    driver.click_aim(&Aim::Sheet(grip)).expect("the point laid in the box of the text");
    driver.put_down().expect("put down");
    let points = |driver: &Driver| {
        driver
            .harness()
            .read(|read| read.doc().sketch(sketch).map(|s| s.points.iter().map(|p| p.at).collect::<Vec<Point2>>()))
            .flatten()
            .unwrap_or_default()
    };
    let before = points(&driver);
    let from = driver.aim(&Aim::Sheet(grip)).expect("on screen");
    let to = driver.aim(&Aim::Sheet(Point2 { x: grip.x + 15.0, y: grip.y + 10.0 })).expect("on screen");
    driver.drag(&DragPath { from, to, button: Button::Primary, steps: Some(12) }).expect("the drag");
    driver.settle().expect("settled");
    let now = texts(&driver, sketch).first().copied();
    let after = points(&driver);
    driver.quit();
    assert!(before.iter().any(|p| p.distance(grip) <= 0.5), "GUARD: the point laid at {grip:?}: {before:?}");
    let went = now.map(|now| (now.x - stood.x, now.y - stood.y));
    assert!(
        went.is_some_and(|(x, y)| (x - 15.0).abs() <= 0.5 && (y - 10.0).abs() <= 0.5),
        "led 15, 10 from the point inside its box the text went {went:?}"
    );
    assert_eq!(before, after, "the points of the sketch moved");
}

/// A TEXT PLACED KEEPS THE HEIGHT TYPED FOR IT AS TYPED: the text tool's height typed as the formula "3+4" and the words
/// placed at (10, 20) - the text stands 7 high and keeps the formula.
#[test]
fn a_text_placed_keeps_the_height_typed_for_it_as_typed() {
    let mut driver = start("text-height-formula");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", code!("text")).expect("the text tool");
    driver.take(&tool).expect("taken");
    driver.type_field(&FieldKey::of(code!("words")), "words").expect("the words typed");
    driver.type_field(&FieldKey::of(code!("height")), "3+4").expect("the height typed");
    driver.click_aim(&Aim::Sheet(PLACE)).expect("the words placed");
    driver.settle().expect("settled");
    let sketch = open_sketch(&mut driver);
    let height = driver
        .harness()
        .read(|read| read.doc().sketch(sketch).and_then(|s| s.texts.iter().next().map(|t| t.height.input().clone())))
        .flatten();
    driver.quit();
    let kept = matches!(&height, Some(qymcad_doc::ValueInput::Formula(f)) if f.text() == "3+4");
    assert!(kept, "the height of the text placed holds {height:?}, not the formula 3+4");
}

/// A TEXT SELECTED IS TURNED BY ROTATE: the text at (10, 20) selected by a click on its words, rotate taken, the centre
/// clicked at the origin, 90 typed and Enter - the text stands at (-20, 10) turned 90 deg, one step.
#[test]
fn a_text_selected_is_turned_by_rotate() {
    let mut driver = start("text-rotated");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    lay_text(&mut driver, "words");
    let sketch = open_sketch(&mut driver);
    driver.click_aim(&Aim::Sheet(Point2 { x: PLACE.x + 1.0, y: PLACE.y + 1.0 })).expect("the text selected");
    let tool = driver.tool("sketch", code!("rotate")).expect("rotate");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 0.0, y: 0.0 })).expect("the centre");
    driver.type_field(&FieldKey::of(code!("angle")), "90").expect("the angle typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let turned = driver
        .harness()
        .read(|read| read.doc().sketch(sketch).and_then(|s| s.texts.iter().next().map(|t| (t.at, t.turn.to_degrees()))))
        .expect("the program runs");
    driver.quit();
    let Some((at, turn)) = turned else { panic!("no text left") };
    assert!(
        (at.x + 20.0).abs() < 1e-6 && (at.y - 10.0).abs() < 1e-6 && (turn - 90.0).abs() < 1e-6,
        "the text stands at {at:?} turned {turn} deg, not at (-20, 10) turned 90"
    );
}

/// A NOTE DOUBLE-CLICKED OPENS ITS WORDS: a note "todo" laid by the text tool in its mode "Note", a double click on its
/// words with nothing in hand takes the text tool with them; "done" typed and Enter write the note anew at one step,
/// where it stood (released: `note_at` found the note under the double click, `note_box` opened its words at it).
#[test]
fn a_note_double_clicked_opens_its_words_and_enter_writes_them_at_one_step() {
    let mut driver = start("note-reopened");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    lay_note(&mut driver, "todo");
    let sketch = open_sketch(&mut driver);
    let laid = notes(&driver, sketch);
    let at = on_the_words(&mut driver, PLACE);
    driver.double_click(at).expect("the double click");
    driver.settle().expect("settled");
    let in_hand = driver.tool_in_hand().map(|tool| tool.tool);
    let was = undo_steps(&driver);
    let typed = driver.type_field(&FieldKey::of(code!("words")), "done");
    let _ = driver.enter();
    let _ = driver.settle();
    let now = notes(&driver, sketch);
    let made = undo_steps(&driver) - was;
    driver.quit();
    assert_eq!(laid.iter().map(|note| note.words.as_str()).collect::<Vec<_>>(), ["todo"], "the note laid");
    assert_eq!(in_hand, Some(code!("text")), "the double click on the words of a note took {in_hand:?}");
    assert!(typed.is_ok(), "the words of the note reopened could not be typed: {typed:?}");
    assert_eq!(now, vec![NoteAt { at: PLACE, words: "done".to_owned() }], "the note after Enter");
    assert_eq!(made, 1, "Enter made {made} steps of undo");
}

/// A NOTE DRAGGED FOLLOWS THE POINTER: pressed on its words and led 15 mm right and 10 mm up with nothing in hand, it
/// stands 15 and 10 further after the release, its words kept, one step of undo.
#[test]
fn a_note_dragged_goes_where_the_pointer_leads_it() {
    let mut driver = start("note-dragged");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    lay_note(&mut driver, "todo");
    let sketch = open_sketch(&mut driver);
    let from = on_the_words(&mut driver, PLACE);
    let shifted = on_the_words(&mut driver, Point2 { x: PLACE.x + 15.0, y: PLACE.y + 10.0 });
    let was = undo_steps(&driver);
    driver.drag(&DragPath { from, to: shifted, button: Button::Primary, steps: Some(12) }).expect("the drag");
    driver.settle().expect("settled");
    let now = notes(&driver, sketch);
    let made = undo_steps(&driver) - was;
    driver.quit();
    let went = now.first().map(|note| note.at - PLACE);
    assert!(
        went.is_some_and(|by| (by.x - 15.0).abs() <= 0.5 && (by.y - 10.0).abs() <= 0.5),
        "led 15, 10 the note went {went:?}"
    );
    assert!(now.iter().all(|note| note.words == "todo"), "the words of the note dragged: {now:?}");
    assert_eq!(made, 1, "the drag made {made} steps of undo");
}

/// A NOTE IS LED BY THE MOTION OF THE POINTER, NOT BY ITS SNAP: pressed on its words and led so the pointer ends 2 px
/// off the end (20, 0) of the fixture's line, where the cursor snaps to that end, the note goes as far as the pointer
/// went, to a twentieth of a millimetre.
#[test]
fn a_note_dragged_goes_by_the_motion_of_the_pointer_and_not_its_snap() {
    let mut driver = start("note-led-raw");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    lay_note(&mut driver, "todo");
    let sketch = open_sketch(&mut driver);
    let from = on_the_words(&mut driver, PLACE);
    let end = driver.aim(&Aim::Sheet(Point2 { x: 20.0, y: 0.0 })).expect("on screen");
    let to = egui::pos2(end.x + 2.0, end.y - 2.0);
    let origin = driver.aim(&Aim::Sheet(Point2 { x: 0.0, y: 0.0 })).expect("on screen");
    let unit = driver.aim(&Aim::Sheet(Point2 { x: 10.0, y: 0.0 })).expect("on screen");
    let px_per_mm = f64::from(unit.x - origin.x) / 10.0;
    let led = Point2 { x: f64::from(to.x - from.x) / px_per_mm, y: -f64::from(to.y - from.y) / px_per_mm };
    driver.drag(&DragPath { from, to, button: Button::Primary, steps: Some(12) }).expect("the drag");
    driver.settle().expect("settled");
    let now = notes(&driver, sketch);
    driver.quit();
    let went = now.first().map(|note| note.at - PLACE);
    assert!(
        went.is_some_and(|by| (by.x - led.x).abs() <= 0.05 && (by.y - led.y).abs() <= 0.05),
        "the pointer led {led:?}, the note went {went:?}"
    );
}

/// A NOTE IS WRITTEN AT 14 PX BY ITS BOTTOM LEFT CORNER ON ITS PLACE: the words "todo" of a note laid at (10, 20) are
/// painted at 14 px, the left of their box and its bottom on the screen point of the place.
#[test]
fn a_note_is_written_at_14_px_by_its_bottom_left_corner_on_its_place() {
    let mut driver = start("note-lettered");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    lay_note(&mut driver, "todo");
    let place = driver.aim(&Aim::Sheet(PLACE)).expect("on screen");
    driver.settle().expect("settled");
    let found = super::painted(&driver);
    driver.quit();
    let note = found.iter().find(|p| p.words == "todo");
    assert!(
        note.is_some_and(|p| (p.size - 14.0).abs() < 1e-3
            && (p.left - place.x).abs() <= 0.5
            && (p.bottom - place.y).abs() <= 0.5),
        "the words of the note at {place:?} are painted {note:?}"
    );
}

/// DELETE TAKES A TEXT OR A NOTE SELECTED BY A CLICK ON ITS WORDS: a text laid at (10, 20) clicked on its outlines and
/// Delete pressed - the text gone, one step; a note laid there clicked on its words and Delete pressed - the note gone,
/// one step.
/// Coverage of an equal outcome.
#[test]
fn delete_takes_a_text_or_a_note_clicked_on_its_words() {
    let mut faults = Vec::new();
    for note in [false, true] {
        let mut driver = start("words-deleted");
        Fixture::LineInSketch.build(&mut driver).expect("a sketch");
        let sketch = open_sketch(&mut driver);
        let at = if note {
            lay_note(&mut driver, "todo");
            on_the_words(&mut driver, PLACE)
        } else {
            lay_text(&mut driver, "words");
            driver.aim(&Aim::Sheet(Point2 { x: PLACE.x + 1.0, y: PLACE.y + 1.0 })).expect("on screen")
        };
        let was = undo_steps(&driver);
        driver.click(at).expect("the words clicked");
        driver.key(egui::Key::Delete).expect("Delete");
        driver.settle().expect("settled");
        let left = if note { notes(&driver, sketch).len() } else { texts(&driver, sketch).len() };
        let made = undo_steps(&driver) - was;
        driver.quit();
        if left != 0 || made != 1 {
            let what = if note { "note" } else { "text" };
            faults.push(format!("the {what} clicked and deleted: {left} left, {made} steps"));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A CLICK OF THE TEXT TOOL ON A LABEL STANDING THERE LAYS NOTHING: a text laid at (10, 20), the text tool taken again
/// with words typed and clicked 1 mm into the box of that text - no second text is laid, no step is made, and "There
/// is a label here already" is said once as information. Red before: a second text laid at the click.
#[test]
fn the_text_tool_clicked_on_a_label_standing_there_lays_nothing_and_says_so() {
    let mut driver = start("text-on-label");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let sketch = open_sketch(&mut driver);
    lay_text(&mut driver, "words");
    let was = undo_steps(&driver);
    let told = driver.harness().told_count();
    let tool = driver.tool("sketch", code!("text")).expect("the text tool");
    driver.take(&tool).expect("taken");
    driver.type_field(&FieldKey::of(code!("words")), "more").expect("the words typed");
    driver.click_aim(&Aim::Sheet(Point2 { x: PLACE.x + 1.0, y: PLACE.y + 1.0 })).expect("the label clicked");
    driver.settle().expect("settled");
    let laid = texts(&driver, sketch).len();
    let made = undo_steps(&driver) - was;
    let said: Vec<qymcad::harness::Told> = driver.harness().told_since(told).into_iter().collect();
    let wanted = driver.harness().say(&qymcad_phrase::Phrase::new(qymcad_phrase::key!("sk-text-on-label")));
    driver.quit();
    let once = said.iter().filter(|told| told.words == wanted && told.tone == qymcad_phrase::Tone::Info).count();
    assert!(laid == 1 && made == 0 && once == 1, "texts {laid}, steps {made}, said {said:?}");
}

/// THE BOX OF WORDS REOPENED STANDS BY THEM AND TAKES THE KEYBOARD, as the released box of a label edited stood at the
/// label (`text_box`: by the top left of its outline) and the box of a note at the note, its words taking the keyboard
/// (`note_box`, `note_focus`): a text and a note laid at (10, 20), each double-clicked on its words - the field of the
/// words within 200 points of the place clicked, or on its line within 400 across, clear of it, and holding the
/// keyboard. Measured before: both boxes stood in the corner of the view.
#[test]
fn the_box_of_words_reopened_stands_by_them_and_takes_the_keyboard() {
    let mut faults = Vec::new();
    for note in [false, true] {
        let mut driver = start("words-reopened-box");
        Fixture::LineInSketch.build(&mut driver).expect("a sketch");
        if note {
            lay_note(&mut driver, "todo");
        } else {
            lay_text(&mut driver, "words");
        }
        let at = on_the_words(&mut driver, PLACE);
        driver.double_click(at).expect("the double click");
        driver.settle().expect("settled");
        let caption =
            driver.harness().held(|held| held.shown_fields().first().map(|f| held.derived.field_words(f))).flatten();
        let words = caption.map(|caption| driver.harness().say(&caption)).unwrap_or_default();
        let field = driver.field_at_geometry(&words).and_then(|node| node.bounds);
        let keyboard = driver.harness().held(|held| held.keyboard.clone());
        driver.quit();
        // the box stands by the words: the box of a text at the top left of their outline, its field within 200 of
        // the place clicked (measured x 541-701, y 176-195 for the words at (585, 337)); the box of a note on their
        // line, its field within 400 across (measured x 211-371, y 332-351, 294 across: the row of Apply and Cancel,
        // x 255-459, makes the box wider than its field). On the line is within 40, two rows of a box (19 high each).
        // A field in the corner of the view, x 176-336 at y 121-141, 206 above the words, is neither.
        let near = field.is_some_and(|field| {
            let by = field.expand(200.0).contains(at);
            let on_the_line = (field.center().y - at.y).abs() < 40.0 && (field.center().x - at.x).abs() < 400.0;
            (by || on_the_line) && !field.contains(at)
        });
        let held = matches!(keyboard, Some(qymcad_tool::Keyboard::InField(_)));
        if !near || !held {
            faults.push(format!("note {note}: the field at {field:?}, the words at {at:?}, the keyboard {keyboard:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE WORDS OF A TEXT REOPENED ARE TAKEN WHOLE BY WHAT IS TYPED, IN A FIELD 160 WIDE, as the released field of a text
/// (`text_opt`: opened for editing it took the keyboard with all its text selected, `TEXT_WIDTH` 160): a text "words"
/// laid at (10, 20) double-clicked on its words, "new" typed and Enter - the text reads "new", and the field of the
/// words is 160 points across.
#[test]
fn the_words_of_a_text_reopened_are_taken_whole_by_what_is_typed() {
    let mut driver = start("words-reopened-typed");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    lay_text(&mut driver, "words");
    let at = on_the_words(&mut driver, PLACE);
    driver.double_click(at).expect("the double click");
    driver.settle().expect("settled");
    let caption =
        driver.harness().held(|held| held.shown_fields().first().map(|f| held.derived.field_words(f))).flatten();
    let words = caption.map(|caption| driver.harness().say(&caption)).unwrap_or_default();
    let width = driver.field_at_geometry(&words).and_then(|node| node.bounds).map(|field| field.width());
    // a letter a frame, as a hand types: the second letter lands after the first, not over it
    for letter in ["n", "e", "w"] {
        driver.type_text(letter).expect("typed");
    }
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let sketch = open_sketch(&mut driver);
    let text = driver
        .harness()
        .read(|read| read.doc().sketch(sketch).and_then(|s| s.texts.iter().next().map(|t| t.text.clone())))
        .flatten();
    driver.quit();
    assert_eq!(text.as_deref(), Some("new"), "the words reopened and typed over read {text:?}");
    assert!(width.is_some_and(|width| (width - 160.0).abs() < 1.0), "the field of the words is {width:?} across");
}

/// THE TEXT TOOL LAYS ONE LABEL AND IS PUT DOWN, AND TAKEN AGAIN IT HOLDS NO WORDS: the words typed and the place
/// clicked lay the label and leave nothing in hand; the tool taken again offers an empty field, not the words of the
/// label laid before.
#[test]
fn the_text_tool_lays_one_label_and_taken_again_holds_no_words() {
    let mut driver = start("text-tool-once");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", code!("text")).expect("the text tool");
    driver.take(&tool).expect("taken");
    driver.type_field(&FieldKey::of(code!("words")), "QYM").expect("the words typed");
    driver.click_aim(&Aim::Sheet(PLACE)).expect("the words placed");
    driver.settle().expect("settled");
    let after_one = driver.tool_in_hand();
    let sketch = open_sketch(&mut driver);
    let laid = texts(&driver, sketch).len();
    if after_one.is_some() {
        driver.put_down().expect("put down");
    }
    driver.take(&tool).expect("taken again");
    let words = driver
        .harness()
        .held(|held| held.state.fields.get(&FieldKey::of(code!("words"))).map(|entry| entry.text.clone()))
        .flatten()
        .unwrap_or_default();
    driver.quit();
    assert_eq!(laid, 1, "GUARD: the label is laid");
    assert_eq!(after_one, None, "the text tool stays in hand after the label it placed");
    assert!(words.is_empty(), "the text tool taken again holds the words {words:?}");
}
