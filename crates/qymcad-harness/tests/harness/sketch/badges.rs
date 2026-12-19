//! A CUT CORNER DRAWS CLEAN: a corner rounded or bevelled holds itself by constraints of its own - the sharp on the
//! sides, the legs of a symmetric bevel kept equal, the arc touching the lines - and none of them is drawn as a badge:
//! the badges after the cut are badges the sketch showed before it.
//!
//! Reported behaviour: two "=" and a point-on-line badge stood out in the air beside the cut of a chamfer, and a fillet
//! carried a tangency badge on each line.

use std::collections::BTreeSet;

use qymcad_doc::{ConstraintRec, Id, SketchPointRec};
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_pick::{ElementRole, HitShape, Showing};
use qymcad_tool::{Aim, ChoiceKey, Code, FieldKey, ModeIs, ModeKey, code};

use crate::start;

/// The constraints whose badges the view draws now.
fn badges_drawn(driver: &Driver) -> BTreeSet<Id<ConstraintRec>> {
    driver
        .harness()
        .laid_over()
        .into_iter()
        .filter(|element| element.shown == Showing::Shown)
        .filter_map(|element| match element.role {
            ElementRole::Badge(constraint) => Some(constraint),
            ElementRole::Handle(_)
            | ElementRole::ClickedHandle(_)
            | ElementRole::Glyph(_)
            | ElementRole::Dimension(_)
            | ElementRole::Note(_)
            | ElementRole::SizeCaption(_)
            | ElementRole::SplineHandle(_) => None,
        })
        .collect()
}

/// A way a corner is cut: the tool, its mode, the field typed.
struct Cut {
    tool: Code,
    mode: Option<ModeIs>,
    field: Code,
}

fn every_cut() -> Vec<Cut> {
    let chamfer =
        |choice: Code| Some(ModeIs { group: ModeKey::of(code!("chamfer-by")), choice: ChoiceKey::of(choice) });
    vec![
        Cut { tool: code!("corner"), mode: None, field: code!("radius") },
        Cut { tool: code!("corner-chamfer"), mode: chamfer(code!("symmetric")), field: code!("size") },
        Cut { tool: code!("corner-chamfer"), mode: chamfer(code!("two-distances")), field: code!("first") },
        Cut { tool: code!("corner-chamfer"), mode: chamfer(code!("leg-angle")), field: code!("leg") },
    ]
}

#[test]
fn a_corner_cut_shows_no_badge_of_what_holds_it() {
    let mut faults = Vec::new();
    for cut in every_cut() {
        let mut driver = start("cut-corner-badges");
        Fixture::CornerInSketch.build(&mut driver).expect("a corner");
        let before = badges_drawn(&driver);
        if before.is_empty() {
            faults.push(format!("{}: GUARD: the lines of the corner show no badge of their own", cut.tool));
        }
        let tool = driver.tool("sketch", cut.tool.clone()).expect("the tool");
        driver.take(&tool).expect("taken");
        if let Some(mode) = &cut.mode {
            driver.set_mode(mode).expect("the mode");
        }
        driver.click_aim(&Aim::Sheet(Point2 { x: 2.0, y: 0.0 })).expect("the corner");
        driver.type_field(&FieldKey::of(cut.field.clone()), "3").expect("the size");
        driver.enter().expect("Enter");
        driver.put_down().expect("put down");
        let lines = super::line_ends(&mut driver).len();
        let arcs = super::arc_radii(&mut driver).len();
        if lines + arcs < 3 {
            faults.push(format!("{} {:?}: the corner was not cut", cut.tool, cut.mode));
        }
        let new: Vec<_> = badges_drawn(&driver).difference(&before).copied().collect();
        if !new.is_empty() {
            faults.push(format!("{} {:?}: badges of what holds the cut: {new:?}", cut.tool, cut.mode));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "a cut corner:\n{}", faults.join("\n"));
}

/// Where the badge of a constraint stands on the screen, the middle of what is drawn.
fn badge_at(driver: &Driver, constraint: Id<ConstraintRec>) -> Option<egui::Pos2> {
    let element = driver
        .harness()
        .laid_over()
        .into_iter()
        .find(|element| element.shown == Showing::Shown && element.role == ElementRole::Badge(constraint))?;
    let middle = match element.shape {
        HitShape::Dot(at) => at,
        HitShape::Box(rect) => rect.centre(),
        HitShape::Segment(_) | HitShape::Polyline(_) | HitShape::Label(_) => return None,
    };
    Some(qymcad_ui::pos_of(middle))
}

/// A BADGE CLICKED SELECTS ITS CONSTRAINT, DELETE REMOVES IT: the line of the fixture given Horizontal, its badge
/// clicked with nothing in hand - that constraint selected alone; Delete - the constraint gone, the line kept (released:
/// `sketch_select_click` picked the glyph under the click, `constraint_glyph_at`, and `delete_selected_in` removed
/// it).
#[test]
fn a_badge_clicked_selects_its_constraint_and_delete_removes_it() {
    let mut driver = start("badge-picked-and-deleted");
    Fixture::LineInSketch.build(&mut driver).expect("the line in a sketch");
    let before = badges_drawn(&driver);
    driver.select(&[Aim::Sheet(Point2 { x: 10.0, y: 0.0 })]).expect("the line selected");
    driver.run_named("sketch", code!("con-horizontal")).expect("Horizontal");
    driver.settle().expect("settled");
    let level = badges_drawn(&driver).difference(&before).next().copied().or_else(|| before.iter().next().copied());
    let level = level.expect("GUARD: a badge of the level drawn");
    let at = badge_at(&driver, level).expect("GUARD: the badge on the screen");
    driver.click(at).expect("the badge clicked");
    let picked = driver.harness().read(|read| read.selection().items().to_vec()).expect("the program runs");
    driver.key(egui::Key::Delete).expect("Delete");
    driver.settle().expect("settled");
    let sketch = super::open_sketch(&mut driver);
    let held = driver
        .harness()
        .read(|read| read.doc().sketch(sketch).map(|held| held.constraints.get(level).is_some()))
        .expect("the program runs");
    let lines = super::line_ends(&mut driver).len();
    driver.quit();
    let constraint = qymcad_select::Picked::whole(qymcad_doc::ItemRef::Record(qymcad_doc::AnyId::Constraint(level)));
    assert_eq!(picked, vec![constraint], "the badge clicked");
    assert_eq!(held, Some(false), "the constraint after Delete");
    assert_eq!(lines, 1, "the line after Delete");
}

/// A click by a badge: how far from its middle, in points, and whether it takes the badge.
struct Reached {
    off: f32,
    taken: Taken,
}

/// Whether a click takes the badge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Taken {
    Yes,
    No,
}

/// A BADGE IS TAKEN WITHIN THE REACH OF A LABEL: the badge of the level of the fixture's line clicked 11 points from its
/// middle, away from the line, selects its constraint; 13 points from it, nothing. Coverage of an equal outcome.
#[test]
fn a_badge_is_taken_within_the_reach_of_a_label() {
    let mut faults = Vec::new();
    for Reached { off, taken } in [Reached { off: 11.0, taken: Taken::Yes }, Reached { off: 13.0, taken: Taken::No }] {
        let mut driver = start("badge-reach");
        Fixture::LineInSketch.build(&mut driver).expect("the line in a sketch");
        let before = badges_drawn(&driver);
        driver.select(&[Aim::Sheet(Point2 { x: 10.0, y: 0.0 })]).expect("the line selected");
        driver.run_named("sketch", code!("con-horizontal")).expect("Horizontal");
        driver.settle().expect("settled");
        driver.clear_selection().expect("nothing selected");
        let level = badges_drawn(&driver).difference(&before).next().copied().or_else(|| before.iter().next().copied());
        let level = level.expect("GUARD: a badge of the level drawn");
        let at = badge_at(&driver, level).expect("GUARD: the badge on the screen");
        let line = driver.aim(&Aim::Sheet(Point2 { x: 10.0, y: 0.0 })).expect("on screen");
        let away = if at.y < line.y { -1.0 } else { 1.0 };
        driver.click(egui::pos2(at.x, at.y + away * off)).expect("a click by the badge");
        let picked = driver.harness().read(|read| read.selection().items().to_vec()).expect("the program runs");
        driver.quit();
        let constraint =
            qymcad_select::Picked::whole(qymcad_doc::ItemRef::Record(qymcad_doc::AnyId::Constraint(level)));
        let got = if picked == vec![constraint] { Taken::Yes } else { Taken::No };
        if got != taken {
            faults.push(format!("{off} points from the badge selected {picked:?}"));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The numbers the last frame lettered over the sheet at the size of a point's number.
fn numbers_on_sheet(driver: &mut Driver) -> Vec<String> {
    let numbered = |run: &super::Painted| (run.size - POINT_NUMBER).abs() < 0.01;
    super::painted_on_sheet(driver).into_iter().filter(numbered).map(|run| run.words).collect()
}

/// The size a point's number is lettered at, points, as the released sheet numbered the points.
const POINT_NUMBER: f32 = 10.0;

/// THE POINTS OF THE OPEN SKETCH ARE NUMBERED ONCE THE SETTINGS ASK FOR IT: the two ends of the line stand with no
/// number at first (off by factory); "Point numbers" ticked on the Sketch's page, they read 1 and 2 at 10 points
/// beside them, as the released sheet numbered them (`show_point_numbers`). Red before: nothing read the row.
#[test]
fn the_points_of_the_open_sketch_are_numbered_once_the_settings_ask_for_it() {
    let mut driver = start("point-numbers");
    Fixture::LineInSketch.build(&mut driver).expect("a line in a sketch");
    let before = numbers_on_sheet(&mut driver);
    let row = driver.say(qymcad_phrase::key!("settings-point-numbers"));
    driver.settings_page(qymcad_phrase::key!("wb-sketch")).expect("the page of the sketch");
    crate::settings_pages::press_at(&mut driver, &row, crate::settings_pages::Side::Settings)
        .expect("the row of the numbers ticked");
    driver.close_settings_if_open().expect("the settings closed");
    let mut after = numbers_on_sheet(&mut driver);
    after.sort();
    driver.quit();
    assert!(before.is_empty(), "the points are numbered with the setting off: {before:?}");
    assert_eq!(after, vec!["1".to_owned(), "2".to_owned()], "the numbers of the two ends of the line");
}

/// THE INNER NODES OF A COPY AN OFFSET HOLDS ARE NOT NUMBERED: the spline through four nodes offset 3 to its side, its
/// copy laid again from it - the four nodes are numbered 1 to 4 and no number stands at the place of an inner node of
/// the copy, which the released sheet neither dotted nor numbered (`held_copy_nodes`), nor does the scene the view
/// draws hold them among the points of the sketch. Red before: the inner nodes numbered and dotted.
#[test]
fn the_inner_nodes_of_a_copy_an_offset_holds_are_not_numbered() {
    let mut driver = start("point-numbers-offset");
    Fixture::SplineInSketch.build(&mut driver).expect("a spline in a sketch");
    driver.select(&[Aim::OnCurve(Point2 { x: 15.0, y: -5.0 })]).expect("the spline selected");
    let tool = driver.tool("sketch", code!("offset")).expect("offset");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 0.0, y: 20.0 })).expect("its side");
    driver.type_field(&FieldKey::of(code!("distance")), "3").expect("the distance typed");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let row = driver.say(qymcad_phrase::key!("settings-point-numbers"));
    driver.settings_page(qymcad_phrase::key!("wb-sketch")).expect("the page of the sketch");
    crate::settings_pages::press_at(&mut driver, &row, crate::settings_pages::Side::Settings)
        .expect("the row of the numbers ticked");
    driver.close_settings_if_open().expect("the settings closed");
    let places = driver.harness().read(|read| {
        let sketch = read.doc().sketches().iter().next()?;
        let held = sketch.held_copy_nodes();
        let beside_frame = sketch.points.iter().filter(|point| !sketch.frame.holds(point.id)).enumerate();
        let places = beside_frame.filter(|(_, point)| held.contains(&point.id)).map(|(at, _)| (at + 1).to_string());
        Some(HeldPlaces { places: places.collect(), held })
    });
    let HeldPlaces { held, places } = places.flatten().expect("the sketch");
    let numbers = numbers_on_sheet(&mut driver);
    let scene = driver.view().expect("the view").scene;
    let dotted: Vec<_> = scene.sketches().iter().flat_map(|shown| shown.points.iter().map(|p| p.id)).collect();
    driver.quit();
    let first: Vec<String> = (1..=4).map(|n| n.to_string()).collect();
    assert!(!places.is_empty(), "the copy holds no inner node");
    assert!(first.iter().all(|n| numbers.contains(n)), "the nodes of the spline are numbered: {numbers:?}");
    assert!(numbers.iter().all(|n| !places.contains(n)), "the numbers {numbers:?} stand at inner nodes {places:?}");
    assert!(held.iter().all(|node| !dotted.contains(node)), "the scene dots the inner nodes {held:?}");
}

/// The inner nodes of the copies an offset holds, and their places among the points beside the frame, as numbers.
struct HeldPlaces {
    held: BTreeSet<Id<SketchPointRec>>,
    places: Vec<String>,
}

/// THE POINTS OF A CURVE STAND UNDOTTED AT REST UNTIL IT IS LIT OR THE SETTINGS ASK FOR THEM: with the factory "Show the
/// points of the geometry" off, the ends of the line stand undotted; the pointer over the line, a lit dot stands at each
/// end (its rim 3.5 points above the end, where the lit line does not reach); the row ticked on the Sketch's page, a dot
/// stands at each end at rest, the middle of the line unchanged. Red before: the ends stood dotted whatever the
/// settings held, and a lit curve lit its line alone.
#[test]
fn the_points_of_a_curve_stand_undotted_at_rest_until_the_settings_ask() {
    let mut driver = start("geometry-points");
    Fixture::LineInSketch.build(&mut driver).expect("a line in a sketch");
    let away = driver.aim(&Aim::Sheet(Point2 { x: 0.0, y: 30.0 })).expect("on screen");
    let ends: Vec<egui::Pos2> = [Point2 { x: -20.0, y: 0.0 }, Point2 { x: 20.0, y: 0.0 }]
        .into_iter()
        .map(|end| driver.aim(&Aim::Sheet(end)).expect("on screen"))
        .collect();
    let middle = driver.aim(&Aim::Sheet(Point2 { x: 10.0, y: 0.0 })).expect("on screen");
    let off = super::resting_at(&mut driver, away);
    let lit = super::resting_at(&mut driver, middle);
    let row = driver.say(qymcad_phrase::key!("settings-geometry-points"));
    driver.settings_page(qymcad_phrase::key!("wb-sketch")).expect("the page of the sketch");
    crate::settings_pages::press_at(&mut driver, &row, crate::settings_pages::Side::Settings)
        .expect("the row of the points ticked");
    driver.close_settings_if_open().expect("the settings closed");
    let on = super::resting_at(&mut driver, away);
    driver.quit();
    let shots = super::Shots { before: &off, after: &on };
    let at_ends: Vec<usize> = ends.iter().map(|end| super::changed_near(&shots, *end, 3.0)).collect();
    let at_middle = super::changed_near(&shots, middle, 3.0);
    let lighting = super::Shots { before: &off, after: &lit };
    let above = |end: &egui::Pos2| *end + egui::vec2(0.0, -3.5);
    let lit_ends: Vec<usize> = ends.iter().map(|end| super::changed_near(&lighting, above(end), 0.5)).collect();
    assert!(lit_ends.iter().all(|changed| *changed > 0), "pixels the lit dots change above the ends: {lit_ends:?}");
    assert!(
        at_ends.iter().all(|changed| *changed > 0) && at_middle == 0,
        "pixels changed at the ends {at_ends:?}, at the middle {at_middle}"
    );
}

/// What a sketch holds, counted.
#[derive(Debug, PartialEq, Eq)]
struct Held {
    points: usize,
    constraints: usize,
}

fn held(driver: &mut Driver) -> Held {
    let sketch = super::open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            read.doc()
                .sketch(sketch)
                .map(|held| Held { points: held.points.len(), constraints: held.constraints.len() })
        })
        .flatten()
        .expect("the sketch open")
}

/// Where the label of a dimension stands on the screen.
fn label_at(driver: &Driver, dimension: Id<ConstraintRec>) -> Option<egui::Pos2> {
    let element = driver.harness().laid_over().into_iter().find(|element| {
        element.shown == Showing::Shown
            && element.role == ElementRole::Dimension(dimension)
            && matches!(element.shape, HitShape::Label(_))
    })?;
    let HitShape::Label(label) = element.shape else { return None };
    Some(qymcad_ui::pos_of(label.centre))
}

/// A DIMENSION FROM THE MIDDLE OF A LINE SHOWS NO TIE OF ITS OWN AND TAKES IT AWAY WHEN IT GOES: the rectangle 40 x 30,
/// a dimension from the middle of its bottom (20, 0) to its corner (40, 30) - no badge more than before, the point the
/// dimension stands on held at the middle unseen; the dimension deleted by its label - the sketch holds the points and
/// constraints it held before, as a dimension to a middle in a pro-CAD program lays no relation of its own. Reported
/// behaviour: the point at the middle stood with the "+" badge of a midpoint beside the dimension.
#[test]
fn a_dimension_from_a_middle_shows_no_tie_of_its_own_and_takes_it_away_when_it_goes() {
    let mut driver = start("middle-dimension-badges");
    Fixture::RectangleInSketch.build(&mut driver).expect("the rectangle");
    let badges = badges_drawn(&driver);
    let before = held(&mut driver);
    let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
    driver.take(&tool).expect("taken");
    for at in [Point2 { x: 20.0, y: 0.0 }, Point2 { x: 40.0, y: 30.0 }, Point2 { x: 60.0, y: 10.0 }] {
        driver.click_aim(&Aim::Sheet(at)).expect("a click");
    }
    driver.enter().expect("Enter");
    driver.put_down().expect("nothing in hand");
    driver.settle().expect("settled");
    let mut faults: Vec<String> = Vec::new();
    let more: Vec<Id<ConstraintRec>> = badges_drawn(&driver).difference(&badges).copied().collect();
    if !more.is_empty() {
        faults.push(format!("badges drawn after the dimension: {more:?}"));
    }
    let sketch = super::open_sketch(&mut driver);
    let dimension = driver
        .harness()
        .read(|read| {
            read.doc()
                .sketch(sketch)
                .and_then(|s| s.constraints.iter().filter(|c| c.dimension.is_some()).last().map(|c| c.id))
        })
        .flatten()
        .expect("GUARD: the dimension laid");
    match label_at(&driver, dimension) {
        Some(at) => {
            driver.click(at).expect("the label clicked");
            driver.key(egui::Key::Delete).expect("Delete");
            driver.settle().expect("settled");
            let after = held(&mut driver);
            if after != before {
                faults.push(format!("the dimension deleted leaves {after:?}, before it {before:?}"));
            }
        }
        None => faults.push("GUARD: the label of the dimension on the screen".to_owned()),
    }
    driver.quit();
    assert!(faults.is_empty(), "a dimension from a middle: {faults:#?}");
}
