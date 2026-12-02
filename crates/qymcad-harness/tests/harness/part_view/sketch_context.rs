//! WHAT STANDS AROUND A SKETCH OPEN IN A PART OF AN ASSEMBLY: "Show bodies" puts aside the bodies of the part sketched
//! in alone; "In context" shows the parts around as ghosts, as it does with no sketch open.

use qymcad_doc::{AnyId, ComponentRec, Id, SketchRec};
use qymcad_harness::{Driver, Fixture};
use qymcad_phrase::key;
use qymcad_scene::Standing;

use super::standing_of;
use crate::start;

/// A sketch and the part that holds it.
#[derive(Clone, Copy, Debug)]
struct Held {
    sketch: Id<SketchRec>,
    part: Id<ComponentRec>,
}

/// The sketch of each block of the fixture and the part that holds it, the first block first.
fn sketches_by_part(driver: &mut Driver) -> Vec<Held> {
    driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            doc.sketches()
                .ids()
                .filter_map(|sketch| {
                    qymcad_doc::node_holding(doc, AnyId::Sketch(sketch)).map(|node| Held { sketch, part: node.part })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// What the view shows of the part sketched in and of its neighbour.
#[derive(Clone, Debug, PartialEq)]
struct Around {
    own: Vec<Standing>,
    neighbour: Vec<Standing>,
}

/// THE SWITCHES OF A SKETCH OPEN IN AN ASSEMBLY: the first of two blocks entered and its sketch opened by its row - its
/// own block stands, the second does not; "In context" pressed - the second stands as a ghost beside it; "Show bodies"
/// pressed - the first block is put aside and the second still stands. Reported behaviour: "Show bodies" put aside
/// every body, and "In context" showed nothing in a sketch.
#[test]
fn in_a_sketch_show_bodies_puts_aside_the_own_part_and_in_context_shows_the_parts_around() {
    let mut driver = start("sketch-context");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    let pairs = sketches_by_part(&mut driver);
    let [first, second] = pairs.as_slice() else { panic!("two sketches, one in each block: {pairs:?}") };
    driver.open_row(AnyId::Component(first.part)).expect("the first block's part entered");
    driver.settle().expect("settled");
    driver.open_row(AnyId::Sketch(first.sketch)).expect("the first block's sketch opened");
    driver.settle().expect("settled");
    let around = |driver: &mut Driver| Around {
        own: standing_of(driver, first.part),
        neighbour: standing_of(driver, second.part),
    };
    let alone = around(&mut driver);
    let context = driver.say(key!("wb-in-context"));
    driver.press_words(&context).expect("In context pressed");
    driver.settle().expect("settled");
    let ghosted = around(&mut driver);
    let bodies = driver.say(key!("sk-show-bodies"));
    driver.press_words(&bodies).expect("Show bodies pressed");
    driver.settle().expect("settled");
    let aside = around(&mut driver);
    driver.quit();
    assert_eq!(alone, Around { own: vec![Standing::Own], neighbour: Vec::new() }, "a sketch open alone");
    assert_eq!(ghosted, Around { own: vec![Standing::Own], neighbour: vec![Standing::Neighbour] }, "In context on");
    assert_eq!(aside, Around { own: Vec::new(), neighbour: vec![Standing::Neighbour] }, "Show bodies off");
}
