//! A rebuild touches exactly what an edit reaches, and the incremental rebuild equals the full one: an edit of one
//! part leaves the other alone, a clean document plans nothing, a parameter rebuilds only what reads it by its own
//! name and case, a switch or the rollback bar builds nothing above the node, one action is one pass, and a delete
//! with nothing to rebuild still moves the derived revision.

use qymcad_doc::{
    BarAt, BasePlane, DatumNumber, DatumValue, FeatureField, FeatureKind, FeatureValue, FilletFeature, Id, Node,
    NodeState, OffsetBase, TopoRef, Value, ValueInput, ValueKey,
};
use qymcad_kernel_port::GeomQuality;
use qymcad_math::{Length, Placement, Point2, Vec2, Vec3};
use qymcad_ops::{
    AssemblyOp, Cascade, DeleteNode, DragPoints, NewParam, NodeStateChange, OpRequest, PlaceComponent, SketchOp,
    SketchSeat, TimelineOp, ValueOp,
};
use qymcad_rebuild::{BodyKey, NodeOutcome, plan};
use qymcad_session::OpOutcome;
use qymcad_value::{Formula, Ident};

use crate::bench::{Bench, Pocket, Rect, datum, plane_from, plane_made};

/// The block of every check: 20 x 20 x 10 mm.
const BLOCK: Vec3 = Vec3 { x: 20.0, y: 20.0, z: 10.0 };

/// A block, a pocket in its top and a fillet on an edge of the pocketed body: a chain of three nodes on one body.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Chain {
    pub(crate) block: Id<Node>,
    pub(crate) pocket: Id<Node>,
    pub(crate) fillet: Id<Node>,
}

/// The chain built in the part of `bench`.
pub(crate) fn chain(bench: &mut Bench) -> Chain {
    let block = bench.block(BLOCK);
    let pocket = bench.pocket(block, Pocket { half: 3.0, depth: Length::mm(3.0) });
    let edge = bench.edges_at(pocket, 0.0).first().copied().expect("an edge on the bottom of the block");
    let spec = FilletFeature {
        legs: qymcad_doc::FilletLegs::Equal,
        counted_from: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        source: Bench::body_ref(pocket),
        edges: TopoRef::picks(vec![bench.pick(pocket, edge)]),
        radius: Value::literal(1.0),
        at_vertices: Vec::new(),
        edge_radii: Vec::new(),
        along: Vec::new(),
        transition: qymcad_doc::FilletTransition::Smooth,
        reach: qymcad_doc::EdgeReach::TangentChain,
        corner: qymcad_doc::FilletCorner::Ball,
        by: qymcad_doc::FilletBy::Radius,
        section: qymcad_doc::FilletSection::Circular,
        tangency: Value::literal(1.0),
        overflow: qymcad_doc::BlendOverflow::KeepEdge,
    };
    let fillet = bench.feature(FeatureKind::Fillet(spec));
    Chain { block, pocket, fillet }
}

/// The recipe of `node` as derived now.
fn recipe(bench: &Bench, node: Id<Node>) -> Option<qymcad_rebuild::RecipeKey> {
    bench.derived().node(node).map(|n| n.recipe)
}

/// How many nodes the last pass built.
fn built(bench: &Bench) -> u32 {
    bench.derived().report().built
}

#[test]
fn an_edit_of_one_part_builds_that_part_alone() {
    let mut bench = Bench::new("reach-two-parts");
    let first = bench.part();
    let first_block = bench.block(BLOCK);
    let second = bench.new_part(Placement::shift(Vec3 { x: 60.0, y: 0.0, z: 0.0 }));
    let second_block = bench.block_in(second, BLOCK);
    let before = bench.shot();
    let second_recipe = recipe(&bench, second_block);
    bench.enter(first);
    bench.height(first_block, 12.0);
    let mut failures = Vec::new();
    if built(&bench) != 1 {
        failures.push(format!("the pass built {} nodes, the one prism edited wanted", built(&bench)));
    }
    if recipe(&bench, second_block) != second_recipe {
        failures.push("the block of the other part changed its recipe".to_owned());
    }
    let key = BodyKey::own(second_block);
    let after = bench.shot();
    let same = before.bodies.get(&key).map(|b| b.volume) == after.bodies.get(&key).map(|b| b.volume);
    if !same {
        failures.push("the body of the other part changed".to_owned());
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_clean_document_plans_nothing_and_what_nothing_reads_builds_nothing() {
    let mut bench = Bench::new("reach-clean");
    let chain = chain(&mut bench);
    let mut failures = Vec::new();
    let planned = plan(bench.session.read().head(), bench.derived(), GeomQuality::Normal).nodes;
    if !planned.is_empty() {
        failures.push(format!("a derived document plans {planned:?}"));
    }
    let rev = bench.derived().rev();
    let name = Ident::new("unread").expect("a name");
    let _added = bench.run(&OpRequest::Value(ValueOp::AddParam(NewParam { name, value: ValueInput::Literal(5.0) })));
    if bench.derived().rev() != rev && built(&bench) != 0 {
        failures.push(format!("a parameter nothing reads built {} nodes", built(&bench)));
    }
    let rev = bench.derived().rev();
    let key = ValueKey::Feature(FeatureValue { node: chain.block, field: FeatureField::Distance });
    let outcome = bench.set(key, ValueInput::Literal(BLOCK.z));
    if !matches!(outcome, OpOutcome::Unchanged) {
        failures.push(format!("a height set to what it is answered {outcome:?}"));
    }
    if bench.derived().rev() != rev {
        failures.push("a height set to what it is ran a pass".to_owned());
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A parameter of the check: its name and its number.
struct Given {
    name: &'static str,
    value: f64,
}

/// Whether an edit rebuilds the block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Block {
    /// Its recipe moves: it is built again.
    Rebuilt,
    /// Its recipe stays: it is not built.
    Kept,
}

/// A parameter set to a number and what it does to the block written over `H`.
struct Edit {
    given: Given,
    block: Block,
}

#[test]
fn a_parameter_rebuilds_only_what_is_written_over_its_own_name() {
    let mut bench = Bench::new("reach-param-case");
    let params = [Given { name: "H", value: 10.0 }, Given { name: "h", value: 5.0 }, Given { name: "HH", value: 7.0 }];
    for given in params {
        let new = NewParam { name: Ident::new(given.name).expect("a name"), value: ValueInput::Literal(given.value) };
        let _added = bench.run(&OpRequest::Value(ValueOp::AddParam(new)));
    }
    let block = bench.block(BLOCK);
    let key = ValueKey::Feature(FeatureValue { node: block, field: FeatureField::Distance });
    let over_h = bench.set(key, ValueInput::Formula(Formula::parse("H").expect("a formula")));
    assert!(matches!(over_h, OpOutcome::Done { .. }), "{over_h:?}");
    let part = bench.part();
    let mut failures = Vec::new();
    let edits = [
        Edit { given: Given { name: "h", value: 6.0 }, block: Block::Kept },
        Edit { given: Given { name: "HH", value: 8.0 }, block: Block::Kept },
        Edit { given: Given { name: "H", value: 12.0 }, block: Block::Rebuilt },
    ];
    for edit in edits {
        let held = recipe(&bench, block);
        let id = bench.param_id(edit.given.name);
        let _set = bench.set(ValueKey::Param(id), ValueInput::Literal(edit.given.value));
        let got = if recipe(&bench, block) == held { Block::Kept } else { Block::Rebuilt };
        if got != edit.block {
            let Given { name, value } = edit.given;
            failures.push(format!("{name} set to {value}: the block {got:?}, want {:?}", edit.block));
        }
    }
    let volume = bench.part_volume(part);
    if (volume - 20.0 * 20.0 * 12.0).abs() > 1e-6 * volume {
        failures.push(format!("the block of H = 12 holds {volume:.3} mm^3"));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_switch_or_the_bar_builds_nothing_above_the_node_and_back_gives_the_same() {
    let mut bench = Bench::new("reach-switch-bar");
    let chain = chain(&mut bench);
    let part = bench.part();
    let first = bench.shot();
    let block_recipe = recipe(&bench, chain.block);
    let fillet_recipe = recipe(&bench, chain.fillet);
    let mut failures = Vec::new();
    let switch = |node, state| OpRequest::Timeline(TimelineOp::SetState(NodeStateChange { node, state }));
    let _off = bench.run(&switch(chain.pocket, NodeState::Suppressed));
    if bench.state(chain.pocket) != Some(NodeOutcome::Suppressed) {
        failures.push(format!("the pocket switched off stands {:?}", bench.state(chain.pocket)));
    }
    // the fillet stands on the body the pocket passes on; its edge, on the bottom of the block, is still there
    if recipe(&bench, chain.fillet) == fillet_recipe {
        failures.push("the fillet kept the body of the pocket switched off".to_owned());
    }
    if bench.state(chain.fillet) != Some(NodeOutcome::Built) {
        failures.push(format!("the fillet on an edge the pocket leaves stands {:?}", bench.state(chain.fillet)));
    }
    if recipe(&bench, chain.block) != block_recipe {
        failures.push("the block above the switch was rebuilt".to_owned());
    }
    let _on = bench.run(&switch(chain.pocket, NodeState::Active));
    failures.extend(first.differences(&bench.shot()).into_iter().map(|d| format!("switched back: {d}")));
    let bar = |at| OpRequest::Timeline(TimelineOp::SetBar(at));
    let _bar = bench.run(&bar(BarAt::After(chain.block)));
    for node in [chain.pocket, chain.fillet] {
        if bench.state(node) != Some(NodeOutcome::PastBar) {
            failures.push(format!("{node:?} below the bar stands {:?}", bench.state(node)));
        }
    }
    let volume = bench.part_volume(part);
    if (volume - 4000.0).abs() > 1e-6 * 4000.0 {
        failures.push(format!("the part at the bar holds {volume:.3} mm^3, the block 4000"));
    }
    if recipe(&bench, chain.block) != block_recipe {
        failures.push("the block above the bar was rebuilt".to_owned());
    }
    let _end = bench.run(&bar(BarAt::EndOfEvery));
    failures.extend(first.differences(&bench.shot()).into_iter().map(|d| format!("bar back at the end: {d}")));
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_incremental_rebuild_equals_the_full_one() {
    let mut bench = Bench::new("reach-full");
    let chain = chain(&mut bench);
    for height in [14.0, 8.0, 11.0] {
        bench.height(chain.block, height);
    }
    let pocket_depth = ValueKey::Feature(FeatureValue { node: chain.pocket, field: FeatureField::Distance });
    let _deeper = bench.set(pocket_depth, ValueInput::Literal(-5.0));
    let stepped = bench.shot();
    let nodes = bench.derived().nodes().len();
    bench.session.rebuild_everything();
    bench.settle();
    let mut failures: Vec<String> = stepped.differences(&bench.shot());
    if usize::try_from(built(&bench)).ok() != Some(nodes) {
        failures.push(format!("rebuilding everything built {} of {nodes} nodes", built(&bench)));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn one_action_is_one_pass_and_a_delete_moves_the_derived_revision() {
    let mut bench = Bench::new("reach-passes");
    let chain = chain(&mut bench);
    let mut failures = Vec::new();
    let rev = bench.derived().rev().number();
    bench.height(chain.block, 12.0);
    let passes = bench.derived().rev().number() - rev;
    if passes != 1 {
        failures.push(format!("one edit of a height ran {passes} passes"));
    }
    let rev = bench.derived().rev();
    let delete = DeleteNode { node: chain.fillet, dependents: Cascade::Alone };
    let _gone = bench.run(&OpRequest::Timeline(TimelineOp::Delete(delete)));
    if bench.derived().rev() == rev {
        failures.push("the delete of the fillet left the derived revision where it stood".to_owned());
    }
    if bench.derived().node(chain.fillet).is_some() || bench.derived().body(BodyKey::own(chain.fillet)).is_some() {
        failures.push("the fillet deleted is still derived".to_owned());
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// AN EDIT REACHES WHAT READS IT AND NOTHING ELSE: the offset of a datum plane changed rebuilds the extrusion of the
/// sketch on it and leaves the block on the XY plane as it was; a part moved in its assembly rebuilds no body.
#[test]
fn a_datum_edit_rebuilds_its_consumers_alone_and_a_part_moved_rebuilds_nothing() {
    let mut bench = Bench::new("reach-datum");
    let block = bench.block(BLOCK);
    let made = bench.run(&datum(&bench, plane_from(OffsetBase::World(BasePlane::Xy), 30.0)));
    let plane = plane_made(&made).expect("a plane");
    let on_plane = bench.sketch_on(SketchSeat::Datum(plane));
    bench.square(on_plane, 3.0);
    let boss = bench.extrude(on_plane, 2.0);
    let block_recipe = recipe(&bench, block);
    let boss_recipe = recipe(&bench, boss);
    let offset = ValueKey::Datum(DatumValue::Plane { datum: plane, field: DatumNumber::Offset });
    let moved = bench.set(offset, ValueInput::Literal(40.0));
    bench.settle();
    let mut failures = Vec::new();
    if !matches!(moved, OpOutcome::Done { .. }) {
        failures.push(format!("the offset set to 40: {moved:?}"));
    }
    if recipe(&bench, block) != block_recipe {
        failures.push("the block on XY changed its recipe with the plane".to_owned());
    }
    // the plane itself, the sketch on it and its extrusion: what reads the plane, and nothing else
    if built(&bench) > 3 {
        failures.push(format!("the plane moved rebuilt {} nodes, more than what reads it", built(&bench)));
    }
    if recipe(&bench, boss) == boss_recipe {
        failures.push("the extrusion on the plane kept its recipe after the plane moved".to_owned());
    }
    let part = bench.part();
    let shift = OpRequest::Assembly(AssemblyOp::Place(PlaceComponent {
        component: part,
        placement: Placement::shift(Vec3 { x: 15.0, y: 0.0, z: 0.0 }),
    }));
    let _placed = bench.run(&shift);
    bench.settle();
    if built(&bench) != 0 {
        failures.push(format!("a part moved rebuilt {} nodes", built(&bench)));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Where a point a hand drags stands, and where it is led.
#[derive(Clone, Copy)]
struct Led {
    from: Point2,
    to: Point2,
}

/// The point of `sketch` standing at `led.from`, dragged to `led.to` as a hand drags it.
fn dragged(bench: &mut Bench, sketch: Id<qymcad_doc::SketchRec>, led: Led) {
    let held = bench.sketch_held(sketch);
    let point = crate::bench::point_at(&held, led.from).expect("a corner there");
    bench.run(&OpRequest::Sketch(SketchOp::DragPoints(DragPoints { sketch, grip: vec![point], to: led.to })));
    bench.settle();
}

/// AN EDIT OF A SKETCH BUILDS ONLY WHAT READS IT: in one part a rectangle 20 x 10 pushed up 10 and a square of 10
/// beside it at x = 40 that nothing reads. A corner of the square dragged 2 leaves the recipe of the prism as it
/// was; a corner of the rectangle dragged 2 changes it and the prism's volume.
#[test]
fn an_edit_of_a_sketch_builds_only_what_reads_it() {
    let mut bench = Bench::new("reach-own-sketch");
    let read_by = bench.sketch();
    bench.rect(read_by, Rect { centre: Point2::ORIGIN, half: Vec2 { x: 10.0, y: 5.0 } });
    let prism = bench.extrude(read_by, 10.0);
    let aside = bench.sketch();
    bench.rect(aside, Rect { centre: Point2 { x: 40.0, y: 0.0 }, half: Vec2 { x: 5.0, y: 5.0 } });
    bench.settle();
    let first = recipe(&bench, prism);
    let part = bench.part();
    let volume = bench.part_volume(part);
    let mut failures = Vec::new();
    dragged(&mut bench, aside, Led { from: Point2 { x: 45.0, y: 5.0 }, to: Point2 { x: 47.0, y: 5.0 } });
    if recipe(&bench, prism) != first {
        failures.push("a corner of the square nothing reads dragged, the prism was built again".to_owned());
    }
    dragged(&mut bench, read_by, Led { from: Point2 { x: 10.0, y: 5.0 }, to: Point2 { x: 12.0, y: 5.0 } });
    if recipe(&bench, prism) == first || (bench.part_volume(part) - volume).abs() < 1e-6 {
        failures.push("a corner of the rectangle the prism reads dragged, the prism stayed as it was".to_owned());
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// DELETING A NODE IS WORK OF ITS OWN: ten parts 60 apart, a block in each; the block of the last deleted, the pass
/// builds nothing, plans nothing after it, and the blocks of the nine others keep their recipes.
#[test]
fn deleting_a_node_is_work_of_its_own() {
    let mut bench = Bench::new("reach-delete-local");
    let mut blocks = vec![bench.block(BLOCK)];
    for step in 1..10 {
        let part = bench.new_part(Placement::shift(Vec3 { x: 60.0 * f64::from(step), y: 0.0, z: 0.0 }));
        bench.enter(part);
        blocks.push(bench.block(BLOCK));
    }
    bench.settle();
    let last = blocks.pop().expect("the last block");
    let kept: Vec<_> = blocks.iter().map(|b| recipe(&bench, *b)).collect();
    let _gone =
        bench.run(&OpRequest::Timeline(TimelineOp::Delete(DeleteNode { node: last, dependents: Cascade::Alone })));
    bench.settle();
    let mut failures = Vec::new();
    if built(&bench) != 0 {
        failures.push(format!("the delete built {} nodes", built(&bench)));
    }
    let left = {
        let read = bench.session.read();
        plan(read.head(), read.derived(), GeomQuality::Normal).nodes.len()
    };
    if left != 0 {
        failures.push(format!("after the delete {left} nodes are still planned"));
    }
    if blocks.iter().map(|b| recipe(&bench, *b)).collect::<Vec<_>>() != kept {
        failures.push("a block of another part was built again by the delete".to_owned());
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// AN UNDO IN A BIG ASSEMBLY PLANS ONLY WHAT IT TOOK BACK: thirty parts 60 apart, a block in each, worked out on the
/// workers; the height of the first block changed and the change undone, the plan of the rebuild the undo asks, read
/// before it runs, holds the first block alone.
#[test]
fn an_undo_in_a_big_assembly_plans_only_what_it_took_back() {
    let mut bench = Bench::with_jobs("reach-undo-big", crate::bench::Jobs::OnWorkers);
    let first = bench.block(BLOCK);
    for step in 1..30 {
        let part = bench.new_part(Placement::shift(Vec3 { x: 60.0 * f64::from(step), y: 0.0, z: 0.0 }));
        let _block = bench.block_in(part, BLOCK);
    }
    bench.settle();
    bench.height(first, 12.0);
    bench.settle();
    let _undone = bench.session.undo();
    let planned = {
        let read = bench.session.read();
        plan(read.head(), read.derived(), GeomQuality::Normal).nodes
    };
    bench.settle();
    assert_eq!(planned, vec![first], "the undo of one height in thirty parts plans {planned:?}");
}

/// The nodes `bench`'s rebuild plans now, read before it runs.
fn planned(bench: &Bench) -> Vec<Id<Node>> {
    let read = bench.session.read();
    plan(read.head(), read.derived(), GeomQuality::Normal).nodes
}

/// The nodes of the timeline standing after `node`.
fn below(bench: &Bench, node: Id<Node>) -> Vec<Id<Node>> {
    bench.doc(|doc| doc.timeline().in_order().map(|n| n.id).skip_while(|n| *n != node).skip(1).collect())
}

/// THE BAR MOVED DOWN PLANS ONLY THE ROWS IT CROSSES: the chain of a block, a pocket and a fillet, worked out on the
/// workers, its bar after the block and after the pocket in turn; brought back to the end from each, the plan read
/// before the rebuild runs holds only nodes below where the bar stood, the last of the chain among them; the move undone,
/// the plan again holds only those rows.
#[test]
fn the_bar_moved_down_plans_only_the_rows_it_crosses() {
    let mut failures = Vec::new();
    for at in [Stop::AfterBlock, Stop::AfterPocket] {
        let mut bench = Bench::with_jobs(&format!("reach-bar-{at:?}"), crate::bench::Jobs::OnWorkers);
        let chain = chain(&mut bench);
        bench.settle();
        let stood = match at {
            Stop::AfterBlock => chain.block,
            Stop::AfterPocket => chain.pocket,
        };
        let crossed = below(&bench, stood);
        let bar = |at| OpRequest::Timeline(TimelineOp::SetBar(at));
        let _up = bench.run(&bar(BarAt::After(stood)));
        bench.settle();
        let _down = bench.run(&bar(BarAt::EndOfEvery));
        let down = planned(&bench);
        bench.settle();
        if down.iter().any(|n| !crossed.contains(n)) || !down.contains(&chain.fillet) {
            failures.push(format!("{at:?}: back at the end it plans {down:?}, the rows below being {crossed:?}"));
        }
        let _undone = bench.session.undo();
        let undone = planned(&bench);
        bench.settle();
        if undone.iter().any(|n| !crossed.contains(n)) {
            failures.push(format!("{at:?}: the move undone plans {undone:?}, the rows crossed being {crossed:?}"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Where the bar of the chain stands before it is brought back.
#[derive(Clone, Copy, Debug)]
enum Stop {
    AfterBlock,
    AfterPocket,
}

/// AN EDIT OF ONE PART BUILDS NOTHING OF ANOTHER, WHATEVER THE OTHER HOLDS: two parts, the second holding a rounding of
/// R6 on every edge of its block, past half its least side, which the kernel refuses - the height of the first part's block edited builds that block alone,
/// not the refused rounding again; the bar of the first part moved above its pocket and back builds nothing of the
/// second. Reported behaviour: an edit in one part, or its timeline moved, and every part was built again.
#[test]
fn an_edit_of_one_part_builds_nothing_of_another_whatever_the_other_holds() {
    let mut failures = Vec::new();
    // a refused node of the other part
    let mut bench = Bench::new("reach-refused-beside");
    let first = bench.part();
    let first_block = bench.block(BLOCK);
    let second = bench.new_part(Placement::shift(Vec3 { x: 60.0, y: 0.0, z: 0.0 }));
    let second_block = bench.block_in(second, BLOCK);
    // every edge of the block R6, past half its least side: refused
    let refused = crate::export_policy::every_edge(&mut bench, second_block, Length::mm(6.0));
    if !matches!(bench.state(refused), Some(NodeOutcome::Failed { .. })) {
        failures.push(format!("GUARD: the rounding of R50 stands {:?}, refused wanted", bench.state(refused)));
    }
    bench.enter(first);
    bench.height(first_block, 12.0);
    if built(&bench) != 1 {
        failures.push(format!("beside a refused node, the edit built {} nodes, the one prism wanted", built(&bench)));
    }
    // the bar of the first part moved and back
    let mut bench = Bench::new("reach-bar-beside");
    let first = bench.part();
    let block = bench.block(BLOCK);
    let pocket = bench.pocket(block, Pocket { half: 3.0, depth: Length::mm(3.0) });
    let second = bench.new_part(Placement::shift(Vec3 { x: 60.0, y: 0.0, z: 0.0 }));
    let other = bench.block_in(second, BLOCK);
    let other_recipe = recipe(&bench, other);
    bench.enter(first);
    let bar = |at| OpRequest::Timeline(TimelineOp::SetBar(at));
    let _up = bench.run(&bar(BarAt::After(block)));
    if built(&bench) != 0 {
        failures.push(format!("the bar moved above the pocket built {} nodes, none wanted", built(&bench)));
    }
    let _down = bench.run(&bar(BarAt::EndOf(first)));
    if built(&bench) != 1 {
        failures.push(format!("the bar back at the end built {} nodes, the pocket alone wanted", built(&bench)));
    }
    if recipe(&bench, other) != other_recipe || bench.state(pocket) != Some(NodeOutcome::Built) {
        failures.push("the other part's block changed, or the pocket did not build".to_owned());
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
