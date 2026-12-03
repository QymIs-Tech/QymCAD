//! The edges a frame draws stay within the budget of segments, a picked edge is always drawn, and a light body draws
//! every edge.

use qymcad_doc::{Combine, FeatureKind, PrimitiveFeature, PrimitiveShape, Target, Value};
use qymcad_math::{Placement, Vec3};
use qymcad_scene::{EdgeKey, Emphasis, SceneCache, SceneEdge, SegmentBudget, edge_budget};

use crate::kit::{Bench, ViewAsk};

/// A block of 20 x 20 x 10 mm with a shaft of radius 3 and 20 long standing through it: straight edges of one segment
/// and round ones of many.
pub(crate) fn block_and_shaft(bench: &mut Bench) {
    let _block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let lit = Value::literal;
    let _shaft = bench.feature(FeatureKind::Primitive(PrimitiveFeature {
        shape: PrimitiveShape::Cylinder { radius: lit(3.0), height: lit(20.0) },
        placement: Placement::IDENTITY,
        combine: Combine::Add(Target::PartBody),
    }));
}

/// Which edges a row picks.
#[derive(Clone, Copy, Debug)]
enum Picks {
    /// None.
    None,
    /// The first edge of the scene.
    First,
    /// The last edge of the scene.
    Last,
    /// The edge of the most segments.
    Longest,
    /// The first and the last.
    Ends,
}

/// The keys `picks` names among `edges`.
fn picked(edges: &[SceneEdge], picks: Picks) -> Vec<EdgeKey> {
    let first = edges.first().map(SceneEdge::key);
    let last = edges.last().map(SceneEdge::key);
    let longest = edges.iter().max_by_key(|e| e.segments()).map(SceneEdge::key);
    match picks {
        Picks::None => Vec::new(),
        Picks::First => first.into_iter().collect(),
        Picks::Last => last.into_iter().collect(),
        Picks::Longest => longest.into_iter().collect(),
        Picks::Ends => first.into_iter().chain(last).collect(),
    }
}

/// The released check laid 267 000 edges by hand; a scene of a body holds the edges the kernel made, so the budget is
/// taken small instead of the edges many.
#[test]
fn the_edges_drawn_stay_within_the_budget_and_every_picked_one_is_drawn() {
    let mut bench = Bench::new("edge-budget");
    block_and_shaft(&mut bench);
    let scene = bench.scene(&ViewAsk::default(), &mut SceneCache::default());
    let edges: Vec<SceneEdge> = scene.edges().collect();
    let total: usize = edges.iter().map(SceneEdge::segments).sum();
    let mut failures = Vec::new();
    // the 12 of the block, the shaft's rim on the top of the block and its top; its foot merged into the bottom and
    // its seam is no edge
    if edges.len() != 14 || edges.iter().all(|e| e.segments() <= 1) {
        failures.push(format!("setup: {} edges, wanted 14 of more than one segment", edges.len()));
    }
    let all = u32::try_from(total).expect("a count of segments") + 1;
    for picks in [Picks::None, Picks::First, Picks::Last, Picks::Longest, Picks::Ends] {
        let keys = picked(&edges, picks);
        for budget in 0..=all {
            let draw = edge_budget(&scene, &keys, SegmentBudget { segments: budget });
            let at = format!("{picks:?}, budget {budget}");
            let picked_drawn: Vec<EdgeKey> =
                draw.edges.iter().take_while(|d| d.emphasis == Emphasis::Picked).map(|d| d.edge.key()).collect();
            if keys.iter().any(|k| !picked_drawn.contains(k))
                || draw.edges.iter().filter(|d| d.emphasis == Emphasis::Picked).count() != picked_drawn.len()
            {
                failures.push(format!("{at}: the picked edges are not all drawn first"));
            }
            let counted: usize = draw.edges.iter().map(|d| d.edge.segments()).sum();
            if u32::try_from(counted).ok() != Some(draw.segments) {
                failures.push(format!("{at}: {} segments said, {counted} drawn", draw.segments));
            }
            let idle: Vec<EdgeKey> =
                draw.edges.iter().filter(|d| d.emphasis == Emphasis::Idle).map(|d| d.edge.key()).collect();
            if !idle.is_empty() && draw.segments > budget {
                failures.push(format!("{at}: {} segments drawn over the budget", draw.segments));
            }
            let rest: Vec<EdgeKey> = edges.iter().map(SceneEdge::key).filter(|k| !keys.contains(k)).collect();
            if rest.get(..idle.len()) != Some(idle.as_slice()) {
                failures.push(format!("{at}: the edges not picked are not drawn in the order of the scene"));
            }
            let left = usize::try_from(draw.left_out).unwrap_or(usize::MAX);
            if draw.edges.len().saturating_add(left) != edges.len() {
                failures.push(format!("{at}: {} drawn and {left} left out of {}", draw.edges.len(), edges.len()));
            }
        }
    }
    let first: Vec<&String> = failures.iter().take(20).collect();
    assert!(failures.is_empty(), "{} faults, the first: {first:#?}", failures.len());
}

#[test]
fn a_light_body_draws_every_edge_under_the_budget_of_a_frame() {
    let mut bench = Bench::new("edge-budget-light");
    block_and_shaft(&mut bench);
    let scene = bench.scene(&ViewAsk::default(), &mut SceneCache::default());
    let draw = edge_budget(&scene, &[], SegmentBudget::FRAME);
    assert_eq!(draw.left_out, 0, "a light body left {} edges out", draw.left_out);
    assert_eq!(draw.edges.len(), scene.edges().count(), "a light body drew not every edge");
}

/// WHILE A SKETCH IS OPEN ONLY THE EDGES ON ITS PLANE ARE DRAWN: a block of 20 x 20 x 10 standing on XY and a sketch
/// on XY opened, every edge drawn lies at z = 0, the outline of the face the sketch lies on, and some are; the sketch
/// closed, the top edges at z = 10 are drawn again. Reported behaviour: in a sketch, edges and faces not on its plane
/// were shown.
#[test]
fn while_a_sketch_is_open_only_the_edges_on_its_plane_are_drawn() {
    let mut bench = Bench::new("edges-on-the-sheet");
    let _block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let sketch = bench.sketch();
    let open = ViewAsk { editing: qymcad_scene::Editing::Sketch(sketch), ..ViewAsk::default() };
    let scene = bench.scene(&open, &mut SceneCache::default());
    let drawn = edge_budget(&scene, &[], SegmentBudget::FRAME);
    let off: usize = drawn.edges.iter().filter(|e| e.edge.points().iter().any(|p| p.z.abs() > 1e-6)).count();
    assert!(
        !drawn.edges.is_empty() && off == 0,
        "a sketch on XY open: {} edges drawn, {off} off its plane",
        drawn.edges.len()
    );
    let closed = bench.scene(&ViewAsk::default(), &mut SceneCache::default());
    let top = edge_budget(&closed, &[], SegmentBudget::FRAME)
        .edges
        .iter()
        .filter(|e| e.edge.points().iter().all(|p| (p.z - 10.0).abs() < 1e-6))
        .count();
    assert!(top > 0, "the sketch closed, no edge of the top is drawn");
}
