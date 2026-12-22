//! A PART WITH NO LEVEL FACE IS CUT BY ITS OUTLINE, from the click: a cylinder laid on its side by "Lay part", its
//! round side clicked before "Clear pocket" and "Cut contour" - the outline of the part as the spindle sees it is
//! taken, the rectangle 20 x 10 of the cylinder; the depth typed cuts a flat into it with a word of how deep it goes,
//! and the simulation marks nothing; the operation reopened keeps the outline. A chamfer, which runs along an edge, is
//! refused in words.

use qymcad_cam::{CopyPick, CopyTaken, CurvesFrom, CurvesTaken, HeightFrom, Margins};
use qymcad_curve2::Curve;
use qymcad_harness::{Driver, Fixture, RunEnds, RunOn, first_copy_box, laid_volume};
use qymcad_math::{Box2, Point3, tol};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{Aim, FieldKey, code};

use crate::machining::{contours, enter, pockets, reopened, shown_like, the_one};

/// The diameter of the cylinder of the fixture and its length, mm.
const ACROSS: f64 = 20.0;
const ALONG: f64 = 10.0;
/// How deep the flat is cut into the round side, mm.
const FLAT: f64 = 3.0;

/// The cylinder laid on its side and set up, and the top of its round side.
struct Lying {
    driver: Driver,
    round: Aim,
}

/// The cylinder of the fixture brought in, tipped 90 deg about X by "Lay part" and set up, in a check named `name`.
fn lying(name: &str) -> Lying {
    let mut driver = crate::start(name);
    Fixture::CylinderBody.build(&mut driver).expect("the cylinder");
    driver.put_down().expect("nothing in hand");
    qymcad_harness::machining_on(&mut driver).expect("the Machining turned on");
    let top = Aim::Face(Point3 { x: 20.0, y: 15.0, z: ALONG });
    qymcad_harness::bring_in_at(&mut driver, &top).expect("the cylinder brought in");
    driver.clear_selection().expect("nothing selected");
    driver.run_named(qymcad::harness::MACHINING, code!("lay-part")).expect("Lay part taken");
    driver.settle().expect("settled");
    driver.click_aim(&top).expect("the copy clicked");
    driver.settle().expect("settled");
    driver.type_field(&FieldKey::of(code!("turn-x")), "90").expect("the tip typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.put_down().expect("the tool put down");
    let span = first_copy_box(&driver).expect("GUARD: the copy is measured");
    let round = Aim::Face(Point3 { z: span.max.z, ..span.centre() });
    let setup = RunOn { aim: &round, command: code!("setup"), ends: RunEnds::Applied };
    qymcad_harness::run_on(&mut driver, setup).expect("the cylinder set up");
    Lying { driver, round }
}

/// What is wrong with `curves` as the outline of the cylinder lying: one rectangle [`ACROSS`] x [`ALONG`], kept by the
/// wall picked; `None` for the right one.
fn wrong_outline(curves: &CurvesTaken) -> Option<String> {
    let CurvesFrom::Copy(CopyTaken { picked: CopyPick::Outline(_), .. }) = &curves.from else {
        return Some(format!("taken by {:?}", curves.from));
    };
    let [run] = curves.runs.as_slice() else { return Some(format!("{} runs", curves.runs.len())) };
    let straight = run.curves.iter().all(|curve| matches!(curve, Curve::Line(_)));
    let size = Box2::of_points(run.curves.iter().map(|curve| curve.at(curve.range().from))).size();
    // the round side is drawn by flats: the outline stands inside the true one by what they stray at most
    let near = |got: f64, wanted: f64| got <= wanted + tol::HELD.mm && got >= wanted - 0.1;
    let sides = near(size.x.max(size.y), ACROSS) && near(size.x.min(size.y), ALONG);
    (!(straight && sides && run.curves.len() == 4)).then(|| format!("{} sides of {size:?}", run.curves.len()))
}

#[test]
fn a_flat_is_cut_into_a_cylinder_laid_on_its_side_by_a_pocket_on_its_outline_and_marks_nothing() {
    let Lying { mut driver, round } = lying("machining-lying-pocket");
    let margin = Margins::DEFAULT.top().mm;
    let run = RunOn { aim: &round, command: code!("pocket"), ends: RunEnds::InHand };
    qymcad_harness::run_on(&mut driver, run).expect("Clear pocket on the round side");
    let offered = crate::number_in_hand(&driver, code!("depth"));
    driver.type_field(&FieldKey::of(code!("depth")), &format!("{}", margin + FLAT)).expect("the depth typed");
    driver.settle().expect("settled");
    let into =
        Phrase::new(key!("cam-cut-into-part")).with("into", Arg::length(FLAT)).with("depth", Arg::length(margin));
    let told = shown_like(&driver, &driver.harness().say(&into));
    enter(&mut driver);
    let made = the_one(pockets(&driver));
    // opened again and cut deeper, it is the outline still
    reopened(&mut driver, key!("cam-plan-pocket-row"));
    driver.type_field(&FieldKey::of(code!("depth")), &format!("{}", margin + FLAT + 1.0)).expect("the depth typed");
    enter(&mut driver);
    let deeper = the_one(pockets(&driver));
    driver.run_named(qymcad::harness::MACHINING, code!("simulate")).expect("Simulate");
    driver.settle().expect("settled");
    let whole = laid_volume(&mut driver, "machining-stock").expect("the stock measured");
    let to_end = driver.say(key!("cam-sim-to-end"));
    driver.press_words(&to_end).expect("to the end");
    driver.settle().expect("settled");
    let left = laid_volume(&mut driver, "machining-stock").expect("the stock measured");
    let spoilt = laid_volume(&mut driver, "machining-gouge").expect("what is spoilt measured");
    driver.quit();
    assert!(offered.is_some_and(|offered| (offered - margin).abs() < 1e-3), "the depth offered is {offered:?}");
    assert!(told.is_some(), "nothing is said of how deep the pocket goes into the cylinder");
    for (record, down) in [&made, &deeper].into_iter().zip([FLAT, FLAT + 1.0]) {
        assert_eq!(wrong_outline(&record.curves[0]), None, "the pocket {down} deep");
        let bottom = record.heights.bottom;
        assert_eq!(bottom.from, HeightFrom::Chain, "the bottom is kept against the outline");
        assert!((bottom.offset.mm + down).abs() < 1e-3, "the bottom stands {:?} under the top", bottom.offset);
    }
    assert!(whole - left > ACROSS * ALONG * FLAT, "the flat is not cut: {whole} mm^3, then {left}");
    assert!(spoilt.abs() < 1e-9, "the flat asked for is marked as spoilt: {spoilt} mm^3");
}

#[test]
fn a_contour_round_a_cylinder_laid_on_its_side_goes_round_its_outline_and_through_it() {
    let Lying { mut driver, round } = lying("machining-lying-contour");
    let run = RunOn { aim: &round, command: code!("contour"), ends: RunEnds::InHand };
    qymcad_harness::run_on(&mut driver, run).expect("Cut contour on the round side");
    let depth = crate::number_in_hand(&driver, code!("depth"));
    enter(&mut driver);
    let made = the_one(contours(&driver));
    driver.quit();
    assert_eq!(wrong_outline(&made.curves[0]), None);
    let through = Margins::DEFAULT.top().mm + ACROSS;
    assert!(depth.is_some_and(|depth| (depth - through).abs() < 0.1), "the depth offered is {depth:?}, not {through}");
}

#[test]
fn a_chamfer_asked_on_a_round_side_is_refused_in_words_and_adds_nothing() {
    let Lying { mut driver, round } = lying("machining-lying-chamfer");
    let rows = crate::machining::cam_section(&driver).operations().count();
    let run = RunOn { aim: &round, command: code!("chamfer"), ends: RunEnds::InHand };
    qymcad_harness::run_on(&mut driver, run).expect("Chamfer on the round side");
    let said = driver.say(key!("cam-chain-not-level"));
    let shown = shown_like(&driver, &said);
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let after = crate::machining::cam_section(&driver).operations().count();
    driver.quit();
    assert!(shown.is_some(), "nothing says why the round side is not chamfered");
    assert_eq!(after, rows, "a refused chamfer was added");
}
