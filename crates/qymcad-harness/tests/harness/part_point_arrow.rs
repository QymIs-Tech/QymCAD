//! The arrows of the points along an edge of a variable fillet, through the window's frames: one stands at every point,
//! on its edge, pointing the way the edge runs, and dragged along the edge it moves the point's share by the
//! millimetres dragged over the edge's length.

use qymcad_harness::Fixture;
use qymcad_math::Point3;
use qymcad_tool::{Aim, FieldKey, HandleItem, ItemField, PressKey, code};

use crate::start;

/// The middle of the top front edge of the block 40 x 30 x 10.
const TOP_FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 10.0 };
/// Its length.
const TOP_FRONT_LENGTH: f64 = 40.0;

/// THE ARROW OF THE POINT SET ALONG AN EDGE STANDS AT IT AND MOVES ITS SHARE: the fillet taken, the top front edge of
/// the block clicked and "Add a point" pressed - the arrow stands at the middle of the edge (its share 0.5) along it;
/// dragged 40 points the way it points, the share grows by the millimetres the drag covers over the edge's 40, between
/// 0.5 and 1, never by the millimetres themselves.
#[test]
fn the_arrow_of_the_point_set_along_an_edge_stands_at_it_and_a_drag_moves_its_share() {
    let mut driver = start("point-arrow");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    for aim in [Aim::Edge(TOP_FRONT), Aim::Press(PressKey::of(code!("add-point")))] {
        driver.click_aim(&aim).expect("clicked");
        driver.settle().expect("settled");
    }
    let arrow = driver
        .harness()
        .held(|tool| tool.derived.handles.iter().find(|h| h.handle.as_str() == "point-arrow").cloned())
        .flatten();
    let Some(arrow) = arrow.clone().filter(|a| a.at.distance(TOP_FRONT) < 1e-6 && a.dir.get().x.abs() > 1.0 - 1e-9)
    else {
        driver.quit();
        panic!("the arrow of the point stands {arrow:?}, not at the middle of the edge along it");
    };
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
    let key = FieldKey::new("point-share").expect("a field key");
    let share = driver
        .harness()
        .held(|tool| tool.state.entry(&key).map(|e| e.text.clone()))
        .flatten()
        .and_then(|text| text.parse::<f64>().ok());
    driver.quit();
    let want = 0.5 + 40.0 / f64::from(per_mm) / TOP_FRONT_LENGTH;
    assert!(
        share.is_some_and(|s| (s - want).abs() < 0.02 && s < 1.0),
        "dragged 40 points ({per_mm} a millimetre), the share reads {share:?}, not about {want}"
    );
}

/// The point a quarter along the top front edge.
const QUARTER: Point3 = Point3 { x: 10.0, y: 0.0, z: 10.0 };

/// THE ARROW OF THE SECOND POINT MOVES THE SECOND POINT'S SHARE ALONE: two points added on the top front edge, the
/// second typed to 0.25 - an arrow stands at each, the second's a quarter along; dragged 40 points the way it points,
/// the second share grows past 0.25 and the first stays at 0.5.
#[test]
fn the_arrow_of_the_second_point_moves_the_second_points_share_alone() {
    let mut driver = start("point-arrow-second");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    let add = Aim::Press(PressKey::of(code!("add-point")));
    for aim in [Aim::Edge(TOP_FRONT), add.clone(), add] {
        driver.click_aim(&aim).expect("clicked");
        driver.settle().expect("settled");
    }
    let key = FieldKey::of(code!("point-share"));
    driver.type_item(&ItemField { field: key.clone(), item: 1 }, "0.25").expect("the second share");
    driver.settle().expect("settled");
    let second = driver
        .harness()
        .held(|tool| {
            tool.derived
                .handles
                .iter()
                .find(|h| h.handle.as_str() == "point-arrow" && h.item == HandleItem::Item { at: 1 })
                .cloned()
        })
        .flatten();
    let Some(arrow) = second.clone().filter(|a| a.at.distance(QUARTER) < 1e-6) else {
        driver.quit();
        panic!("the arrow of the second point stands {second:?}, not a quarter along the edge");
    };
    let from = driver.on_screen(arrow.at).expect("the arrow is seen");
    let ahead = driver.on_screen(arrow.at + arrow.dir.get()).expect("the arrow is seen");
    let way = (ahead - from).normalized();
    let path = qymcad_harness::DragPath {
        // taken near its foot, away from the first arrow at the middle of the edge
        from: from + way * 10.0,
        to: from + way * 50.0,
        button: qymcad_harness::Button::Primary,
        steps: Some(8),
    };
    driver.drag(&path).expect("the arrow dragged");
    let share = |item: u32| {
        driver
            .harness()
            .held(|tool| tool.state.item_entry(&key, item).map(|e| e.text.clone()))
            .flatten()
            .and_then(|text| text.parse::<f64>().ok())
    };
    let first = share(0);
    let second = share(1);
    driver.quit();
    assert!(first.is_some_and(|s| (s - 0.5).abs() < 1e-9), "the second arrow dragged, the first share reads {first:?}");
    assert!(second.is_some_and(|s| s > 0.25 + 0.01), "the second arrow dragged, its share reads {second:?}");
}
