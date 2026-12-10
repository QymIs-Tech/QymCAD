//! A LETTER CUT, REWRITTEN, CUT AGAIN AND SAVED, from the click: on the top of the block a sketch with the letter "I"
//! written, cut 2 into the block; in the sketch the letter deleted and an "L" written in its place; the cut -
//! red, its letter gone - reopened by its row, the new letter clicked, Enter: nothing refused, the cut built of the new
//! letter alone; the project saved and opened again as it was. Reported behaviour: a letter of a sketch rewritten, its
//! cut red could not be edited - the old letter stayed taken and the new one could not be picked - and the project
//! saved did not open again ("the project file does not add up").

use qymcad_doc::{AnyId, Combine, FeatureKind};
use qymcad_math::{Point2, Point3};
use qymcad_rebuild::NodeOutcome;
use qymcad_tool::{Aim, ChoiceKey, FieldKey, ModeKey, code};

use super::{FeatureCode, profiles, refusals, sketch, sketches, start};

/// Where the letters are written on the sheet of the top.
const PLACE: Point2 = Point2 { x: 10.0, y: 10.0 };

/// Steps across the box of a letter along the line through its middle, looking for its stroke.
const STEPS: u32 = 200;

/// A point inside the region of the letter of `sketch` (its one contour), in the world: on the line through the middle
/// of the box of its outline, the middle of the first stretch inside it - inside a stroke for "I" and for "L" alike,
/// whose box's middle lies outside its stroke.
fn inside_letter(driver: &mut qymcad_harness::Driver, sketch: AnyId) -> Option<Point3> {
    let AnyId::Sketch(id) = sketch else { return None };
    let scene = driver.view().ok()?.scene;
    let shown = scene.sketches().iter().find(|s| s.sketch == id)?;
    let contour = shown.contours.first()?;
    let qymcad_math::Box2::Spanned(span) = contour.outline.bounds() else { return None };
    let y = f64::midpoint(span.min.y, span.max.y);
    let at = |step: u32| Point2 { x: span.min.x + (span.max.x - span.min.x) * f64::from(step) / f64::from(STEPS), y };
    let first = (0..=STEPS).find(|step| contour.outline.contains(at(*step)))?;
    let last = (first..=STEPS).take_while(|step| contour.outline.contains(at(*step))).last()?;
    Some(shown.lift(Point2 { x: f64::midpoint(at(first).x, at(last).x), y }))
}

#[test]
fn a_letter_cut_rewritten_and_cut_again_is_edited_from_the_click_and_the_project_saved_opens() {
    let mut driver = start("letter-rewritten");
    qymcad_harness::Fixture::Block.build(&mut driver).expect("the block");
    sketch(&mut driver, Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 }), |driver| {
        crate::sketch::lay_text(driver, "I", PLACE);
    });
    let letters = *sketches(&driver).last().expect("the sketch of the letter");
    // the cut of the letter, 2 into the block
    driver.clear_selection().expect("nothing selected");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("taken");
    let cut = qymcad_tool::ModeIs {
        group: ModeKey::of(code!("combine")),
        choice: ChoiceKey::of(qymcad_tool::Code::new("cut").expect("a code")),
    };
    driver.set_mode(&cut).expect("the cut chosen");
    let at = inside_letter(&mut driver, letters).expect("the letter shown");
    driver.click_aim(&Aim::Space(at)).expect("the letter taken");
    // a cut into the body is a negative length: the side of a length is its sign
    driver.type_field(&FieldKey::new("length").expect("a key"), "-2").expect("the depth typed");
    driver.enter().expect("applied");
    driver.settle().expect("settled");
    let node = driver.last_node(Some(FeatureCode::Prism)).expect("the cut");
    let cut = super::last_kind(&driver, FeatureCode::Prism)
        .is_some_and(|kind| matches!(kind, FeatureKind::Prism(prism) if matches!(prism.combine, Combine::Cut(_))));
    assert!(cut && profiles(&driver) == Some(1), "GUARD: the cut holds the letter; told {:?}", refusals(&driver));
    // the letter deleted and another written in its place
    driver.open_row(letters).expect("the sketch opened");
    driver.settle().expect("settled");
    let on = inside_letter(&mut driver, letters).expect("the letter shown");
    driver.click_aim(&Aim::Space(on)).expect("the letter selected");
    driver.key(egui::Key::Delete).expect("the letter deleted");
    driver.settle().expect("settled");
    crate::sketch::lay_text(&mut driver, "L", PLACE);
    driver.finish_open().expect("the sketch left");
    driver.settle().expect("settled");
    // the cut reopened, the new letter picked, Enter
    driver.open_row(node).expect("the cut reopened");
    driver.settle().expect("settled");
    let said = refusals(&driver).len();
    let at = inside_letter(&mut driver, letters).expect("the new letter shown");
    driver.click_aim(&Aim::Space(at)).expect("the new letter taken");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let refused: Vec<String> = refusals(&driver).into_iter().skip(said).collect();
    let AnyId::Node(id) = node else { panic!("the cut is a node") };
    let state = driver.harness().read(|read| read.derived().node(id).map(|n| n.outcome.clone())).flatten();
    let profiles = profiles(&driver);
    // saved and opened again
    let saved = driver.home().file("letter-rewritten.qcad");
    if let Some(folder) = saved.parent() {
        std::fs::create_dir_all(folder).expect("a folder for the file");
    }
    driver.save_as(&saved).expect("saved");
    let opened = driver.open(&saved);
    driver.quit();
    assert!(
        refused.is_empty() && state == Some(NodeOutcome::Built) && profiles == Some(1) && opened.is_ok(),
        "refused {refused:?}, the cut {state:?} holding {profiles:?}, opened again {opened:?}"
    );
}
