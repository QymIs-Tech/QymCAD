//! WHAT IS SELECTED FOLLOWS A STEP INTO A COMPONENT: of two parts side by side, the second selected, then the first
//! entered, the second is no longer selected, so the properties show what is worked in and nothing beside it; a sketch
//! of the part entered, selected before the step, stays selected. Reported behaviour: inside a part, the properties
//! still showed the other part selected before the step. A sketch entered lets go in the same way of the body selected
//! before it and keeps a line of its own. Reported behaviour: in a sketch, the properties showed the part or the datum.

use qymcad_doc::{AnyId, ItemRef};
use qymcad_math::{Placement, Point2, Vec3};
use qymcad_ops::{LineBy, Shape, Spot};
use qymcad_select::{NoRows, Picked, SelectionChange, SelectionOp};
use qymcad_session::{SketchScopeChange, SketchScoped};

use crate::bench::Bench;

/// The items selected now.
fn selected(bench: &Bench) -> Vec<ItemRef> {
    bench.session.read().selection().items().iter().map(|picked| picked.item).collect()
}

/// `items` made the selection.
fn select(bench: &mut Bench, items: &[ItemRef]) {
    let picked = items.iter().map(|item| Picked::whole(*item)).collect();
    bench.session.select(SelectionChange::of(SelectionOp::Replace, picked), &NoRows);
}

#[test]
fn a_step_into_a_part_lets_go_of_what_stands_beside_it_and_keeps_what_is_in_it() {
    let mut bench = Bench::new("selection-on-step");
    let first = bench.new_part(Placement::IDENTITY);
    let second = bench.new_part(Placement::IDENTITY);
    bench.in_root();
    let other = ItemRef::Record(AnyId::Component(second));
    select(&mut bench, &[other]);
    bench.enter(first);
    let mut faults = Vec::new();
    if selected(&bench).contains(&other) {
        faults.push("the part beside the one entered is still selected".to_owned());
    }
    // the first part worked in, a sketch drawn in it
    let sketch = ItemRef::Record(AnyId::Sketch(bench.sketch()));
    bench.in_root();
    select(&mut bench, &[sketch, other]);
    bench.enter(first);
    if selected(&bench) != vec![sketch] {
        faults.push(format!("a sketch of the part entered and the part beside it: {:?} selected", selected(&bench)));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_sketch_entered_lets_go_of_the_body_and_keeps_its_own_line() {
    let mut bench = Bench::new("selection-into-sketch");
    let node = bench.block(Vec3 { x: 10.0, y: 10.0, z: 10.0 });
    let body = ItemRef::Body(Bench::body_ref(node));
    let sketch = bench.sketch();
    let line = bench
        .draw(sketch, Shape::Line(LineBy { from: Spot::At(Point2::ORIGIN), to: Spot::At(Point2 { x: 5.0, y: 0.0 }) }))
        .into_iter()
        .find(|id| matches!(id, AnyId::Entity(_)))
        .expect("a line drawn");
    select(&mut bench, &[body, ItemRef::Record(line)]);
    assert_eq!(bench.session.sketch_scope(SketchScopeChange::Enter(sketch)), SketchScoped::Entered);
    assert_eq!(selected(&bench), vec![ItemRef::Record(line)], "selected in the sketch entered");
}

/// THE PART STEPPED INTO IS NOT LEFT SELECTED: of two parts, the first selected as a row of the assembly and stepped
/// into, nothing stays selected, so the properties show the part's own card. Reported behaviour: a part or a
/// sub-assembly stepped into stood selected.
#[test]
fn a_part_stepped_into_is_not_left_selected() {
    let mut bench = Bench::new("selection-of-the-part-entered");
    let first = bench.new_part(Placement::IDENTITY);
    let _second = bench.new_part(Placement::IDENTITY);
    bench.in_root();
    select(&mut bench, &[ItemRef::Record(AnyId::Component(first))]);
    bench.enter(first);
    assert_eq!(selected(&bench), Vec::<ItemRef>::new(), "selected in the part stepped into");
}
