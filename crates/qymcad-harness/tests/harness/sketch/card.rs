//! THE PANEL OF THE SKETCH OPEN lists its constraints as the released panel did (`sketch_props`): each by its word and
//! the curves it stands on, deleted from its own row.

use qymcad_doc::{AnyId, ConstraintKind, LinePoints, Name, display_name};
use qymcad_harness::{Driver, Entry, Fixture};
use qymcad_math::Point2;
use qymcad_phrase::{Arg, DisplayName, Phrase, key};
use qymcad_tool::{Aim, code};

use crate::start;

/// The level constraints the open sketch holds.
fn levels(driver: &mut Driver) -> Vec<LinePoints> {
    let sketch = super::open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            read.doc().sketch(sketch).map_or_else(Vec::new, |held| {
                held.constraints
                    .iter()
                    .filter_map(|c| {
                        let ConstraintKind::Horizontal { first, second } = c.kind else { return None };
                        Some(LinePoints { start: first, end: second })
                    })
                    .collect()
            })
        })
        .expect("the program runs")
}

/// A CONSTRAINT OF THE LIST NAMES WHAT IT STANDS ON AND IS DELETED FROM ITS ROW: the fixture's line given Horizontal -
/// the panel lists "Horizontal: Line 1"; the delete of that row pressed, the constraint is gone and the line kept.
/// Red
/// before: the row read "Horizontal" alone and had no delete.
#[test]
fn a_constraint_of_the_list_names_its_curves_and_is_deleted_from_its_row() {
    let mut driver = start("card-constraint-row");
    Fixture::LineInSketch.build(&mut driver).expect("the line in a sketch");
    driver.select(&[Aim::Sheet(Point2 { x: 10.0, y: 0.0 })]).expect("the line selected");
    driver.run_named("sketch", code!("con-horizontal")).expect("Horizontal");
    driver.settle().expect("settled");
    driver.clear_selection().expect("nothing selected");
    let before = levels(&mut driver).len();
    let name = Phrase::new(key!("ent-named"))
        .with("what", Arg::Phrase(Box::new(Phrase::new(key!("ent-line")))))
        .with("n", Arg::Count(1));
    let words = driver.harness().say(
        &Phrase::new(key!("sk-constraint-parts"))
            .with("what", Arg::Phrase(Box::new(Phrase::new(key!("con-horizontal")))))
            .with("parts", Arg::List(vec![Arg::Phrase(Box::new(name))])),
    );
    let row = driver.widget(&words).and_then(|node| node.bounds);
    let cross = row.and_then(|row| {
        driver
            .harness()
            .seen()
            .nodes
            .iter()
            .filter(|node| node.label.as_deref() == Some(egui_phosphor::regular::TRASH))
            .filter_map(|node| node.bounds)
            .find(|rect| rect.left() >= row.left() && (rect.center().y - row.center().y).abs() < rect.height())
            .map(|rect| rect.center())
    });
    if let Some(at) = cross {
        driver.click(at).expect("the delete of the row");
        driver.settle().expect("settled");
    }
    let after = levels(&mut driver).len();
    let lines = super::line_ends(&mut driver).len();
    driver.quit();
    assert!(row.is_some(), "no row reads {words:?}");
    assert!(cross.is_some(), "the row {words:?} has no delete");
    assert_eq!(before, 1, "GUARD: the level laid");
    assert_eq!(after, 0, "the level after the delete of its row");
    assert_eq!(lines, 1, "the line after the delete of the level");
}

/// How many points the open sketch holds.
fn points(driver: &mut Driver) -> usize {
    let sketch = super::open_sketch(driver);
    driver.harness().read(|read| read.doc().sketch(sketch).map_or(0, |s| s.points.len())).expect("the program runs")
}

/// THE PANEL OF THE SKETCH OPEN RENAMES IT, SETS THE SWITCH OF ITS BADGES AND STITCHES ITS POINTS, as the released
/// panel of a sketch in editing did (`sketch_props`): the name typed in the panel and Enter pressed names the sketch;
/// "Show constraints" stands in the panel and not on the path bar; a second line drawn from 0.1 mm off the end of the
/// first, "Stitch coincident points" pressed makes the two ends one point and says "Points stitched: 1", and pressed
/// again says "No coincident points were found" (stand `the_stitch_pressed_twice`). Red before: the name was a readout,
/// the switch stood on the path bar, and no stitch was offered.
#[test]
fn the_panel_of_the_sketch_open_renames_it_holds_its_switch_and_stitches_its_points() {
    let mut driver = start("card-name-switch-stitch");
    Fixture::LineInSketch.build(&mut driver).expect("the line in a sketch");
    let mut faults = Vec::new();
    let caption = driver.say(key!("pp-name"));
    driver.fill_field(&Entry { caption: &caption, text: "Bracket" }).expect("the name typed");
    driver.enter().expect("Enter");
    let sketch = super::open_sketch(&mut driver);
    let name = driver.harness().read(|read| read.doc().sketch(sketch).map(|s| s.name.clone())).expect("runs");
    if name != Some(Name::Given("Bracket".to_owned())) {
        faults.push(format!("the sketch is named {name:?}"));
    }
    let show = driver.say(key!("sk-show-constraints"));
    let shown = driver.widgets(&show).into_iter().filter(|node| node.bounds.is_some()).count();
    if shown != 1 {
        faults.push(format!("\"Show constraints\" stands {shown} times (the panel alone wanted)"));
    }
    let exact = qymcad_tool::SwitchIs { key: qymcad_tool::SwitchKey::of(code!("no-ties")), is: qymcad_tool::Lit::On };
    let line = driver.tool("sketch", code!("line")).expect("the line tool");
    driver.take(&line).expect("taken");
    driver.set_switch(&exact).expect("no ties");
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.1, y: 0.0 })).expect("the start");
    driver.click_aim(&Aim::Sheet(Point2 { x: 30.0, y: 10.0 })).expect("the end");
    driver.put_down().expect("put down");
    let before = points(&mut driver);
    let said = driver.harness().told_count();
    driver.press(key!("sk-stitch-btn")).expect("Stitch pressed");
    driver.settle().expect("settled");
    let after = points(&mut driver);
    let told: Vec<String> = driver.harness().words_since(said);
    let stitched = driver.harness().say(&Phrase::new(key!("sk-stitched-n")).with("n", Arg::Count(1)));
    // pressed again with nothing left to stitch: it says so in information, as the released panel said
    let said = driver.harness().told_count();
    driver.press(key!("sk-stitch-btn")).expect("Stitch pressed again");
    driver.settle().expect("settled");
    let again: Vec<String> = driver.harness().words_since(said);
    let none = driver.say(key!("sk-no-coincident-points"));
    driver.quit();
    if again != [none] {
        faults.push(format!("the stitch pressed again said {again:?}"));
    }
    if after.checked_add(1) != Some(before) {
        faults.push(format!("{before} points before the stitch, {after} after"));
    }
    if !told.contains(&stitched) {
        faults.push(format!("said {told:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A SKETCH NOT OPEN SHOWS ITS OWN CARD, AND ITS EDIT OPENS IT: the sketch of the block picked in the tree shows its
/// name, the line of its freedom, "Edit the sketch", how a body is made of it and "Delete the sketch";
/// Edit pressed opens that sketch. Red before: the card of its node showed "Edit" and
/// "Delete" and no line of the freedom.
#[test]
fn a_sketch_not_open_shows_its_card_and_its_edit_opens_it() {
    let mut driver = start("card-sketch-not-open");
    Fixture::Block.build(&mut driver).expect("the block");
    let sketch = driver
        .harness()
        .read(|read| read.doc().sketches().ids().max())
        .expect("the program runs")
        .expect("the block stands on a sketch");
    let words = match driver.harness().read(|read| display_name(&read.doc(), AnyId::Sketch(sketch))).expect("runs") {
        DisplayName::Given(text) => text,
        DisplayName::Made(phrase) => driver.harness().say(&phrase),
    };
    let row = driver.tree_row_showing(&words).map(|rect| rect.center()).expect("the row of the sketch in the tree");
    driver.click(row).expect("the sketch picked in the tree");
    driver.settle().expect("settled");
    let mut faults = Vec::new();
    for key in [key!("sk-edit-btn"), key!("sk-body-from-sketch"), key!("act-delete-sketch")] {
        let shown = driver.say(key);
        if driver.widget(&shown).is_none() {
            faults.push(format!("no {shown:?}"));
        }
    }
    let states = [key!("dof-fully-defined"), key!("dof-underdefined"), key!("dof-defined-ref"), key!("dof-conflict")]
        .map(|state| driver.say(state));
    let freedom = driver.harness().seen().nodes.iter().any(|node| {
        let shows = |label: &str| states.iter().any(|state| label.contains(state.as_str()));
        qymcad_harness::words_of(node).is_some_and(shows) && node.bounds.is_some()
    });
    if !freedom {
        faults.push("no line of the freedom".to_owned());
    }
    driver.press(key!("sk-edit-btn")).expect("Edit pressed");
    driver.settle().expect("settled");
    let open = driver.view().ok().and_then(|view| view.sketch);
    driver.quit();
    if open != Some(sketch) {
        faults.push(format!("open after Edit: {open:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The colour the last frame painted the first run of words holding `words` in, and whether a glyph of the font of
/// icons stood before them in the same run.
pub(crate) fn painted_colour(driver: &Driver, words: &str) -> Option<PaintedRun> {
    fn gather(shape: &egui::Shape, words: &str, found: &mut Option<PaintedRun>) {
        if let egui::Shape::Text(text) = shape
            && found.is_none()
            && text.galley.text().contains(words)
        {
            let held = text.galley.text();
            let colour = text
                .galley
                .job
                .sections
                .iter()
                .rev()
                .map(|section| section.format.color)
                .find(|colour| *colour != egui::Color32::PLACEHOLDER)
                .unwrap_or(text.fallback_color);
            let marked = held.chars().next().is_some_and(|c| ('\u{E000}'..='\u{F8FF}').contains(&c));
            *found = Some(PaintedRun { colour, marked });
        } else if let egui::Shape::Vec(shapes) = shape {
            for inner in shapes {
                gather(inner, words, found);
            }
        }
    }
    let mut found = None;
    for clipped in &driver.harness().seen().shapes {
        gather(&clipped.shape, words, &mut found);
    }
    found
}

/// A run of words painted: its colour and whether a mark of a tone stood before it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PaintedRun {
    pub(crate) colour: egui::Color32,
    pub(crate) marked: bool,
}

/// Whether a button of the last frame reads `glyph`, a space and the words of `key`, as the released panel wrote its
/// buttons ([`qymcad_ui::glyph_words`]).
fn button_wears(driver: &Driver, glyph: &'static str, key: qymcad_phrase::Key) -> bool {
    let label = qymcad_ui::glyph_words(glyph, &driver.say(key));
    driver
        .harness()
        .seen()
        .nodes
        .iter()
        .any(|node| node.label.as_deref() == Some(label.as_str()) && node.bounds.is_some())
}

/// THE PANEL OF A SKETCH LOOKS AS RELEASED: open, the line of its freedom is small words in the colour of a sketch
/// free to move, with no mark of a tone, Parameters wears
/// the function and Stitch the link (`ph::FUNCTION`, `ph::LINK`), and Stitch says under the pointer what it does
/// (`sk-merge-ends-hint`); the name typed is the sketch's at once, before Enter;
/// not open, Edit wears the pencil and Delete the trash (`ph::PENCIL_SIMPLE`, `ph::TRASH`). Red before: the line in
/// the colour of a warning with its mark, the buttons bare, no hint, the name given on Enter only.
#[test]
fn the_panel_of_a_sketch_wears_the_released_glyphs_colours_and_hints_and_names_it_at_each_key() {
    use egui_phosphor::regular as ph;
    let mut driver = start("card-look");
    Fixture::LineInSketch.build(&mut driver).expect("the line in a sketch");
    let mut faults = Vec::new();
    let free = driver.say(key!("dof-underdefined"));
    let line = painted_colour(&driver, &free);
    let wanted = driver.role_colour(qymcad_scheme::Role::Underdefined).expect("the colours of the scheme");
    if line != Some(PaintedRun { colour: wanted, marked: false }) {
        faults.push(format!("the line of the freedom painted {line:?}, wanted {wanted:?} with no mark"));
    }
    for (glyph, key) in [(ph::FUNCTION, key!("sk-params-btn")), (ph::LINK, key!("sk-stitch-btn"))] {
        if !button_wears(&driver, glyph, key) {
            faults.push(format!("no {:?} wearing its glyph", driver.say(key)));
        }
    }
    let hint = driver.say(key!("sk-merge-ends-hint"));
    if let Ok(at) = driver.place_of(&driver.say(key!("sk-stitch-btn"))) {
        driver.rest_over(at);
        // the toolkit shows what a widget says under the pointer after the pointer rests half a second
        driver.frames_seen(45, |_| {});
    }
    if driver.widget(&hint).is_none() {
        faults.push("Stitch says nothing under the pointer".to_owned());
    }
    let caption = driver.say(key!("pp-name"));
    driver.fill_field(&Entry { caption: &caption, text: "Bracket" }).expect("the name typed");
    driver.settle().expect("settled");
    let sketch = super::open_sketch(&mut driver);
    let name = driver.harness().read(|read| read.doc().sketch(sketch).map(|s| s.name.clone())).expect("runs");
    if name != Some(Name::Given("Bracket".to_owned())) {
        faults.push(format!("before Enter the sketch is named {name:?}"));
    }
    driver.escape().expect("the field left");
    driver.finish_open().expect("the sketch left");
    driver.settle().expect("settled");
    let row = driver.tree_row_showing("Bracket").ok().map(|rect| rect.center());
    if let Some(at) = row {
        driver.click(at).expect("the sketch picked in the tree");
        driver.settle().expect("settled");
    }
    for (glyph, key) in [(ph::PENCIL_SIMPLE, key!("sk-edit-btn")), (ph::TRASH, key!("act-delete-sketch"))] {
        if !button_wears(&driver, glyph, key) {
            faults.push(format!("not open: no {:?} wearing its glyph", driver.say(key)));
        }
    }
    driver.quit();
    assert!(row.is_some(), "GUARD: the row of the sketch in the tree; {faults:#?}");
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE ROW UNDER THE POINTER LIGHTS ITS CONSTRAINT IN THE VIEW: the line of the fixture given Horizontal, the pointer
/// resting on the row "Horizontal: Line 1" of the panel rings the two ends the level ties and draws the line over;
/// resting on the heading of the list, nothing about the
/// ends changes. Read from the picture of the window. Coverage of an equal outcome (run19 wrote the light; no check
/// read it).
#[test]
fn the_row_of_a_constraint_under_the_pointer_lights_its_points_in_the_view() {
    let mut driver = start("card-row-lights");
    Fixture::LineInSketch.build(&mut driver).expect("the line in a sketch");
    driver.select(&[Aim::Sheet(Point2 { x: 10.0, y: 0.0 })]).expect("the line selected");
    driver.run_named("sketch", code!("con-horizontal")).expect("Horizontal");
    driver.settle().expect("settled");
    driver.clear_selection().expect("nothing selected");
    let ends = super::line_ends(&mut driver);
    let name = Phrase::new(key!("ent-named"))
        .with("what", Arg::Phrase(Box::new(Phrase::new(key!("ent-line")))))
        .with("n", Arg::Count(1));
    let words = driver.harness().say(
        &Phrase::new(key!("sk-constraint-parts"))
            .with("what", Arg::Phrase(Box::new(Phrase::new(key!("con-horizontal")))))
            .with("parts", Arg::List(vec![Arg::Phrase(Box::new(name))])),
    );
    let row = driver.place_of(&words).expect("the row of the level");
    let heading = driver.place_of(&driver.say(key!("sk-constraints-and-dims"))).expect("the heading of the list");
    let mut shots = Vec::new();
    for at in [heading, row, heading] {
        driver.rest_over(at);
        driver.settle().expect("settled");
        shots.push(driver.harness().window_picture().expect("a picture of the window").picture);
    }
    let on_screen: Vec<egui::Pos2> = ends.first().map_or_else(Vec::new, |line| {
        line.iter().filter_map(|end| driver.sheet_on_screen(*end).ok().flatten()).collect()
    });
    driver.quit();
    assert_eq!(on_screen.len(), 2, "GUARD: both ends of the line on screen");
    let mut faults = Vec::new();
    for end in &on_screen {
        let lit = super::changed_near(&super::Shots { before: &shots[0], after: &shots[1] }, *end, 8.0);
        let back = super::changed_near(&super::Shots { before: &shots[0], after: &shots[2] }, *end, 8.0);
        if lit < 20 || back != 0 {
            faults.push(format!(
                "about the end {end:?}: {lit} pixels changed with the row under the pointer, {back} after"
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE ROW OF A DIMENSION WHOSE BOX STANDS AT THE GEOMETRY SAYS ITS FORMULA AND VALUE IN WORDS, as the released list
/// wrote it while the box held it (`value_of_a_dimension`, `Typed::InItsBox`): the line's dimension laid as `2*20`, the
/// list holds no "2*20 = 40 mm"; its label double-clicked, the box at the geometry - the list says "2*20 = 40 mm"
/// and holds no field of it.
#[test]
fn the_row_of_a_dimension_whose_box_stands_at_the_geometry_says_it_in_words() {
    let mut driver = start("dim-row-in-words");
    Fixture::LineInSketch.build(&mut driver).expect("a line in a sketch");
    let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 0.0 })).expect("the line clicked");
    for step in 1..=10 {
        let pos = driver.aim(&Aim::Sheet(Point2 { x: 10.0, y: f64::from(step) })).expect("on screen");
        driver.move_to(pos);
    }
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 10.0 })).expect("the place clicked");
    driver.type_field(&qymcad_tool::FieldKey::of(code!("value")), "2*20").expect("the formula typed");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    driver.settle().expect("settled");
    let value = Phrase::new(key!("sk-dim-caption-length")).with("value", Arg::length(40.0));
    let words = driver.harness().say(
        &Phrase::new(key!("sk-dim-caption-led"))
            .with("lead", Arg::Text("2*20".to_owned()))
            .with("caption", Arg::Phrase(Box::new(value))),
    );
    let in_panel = |driver: &Driver| driver.widgets(&words).iter().any(|node| node.role == "Label");
    let before = in_panel(&driver);
    let label = super::painted_on_sheet(&mut driver).into_iter().find(|run| run.words.contains("40"));
    let label = label.expect("the label of the dimension");
    driver.double_click(egui::pos2(label.left + 4.0, label.bottom - 4.0)).expect("the label double-clicked");
    driver.settle().expect("settled");
    let reopened = driver.tool_in_hand().is_some();
    let after = in_panel(&driver);
    // the field of the value is the box's alone: no field of the list holds the formula while the box stands
    let view = driver.view().expect("the view").clear;
    let listed_field = driver.harness().seen().nodes.iter().any(|node| {
        node.role == qymcad_harness::TEXT_INPUT
            && node.value.as_deref() == Some("2*20")
            && node.bounds.is_some_and(|at| !view.contains(qymcad_ui::screen_of(at.center())))
    });
    driver.quit();
    assert!(reopened, "the double click opened no box");
    assert!(!before && after, "{words:?} in the list before the box {before}, while it stands {after}");
    assert!(!listed_field, "a field of the list holds 2*20 while the box stands");
}

/// THE CURVES PICKED IN THE SKETCH OPEN LEAVE THE PANEL TO THE SKETCH'S CARD: a line of the sketch clicked, the panel
/// holds the card of the sketch alone, no title of what is picked and no row naming the line, as the released panel
/// kept the card of the sketch while its curves were picked (their count is the bar's). Reported behaviour: 25 curves
/// and points picked by a frame stood in the panel as 25 rows "Sketch point" and "Sketch curve" above the card.
#[test]
fn the_curves_picked_in_the_sketch_open_leave_the_panel_to_the_sketch_card() {
    let mut driver = start("sketch-picked-panel");
    Fixture::LineInSketch.build(&mut driver).expect("the line in a sketch");
    driver.select(&[Aim::Sheet(Point2 { x: 10.0, y: 0.0 })]).expect("the line clicked");
    let picked = driver.harness().read(|read| read.selection().items().len()).expect("the program runs");
    assert!(picked > 0, "GUARD: the line is picked");
    let mut faults: Vec<String> = Vec::new();
    for words in [driver.say(key!("record-sketch-curve")), driver.say(key!("props-title"))] {
        if driver.widgets(&words).into_iter().any(|node| node.bounds.is_some()) {
            faults.push(format!("the panel shows {words:?} for the line picked"));
        }
    }
    if driver.field_after(&driver.say(key!("pp-name"))).is_none() {
        faults.push("the card of the sketch is not shown".to_owned());
    }
    driver.quit();
    assert!(faults.is_empty(), "the panel with a line picked: {faults:#?}");
}
