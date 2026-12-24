//! A MESH REFUSED AS A FREE FORM IS RECOGNISED ALL THE SAME ONCE THE PERSON SAYS HOW, by the path the refusal names: a
//! rough relief brought in and clicked with the recognition in hand - the bar says it is a free form; "Simplify" raised
//! past its roughness - the bar counts what is found, and Enter builds it.

use qymcad_doc::FeatureCode;
use qymcad_harness::NewDoc;
use qymcad_math::Point3;
use qymcad_phrase::{Arg, MessageKey, Phrase, key};
use qymcad_tool::{FieldKey, code};

use crate::mesh_files::{GridCorner, relief_stl};
use crate::part_import::{brought_in, counted_on_bar, kinds_built};
use crate::start;

/// The side of the relief, squares of a millimetre: 12 800 triangles, foreseen some 6 300 regions as they came.
const SIDE: u16 = 80;

/// How far a corner stands off the plane at most, mm.
const ROUGH: f64 = 0.2;

/// The simplification typed, mm: past the roughness both ways, and the relief is one plane.
const SIMPLIFY: &str = "0.5";

/// The relief: its rim on the plane, every corner inside off it by an amount of its own, the same on every run.
fn relief() -> Vec<u8> {
    relief_stl(SIDE, |GridCorner { i, j }| {
        let inside = i > 0 && j > 0 && i < SIDE && j < SIDE;
        let hashed = (f64::from(i) * 12.9898 + f64::from(j) * 78.233).sin() * 43_758.545_3;
        if inside { ROUGH * (2.0 * hashed.rem_euclid(1.0) - 1.0) } else { 0.0 }
    })
}

#[test]
fn a_relief_refused_as_a_free_form_is_recognised_once_its_simplification_is_raised() {
    let mut driver = start("free-form-anyway");
    brought_in(&mut driver, NewDoc::Part, "relief.stl", &relief());
    let recognise = driver.tool("part", code!("recognise")).expect("the recognition");
    driver.take(&recognise).expect("taken");
    let half = f64::from(SIDE) / 2.0;
    let middle = driver.on_screen(Point3 { x: half, y: half, z: 0.0 }).expect("the relief is seen");
    driver.click(middle).expect("the relief clicked");
    let refused = counted_on_bar(&mut driver);
    driver.type_field(&FieldKey::of(code!("simplify")), SIMPLIFY).expect("typed");
    let counted = counted_on_bar(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("recognised");
    let built = driver.last_node(Some(FeatureCode::MeshRecognised)).map(|made| kinds_built(&driver, made));
    driver.quit();
    // the number of the faces foreseen stands in the words: they are told by their key
    let free_form = refused.first().is_some_and(|said| said.key == MessageKey::Builtin(key!("kernel-mesh-free-form")));
    assert!(free_form, "the bar does not say the relief is a free form: {refused:?}");
    let plane = Phrase::new(key!("recognise-planes")).with("n", Arg::count(1));
    assert_eq!(counted, [plane], "the raised simplification is not counted");
    assert_eq!(built.expect("no body recognised"), counted, "Enter built another body than the bar counted");
}
