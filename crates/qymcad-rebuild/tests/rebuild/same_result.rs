//! The same document builds the same bodies under the same names however it is reached: on one thread or many, by a
//! straight history or a winding one, with its edits in either order, and back after an undo. The waves of a run
//! hold the nodes of its plan, side by side only where they read nothing of each other. A hole made through and back,
//! and the seams of a rod and a tube edited in either order, keep their names.

use std::collections::BTreeSet;

use qymcad_doc::{
    Combine, Extent, FeatureField, FeatureKind, FeatureValue, HoleFeature, HolePlace, HoleShape, HoleShift, Id, Node,
    PrismFeature, Target, TopoRef, Value, ValueInput, ValueKey,
};
use qymcad_kernel_port::{GeomQuality, Junction};
use qymcad_math::{Length, Placement, Point2, Vec2, Vec3};
use qymcad_rebuild::{Derived, plan};
use qymcad_session::OpOutcome;
use qymcad_threads::ThreadCount;

use crate::bench::shot::Shot;
use crate::bench::{Bench, Circle, Rect};
use crate::incremental::{Chain, chain};

/// Three parts standing 60 mm apart, each the chain of [`chain`]; the nodes of each.
fn scene(bench: &mut Bench) -> Vec<Chain> {
    let mut parts = vec![chain(bench)];
    for step in 1..3 {
        let at = Placement::shift(Vec3 { x: 60.0 * f64::from(step), y: 0.0, z: 0.0 });
        let part = bench.new_part(at);
        bench.enter(part);
        parts.push(chain(bench));
    }
    parts
}

/// The key of the extrusion distance of `node`.
fn distance(node: Id<Node>) -> ValueKey {
    ValueKey::Feature(FeatureValue { node, field: FeatureField::Distance })
}

/// Sets the distance of `node` to `mm`; it must make a step.
fn set_distance(bench: &mut Bench, node: Id<Node>, mm: Length) {
    let outcome = bench.set(distance(node), ValueInput::Literal(mm.mm));
    assert!(matches!(outcome, OpOutcome::Done { .. }), "{node:?} to {mm:?}: {outcome:?}");
}

#[test]
fn one_thread_and_many_give_the_same_derived_data() {
    let shots: Vec<Shot> = [1, 4]
        .into_iter()
        .map(|workers| {
            let mut bench = Bench::on(&format!("threads-{workers}"), ThreadCount::new(workers));
            let _scene = scene(&mut bench);
            bench.shot()
        })
        .collect();
    let differences = shots[0].differences(&shots[1]);
    assert!(differences.is_empty(), "one worker against four:\n{}", differences.join("\n"));
}

#[test]
fn the_waves_hold_the_plan_and_no_node_stands_before_what_it_reads() {
    let mut bench = Bench::new("waves");
    let parts = scene(&mut bench);
    let planned = plan(bench.session.read().head(), &Derived::empty(), GeomQuality::Normal);
    let mut failures = Vec::new();
    let in_waves: Vec<Id<Node>> = planned.waves.iter().flat_map(|w| w.nodes.iter().copied()).collect();
    let once: BTreeSet<Id<Node>> = in_waves.iter().copied().collect();
    if once.len() != in_waves.len() || once != planned.nodes.iter().copied().collect::<BTreeSet<_>>() {
        failures.push(format!("the waves {:?} against the plan {:?}", planned.waves, planned.nodes));
    }
    let wave_of = |node: Id<Node>| planned.waves.iter().position(|w| w.nodes.contains(&node));
    let blocks: BTreeSet<Option<usize>> = parts.iter().map(|p| wave_of(p.block)).collect();
    if blocks.len() != 1 || blocks.contains(&None) {
        failures.push(format!("the blocks of the three parts stand in waves {blocks:?}"));
    }
    for part in &parts {
        let links = [wave_of(part.block), wave_of(part.pocket), wave_of(part.fillet)];
        if links.iter().any(Option::is_none) || !links.windows(2).all(|w| w[0] < w[1]) {
            failures.push(format!("{part:?}: the links stand in waves {links:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_document_reached_by_another_history_builds_the_same() {
    let mut straight = Bench::new("history-straight");
    let _parts = scene(&mut straight);
    let mut winding = Bench::new("history-winding");
    let parts = scene(&mut winding);
    for part in &parts {
        set_distance(&mut winding, part.block, Length::mm(30.0));
        set_distance(&mut winding, part.pocket, Length::mm(-6.0));
        set_distance(&mut winding, part.block, Length::mm(10.0));
        set_distance(&mut winding, part.pocket, Length::mm(-3.0));
    }
    let mut failures: Vec<String> = straight.shot().differences(&winding.shot());
    let stepped = winding.shot();
    winding.session.rebuild_everything();
    winding.settle();
    failures.extend(stepped.differences(&winding.shot()).into_iter().map(|d| format!("rebuilt from nothing: {d}")));
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// An edit of the check: the node and the distance it is set to.
#[derive(Clone, Copy, Debug)]
struct Step {
    node: Id<Node>,
    to: Length,
}

#[test]
fn an_edit_undone_gives_back_every_name() {
    let mut bench = Bench::new("names-undo");
    let parts = scene(&mut bench);
    let first = &parts[0];
    let before = bench.shot();
    let steps = [
        Step { node: first.pocket, to: Length::mm(-10.0) },
        Step { node: first.block, to: Length::mm(11.0) },
        Step { node: first.block, to: Length::mm(9.0) },
        Step { node: first.pocket, to: Length::mm(-3.3) },
    ];
    let mut failures = Vec::new();
    for step in steps {
        set_distance(&mut bench, step.node, step.to);
        let _undone = bench.session.undo();
        bench.settle();
        failures.extend(before.differences(&bench.shot()).into_iter().map(|d| format!("{step:?} undone: {d}")));
    }
    set_distance(&mut bench, first.pocket, Length::mm(-10.0));
    set_distance(&mut bench, first.pocket, Length::mm(-3.0));
    failures.extend(before.differences(&bench.shot()).into_iter().map(|d| format!("through and back by edits: {d}")));
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn edits_in_either_order_give_the_same_names() {
    let orders = [[0, 1], [1, 0]];
    let shots: Vec<Shot> = orders
        .iter()
        .map(|order| {
            let mut bench = Bench::new(&format!("names-order-{}{}", order[0], order[1]));
            let parts = scene(&mut bench);
            let steps = [
                Step { node: parts[0].block, to: Length::mm(14.0) },
                Step { node: parts[0].pocket, to: Length::mm(-5.0) },
            ];
            for index in order {
                set_distance(&mut bench, steps[*index].node, steps[*index].to);
            }
            bench.shot()
        })
        .collect();
    let differences = shots[0].differences(&shots[1]);
    assert!(differences.is_empty(), "the two orders:\n{}", differences.join("\n"));
}

/// THIRTY EDITS OF +-10 % EACH UNDONE GIVE BACK EVERY NAME: the height of the first block made 10 % more and 10 %
/// less in turn, thirty times, each edit undone at once, leaves every name of every body as it was before the first.
#[test]
fn thirty_edits_each_undone_give_back_every_name() {
    let mut bench = Bench::new("names-undo-thirty");
    let parts = scene(&mut bench);
    let block = parts[0].block;
    let before = bench.shot();
    let mut failures = Vec::new();
    for turn in 0..30_u32 {
        let to = if turn % 2 == 0 { Length::mm(11.0) } else { Length::mm(9.0) };
        set_distance(&mut bench, block, to);
        let _undone = bench.session.undo();
        bench.settle();
        failures.extend(before.differences(&bench.shot()).into_iter().map(|d| format!("edit {turn} undone: {d}")));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// EVERY NODE IS BUILT ONCE HOWEVER THE WAVES FALL: the three chains of [`scene`] on four workers, rebuilt whole. The
/// pass builds exactly as many nodes as the plan from nothing holds, and some wave of that plan holds more than one,
/// so they ran side by side.
#[test]
fn every_node_is_built_once_however_the_waves_fall() {
    let mut bench = Bench::on("built-once", ThreadCount::new(4));
    let _scene = scene(&mut bench);
    bench.session.rebuild_everything();
    bench.settle();
    let planned = plan(bench.session.read().head(), &Derived::empty(), GeomQuality::Normal);
    let built = bench.derived().report().built;
    let mut failures = Vec::new();
    if usize::try_from(built).ok() != Some(planned.nodes.len()) {
        failures.push(format!("a whole rebuild built {built} nodes, the plan holds {}", planned.nodes.len()));
    }
    if planned.waves.iter().all(|w| w.nodes.len() < 2) {
        failures.push("no wave of three independent chains holds two nodes".to_owned());
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// ONE THREAD MEANS NOTHING IS COMPUTED SIDE BY SIDE: the three independent chains, rebuilt whole on a budget of one
/// thread, run every wave on the document's session and the report holds no wave run in parcels; on four threads it
/// holds waves of more than one parcel, so the budget is what decides.
#[test]
fn one_thread_means_nothing_is_computed_side_by_side() {
    let side_by_side = |workers: usize| {
        let mut bench = Bench::on(&format!("side-by-side-{workers}"), ThreadCount::new(workers));
        let _scene = scene(&mut bench);
        bench.session.rebuild_everything();
        bench.settle();
        bench.derived().report().side_by_side.clone()
    };
    let one = side_by_side(1);
    let four = side_by_side(4);
    let mut faults = Vec::new();
    if !one.is_empty() {
        faults.push(format!("on one thread waves ran in parcels {one:?}"));
    }
    if !four.iter().any(|parcels| *parcels > 1) {
        faults.push(format!("on four threads no wave ran two parcels side by side: {four:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A PLAN OF AN EDIT TAKES WHAT LIES BETWEEN, IN ORDER: a block, a pocket in its top and a second pocket in the first
/// one's floor, worked out on the workers. The height of the block and the depth of the second pocket changed before
/// the rebuild runs, the plan holds the first pocket too, never edited, and its waves stand the block, the first
/// pocket and the second in rising order.
#[test]
fn a_plan_of_an_edit_takes_what_lies_between_in_order() {
    let mut bench = Bench::with_jobs("plan-between", crate::bench::Jobs::OnWorkers);
    let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let middle = bench.pocket(block, crate::bench::Pocket { half: 6.0, depth: Length::mm(2.0) });
    let last = bench.pocket(middle, crate::bench::Pocket { half: 3.0, depth: Length::mm(2.0) });
    bench.settle();
    let _higher = bench.set(distance(block), ValueInput::Literal(12.0));
    let _deeper = bench.set(distance(last), ValueInput::Literal(3.0));
    let waves: Vec<Option<usize>> = {
        let read = bench.session.read();
        let planned = plan(read.head(), read.derived(), GeomQuality::Normal);
        [block, middle, last].map(|n| planned.waves.iter().position(|w| w.nodes.contains(&n))).to_vec()
    };
    bench.settle();
    let rising = waves.windows(2).all(|pair| pair[0].is_some_and(|a| pair[1].is_some_and(|b| a < b)));
    assert!(rising, "the block, the first pocket and the second stand in the waves {waves:?}, not rising");
}

/// The key of the depth of the hole `node`.
fn hole_depth(node: Id<Node>) -> ValueKey {
    ValueKey::Feature(FeatureValue { node, field: FeatureField::HoleDepth })
}

/// A HOLE MADE THROUGH AND BACK BLIND GIVES BACK EVERY NAME: a block 30 x 20 x 12, a hole of 5 in the middle of its
/// top 6 deep - eight faces; 20 deep it runs through - seven faces, its floor gone; 6 deep again by an edit, not an
/// undo, every name of every body is what it was blind.
#[test]
fn a_hole_made_through_and_back_blind_gives_back_every_name() {
    let mut bench = Bench::new("names-hole-through");
    let block = bench.block(Vec3 { x: 30.0, y: 20.0, z: 12.0 });
    let top = bench.face_towards(block, Vec3 { x: 0.0, y: 0.0, z: 1.0 });
    let spec = FeatureKind::Hole(HoleFeature {
        source: Bench::body_ref(block),
        place: HolePlace::Face {
            face: TopoRef::one(bench.pick(block, top)),
            shift: HoleShift { u: Value::literal(0.0), v: Value::literal(0.0) },
        },
        diameter: Value::literal(5.0),
        depth: Value::literal(6.0),
        shape: HoleShape::Simple,
    });
    let hole = bench.feature(spec);
    let blind = bench.shot();
    let faces = |bench: &Bench| bench.body(hole).built.faces().len();
    let mut failures = Vec::new();
    if faces(&bench) != 8 {
        failures.push(format!("the blind hole leaves {} faces, not 8", faces(&bench)));
    }
    let _through = bench.set(hole_depth(hole), ValueInput::Literal(20.0));
    bench.settle();
    if faces(&bench) != 7 {
        failures.push(format!("the hole through leaves {} faces, not 7", faces(&bench)));
    }
    let _back = bench.set(hole_depth(hole), ValueInput::Literal(6.0));
    bench.settle();
    failures.extend(blind.differences(&bench.shot()).into_iter().map(|d| format!("blind again: {d}")));
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// What the seams are counted on: a rod, or a tube with a bore.
#[derive(Clone, Copy, Debug)]
enum Round {
    /// A cylinder of radius 10: one seam.
    Rod,
    /// A tube of radii 20 and 10: two seams, one on each round wall.
    Tube,
}

impl Round {
    /// How many seams it has.
    fn seams(self) -> usize {
        match self {
            Round::Rod => 1,
            Round::Tube => 2,
        }
    }
}

/// The names of the seams of the last body of a `round` 2b high with a quarter of it, 15 square, cut a high, after
/// the parameters a and b, both 20, are set to 22 in `order`.
fn seams_after(round: Round, order: [&str; 2]) -> Vec<qymcad_doc::NameId> {
    let mut bench = Bench::new(&format!("names-seams-{round:?}-{}", order[0]));
    bench.param("a", 20.0);
    bench.param("b", 20.0);
    let sketch = bench.sketch();
    bench.circle(sketch, Circle { centre: Point2::ORIGIN, radius: 10.0 });
    if let Round::Tube = round {
        bench.circle(sketch, Circle { centre: Point2::ORIGIN, radius: 20.0 });
    }
    let outer: Vec<_> = {
        let held = bench.sketch_held(sketch);
        held.contours.iter().filter(|c| c.parent.is_none()).map(|c| c.id).collect()
    };
    let formula = |text: &str| Value::typed(ValueInput::of_text(text).expect("a formula"));
    let _solid = bench.feature(FeatureKind::Prism(PrismFeature {
        faces: Vec::new(),
        profiles: outer,
        extent: Extent::Length { value: formula("2 * b") },
        combine: Combine::Add(Target::PartBody),
    }));
    let quarter = bench.sketch();
    bench.rect(quarter, Rect { centre: Point2 { x: 7.5, y: 7.5 }, half: Vec2 { x: 7.5, y: 7.5 } });
    let profiles = bench.sketch_held(quarter).contours.ids().collect();
    let cut = bench.feature(FeatureKind::Prism(PrismFeature {
        faces: Vec::new(),
        profiles,
        extent: Extent::Length { value: formula("a") },
        combine: Combine::Cut(Target::PartBody),
    }));
    for name in order {
        bench.set_param(name, 22.0);
        bench.settle();
    }
    let mut seams: Vec<_> =
        bench.body(cut).lines.iter().filter(|l| l.junction == Junction::Seam).map(|l| l.name).collect();
    seams.sort();
    seams
}

/// A SEAM KEEPS ITS NAME WHATEVER ORDER THE EDITS COME IN: a rod of radius 10 and a tube of radii 20 and 10, each 2b
/// high with a quarter 15 square cut a high, a and b both 20, set to 22 a first and b second, and b first and a
/// second: the rod has one seam and the tube two, under the same names both ways.
#[test]
fn a_seam_keeps_its_name_whatever_order_the_edits_come_in() {
    let mut failures = Vec::new();
    for round in [Round::Rod, Round::Tube] {
        let count = round.seams();
        let first = seams_after(round, ["a", "b"]);
        let second = seams_after(round, ["b", "a"]);
        if first.len() != count || first != second {
            failures.push(format!("{round:?}: a then b {first:?}, b then a {second:?}, {count} wanted"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A plate 200 x 200 x 10 with `holes` holes of 6 cut through it in one step, in rows of five 40 apart, on `workers`
/// workers: what the run derived.
fn plate_with_holes(name: &str, holes: u32, workers: usize) -> Shot {
    let mut bench = Bench::on(name, ThreadCount::new(workers));
    let _plate = bench.block(Vec3 { x: 200.0, y: 200.0, z: 10.0 });
    let sketch = bench.sketch();
    for k in 0..holes {
        let centre = Point2 { x: -80.0 + 40.0 * f64::from(k % 5), y: -80.0 + 40.0 * f64::from(k / 5) };
        bench.circle(sketch, Circle { centre, radius: 6.0 });
    }
    let profiles = bench.sketch_held(sketch).contours.ids().collect();
    let _holes = bench.feature(FeatureKind::Prism(PrismFeature {
        faces: Vec::new(),
        profiles,
        extent: Extent::Length { value: Value::literal(20.0) },
        combine: Combine::Cut(Target::PartBody),
    }));
    bench.settle();
    bench.shot()
}

/// A CUT OF MANY HOLES GIVES THE SAME BODY HOWEVER IT IS COMPUTED AND TELLS ONE HOLE MORE: a plate of 200 cut by 20
/// holes in one step gives the same body and names on one worker and on four, and on four ten runs give what the first
/// gave; 21 holes give another body.
#[test]
fn a_cut_of_many_holes_gives_the_same_body_however_computed_and_tells_one_hole_more() {
    let once = plate_with_holes("holes-one", 20, 1);
    let mut failures: Vec<String> = Vec::new();
    for run in 0..10 {
        let again = plate_with_holes(&format!("holes-four-{run}"), 20, 4);
        failures.extend(once.differences(&again).into_iter().map(|d| format!("run {run} on four workers: {d}")));
    }
    if once.differences(&plate_with_holes("holes-more", 21, 4)).is_empty() {
        failures.push("21 holes give what 20 gave".to_owned());
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
