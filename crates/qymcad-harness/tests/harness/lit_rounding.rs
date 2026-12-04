//! THE FACES AND EDGES OF A ROUNDING OF A GRID LIT IN THE VIEW: the private sample `rectangle_grill.qcad` (a grid of
//! 400 squares extruded 10 mm, every edge of its top face rounded R2 - thousands of faces and edges made by one node)
//! with its rounding selected by a click on its row of the tree, then reopened by a double click: the frames that
//! light what the node made read each triangle of the body and each edge lit a bounded number of times, not once for
//! every face or edge lit. Reported behaviour: the rounding of the grid clicked in the tree, the window stood still;
//! reopened, the same.

use qymcad_doc::AnyId;
use qymcad_math::work::{WorkKind, done_here};

use crate::start;

/// The frames counted after each click: the program at rest, the selection or the tool drawn on each.
const FRAMES: u32 = 4;

/// How many times a frame may read each triangle of the body for the faces it lights: once for each overlay of
/// faces of an item - the selection, what the tool holds, what it refuses, the preview beside it. Measured on the
/// sample: about 1 a frame for the rounding selected, about 10 reopened (52 924 triangles); a face lit as an overlay of
/// its own reads the body once for each of its thousands of faces, 934 million triangles over six frames.
const READS_A_TRIANGLE: u64 = 16;

/// How many lookups a frame may make for each edge of the body: one for each lighting an edge takes part in (held,
/// taken by the chain, of another set, pointed at). Measured on the sample reopened: about 6 a frame (8 020 edges).
const LOOKUPS_AN_EDGE: u64 = 8;

#[test]
fn a_rounding_of_a_grid_selected_and_reopened_lights_what_it_made_by_one_read_of_the_body() {
    let Some(path) = crate::private_samples::sample("rectangle_grill.qcad") else {
        eprintln!("PASSED OVER: rectangle_grill.qcad is not among the private samples");
        return;
    };
    let mut driver = start("lit-rounding-of-a-grid");
    driver.open(&path).expect("the sample opens");
    driver.settle().expect("the program comes to rest");
    let rounding = driver.last_node(None).expect("the rounding is the last node");
    let AnyId::Node(_) = rounding else { panic!("the last node is a node: {rounding:?}") };
    let scene = driver.view().expect("the program runs").scene;
    let count = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
    let triangles: u64 = scene.items().iter().map(|item| count(item.own_triangles().len())).sum();
    let edges: u64 = scene.items().iter().map(|item| count(item.edges().count())).sum();
    let row = driver.tree_row_of(rounding).expect("the row of the rounding").center();
    // the work of the frames counted alone, the program at rest: how many frames a rest takes is no measure
    driver.click(row).expect("the row clicked");
    driver.settle().expect("the program comes to rest");
    let before = done_here();
    driver.frames_seen(FRAMES, |_| {});
    let selected = done_here().since(before);
    driver.open_row(rounding).expect("the rounding reopens");
    driver.settle().expect("the program comes to rest");
    let before = done_here();
    driver.frames_seen(FRAMES, |_| {});
    let reopened = done_here().since(before);
    driver.quit();
    let frames = u64::from(FRAMES);
    let mut faults = Vec::new();
    for Counted { what, done } in
        [Counted { what: "selected", done: selected }, Counted { what: "reopened", done: reopened }]
    {
        let read = done.of(WorkKind::TriangleSought);
        if read > frames * READS_A_TRIANGLE * triangles {
            faults.push(format!("{what}: {read} triangles read, the body holds {triangles}"));
        }
        let sought = done.of(WorkKind::EdgeSought);
        if sought > frames * LOOKUPS_AN_EDGE * edges {
            faults.push(format!("{what}: {sought} edges sought, the body holds {edges}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The work of the frames after one click, and what the click did.
struct Counted {
    what: &'static str,
    done: qymcad_math::work::WorkDone,
}
