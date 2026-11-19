//! A CHANGE IN AN OPEN SKETCH AND THE MODEL: the body built from the sketch is rebuilt once the sketch is closed, not
//! at every change made while it is open.

use qymcad_harness::{Driver, Fixture};

use crate::start;

/// A CHANGE IN A SKETCH OPEN REBUILDS THE MODEL WHEN THE SKETCH IS CLOSED, as the released program rebuilt on leaving
/// the sketch (`rebuild_after_sketch`), so a large assembly does not stop at every line changed: the block of the
/// fixture, its sketch opened from its row and its width typed 50 - the body still stands 40 wide while the sketch is
/// open; the sketch closed, the body stands 50 wide.
#[test]
fn a_change_in_a_sketch_open_rebuilds_the_model_when_the_sketch_is_closed() {
    use qymcad_doc::FeatureCode;
    let mut driver = start("sketch-held-rebuild");
    Fixture::Block.build(&mut driver).expect("the block");
    driver.settle().expect("settled");
    let width = |driver: &Driver| {
        driver
            .harness()
            .read(|read| read.derived().bodies().values().next().map(|body| body.built.mesh().bounds().size().x))
            .flatten()
    };
    let before = width(&driver);
    let sketch = driver.last_node(Some(FeatureCode::Sketch)).expect("the sketch of the block");
    driver.open_row(sketch).expect("the sketch opened");
    driver.settle().expect("settled");
    let label = super::painted_on_sheet(&mut driver).into_iter().find(|run| run.words == "40").expect("the label 40");
    driver.double_click(egui::pos2(label.left + 4.0, label.bottom - 4.0)).expect("the width reopened");
    driver.settle().expect("settled");
    driver.replace_text("50").expect("50 typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.put_down().expect("put down");
    let open = width(&driver);
    driver.finish_sketch().expect("the sketch closed");
    driver.settle().expect("settled");
    let closed = width(&driver);
    driver.quit();
    assert_eq!(open, before, "while the sketch is open the body stood {open:?}, it stood {before:?}");
    assert!(
        closed.is_some_and(|width| (width - before.unwrap_or(0.0)).abs() > 1.0),
        "closed, the body stands {closed:?}"
    );
}
