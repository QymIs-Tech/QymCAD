//! A SKETCH MOVED ONTO A FACE BUILT FROM IT IS REFUSED AT THE CLICK: on the block (its sketch 40 x 30 on XY, extruded
//! 10), "Move (change the plane)" taken, the row of the block's sketch clicked, then a face of the block - every face
//! of it is made from that sketch - and the move is refused in words at once, the document as it was. The move onto
//! a plane is its contract (`crates/qymcad-part/src/profile/seat.rs`).

use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point3;
use qymcad_phrase::{MessageKey, Tone, key};
use qymcad_tool::{Aim, code};

use crate::start;

/// The faces of the block the view shows: the top, the front (y 0) and the right side (x 40), a point inside each.
const FACES: [Point3; 3] =
    [Point3 { x: 20.0, y: 15.0, z: 10.0 }, Point3 { x: 20.0, y: 0.0, z: 5.0 }, Point3 { x: 40.0, y: 15.0, z: 5.0 }];

/// The name of the block's sketch as the tree shows it.
const SKETCH: &str = "Sketch 1";

/// The keys of the refusals said in the window since `from` of its history.
fn refusals_since(driver: &Driver, from: usize) -> Vec<MessageKey> {
    driver
        .harness()
        .read(|read| {
            read.board()
                .history()
                .skip(from)
                .filter(|told| told.notice.tone == Tone::Refusal)
                .map(|told| told.notice.phrase.key.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// How many words the window has said so far.
fn said_so_far(driver: &Driver) -> usize {
    driver.harness().read(|read| read.board().history().count()).unwrap_or(0)
}

/// A SKETCH MOVED ONTO A FACE MADE FROM IT IS REFUSED IN WORDS AND CHANGES NOTHING: for each face of the block the
/// view shows, the tool taken, the sketch's row and the face clicked - the refusal "the sketch cannot read what is
/// built from it" is said and the document stands as it was. Reported behaviour: the refusal came only at Apply.
#[test]
fn a_sketch_moved_onto_a_face_built_from_it_is_refused_in_words_at_the_click_and_nothing_changes() {
    let mut faults = Vec::new();
    for face in FACES {
        let mut driver = start(&format!("seat-on-itself-{}-{}-{}", face.x, face.y, face.z));
        Fixture::Block.build(&mut driver).expect("the block");
        let before = driver.harness().read(|read| read.head().key);
        let from = said_so_far(&driver);
        let tool = driver.tool("part", code!("sketch-seat")).expect("the move of a sketch");
        driver.take(&tool).expect("taken");
        driver.click_aim(&Aim::Named(SKETCH.to_owned())).expect("the row of the sketch clicked");
        driver.click_aim(&Aim::Face(face)).expect("the face clicked");
        driver.settle().expect("settled");
        let said = refusals_since(&driver, from);
        let after = driver.harness().read(|read| read.head().key);
        driver.quit();
        if !said.contains(&MessageKey::Builtin(key!("sketch-seat-built-on-it"))) {
            faults.push(format!("at {face:?}: the refusals said are {said:?}"));
        }
        if after != before {
            faults.push(format!("at {face:?}: the document changed"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

mod rounding_moved;
