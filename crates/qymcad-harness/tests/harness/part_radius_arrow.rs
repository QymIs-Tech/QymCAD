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
pub(crate) fn arrow_of(
    driver: &Driver,
    handle: &str,
    item: qymcad_tool::HandleItem,
) -> Option<qymcad_tool::HandlePlace> {
    driver
        .harness()
        .held(|tool| tool.derived.handles.iter().find(|h| h.handle.as_str() == handle && h.item == item).cloned())
        .flatten()
}

/// A drag of 40 points along the arrow `arrow` on the screen, from 30 points past its foot; the millimetres it
/// covers there.
pub(crate) fn drag_along(driver: &mut Driver, arrow: &qymcad_tool::HandlePlace) -> f64 {
    drag_by(driver, arrow, Drag { points: 40.0, steps: 8 })
}

/// How far a drag goes along an arrow on the screen, points, and in how many frames.
#[derive(Clone, Copy)]
pub(crate) struct Drag {
    pub(crate) points: f32,
    pub(crate) steps: u32,
}

/// A drag of `drag` along the arrow `arrow` on the screen, from 30 points past its foot; the millimetres it covers
/// there.
pub(crate) fn drag_by(driver: &mut Driver, arrow: &qymcad_tool::HandlePlace, drag: Drag) -> f64 {
    let from = driver.on_screen(arrow.at).expect("the arrow is seen");
    let ahead = driver.on_screen(arrow.at + arrow.dir.get()).expect("the arrow is seen");
    let per_mm = (ahead - from).length();
    let way = (ahead - from).normalized();
    let path = qymcad_harness::DragPath {
        from: from + way * 30.0,
        to: from + way * (30.0 + drag.points),
        button: qymcad_harness::Button::Primary,
        steps: Some(drag.steps),
    };
    driver.drag(&path).expect("the arrow dragged");
    f64::from(drag.points) / f64::from(per_mm)
}

/// An arrow out of the corner of the top front edge of the block: the tool taken and the edge picked, the arrow
/// `handle` stands at the middle of the edge along the bisector of the top and the front; dragged 40 points the way it
/// points, the field `field` grows by `per` times the millimetres the drag covers, written with no more decimals than
/// a length is shown with.
struct CornerArrow {
    start: &'static str,
    tool: qymcad_tool::Code,
    handle: &'static str,
    field: qymcad_tool::Code,
    per: f64,
}

/// The drag of the arrow of `case` checked as [`CornerArrow`] says.
fn corner_arrow_moves_its_field(case: &CornerArrow) {
    let mut driver = start(case.start);
    Fixture::Block.build(&mut driver).expect("the block");
    let tool = driver.tool("part", case.tool.clone()).expect("the tool");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the edge");
    driver.settle().expect("settled");
    let field = FieldKey::of(case.field.clone());
    let before = crate::item_number(&driver, &field, 0);
    let arrow = arrow_of(&driver, case.handle, qymcad_tool::HandleItem::Whole);
    let bisector = std::f64::consts::FRAC_1_SQRT_2;
    let Some(arrow) = arrow.clone().filter(|a| {
        a.at.distance(TOP_FRONT) < 1e-6
            && (a.dir.get().y + bisector).abs() < 1e-3
            && (a.dir.get().z - bisector).abs() < 1e-3
    }) else {
        driver.quit();
        panic!("the arrow {} stands {arrow:?}, not at the middle of the edge out of the corner", case.handle);
    };
    let mm = drag_along(&mut driver, &arrow);
    let after = crate::item_number(&driver, &field, 0);
    let text = driver.harness().held(|tool| tool.state.item_entry(&field, 0).map(|entry| entry.text.clone())).flatten();
    driver.quit();
    let want = before.map(|v| v + case.per * mm);
    assert!(
        after.is_some_and(|a| want.is_some_and(|w| (a - w).abs() < 0.1)),
        "dragged {mm} mm, {} went {before:?} -> {after:?}, not {want:?}",
        case.handle
    );
    // the number dragged in is rounded as a length is shown: two decimals as the program opens
    let decimals = text.as_deref().and_then(|t| t.split_once('.')).map_or(0, |(_, after)| after.len());
    assert!(decimals <= 2, "{} wrote {text:?} into its field: more decimals than a length is shown with", case.handle);
}

/// THE ARROW OF THE RADIUS OF A FILLET STANDS OUT OF THE CORNER AND MOVES THE RADIUS: the fillet taken, the top front
/// edge of the block picked - the arrow stands at the middle of the edge, pointing up and out of the front (the
/// bisector of the top and the front); dragged 40 points the way it points, the radius grows by the millimetres the
/// drag covers.
#[test]
fn the_arrow_of_the_radius_of_a_fillet_stands_out_of_the_corner_and_a_drag_moves_the_radius() {
    corner_arrow_moves_its_field(&CornerArrow {
        start: "radius-arrow",
        tool: code!("fillet"),
        handle: "radius-arrow",
        field: code!("radius"),
        per: 1.0,
    });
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

/// One end of a span of an edge: the arrow that drives it, the field it moves, the other end's field, where the arrow
/// stands and the way it points along the edge, the share it starts at and the way a drag along it moves the share.
struct SpanEnd {
    arrow: &'static str,
    field: qymcad_tool::Code,
    other: qymcad_tool::Code,
    at: Point3,
    way: f64,
    share: f64,
}

/// The two ends of the span of the top front edge of the block (40 long), as "Span of the edge" lays it: from a
/// quarter to three quarters along.
fn span_ends() -> [SpanEnd; 2] {
    [
        SpanEnd {
            arrow: "span-start-arrow",
            field: code!("span-start"),
            other: code!("span-end"),
            at: Point3 { x: 10.0, y: 0.0, z: 10.0 },
            way: -1.0,
            share: 0.25,
        },
        SpanEnd {
            arrow: "span-end-arrow",
            field: code!("span-end"),
            other: code!("span-start"),
            at: Point3 { x: 30.0, y: 0.0, z: 10.0 },
            way: 1.0,
            share: 0.75,
        },
    ]
}

/// THE ARROW OF EACH END OF A SPAN POINTS OUT OF IT AND A DRAG MOVES THAT END ALONE: the top front edge of the block
/// (40 long) picked, "Span of the edge" ticked - the arrow of the start stands a quarter along (x = 10) pointing back
/// along the edge (-X), the arrow of the end three quarters along (x = 30) pointing on (+X); dragged 12 points the way
/// it points, its share moves out by the millimetres the drag covers over 40, the share of the other end stays.
#[test]
fn the_arrow_of_each_end_of_a_span_points_out_of_it_and_a_drag_moves_that_end_alone() {
    let mut faults = Vec::new();
    for end in span_ends() {
        let mut driver = start(&format!("span-arrow-{}", end.arrow));
        Fixture::Block.build(&mut driver).expect("the block");
        let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
        driver.take(&fillet).expect("taken");
        driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the edge");
        driver.set_switch(&SwitchIs { key: SwitchKey::of(code!("span")), is: Lit::On }).expect("Span ticked");
        driver.settle().expect("settled");
        let own = FieldKey::of(end.field.clone());
        let other = FieldKey::of(end.other.clone());
        let other_before = crate::item_number(&driver, &other, 0);
        let arrow = arrow_of(&driver, end.arrow, qymcad_tool::HandleItem::Whole);
        let Some(arrow) =
            arrow.clone().filter(|a| a.at.distance(end.at) < 1e-6 && (a.dir.get().x - end.way).abs() < 1e-9)
        else {
            driver.quit();
            faults.push(format!("{}: stands {arrow:?}, not at {:?} pointing {}", end.arrow, end.at, end.way));
            continue;
        };
        // a short drag: the end stays inside its edge, where the share moves in proportion
        let mm = drag_by(&mut driver, &arrow, Drag { points: 12.0, steps: 4 });
        let after = crate::item_number(&driver, &own, 0);
        let other_after = crate::item_number(&driver, &other, 0);
        driver.quit();
        let want = end.share + end.way * mm / 40.0;
        if !after.is_some_and(|s| (s - want).abs() < 0.01) || other_after != other_before {
            faults.push(format!(
                "{}: dragged {mm} mm, reads {after:?}, not {want}; the other {other_before:?} -> {other_after:?}",
                end.arrow
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// EACH EDGE WITH ITS OWN SPAN MOVES ITS OWN ARROW AND LEAVES THE OTHER EDGE BE: the top front and the top back edges
/// of the block picked, "Span of the edge" and "Span per edge" ticked; the arrow of the end of the own span of the
/// back (the second value) dragged 12 points on moves the end of the back alone, the span of the front stays.
#[test]
fn each_edge_with_its_own_span_moves_its_own_arrow_and_leaves_the_other_edge_be() {
    let mut driver = start("span-arrow-per-edge");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the front");
    driver.click_aim(&Aim::Edge(TOP_BACK)).expect("the back");
    driver.set_switch(&SwitchIs { key: SwitchKey::of(code!("span")), is: Lit::On }).expect("Span ticked");
    let per_edge = SwitchIs { key: SwitchKey::of(code!("span-per-edge")), is: Lit::On };
    driver.set_switch(&per_edge).expect("Span per edge ticked");
    driver.settle().expect("settled");
    let end = FieldKey::of(code!("edge-span-end"));
    let start = FieldKey::of(code!("edge-span-start"));
    let front_before = [crate::item_number(&driver, &start, 0), crate::item_number(&driver, &end, 0)];
    let back_before = crate::item_number(&driver, &end, 1);
    let Some(arrow) = arrow_of(&driver, "edge-span-end-arrow", qymcad_tool::HandleItem::Item { at: 1 }) else {
        driver.quit();
        panic!("no arrow of the end of the span of the back");
    };
    drag_by(&mut driver, &arrow, Drag { points: 12.0, steps: 4 });
    let front_after = [crate::item_number(&driver, &start, 0), crate::item_number(&driver, &end, 0)];
    let back_after = crate::item_number(&driver, &end, 1);
    driver.quit();
    assert!(
        front_after == front_before && back_after != back_before,
        "the front {front_before:?} -> {front_after:?}, the back's end {back_before:?} -> {back_after:?}"
    );
}

/// A SHARE DRAGGED PAST THE START OF ITS EDGE STOPS THERE: the arrow of the start of a span of the top front edge of
/// the block (its start a quarter along, 10 mm in) dragged back 60 points - past the start of the edge - leaves the
/// start at the very start of the edge, 0, not below it.
#[test]
fn a_share_dragged_past_the_start_of_its_edge_stops_at_the_least_the_field_takes() {
    let mut driver = start("span-arrow-past");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the edge");
    driver.set_switch(&SwitchIs { key: SwitchKey::of(code!("span")), is: Lit::On }).expect("Span of the edge ticked");
    driver.settle().expect("settled");
    let start_key = FieldKey::of(code!("span-start"));
    let Some(arrow) = arrow_of(&driver, "span-start-arrow", qymcad_tool::HandleItem::Whole) else {
        driver.quit();
        panic!("no arrow of the start of the span");
    };
    let mm = drag_by(&mut driver, &arrow, Drag { points: 60.0, steps: 6 });
    let start_after = crate::item_number(&driver, &start_key, 0);
    driver.quit();
    // past the edge's start by far: 0.25 less the share dragged is below zero
    assert!(0.25 - mm / 40.0 < -0.05, "the drag of {mm} mm did not reach past the start");
    // the least share a span takes is the very start of the edge
    assert!(
        start_after.is_some_and(|s| s.abs() < 1e-9),
        "dragged past the start, the start reads {start_after:?}, not the very start 0"
    );
}

/// A tool that blends a span of an edge, and the kind of node it makes.
struct Blending {
    code: qymcad_tool::Code,
    node: qymcad_doc::FeatureCode,
}

/// The start and the end of a span as typed, in per cent.
#[derive(Clone, Copy)]
struct TypedSpan {
    from: &'static str,
    to: &'static str,
}

/// A SPAN OF AN EDGE IS TYPED IN PER CENT FROM THE VERY START TO THE VERY END, ROUNDED OR BEVELLED: the fillet and the
/// chamfer of the top front edge of the block, their span ticked, its start typed 0 and its end 50, then its start 50
/// and its end 100 - each typed number is taken as per cent (the field reads 0, 50, 100 back), and the blend of half
/// the edge from either vertex builds. Reported behaviour: the field of the span said 0.1 .. 0.99 and refused whatever
/// was typed; the chamfer had no span.
#[test]
fn a_span_of_an_edge_is_typed_in_per_cent_from_the_very_start_to_the_very_end_rounded_or_bevelled() {
    let mut faults = Vec::new();
    let tools = [
        Blending { code: code!("fillet"), node: qymcad_doc::FeatureCode::Fillet },
        Blending { code: code!("chamfer"), node: qymcad_doc::FeatureCode::Chamfer },
    ];
    let spans = [TypedSpan { from: "0", to: "50" }, TypedSpan { from: "50", to: "100" }];
    for blending in &tools {
        for &TypedSpan { from, to } in &spans {
            let mut driver = start(&format!("span-typed-{}-{from}-{to}", blending.code.as_str()));
            Fixture::Block.build(&mut driver).expect("the block");
            let tool = driver.tool("part", blending.code.clone()).expect("the tool");
            driver.take(&tool).expect("taken");
            driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the edge");
            driver
                .set_switch(&SwitchIs { key: SwitchKey::of(code!("span")), is: Lit::On })
                .expect("Span of the edge ticked");
            driver.settle().expect("settled");
            let start_key = FieldKey::of(code!("span-start"));
            let end_key = FieldKey::of(code!("span-end"));
            let typed = driver.type_field(&end_key, to).and_then(|()| driver.type_field(&start_key, from));
            driver.settle().expect("settled");
            let start_read = crate::item_number(&driver, &start_key, 0);
            let end_read = crate::item_number(&driver, &end_key, 0);
            driver.enter().expect("Enter");
            driver.settle().expect("settled");
            let built = crate::part_view::outcome_of(&mut driver, blending.node);
            driver.quit();
            // a number typed is per cent: 50 reads back as the share 0.5
            let as_typed = |got: Option<f64>, text: &str| {
                got.is_some_and(|got| text.parse::<f64>().is_ok_and(|per_cent| (got - per_cent / 100.0).abs() < 1e-9))
            };
            let same = as_typed(start_read, from) && as_typed(end_read, to);
            if typed.is_err() || !same || built != Some(qymcad_rebuild::NodeOutcome::Built) {
                faults.push(format!(
                    "{:?} {from} .. {to}: typed {typed:?}, read {start_read:?} .. {end_read:?}, built {built:?}",
                    blending.node
                ));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A DRAG OF A HANDLE COUNTS FROM WHERE THE BUTTON WENT DOWN, in steps of any size: the arrow of the radius of a
/// fillet dragged 40 points in 40, 13, 8 and 2 frames - steps of 1 to 20 points, under and over the distance that
/// makes a press a drag (6 points) - moves the radius by the same millimetres, those the whole drag covers. Reported
/// behaviour: counted from the last frame, the steps before a press is a drag are lost, and a drag in steps of 5 moves
/// its handle 35 points of 40.
#[test]
fn a_drag_of_a_handle_counts_from_where_the_button_went_down_in_steps_of_any_size() {
    let mut moved = Vec::new();
    for steps in [40, 13, 8, 2] {
        let mut driver = start("drag-steps");
        Fixture::Block.build(&mut driver).expect("the block");
        let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
        driver.take(&fillet).expect("taken");
        driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the edge");
        driver.settle().expect("settled");
        let radius = FieldKey::of(code!("radius"));
        let before = crate::item_number(&driver, &radius, 0);
        let Some(arrow) = arrow_of(&driver, "radius-arrow", qymcad_tool::HandleItem::Whole) else {
            driver.quit();
            panic!("no arrow of the radius is laid");
        };
        let mm = drag_by(&mut driver, &arrow, Drag { points: 40.0, steps });
        let after = crate::item_number(&driver, &radius, 0);
        driver.quit();
        moved.push(format!("{steps} frames: {before:?} -> {after:?}, {mm} mm"));
        let right = before.and_then(|b| after.map(|a| ((a - b) - mm).abs() < 0.02)).unwrap_or(false);
        assert!(right, "{moved:#?}");
    }
}

/// THE ARROW OF THE RADIUS AT A VERTEX STANDS AT THE END OF ITS EDGE AND MOVES THAT RADIUS ALONE: the top front edge of
/// the block picked, then its right end (40, 0, 10) clicked - the vertex's arrow stands at that end, out of the corner
/// of the edge; dragged 40 points the way it points, the radius at the vertex grows by the millimetres the drag covers
/// and the fillet's radius stays.
#[test]
fn the_arrow_of_the_radius_at_a_vertex_stands_at_its_end_of_the_edge_and_moves_that_radius_alone() {
    let corner = Point3 { x: 40.0, y: 0.0, z: 10.0 };
    let mut driver = start("radius-arrow-vertex");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the edge");
    driver.settle().expect("settled");
    driver.calm_frames();
    driver.click_aim(&Aim::Vertex(corner)).expect("the corner");
    driver.settle().expect("settled");
    let radius = FieldKey::of(code!("radius"));
    let at_vertex = FieldKey::of(code!("vertex-radius"));
    let whole_before = crate::item_number(&driver, &radius, 0);
    let before = crate::item_number(&driver, &at_vertex, 0);
    let arrow = arrow_of(&driver, "vertex-radius-arrow", qymcad_tool::HandleItem::Item { at: 0 });
    let Some(arrow) = arrow.clone().filter(|a| a.at.distance(corner) < 1e-6) else {
        driver.quit();
        panic!("the arrow of the vertex stands {arrow:?}, not at the corner {corner:?}");
    };
    let mm = drag_along(&mut driver, &arrow);
    let after = crate::item_number(&driver, &at_vertex, 0);
    let whole = crate::item_number(&driver, &radius, 0);
    driver.quit();
    let want = before.map(|r| r + mm);
    assert_eq!(whole, whole_before, "the fillet's radius moved with the vertex's arrow");
    assert!(
        after.is_some_and(|a| want.is_some_and(|w| (a - w).abs() < 0.1)),
        "dragged {mm} mm, the vertex's radius went {before:?} -> {after:?}, not {want:?}"
    );
}

/// THE ARROW OF THE LEG OF A CHAMFER STANDS OUT OF THE CORNER AND A DRAG MOVES THE LEG BY SQRT 2 OF IT: the chamfer
/// taken, the top front edge of the block picked - the arrow stands at the middle of the edge along the bisector of
/// the top and the front; dragged 40 points the way it points, the leg grows by sqrt 2 times the millimetres the drag
/// covers, the bevel's middle moving as far as the pointer.
#[test]
fn the_arrow_of_the_leg_of_a_chamfer_stands_out_of_the_corner_and_a_drag_moves_the_leg_by_sqrt_2_of_it() {
    corner_arrow_moves_its_field(&CornerArrow {
        start: "leg-arrow",
        tool: code!("chamfer"),
        handle: "leg-arrow",
        field: code!("leg"),
        per: std::f64::consts::SQRT_2,
    });
}

/// THE ARROW OF THE END A SPAN COUNTS FROM, CLICKED, COUNTS THE SPAN FROM THE OTHER END, rounded or bevelled: the
/// fillet and the chamfer of the top front edge of the block, their span ticked and typed 10 .. 30 per cent - the arrow
/// of the start of the span stands on one half of the edge; the arrow of the counting end clicked at its tip, it stands
/// on the other half, and the blend builds. Reported behaviour: the chamfer had no arrow of the counting end, its span
/// counted from the first vertex alone.
#[test]
fn the_arrow_of_the_counting_end_clicked_counts_the_span_from_the_other_end_rounded_or_bevelled() {
    let mut faults = Vec::new();
    let tools = [
        Blending { code: code!("fillet"), node: qymcad_doc::FeatureCode::Fillet },
        Blending { code: code!("chamfer"), node: qymcad_doc::FeatureCode::Chamfer },
    ];
    for blending in &tools {
        let mut driver = start(&format!("span-count-end-{}", blending.code.as_str()));
        Fixture::Block.build(&mut driver).expect("the block");
        let tool = driver.tool("part", blending.code.clone()).expect("the tool");
        driver.take(&tool).expect("taken");
        driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the edge");
        driver
            .set_switch(&SwitchIs { key: SwitchKey::of(code!("span")), is: Lit::On })
            .expect("Span of the edge ticked");
        driver.settle().expect("settled");
        let typed = driver
            .type_field(&FieldKey::of(code!("span-end")), "30")
            .and_then(|()| driver.type_field(&FieldKey::of(code!("span-start")), "10"));
        driver.settle().expect("settled");
        let start_arrow = |driver: &Driver| {
            driver
                .harness()
                .held(|tool| {
                    tool.derived.handles.iter().find(|h| h.handle.as_str() == "span-start-arrow").map(|h| h.at)
                })
                .flatten()
        };
        let before = start_arrow(&driver);
        let tip = crate::laid_handles(&mut driver).and_then(|handles| crate::tip_on_screen(&handles, "count-end"));
        let clicked = tip.map(|tip| driver.click(qymcad_ui::pos_of(tip)));
        driver.settle().expect("settled");
        let after = start_arrow(&driver);
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let built = crate::part_view::outcome_of(&mut driver, blending.node);
        driver.quit();
        // the edge runs x 0 .. 40: the start of the span 10 per cent from one end stands on the other half once turned
        let halves = before.is_some_and(|b| after.is_some_and(|a| (b.x - 20.0) * (a.x - 20.0) < 0.0));
        if typed.is_err() || clicked.is_none() || !halves || built != Some(qymcad_rebuild::NodeOutcome::Built) {
            faults.push(format!(
                "{:?}: typed {typed:?}, the end's arrow clicked {clicked:?}, the span's start {before:?} -> {after:?}, \
                 built {built:?}",
                blending.node
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
