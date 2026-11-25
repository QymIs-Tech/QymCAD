//! The arrows of the points along an edge of a variable fillet, through the window's frames: one stands at every point,
//! on its edge, pointing the way the edge runs, and dragged along the edge it moves the point's share by the
//! millimetres dragged over the edge's length.

use qymcad_harness::Fixture;
use qymcad_math::Point3;
use qymcad_tool::{Aim, FieldKey, HandleItem, PressKey, code};

use crate::start;

/// The middle of the top front edge of the block 40 x 30 x 10.
const TOP_FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 10.0 };
/// Its length.
const TOP_FRONT_LENGTH: f64 = 40.0;

/// THE ARROW OF THE POINT SET ALONG AN EDGE STANDS AT IT AND MOVES ITS SHARE: the fillet taken, the top front edge of
/// the block clicked, "Add a point" pressed and the middle of the edge clicked - the arrow stands there (its share 0.5)
/// along it;
/// dragged 40 points the way it points, the share grows by the millimetres the drag covers over the edge's 40, between
/// 0.5 and 1, never by the millimetres themselves.
#[test]
fn the_arrow_of_the_point_set_along_an_edge_stands_at_it_and_a_drag_moves_its_share() {
    let mut driver = start("point-arrow");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    for aim in [Aim::Edge(TOP_FRONT), Aim::Press(PressKey::of(code!("add-point"))), Aim::Edge(TOP_FRONT)] {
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

/// THE ARROW OF THE SECOND POINT MOVES THE SECOND POINT'S SHARE ALONE: "Add a point" pressed, the top front edge clicked
/// at its middle and a quarter along - an arrow stands at each point; the second's dragged 40 points the way it points,
/// the second share grows past 0.25 and the first stays at 0.5.
#[test]
fn the_arrow_of_the_second_point_moves_the_second_points_share_alone() {
    let mut driver = start("point-arrow-second");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    let add = Aim::Press(PressKey::of(code!("add-point")));
    for aim in [Aim::Edge(TOP_FRONT), add, Aim::Edge(TOP_FRONT), Aim::Edge(QUARTER)] {
        driver.click_aim(&aim).expect("clicked");
        driver.settle().expect("settled");
    }
    let key = FieldKey::of(code!("point-share"));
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
        // taken past the gap at its own foot (16 points), where the first arrow, at the middle of the edge, still
        // stands in the gap at its foot
        from: from + way * 20.0,
        to: from + way * 60.0,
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

/// What the fillet in hand holds: the edges picked, the points put and the shares of the first two.
struct Held {
    picked: usize,
    put: usize,
    shares: Vec<Option<String>>,
}

/// A CLICK ON AN EDGE WITH "ADD A POINT" PRESSED PUTS A POINT WHERE IT LANDS: the fillet taken, "Add a point" pressed
/// with nothing picked, the top front edge clicked a quarter along and three quarters along - the edge is picked once,
/// two points stand on it at the shares 0.25 and 0.75; "Add a point" pressed again, a click on the top back edge picks
/// that edge and puts no point.
#[test]
fn a_click_on_an_edge_with_add_a_point_pressed_puts_a_point_where_it_lands() {
    let mut driver = start("point-by-click");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    let add = Aim::Press(PressKey::of(code!("add-point")));
    let three_quarters = Point3 { x: 30.0, y: 0.0, z: 10.0 };
    let top_back = Point3 { x: 20.0, y: 30.0, z: 10.0 };
    for aim in [add.clone(), Aim::Edge(QUARTER), Aim::Edge(three_quarters), add, Aim::Edge(top_back)] {
        driver.click_aim(&aim).expect("clicked");
        driver.settle().expect("settled");
    }
    let edges = qymcad_tool::SlotKey::of(code!("edges"));
    let points = qymcad_tool::SlotKey::of(code!("points"));
    let share = FieldKey::of(code!("point-share"));
    let read = driver.harness().held(|tool| Held {
        picked: tool.state.values(&edges).len(),
        put: tool.state.values(&points).len(),
        shares: (0..2).map(|item| tool.state.item_entry(&share, item).map(|e| e.text.clone())).collect(),
    });
    driver.quit();
    let Some(Held { picked, put, shares }) = read else { panic!("the fillet is not in hand") };
    let near = |text: &Option<String>, want: f64| {
        text.as_deref().and_then(|t| t.parse::<f64>().ok()).is_some_and(|v| (v - want).abs() < 0.01)
    };
    assert!(
        picked == 2
            && put == 2
            && shares.first().is_some_and(|s| near(s, 0.25))
            && shares.get(1).is_some_and(|s| near(s, 0.75)),
        "{picked} edges picked, {put} points, shares {shares:?}: not 2, 2, 0.25 and 0.75"
    );
}

/// THE ARROW OF THE END AN EDGE COUNTS FROM, CLICKED, COUNTS FROM THE OTHER END AND KEEPS THE POINT WHERE IT STANDS:
/// "Add a point" pressed and the top front edge clicked a quarter along - an arrow stands at the end the share counts
/// from; clicked at its tip, the share reads three quarters and the point's arrow still stands a quarter
/// along; the arrow of the end now stands at the other end.
#[test]
fn the_arrow_of_the_counting_end_clicked_counts_from_the_other_end_and_keeps_the_point() {
    let mut driver = start("count-end");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    for aim in [Aim::Press(PressKey::of(code!("add-point"))), Aim::Edge(QUARTER)] {
        driver.click_aim(&aim).expect("clicked");
        driver.settle().expect("settled");
    }
    let end_arrow = |driver: &qymcad_harness::Driver| {
        driver
            .harness()
            .held(|tool| tool.derived.handles.iter().find(|h| h.handle.as_str() == "count-end").cloned())
            .flatten()
    };
    let Some(before) = end_arrow(&driver) else {
        driver.quit();
        panic!("no arrow of the counting end is laid");
    };
    let tip = crate::laid_handles(&mut driver).and_then(|handles| crate::tip_on_screen(&handles, "count-end"));
    driver.click(qymcad_ui::pos_of(tip.expect("the tip of the arrow is laid"))).expect("the arrow clicked");
    driver.settle().expect("settled");
    let share = crate::item_number(&driver, &FieldKey::of(code!("point-share")), 0);
    let point = driver
        .harness()
        .held(|tool| tool.derived.handles.iter().find(|h| h.handle.as_str() == "point-arrow").map(|h| h.at))
        .flatten();
    let after = end_arrow(&driver);
    driver.quit();
    assert!(
        share.is_some_and(|s| (s - 0.75).abs() < 0.01)
            && point.is_some_and(|p| p.distance(QUARTER) < 0.05)
            && after.as_ref().is_some_and(|a| a.at.distance(before.at) > 30.0),
        "the share reads {share:?}, the point stands {point:?}, the end's arrow {before:?} -> {after:?}"
    );
    // the arrow stands at an end of the edge, out of it: at x = 0 or 40, pointing away from the middle
    let out_of_an_end = |arrow: &qymcad_tool::HandlePlace| {
        let at_an_end = (arrow.at.x.abs() < 1e-6 || (arrow.at.x - 40.0).abs() < 1e-6) && arrow.at.z > 10.0 - 1e-6;
        at_an_end && arrow.dir.get().x * (arrow.at.x - 20.0) > 0.0
    };
    assert!(
        out_of_an_end(&before) && after.as_ref().is_some_and(out_of_an_end),
        "the end's arrow stands {before:?} -> {after:?}, not out of an end of the edge"
    );
}

/// THE ARROW OF THE COUNTING END IS CLICKED WHERE THE ARROW OF A RADIUS STANDS AT THE SAME VERTEX: a point put a
/// quarter along the top front edge and its start vertex (0, 0, 10) given a radius of its own - the arrow of that
/// radius stands at the vertex as the arrow of the end does; a click on the tip of the end's arrow counts the
/// share from the other end all the same: a click takes the nearest handle only clicked, whatever handle that drags
/// stands as near.
#[test]
fn the_arrow_of_the_counting_end_is_clicked_where_the_arrow_of_a_radius_stands_at_the_same_vertex() {
    let mut driver = start("count-end-at-a-radius");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    let add = Aim::Press(PressKey::of(code!("add-point")));
    for aim in [add.clone(), Aim::Edge(QUARTER), add, Aim::Vertex(Point3 { x: 0.0, y: 0.0, z: 10.0 })] {
        driver.click_aim(&aim).expect("clicked");
        driver.settle().expect("settled");
    }
    let arrow = driver
        .harness()
        .held(|tool| tool.derived.handles.iter().find(|h| h.handle.as_str() == "count-end").cloned())
        .flatten();
    let radius_at_vertex = driver
        .harness()
        .held(|tool| tool.derived.handles.iter().any(|h| h.handle.as_str() == "vertex-radius-arrow"))
        .unwrap_or(false);
    if arrow.is_none() || !radius_at_vertex {
        driver.quit();
        panic!("no arrow of the end, or none of a radius at the vertex: {radius_at_vertex}");
    }
    let tip = crate::laid_handles(&mut driver).and_then(|handles| crate::tip_on_screen(&handles, "count-end"));
    driver.click(qymcad_ui::pos_of(tip.expect("the tip of the arrow is laid"))).expect("the arrow clicked");
    driver.settle().expect("settled");
    let share = crate::item_number(&driver, &FieldKey::of(code!("point-share")), 0);
    driver.quit();
    assert!(share.is_some_and(|s| (s - 0.75).abs() < 0.01), "the share reads {share:?}, not 0.75");
}

/// THE CROSS OF THE ROW OF A POINT TAKES THAT POINT OUT AND THE NEXT KEEPS ITS SHARE: "Add a point" pressed and the top
/// front edge clicked a quarter and three quarters along - the bar shows "Point 1" and "Point 2"; the cross after
/// "Point 1" pressed, one point is left and its share is the three quarters the second had, the edge still picked;
/// the arrow of its radius, dragged, moves its radius - the point left is the first, whose numbers are the fields.
#[test]
fn the_cross_of_the_row_of_a_point_takes_that_point_out_and_the_next_keeps_its_share() {
    let mut driver = start("point-row-cross");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    let add = Aim::Press(PressKey::of(code!("add-point")));
    let three_quarters = Point3 { x: 30.0, y: 0.0, z: 10.0 };
    for aim in [add.clone(), Aim::Edge(QUARTER), Aim::Edge(three_quarters), add] {
        driver.click_aim(&aim).expect("clicked");
        driver.settle().expect("settled");
    }
    let row = driver.harness().say(
        &qymcad_phrase::Phrase::new(qymcad_phrase::key!("cmd-point-row")).with("n", qymcad_phrase::Arg::count(1_usize)),
    );
    let Some(cross) = driver.slot_reset(&row) else {
        driver.quit();
        panic!("no cross after the row {row:?} on the bar");
    };
    driver.click(cross.center()).expect("the cross pressed");
    driver.settle().expect("settled");
    // the point left is the first now: its radius arrow moves its radius
    let radius = FieldKey::of(code!("point-radius"));
    let radius_before = crate::item_number(&driver, &radius, 0);
    let moved = crate::part_radius_arrow::arrow_of(&driver, "point-radius-arrow", HandleItem::Item { at: 0 })
        .map(|arrow| crate::part_radius_arrow::drag_along(&mut driver, &arrow));
    let radius_after = crate::item_number(&driver, &radius, 0);
    let edges = qymcad_tool::SlotKey::of(code!("edges"));
    let points = qymcad_tool::SlotKey::of(code!("points"));
    let share = FieldKey::of(code!("point-share"));
    let read = driver.harness().held(|tool| Held {
        picked: tool.state.values(&edges).len(),
        put: tool.state.values(&points).len(),
        shares: vec![tool.state.item_entry(&share, 0).map(|e| e.text.clone())],
    });
    driver.quit();
    let Some(Held { picked, put, shares }) = read else { panic!("the fillet is not in hand") };
    let left = shares.first().cloned().flatten().and_then(|t| t.parse::<f64>().ok());
    assert!(
        picked == 1 && put == 1 && left.is_some_and(|v| (v - 0.75).abs() < 0.01),
        "{picked} edges picked, {put} points, the share left {left:?}: not 1, 1 and 0.75"
    );
    let want = radius_before.and_then(|r| moved.map(|m| r + m));
    assert!(
        radius_after.is_some_and(|r| want.is_some_and(|w| (r - w).abs() < 0.1)),
        "the arrow of the point left dragged {moved:?} mm, its radius went {radius_before:?} -> {radius_after:?}"
    );
}
