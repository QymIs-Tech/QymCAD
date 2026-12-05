//! A SKETCH STANDS ON ANY PLANE, WHATEVER THE ORDER OF THE HISTORY: in a reported project (a private sample), every
//! datum plane of every part at the top of the tree selected in the tree and the sketch command pressed lays a new
//! sketch on it - a sketch is no step of the history, and no order of the history refuses it. Reported behaviour: a
//! datum plane of a part selected, the sketch command refused "the operation would stand before what it reads".

use qymcad_doc::{AnyId, ComponentRec, Id, PlaneRec};
use qymcad_tool::code;

/// A datum plane and the part that holds it.
#[derive(Clone, Copy, Debug)]
struct PlaneOf {
    plane: Id<PlaneRec>,
    part: Id<ComponentRec>,
}

/// The datum planes of the open document, each with the part whose node holds it.
fn planes(driver: &qymcad_harness::Driver) -> Vec<PlaneOf> {
    driver
        .harness()
        .read(|read| {
            let view = read.doc();
            view.planes()
                .iter()
                .filter_map(|plane| {
                    let node = qymcad_doc::node_holding(view, AnyId::Plane(plane.id))?;
                    Some(PlaneOf { plane: plane.id, part: node.part })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// How many sketches the open document holds.
fn sketches(driver: &qymcad_harness::Driver) -> usize {
    driver.harness().read(|read| read.doc().sketches().len()).unwrap_or_default()
}

#[test]
fn a_sketch_is_laid_on_every_datum_plane_of_a_reported_project_whatever_the_order_of_its_history() {
    let Some(path) = crate::private_samples::sample("qymbot2-fender.qcad") else { return };
    let mut driver = crate::start("sketch-on-every-plane");
    driver.open(&path).expect("the sample opens");
    driver.settle().expect("the program comes to rest");
    let tool = driver.tool("part", code!("sketch")).expect("the sketch tool");
    // the parts the tree shows at its top: a part inside a folded assembly has no row to step into
    let top = driver.root_parts().expect("the program runs");
    let all: Vec<PlaneOf> = planes(&driver).into_iter().filter(|one| top.contains(&one.part)).collect();
    let mut faults = Vec::new();
    let mut ran = 0_usize;
    for one in &all {
        driver.open_row(AnyId::Component(one.part)).expect("the part stepped into");
        driver.settle().expect("settled");
        driver.select_row(AnyId::Plane(one.plane)).expect("the plane selected in the tree");
        let before = sketches(&driver);
        // with a plane selected the command lays the sketch at once and opens it: no tool stays in hand
        match driver.take(&tool) {
            Ok(()) | Err(qymcad_harness::DriverError::NotTaken { .. }) => {}
            Err(error) => panic!("the sketch command: {error}"),
        }
        driver.settle().expect("settled");
        let made = sketches(&driver).saturating_sub(before);
        ran += 1;
        if made != 1 {
            faults.push(format!("{one:?}: {made} sketches laid"));
        }
        let _put = driver.put_down();
        if made > 0 {
            driver.undo().expect("undo");
        }
        driver.settle().expect("settled");
    }
    driver.quit();
    assert!(ran > 0, "GUARD: the project holds datum planes");
    assert!(faults.is_empty(), "planes refusing a sketch, {} of {ran}:\n{}", faults.len(), faults.join("\n"));
}
