//! Letters of a sketch cut into the round of a tube to a depth along it, on the document as the person saved it.

use super::{solid_volume, start};

/// The extrusion of the letters into the round of the sample, by its number in the document.
const LETTERS: u64 = 3112;

/// LETTERS CUT 1 MM ALONG THE ROUND OF A TUBE STAY ON ITS FRONT: the document as the person saved it, its last step a
/// cut 1 mm deep along the outer round of a tube of 3.1 to 3.5 over a hole of 2.05, contours up to 3.07 to each side -
/// the body loses the layer of the front alone, 36.067 mm^3 of 609.814. Reported behaviour: 1 mm given, the letters
/// went through the tube and out of its back, 72.134 mm^3.
#[test]
fn letters_cut_along_the_round_of_a_tube_stay_on_its_front() {
    let Some(path) = crate::private_samples::sample("extrude_an_edge.qcad") else {
        eprintln!("PASSED OVER: extrude_an_edge.qcad is not among the private samples");
        return;
    };
    let mut driver = start("letters-along-a-tube");
    driver.open(&path).expect("the sample opens");
    driver.settle().expect("the program comes to rest");
    let node =
        driver.harness().read(|read| read.doc().timeline().in_order().find(|n| n.id.raw() == LETTERS).map(|n| n.id));
    let node = node.flatten().expect("the extrusion of the letters");
    driver.open_row(qymcad_doc::AnyId::Node(node)).expect("the extrusion reopens");
    driver.settle().expect("settled");
    // typed again: the step is built anew by this kernel, not taken from what the file keeps
    let depth = qymcad_tool::FieldKey::new("length").expect("a key");
    driver.type_field(&depth, "1.001").expect("the depth typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let volume = solid_volume(&mut driver).expect("the body stands");
    driver.quit();
    // the volume is measured on the mesh of the view, whose chords stand inside the rounds: under 1 % less of the body
    let held = 609.814 - 36.1;
    assert!(volume < held + 0.2 && volume > held * 0.99, "the body holds {volume:.3} mm^3, not {held:.3}");
}
