//! The arrows of the radii of a fillet, through the window's frames: the arrow of the fillet's radius stands at the
//! middle of the edge picked, out of the corner along the bisector of its faces, and dragged it moves the radius by the
//! millimetres dragged; with a radius per edge, each edge's own arrow moves that edge's radius alone. The arrows of a
//! span stand at its start and end, along the edge, and move their shares.

use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point3;
use qymcad_tool::{Aim, FieldKey, ItemField, Lit, SwitchIs, SwitchKey, code};

use crate::start;

/// The middle of the top front edge of the block 40 x 30 x 10.
const TOP_FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 10.0 };
/// The middle of its top back edge.
const TOP_BACK: Point3 = Point3 { x: 20.0, y: 30.0, z: 10.0 };

/// The arrow `handle` of the tool in hand standing for `item`, as the tool lays it.
fn arrow_of(driver: &Driver, handle: &str, item: qymcad_tool::HandleItem) -> Option<qymcad_tool::HandlePlace> {
    driver
        .harness()
        .held(|tool| tool.derived.handles.iter().find(|h| h.handle.as_str() == handle && h.item == item).cloned())
        .flatten()
}

/// A drag of 40 points along the arrow `arrow` on the screen, from 30 points past its foot; the millimetres it
/// covers there.
fn drag_along(driver: &mut Driver, arrow: &qymcad_tool::HandlePlace) -> f64 {
    let from = driver.on_screen(arrow.at).expect("the arrow is seen");
    let ahead = driver.on_screen(arrow.at + arrow.dir.get()).expect("the arrow is seen");
    let per_mm = (ahead - from).length();
    let way = (ahead - from).normalized();
    let path = qymcad_harness::DragPath {
        from: from + way * 30.0,
        to: from + way * 70.0,
        button: qymcad_harness::Button::Primary,
        steps: Some(8),
    };
    driver.drag(&path).expect("the arrow dragged");
    40.0 / f64::from(per_mm)
}

/// THE ARROW OF THE RADIUS OF A FILLET STANDS OUT OF THE CORNER AND MOVES THE RADIUS: the fillet taken, the top front
/// edge of the block picked - the arrow stands at the middle of the edge, pointing up and out of the front (the
/// bisector of the top and the front); dragged 40 points the way it points, the radius grows by the millimetres the
/// drag covers.
#[test]
fn the_arrow_of_the_radius_of_a_fillet_stands_out_of_the_corner_and_a_drag_moves_the_radius() {
    let mut driver = start("radius-arrow");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the edge");
    driver.settle().expect("settled");
    let radius = FieldKey::of(code!("radius"));
    let before = crate::item_number(&driver, &radius, 0);
    let arrow = arrow_of(&driver, "radius-arrow", qymcad_tool::HandleItem::Whole);
    let bisector = std::f64::consts::FRAC_1_SQRT_2;
    let Some(arrow) = arrow.clone().filter(|a| {
        a.at.distance(TOP_FRONT) < 1e-6
            && (a.dir.get().y + bisector).abs() < 1e-3
            && (a.dir.get().z - bisector).abs() < 1e-3
    }) else {
        driver.quit();
        panic!("the arrow of the radius stands {arrow:?}, not at the middle of the edge out of the corner");
    };
    let mm = drag_along(&mut driver, &arrow);
    let after = crate::item_number(&driver, &radius, 0);
    driver.quit();
    let want = before.map(|r| r + mm);
    assert!(
        after.is_some_and(|a| want.is_some_and(|w| (a - w).abs() < 0.1)),
        "dragged {mm} mm, the radius went {before:?} -> {after:?}, not {want:?}"
    );
}

/// WITH A RADIUS PER SET EACH EDGE'S ARROW MOVES ITS SET'S RADIUS ALONE: the top front edge picked, "Radius per edge"
/// ticked, "+" pressed and the top back edge picked into the new set, its radius typed 2 - the arrow of the back edge
/// dragged 40 points out moves the back's set, the front's stays.
#[test]
fn with_a_radius_per_set_the_arrow_of_an_edge_moves_the_radius_of_its_set_alone() {
    let mut driver = start("radius-arrow-per-edge");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the front");
    driver
        .set_switch(&SwitchIs { key: SwitchKey::of(code!("radius-per-edge")), is: Lit::On })
        .expect("Radius per edge ticked");
    // the back in a set of its own
    driver.new_set().expect("a new set");
    driver.click_aim(&Aim::Edge(TOP_BACK)).expect("the back");
    driver.settle().expect("settled");
    let own = FieldKey::of(code!("edge-radius"));
    driver.type_item(&ItemField { field: own.clone(), item: 1 }, "2").expect("the back's radius");
    driver.settle().expect("settled");
    let front_before = crate::item_number(&driver, &own, 0);
    let Some(arrow) = arrow_of(&driver, "edge-radius-arrow", qymcad_tool::HandleItem::Item { at: 1 }) else {
        driver.quit();
        panic!("no arrow of the back edge's radius is laid");
    };
    let mm = drag_along(&mut driver, &arrow);
    let front = crate::item_number(&driver, &own, 0);
    let back = crate::item_number(&driver, &own, 1);
    driver.quit();
    assert_eq!(front, front_before, "the front's radius moved with the back's arrow");
    assert!(
        back.is_some_and(|b| (b - (2.0 + mm)).abs() < 0.1),
        "dragged {mm} mm, the back reads {back:?}, not {}",
        2.0 + mm
    );
}

/// THE ARROW OF THE START OF A SPAN POINTS BACK AND A DRAG MOVES THE START TOWARD THE START OF THE EDGE: the top front edge
/// of the block (40 long) picked, "Span of the edge" ticked - the start arrow stands a quarter along (x = 10) pointing
/// back along the edge (-X); dragged 40 points the way it points, the start share comes down by the millimetres the drag
/// covers over 40, the end share stays.
#[test]
fn the_arrow_of_the_start_of_a_span_points_back_and_a_drag_brings_the_start_down() {
    let mut driver = start("span-arrow");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the edge");
    driver.set_switch(&SwitchIs { key: SwitchKey::of(code!("span")), is: Lit::On }).expect("Span of the edge ticked");
    driver.settle().expect("settled");
    let start_key = FieldKey::of(code!("span-start"));
    let end_key = FieldKey::of(code!("span-end"));
    let end_before = crate::item_number(&driver, &end_key, 0);
    let quarter = Point3 { x: 10.0, y: 0.0, z: 10.0 };
    let arrow = arrow_of(&driver, "span-start-arrow", qymcad_tool::HandleItem::Whole);
    let Some(arrow) = arrow.clone().filter(|a| a.at.distance(quarter) < 1e-6 && (a.dir.get().x + 1.0).abs() < 1e-9)
    else {
        driver.quit();
        panic!("the arrow of the start of the span stands {arrow:?}, not a quarter along pointing back");
    };
    let mm = drag_along(&mut driver, &arrow);
    let start_after = crate::item_number(&driver, &start_key, 0);
    let end_after = crate::item_number(&driver, &end_key, 0);
    driver.quit();
    let want = 0.25 - mm / 40.0;
    assert!(
        start_after.is_some_and(|s| (s - want).abs() < 0.01) && end_after == end_before,
        "dragged {mm} mm back: the start reads {start_after:?}, not {want}; the end {end_before:?} -> {end_after:?}"
    );
}
