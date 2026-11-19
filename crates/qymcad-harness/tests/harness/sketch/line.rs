//! THE STATUS LINE OF A SKETCH as the released window drew it (`status_bar`): what was said last, kept until new words
//! are said - while a tool is in hand too, whose hint stands on its plate - and beside it the degrees of freedom of the
//! sketch open in the colour of where it stands.

use qymcad_harness::{Driver, Fixture, SCREEN, words_of};
use qymcad_math::Point2;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{Aim, ChoiceKey, ModeIs, ModeKey, code};

use crate::start;

/// How far over the bottom of the window the words of the status line stand, points: the line is one row of widgets.
const LINE_ROW: f32 = 26.0;

/// A label of the status line: where it stands and its words.
#[derive(Debug)]
struct OnLine {
    /// Its left edge, points.
    left: f32,
    /// Its right edge, points.
    right: f32,
    /// Its words.
    words: String,
}

/// The labels the status line shows now, left to right.
fn line_labels(driver: &Driver) -> Vec<OnLine> {
    let seen = driver.harness().seen();
    let mut row: Vec<OnLine> = seen
        .nodes
        .iter()
        .filter(|node| node.role == "Label")
        .filter_map(|node| {
            let bounds = node.bounds.filter(|bounds| bounds.center().y > SCREEN.height - LINE_ROW)?;
            Some(OnLine { left: bounds.min.x, right: bounds.max.x, words: words_of(node)?.to_owned() })
        })
        .collect();
    row.sort_by(|a, b| a.left.total_cmp(&b.left));
    row
}

/// The words the status line shows now, left to right.
fn line_words(driver: &Driver) -> Vec<String> {
    line_labels(driver).into_iter().map(|label| label.words).collect()
}

/// Whether the status line shows `words`, alone or after the mark of its tone: the icon of a warning, a refusal or an
/// error, laid a gap of a space before the words ([`qymcad_ui::notice_job`]), not a character of the text.
fn line_shows(driver: &Driver, words: &str) -> bool {
    line_words(driver)
        .iter()
        .any(|shown| shown.strip_suffix(words).is_some_and(|mark| mark.trim_end().chars().count() <= 1))
}

/// The line of the degrees of freedom, `n` of them, of a sketch free to move.
fn freedom(driver: &Driver, n: i64) -> String {
    let state = Arg::Phrase(Box::new(Phrase::new(key!("dof-underdefined"))));
    driver.harness().say(&Phrase::new(key!("dof-line")).with("n", Arg::Count(n)).with("state", state))
}

/// A refusal said while the arc is in hand stands on the status line, not the arc's hint; a key pressed that says
/// nothing leaves it there; beside it stands the freedom of the sketch, as the released status line drew
/// them. Red before: the line showed the hint of the tool in hand while it was held, and no freedom.
#[test]
fn the_status_line_keeps_what_was_said_while_a_tool_is_in_hand_and_shows_the_freedom_of_the_sketch() {
    let mut driver = start("line-keeps-words");
    Fixture::LineInSketch.build(&mut driver).expect("the fixture");
    let tool = driver.tool("sketch", qymcad_tool::Code::new("arc").expect("a code")).expect("the tool");
    driver.take(&tool).expect("taken");
    let way = ModeIs { group: ModeKey::of(code!("mode")), choice: ChoiceKey::new("three-points").expect("a choice") };
    driver.set_mode(&way).expect("the way chosen");
    for x in [-10.0, 0.0, 10.0] {
        driver.click_aim(&Aim::Sheet(Point2 { x, y: 30.0 })).expect("clicked");
    }
    driver.settle().expect("settled");
    let refused = driver.say(key!("sk-points-collinear-arc"));
    let mut wrong = Vec::new();
    if !line_shows(&driver, &refused) {
        wrong.push(format!("the refusal is not on the line while the arc is in hand: {:?}", line_words(&driver)));
    }
    // a key nothing answers is an action that says nothing: the refusal stays
    driver.key(egui::Key::F20).expect("the key");
    driver.settle().expect("settled");
    if !line_shows(&driver, &refused) {
        wrong.push(format!("an action that said nothing wiped the line: {:?}", line_words(&driver)));
    }
    if driver.tool_in_hand().is_none() {
        wrong.push("the arc is not in hand after its clicks".to_owned());
    }
    let free = (0..=12).map(|n| freedom(&driver, n)).find(|words| line_shows(&driver, words));
    if free.is_none() {
        wrong.push(format!("no freedom of the sketch on the line: {:?}", line_words(&driver)));
    }
    driver.quit();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Where the released status line put its words, measured on the released window (stand
/// `the_places_of_the_words_of_the_status_line_in_a_sketch`): "The tool is put down" from 8.0 to 126.2 points, the
/// freedom of the sketch from 156.2 - the separator and the empty slot of the update note between them, 30 points.
const RELEASED_WORDS_LEFT: f32 = 8.0;
const RELEASED_WORDS_RIGHT: f32 = 126.2;
const RELEASED_FREEDOM_LEFT: f32 = 156.2;

/// How far a place on the line may stand from the released one, points: the glyphs of one font laid by one toolkit
/// land on the same tenth.
const PLACE_SLACK: f32 = 0.5;

/// A place on the line against the released one.
struct Place {
    /// What stands there.
    what: &'static str,
    /// Where it stands here, points.
    at: f32,
    /// Where the released line put it, points.
    released: f32,
}

/// Information on the status line is its words alone, with no mark of a tone, and the freedom of the sketch stands
/// where the released line put it: the line tool taken on the rectangle and put down by Esc. Red before: the words
/// began with the information icon and ended at 142.2, and the freedom stood 22 points after them.
#[test]
fn information_on_the_status_line_is_its_words_alone_and_the_freedom_stands_where_the_released_line_put_it() {
    let mut driver = start("line-places");
    Fixture::RectangleInSketch.build(&mut driver).expect("the fixture");
    let tool = driver.tool("sketch", qymcad_tool::Code::new("line").expect("a code")).expect("the tool");
    driver.take(&tool).expect("taken");
    driver.settle().expect("settled");
    driver.escape().expect("Esc");
    driver.settle().expect("settled");
    let put_down = driver.say(key!("in-tool-released"));
    let labels = line_labels(&driver);
    let mut wrong = Vec::new();
    let words = labels.iter().find(|label| label.words.ends_with(&put_down));
    let free = (0..=12).map(|n| freedom(&driver, n)).find_map(|free| labels.iter().find(|label| label.words == free));
    match (words, free) {
        (Some(words), Some(free)) => {
            if words.words != put_down {
                wrong.push(format!("information carries a mark: {:?}", words.words));
            }
            let places = [
                Place { what: "the words start", at: words.left, released: RELEASED_WORDS_LEFT },
                Place { what: "the words end", at: words.right, released: RELEASED_WORDS_RIGHT },
                Place { what: "the freedom starts", at: free.left, released: RELEASED_FREEDOM_LEFT },
            ];
            for place in places {
                if (place.at - place.released).abs() > PLACE_SLACK {
                    wrong.push(format!("{} at {:.1}, released {:.1}", place.what, place.at, place.released));
                }
            }
        }
        _ => wrong.push(format!("the words or the freedom are not on the line: {labels:?}")),
    }
    driver.quit();
    assert!(wrong.is_empty(), "{wrong:#?}");
}
