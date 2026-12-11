//! A TEXT IS WRITTEN IN A FACE AND KEEPS IT: a text edited is traced again in the face it recorded, not in the face the
//! tool holds now; a text whose face is gone from the machine is left as it is and the face named; words a face cannot
//! write are refused naming the face; a note takes only the letters the window can draw; editing a text takes the text
//! tool with its words, height and face; the face of a text is changed from its own box; Enter of an edit puts the
//! tool down; the plate names the face the tool writes in; the words in hand are traced once wherever the pointer
//! leads them.

use std::path::{Path, PathBuf};

use qymcad_doc::{TextRec, ValueInput};
use qymcad_fonts::{FontPlaces, FontShelf, font_folders};
use qymcad_harness::Driver;
use qymcad_math::Point2;
use qymcad_phrase::{Arg, Phrase, Tone, key};
use qymcad_tool::{Aim, FieldKey, code};

use super::kit::{empty_sketch, held_sketch, told_times};

/// The face the program carries, as a file: Latin and Cyrillic, no CJK.
const OURS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts/LiberationSans-Bold.ttf");

/// Where a text is laid, and its height.
const PLACE: Point2 = Point2 { x: 10.0, y: 20.0 };
const HEIGHT: f64 = 20.0;

/// A place on the letters of "Ag" laid at [`PLACE`] [`HEIGHT`] high: a third of the height right and up, inside the
/// "A" (the words run 1.37 heights wide).
const ON_THE_WORDS: Point2 = Point2 { x: PLACE.x + HEIGHT / 3.0, y: PLACE.y + HEIGHT / 3.0 };

/// The family `file` names itself by.
fn family_of(file: &Path) -> String {
    FontShelf::read_file(file).expect("a font file").first().map(|face| face.family.clone()).expect("a face")
}

/// A family of this machine other than `unlike`: no one font lies on every system, so it is taken from what is
/// installed. A machine with one family cannot tell one face from another, and the check says so.
fn another_family(unlike: &str) -> String {
    let shelf = FontShelf::scan(&font_folders(&FontPlaces::of_this_machine(None)));
    match shelf.faces().iter().find(|face| face.family != unlike) {
        Some(face) => face.family.clone(),
        None => panic!("setup: this machine has no second family to tell one face from another"),
    }
}

/// Words and the face they are written in.
struct Lettering<'a> {
    words: &'a str,
    face: &'a str,
}

/// The lettering laid at [`PLACE`] by the text tool, [`HEIGHT`] high, the tool put down.
fn lay(driver: &mut Driver, lettering: &Lettering<'_>) {
    let Lettering { words, face } = *lettering;
    let tool = driver.tool("sketch", code!("text")).expect("the text tool");
    driver.take(&tool).expect("taken");
    driver.type_field(&FieldKey::of(code!("font")), face).expect("the face named");
    driver.type_field(&FieldKey::of(code!("height")), &format!("{HEIGHT}")).expect("the height typed");
    driver.type_field(&FieldKey::of(code!("words")), words).expect("the words typed");
    driver.click_aim(&Aim::Sheet(PLACE)).expect("the words placed");
    driver.settle().expect("settled");
    if driver.tool_in_hand().is_some() {
        driver.put_down().expect("put down");
    }
}

/// The texts of the open sketch.
fn texts(driver: &mut Driver) -> Vec<TextRec> {
    held_sketch(driver).texts.iter().cloned().collect()
}

/// The one text of the open sketch.
fn the_text(driver: &mut Driver) -> TextRec {
    let all = texts(driver);
    assert_eq!(all.len(), 1, "setup: the sketch holds {} texts", all.len());
    all.into_iter().next().expect("a text")
}

/// The text reopened by a double click on its letters with nothing in hand.
fn reopen(driver: &mut Driver) {
    let at = driver.aim(&Aim::Sheet(ON_THE_WORDS)).expect("the words on screen");
    driver.double_click(at).expect("the double click");
    driver.settle().expect("settled");
}

/// The height of a text as a number, where it was typed as one.
fn height_of(text: &TextRec) -> Option<f64> {
    match text.height.input() {
        ValueInput::Literal(number) => Some(*number),
        ValueInput::Formula(_) => None,
    }
}

/// THE FACE A TEXT WAS WRITTEN IN IS KEPT WHEN IT IS EDITED: "Ag" written in the face the program carries, another
/// family of the machine then named in the tool's box (the face the next text would take), the text reopened and its
/// words typed as "Agg" - traced again, it records the same face, and the loops of its first two letters are the
/// loops it had. Words typed anew, not a height: a height scales the outlines kept and traces nothing. Reported
/// behaviour: a label edited was traced again in the face loaded at that moment, 1.201 wide for its height against its
/// own 1.379.
#[test]
fn a_text_edited_keeps_the_face_it_was_written_in() {
    let ours = family_of(Path::new(OURS));
    let other = another_family(&ours);
    let mut driver = empty_sketch("text-keeps-face");
    lay(&mut driver, &Lettering { words: "Ag", face: OURS });
    let was = the_text(&mut driver);
    let tool = driver.tool("sketch", code!("text")).expect("the text tool");
    driver.take(&tool).expect("taken");
    driver.type_field(&FieldKey::of(code!("font")), &other).expect("another face in hand");
    driver.put_down().expect("put down");
    reopen(&mut driver);
    driver.type_field(&FieldKey::of(code!("words")), "Agg").expect("the words typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let now = the_text(&mut driver);
    driver.quit();
    assert_eq!(now.text, "Agg", "setup: the words were not applied: {:?}", now.text);
    assert_eq!(now.font, was.font, "the text was traced in another face (the face in hand {other})");
    let first_two: Vec<_> = now.outlines.iter().filter(|glyph| glyph.character < 2).cloned().collect();
    assert_eq!(first_two, was.outlines, "the letters kept are not traced in the face the text was written in");
}

/// A TEXT WHOSE FACE IS GONE IS LEFT AS IT IS, AND THE FACE NAMED: "Ag" written in a copy of the face the program
/// carries, the copy then removed (a document carried to a machine without that font), the text reopened and given 40
/// - the height stays 20, the outlines stay, and the refusal names the family gone.
#[test]
fn a_text_whose_face_is_gone_is_not_traced_in_another_one_and_the_face_is_named() {
    let mut driver = empty_sketch("text-face-gone");
    let carried: PathBuf = driver.home().path().join("carried").join("Label.ttf");
    std::fs::create_dir_all(carried.parent().expect("a folder")).expect("the folder of the copy");
    std::fs::copy(OURS, &carried).expect("the copy of the face");
    let family = family_of(&carried);
    lay(&mut driver, &Lettering { words: "Ag", face: &carried.to_string_lossy() });
    let was = the_text(&mut driver);
    std::fs::remove_file(&carried).expect("the copy removed");
    let before = driver.harness().told_count();
    reopen(&mut driver);
    let _typed = driver.type_field(&FieldKey::of(code!("height")), "40");
    let _entered = driver.enter();
    driver.settle().expect("settled");
    let now = the_text(&mut driver);
    let gone = Phrase::new(key!("sk-text-font-gone")).with("name", Arg::Text(family.clone()));
    let said = told_times(&driver, before, &gone, Tone::Refusal);
    driver.quit();
    assert_eq!(height_of(&now), Some(HEIGHT), "the height was applied with no face to trace it in");
    assert_eq!(now.outlines, was.outlines, "the outlines were traced again without their own face");
    assert!(said >= 1, "the face gone, {family}, was not named");
}

/// WORDS THE FACE CANNOT WRITE ARE REFUSED NAMING THE FACE, not "the text is empty": three CJK letters in the face the
/// program carries lay nothing, and the refusal names its family.
#[test]
fn words_the_face_cannot_write_are_refused_naming_the_face() {
    let family = family_of(Path::new(OURS));
    let mut driver = empty_sketch("text-no-letters");
    let before = driver.harness().told_count();
    lay(&mut driver, &Lettering { words: "\u{65e5}\u{672c}\u{8a9e}", face: OURS });
    let laid = texts(&mut driver).len();
    let named = Phrase::new(key!("sk-text-no-letters")).with("name", Arg::Text(family.clone()));
    let said = told_times(&driver, before, &named, Tone::Refusal);
    driver.quit();
    assert_eq!(laid, 0, "a text with nothing in it was laid");
    assert!(said >= 1, "the refusal does not name the face {family} that cannot write the words");
}

/// A NOTE TAKES ONLY THE LETTERS THE WINDOW CAN DRAW: a note is drawn in the face of the window, so a letter no face of
/// the window holds (a Tangut sign) is not laid into it and the refusal says why. Reported behaviour: the letters of a
/// note were asked of the tool's face while the note is drawn in the window's - a box on the sheet.
#[test]
fn a_note_takes_only_the_letters_the_window_can_draw() {
    let mut driver = empty_sketch("note-letters");
    let tool = driver.tool("sketch", code!("text")).expect("the text tool");
    driver.take(&tool).expect("taken");
    driver.set_switch(&super::note_on()).expect("Note");
    let before = driver.harness().told_count();
    driver.type_field(&FieldKey::of(code!("words")), "A\u{17000}").expect("the words typed");
    driver.click_aim(&Aim::Sheet(PLACE)).expect("the note placed");
    driver.settle().expect("settled");
    let notes: Vec<String> = held_sketch(&mut driver).notes.iter().map(|note| note.text.clone()).collect();
    let refused = told_times(&driver, before, &Phrase::new(key!("sk-note-no-letters")), Tone::Refusal);
    driver.quit();
    let drawn = notes.iter().all(|words| !words.contains('\u{17000}'));
    assert!(drawn, "a note holds a letter no face of the window draws: {notes:?}");
    assert!(refused >= 1, "nothing says why the letter was not taken");
}

/// EDITING A TEXT TAKES THE TEXT TOOL, ITS BOX SHOWING WHAT IS EDITED: "Ag" laid 20 high in the face the program
/// carries, the tool put down, other words and height typed into the tool's box meanwhile, the text double-clicked -
/// the text tool in hand, its words "Ag", its height 20, its face the text's family. Reported behaviour: while editing
/// the tool stayed Select, the bar showing the options of the arrow.
#[test]
fn editing_a_text_takes_the_text_tool_with_its_words_height_and_face() {
    let family = family_of(Path::new(OURS));
    let mut driver = empty_sketch("text-edit-takes-tool");
    lay(&mut driver, &Lettering { words: "Ag", face: OURS });
    let tool = driver.tool("sketch", code!("text")).expect("the text tool");
    driver.take(&tool).expect("taken");
    driver.type_field(&FieldKey::of(code!("words")), "something else").expect("other words in the box");
    driver.type_field(&FieldKey::of(code!("height")), "3").expect("another height in the box");
    driver.put_down().expect("put down");
    reopen(&mut driver);
    let in_hand = driver.tool_in_hand().map(|id| id.tool);
    let shown = driver.harness().held(|tool| {
        let words = |key: &FieldKey| tool.state.words(key).map(str::to_owned);
        let height = tool.state.input(&FieldKey::of(code!("height"))).cloned();
        Shown { words: words(&FieldKey::of(code!("words"))), height, face: words(&FieldKey::of(code!("font"))) }
    });
    driver.quit();
    assert_eq!(in_hand, Some(code!("text")), "editing a text left another tool in hand");
    let shown = shown.expect("a tool in hand");
    assert_eq!(shown.words.as_deref(), Some("Ag"), "the box shows other words than the text edited");
    assert_eq!(shown.height, Some(ValueInput::Literal(HEIGHT)), "the box shows another height");
    assert_eq!(shown.face.as_deref(), Some(family.as_str()), "the box shows another face");
}

/// What the box of the text tool shows.
struct Shown {
    words: Option<String>,
    height: Option<ValueInput>,
    face: Option<String>,
}

/// THE FACE OF A TEXT IS CHANGED FROM ITS OWN BOX, the text traced again at once: "Ag" in the face the program carries,
/// reopened, another family of the machine named and Enter - the text records that family and other outlines.
/// Reported behaviour: "the font cannot be changed while editing"; a text had to be deleted and laid again.
#[test]
fn the_face_of_a_text_is_changed_from_its_box() {
    let ours = family_of(Path::new(OURS));
    let other = another_family(&ours);
    let mut driver = empty_sketch("text-face-changed");
    lay(&mut driver, &Lettering { words: "Ag", face: OURS });
    let was = the_text(&mut driver);
    reopen(&mut driver);
    driver.type_field(&FieldKey::of(code!("font")), &other).expect("another face named");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let now = the_text(&mut driver);
    driver.quit();
    let family = now.font.as_ref().map(|font| font.family.clone());
    assert_eq!(family.as_deref(), Some(other.as_str()), "the text records another face: {:?}", now.font);
    // two faces write "Ag" at nearly one width (measured 1.369 against 1.379): the outlines themselves are compared
    assert_ne!(now.outlines, was.outlines, "the outlines are those of the face before");
}

/// ENTER OF AN EDIT PUTS THE TEXT TOOL DOWN: a text reopened and given 40 for its height, Enter - nothing in hand, and
/// a click on the sheet lays nothing. Reported behaviour: after Enter the tool stayed in hand with the values of the
/// edit, and each click laid another text.
#[test]
fn enter_of_an_edit_puts_the_text_tool_down() {
    let mut driver = empty_sketch("text-edit-put-down");
    lay(&mut driver, &Lettering { words: "Ag", face: OURS });
    reopen(&mut driver);
    driver.type_field(&FieldKey::of(code!("height")), "40").expect("the height typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let in_hand = driver.tool_in_hand();
    driver.click_aim(&Aim::Sheet(Point2 { x: 60.0, y: -40.0 })).expect("a click on the sheet");
    driver.settle().expect("settled");
    let laid = texts(&mut driver).len();
    driver.quit();
    assert_eq!(in_hand, None, "the text tool stayed in hand after the edit was applied");
    assert_eq!(laid, 1, "a click after the edit laid another text");
}

/// THE PLATE NAMES THE FACE THE TOOL WILL WRITE IN: the text tool taken and the face the program carries named by its
/// file - the plate says that face by its family. Reported behaviour: the button read "Font..." whatever was chosen.
#[test]
fn the_plate_names_the_face_the_text_tool_writes_in() {
    let family = family_of(Path::new(OURS));
    let mut driver = empty_sketch("text-face-named");
    let tool = driver.tool("sketch", code!("text")).expect("the text tool");
    driver.take(&tool).expect("taken");
    driver.type_field(&FieldKey::of(code!("font")), OURS).expect("the face named");
    driver.settle().expect("settled");
    let named = Phrase::new(key!("pk-font-is")).with("name", Arg::Text(family.clone()));
    let says = driver.harness().held(|tool| tool.derived.says.iter().any(|said| said.phrase == named)).unwrap_or(false);
    driver.quit();
    assert!(says, "the plate does not name the face {family}");
}

/// THE WORDS IN HAND ARE TRACED ONCE, WHEREVER THE POINTER LEADS THEM: the text tool holding a phrase follows the
/// pointer across the sheet for twenty frames, and the phrase is traced from its font at most once for them all - the
/// outline does not depend on the place. Reported behaviour: a phrase of fifty letters in a variable font followed the
/// pointer two seconds late, traced anew at every frame.
#[test]
fn the_words_in_hand_are_traced_once_wherever_the_pointer_leads_them() {
    let mut driver = empty_sketch("text-traced-once");
    let tool = driver.tool("sketch", code!("text")).expect("the text tool");
    driver.take(&tool).expect("taken");
    let words = FieldKey::of(code!("words"));
    driver.type_field(&words, "Пример текста QymCAD 0123456789").expect("the words typed");
    driver.settle().expect("settled");
    let before = qymcad_math::work::done_here();
    for step in 0..20_u8 {
        let at = Point2 { x: f64::from(step) * 3.0, y: f64::from(step) * 2.0 };
        let on = driver.aim(&Aim::Sheet(at)).expect("a place on the sheet");
        driver.move_to(on);
        driver.frames_seen(1, |_| {});
    }
    let traced = qymcad_math::work::done_here().since(before).of(qymcad_math::work::WorkKind::TextTraced);
    assert!(traced <= 1, "the words were traced {traced} times over twenty frames of the pointer");
    driver.quit();
}
