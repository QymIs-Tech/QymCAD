//! The timeline as a list: the bar builds only what stands above it and throws nothing away, a new node goes in at the
//! bar, a node switched off is left out, a node is never moved above what it stands on; a node deleted alone leaves
//! what stands on it red with its cause, deleted with its dependents takes them along, and an undo gives all back.

use qymcad_doc::{
    AnyId, BarAt, BasePlane, BodyRef, BodySlot, Combine, EntityUse, Extent, FeatureKind, HoleFeature, HolePlace,
    HoleShape, HoleShift, Id, Node, NodePlace, NodeState, OffsetBase, ProjectionFollow, Target, Value, node_holding,
};
use qymcad_math::{Point2, Vec2, Vec3};
use qymcad_ops::{
    Cascade, DeleteNode, NodeStateChange, OpRequest, ProjSource, ProjectInto, Reorder, SketchOp, SketchOrigin,
    SketchSeat, TimelineOp,
};

use crate::bench::{Bench, Block, Rect, Want, datum, plane_from, plane_made};
use crate::kit::{WITHIN, face_facing, part_holds, red};

/// A block 20 x 20 x 20 and a hole d8 x 10 in its top: the two nodes.
struct Bored {
    bench: Bench,
    block: Id<Node>,
    hole: Id<Node>,
}

/// The volume of the block with its hole.
fn bored_volume() -> f64 {
    8000.0 - std::f64::consts::PI * 16.0 * 10.0
}

fn bored(name: &str) -> Bored {
    let mut bench = Bench::new(name);
    let block = bench.box_primitive(Block {
        size: Vec3 { x: 20.0, y: 20.0, z: 20.0 },
        at: Vec3::ZERO,
        combine: Combine::NewBody,
    });
    let face = face_facing(&bench, Vec3 { x: 0.0, y: 0.0, z: 1.0 });
    let spec = FeatureKind::Hole(HoleFeature {
        source: BodyRef { node: block, slot: BodySlot::OWN },
        place: HolePlace::Face { face, shift: HoleShift { u: Value::literal(0.0), v: Value::literal(0.0) } },
        diameter: Value::literal(8.0),
        depth: Value::literal(10.0),
        shape: HoleShape::Simple,
    });
    let request = bench.create(spec);
    let hole = qymcad_doc::first_node(&bench.run(&request)).expect("the hole");
    Bored { bench, block, hole }
}

/// The request of a timeline operation.
fn timeline(op: TimelineOp) -> OpRequest {
    OpRequest::Timeline(op)
}

/// The nodes of the document in their order.
fn order(bench: &Bench) -> Vec<Id<Node>> {
    bench.doc(|doc| doc.timeline().order().to_vec())
}

#[test]
fn the_bar_builds_what_stands_above_it_and_a_new_node_goes_in_at_the_bar() {
    let Bored { mut bench, block, hole } = bored("ported-timeline-bar");
    let nodes = order(&bench);
    bench.run(&timeline(TimelineOp::SetBar(BarAt::After(block))));
    let held = part_holds(&bench);
    assert!(Want { mm3: 8000.0, within: WITHIN }.met_by(held.volume), "rolled back to the block: {held:?}");
    assert_eq!(order(&bench), nodes, "the roll back threw a node away");
    let second = bench.box_primitive(Block {
        size: Vec3 { x: 10.0, y: 10.0, z: 10.0 },
        at: Vec3 { x: 0.0, y: 0.0, z: 20.0 },
        combine: Combine::Add(Target::PartBody),
    });
    let now = order(&bench);
    let at = |node| now.iter().position(|n| *n == node);
    assert_eq!(at(second), at(block).map(|p| p + 1), "the new node is not at the bar: {now:?}");
    assert!(at(hole) > at(second), "the node past the bar moved above the new one: {now:?}");
    bench.run(&timeline(TimelineOp::SetBar(BarAt::EndOfEvery)));
    let held = part_holds(&bench);
    assert!(Want { mm3: bored_volume() + 1000.0, within: WITHIN }.met_by(held.volume), "the bar at the end: {held:?}");
}

/// A NODE PUT IN AFTER A NODE TAKES THE BODY OVER THERE: a box added to the part's body put in after the block, the
/// bar at the end, under the hole on the block; the hole then works on the box joined to the block, one body of the
/// block with its hole and the box, as the same box put in at the bar does.
#[test]
fn a_node_put_in_after_a_node_takes_the_body_over_from_there() {
    let Bored { mut bench, block, hole } = bored("ported-timeline-after");
    let box_on_top = Block {
        size: Vec3 { x: 10.0, y: 10.0, z: 10.0 },
        at: Vec3 { x: 0.0, y: 0.0, z: 20.0 },
        combine: Combine::Add(Target::PartBody),
    };
    let second = bench.box_primitive_at(box_on_top, NodePlace::After(block));
    let now = order(&bench);
    let at = |node| now.iter().position(|n| *n == node);
    assert_eq!(at(second), at(block).map(|p| p + 1), "the box is not after the block: {now:?}");
    let held = part_holds(&bench);
    assert!(
        held.bodies == 1 && Want { mm3: bored_volume() + 1000.0, within: WITHIN }.met_by(held.volume),
        "the box put in after the block: {held:?}, the hole {:?}",
        bench.state(hole)
    );
}

#[test]
fn a_node_switched_off_is_left_out_and_switched_on_comes_back() {
    let Bored { mut bench, block: _, hole } = bored("ported-timeline-suppress");
    let switch = |state| timeline(TimelineOp::SetState(NodeStateChange { node: hole, state }));
    bench.run(&switch(NodeState::Suppressed));
    assert!(Want { mm3: 8000.0, within: WITHIN }.met_by(part_holds(&bench).volume), "the hole switched off still cut");
    bench.run(&switch(NodeState::Active));
    assert!(
        Want { mm3: bored_volume(), within: WITHIN }.met_by(part_holds(&bench).volume),
        "the hole switched on did not cut"
    );
}

#[test]
fn a_node_is_never_moved_above_what_it_stands_on() {
    let Bored { mut bench, block: _, hole } = bored("ported-timeline-reorder");
    let before = order(&bench);
    let _refused = bench.refused(&timeline(TimelineOp::Reorder(Reorder { node: hole, to: NodePlace::AtStart })));
    assert_eq!(order(&bench), before, "the refused move changed the order");
}

#[test]
fn a_node_deleted_alone_leaves_its_dependent_red_and_with_its_dependents_takes_them_and_undo_gives_all_back() {
    let Bored { mut bench, block, hole } = bored("ported-timeline-delete");
    let before = order(&bench);
    bench.run(&timeline(TimelineOp::Delete(DeleteNode { node: block, dependents: Cascade::Alone })));
    let left = order(&bench);
    assert!(!left.contains(&block) && left.contains(&hole), "only the block goes: {left:?}");
    assert!(red(&bench, hole), "the hole on a deleted block stands green");
    let _undone = bench.session.undo();
    bench.settle();
    assert_eq!(order(&bench), before, "undo did not give the block back");
    assert!(!red(&bench, hole), "the hole is still red after undo");
    assert!(Want { mm3: bored_volume(), within: WITHIN }.met_by(part_holds(&bench).volume), "the body after undo");
    bench.run(&timeline(TimelineOp::Delete(DeleteNode { node: block, dependents: Cascade::WithDependents })));
    let left = order(&bench);
    assert!(!left.contains(&block) && !left.contains(&hole), "the cascade left {left:?}");
    assert_eq!(part_holds(&bench).bodies, 0, "a body stayed with no node making it");
}

/// TWO HOLES OF ONE FACE SWAPPED KEEP THE BODY: the hole d8 in the middle of the block's top, then a hole d4 shifted 7
/// on the top it left, clear of the first; the second put in right after the block, before the first, stands there in
/// the order and leaves the one body it left before, both holes green.
#[test]
fn two_holes_of_one_face_swapped_keep_the_body_they_made() {
    let Bored { mut bench, block, hole } = bored("ported-timeline-swap");
    let spec = FeatureKind::Hole(HoleFeature {
        source: BodyRef { node: hole, slot: BodySlot::OWN },
        place: HolePlace::Face {
            face: face_facing(&bench, Vec3 { x: 0.0, y: 0.0, z: 1.0 }),
            shift: HoleShift { u: Value::literal(7.0), v: Value::literal(0.0) },
        },
        diameter: Value::literal(4.0),
        depth: Value::literal(10.0),
        shape: HoleShape::Simple,
    });
    let second = qymcad_doc::first_node(&bench.run(&bench.create(spec))).expect("the second hole");
    let before = part_holds(&bench);
    let small = std::f64::consts::PI * 4.0 * 10.0;
    assert!(
        before.bodies == 1 && (Want { mm3: bored_volume() - small, within: WITHIN }).met_by(before.volume),
        "two holes: {before:?}"
    );
    bench.run(&timeline(TimelineOp::Reorder(Reorder { node: second, to: NodePlace::After(block) })));
    let after = part_holds(&bench);
    let mut failures = Vec::new();
    if order(&bench) != vec![block, second, hole] {
        failures.push(format!("the order after the swap: {:?}, not the block, the second, the first", order(&bench)));
    }
    if after.bodies != 1 || (after.volume - before.volume).abs() > 1e-6 {
        failures.push(format!("the holes swapped: {after:?}, not the one body of {}", before.volume));
    }
    for node in [hole, second] {
        if red(&bench, node) {
            failures.push(format!("{node:?} is red after the swap: {:?}", bench.state(node)));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A DELETE LEAVES WHAT IT READ RED AND THE NEIGHBOURS GREEN: a sketch deleted alone from under its extrusion leaves
/// the extrusion red; a datum plane deleted alone from under a sketch on it leaves that sketch standing where it stood,
/// marked, and its extrusion built - a sketch does not depend on the history; a block of another part beside them
/// stays green and whole all along.
#[test]
fn a_base_deleted_alone_leaves_what_reads_it_red_and_its_neighbours_green() {
    let mut bench = Bench::new("ported-timeline-delete-bases");
    let sketch = bench.sketch();
    bench.square(sketch, 5.0);
    let prism = bench.extrude(sketch, 5.0);
    let made = bench.run(&datum(&bench, plane_from(OffsetBase::World(BasePlane::Xy), 30.0)));
    let plane = plane_made(&made).expect("a plane");
    let on_plane = bench.sketch_on(SketchSeat::Datum(plane));
    bench.square(on_plane, 3.0);
    // a body of its own, so it reads the plane alone and not the body of the extrusion below it
    let boss = bench.prism(on_plane, Extent::Length { value: Value::literal(2.0) }, Combine::NewBody);
    let part = bench.part();
    let other = bench.new_part(qymcad_math::Placement::shift(Vec3 { x: 100.0, y: 0.0, z: 0.0 }));
    bench.enter(other);
    let neighbour = bench.box_primitive(Block {
        size: Vec3 { x: 10.0, y: 10.0, z: 10.0 },
        at: Vec3::ZERO,
        combine: Combine::NewBody,
    });
    bench.enter(part);
    let mut failures = Vec::new();
    let alone = |node| timeline(TimelineOp::Delete(DeleteNode { node, dependents: Cascade::Alone }));
    let holding = |bench: &Bench, record| bench.doc(|doc| node_holding(doc, record).map(|n| n.id));
    if red(&bench, boss) {
        failures.push(format!("the extrusion on the plane is red before anything goes: {:?}", bench.state(boss)));
    }
    bench.run(&alone(holding(&bench, AnyId::Sketch(sketch)).expect("the node of the sketch")));
    if !red(&bench, prism) {
        failures.push(format!("the extrusion of a deleted sketch stands {:?}", bench.state(prism)));
    }
    if red(&bench, boss) {
        failures.push(format!("the extrusion on the plane went red with the other sketch: {:?}", bench.state(boss)));
    }
    // a sketch does not depend on the history: its plane deleted, it stands where it stood and its extrusion builds
    bench.run(&alone(holding(&bench, AnyId::Plane(plane)).expect("the node of the plane")));
    if red(&bench, boss) {
        failures.push(format!("the extrusion of a sketch on a deleted plane went red: {:?}", bench.state(boss)));
    }
    if red(&bench, neighbour) || (bench.node_volume(neighbour) - 1000.0).abs() > 1e-6 {
        failures.push(format!("the block of the other part is {:?}", bench.state(neighbour)));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A CUT PUT IN BELOW A ROUNDING JOINS THE CHAIN: a block 40 x 30 x 10 with its top back edge rounded R2; the bar
/// rolled back to the block, a strip 5 wide along the front cut through it, the bar at the end. The rounding now works
/// on the cut block: one body, the block less the strip less the rounding, 10000 - 40 x 4 x (1 - pi / 4) mm^3 - not the
/// block rounded with the cut left aside.
#[test]
fn a_cut_put_in_below_a_rounding_joins_the_chain() {
    let mut bench = Bench::new("ported-timeline-cut-below");
    let block = bench.block(Vec3 { x: 40.0, y: 30.0, z: 10.0 });
    let back = bench
        .body(block)
        .built
        .edges()
        .iter()
        .find(|e| (e.middle - qymcad_math::Point3 { x: 0.0, y: 15.0, z: 10.0 }).length() < 1e-6)
        .map(|e| e.name)
        .expect("the top back edge");
    let rounding = bench.feature(FeatureKind::Fillet(qymcad_doc::FilletFeature {
        legs: qymcad_doc::FilletLegs::Equal,
        counted_from: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        source: Bench::body_ref(block),
        edges: qymcad_doc::TopoRef::picks(vec![bench.pick(block, back)]),
        radius: Value::literal(2.0),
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
    }));
    bench.run(&timeline(TimelineOp::SetBar(BarAt::After(block))));
    let sketch = bench.sketch();
    bench.rect(sketch, Rect { centre: Point2 { x: 0.0, y: -15.0 }, half: Vec2 { x: 25.0, y: 5.0 } });
    let _cut = bench.prism(sketch, Extent::Length { value: Value::literal(20.0) }, Combine::Cut(Target::PartBody));
    bench.run(&timeline(TimelineOp::SetBar(BarAt::EndOfEvery)));
    let held = part_holds(&bench);
    let want = 10000.0 - 40.0 * 4.0 * (1.0 - std::f64::consts::FRAC_PI_4);
    assert!(
        held.bodies == 1 && Want { mm3: want, within: WITHIN }.met_by(held.volume),
        "the cut put in below the rounding: {held:?}, the rounding {:?}, not one body of {want:.1}",
        bench.state(rounding)
    );
}

/// THE BAR PUTS BODIES ASIDE, NOT SKETCHES: the bored block, a sketch on XY drawn after the hole with a square 10 x 10
/// beside the block, the bar rolled back to the block - the sketch stands past the bar and is laid on its plane all the
/// same; a box extruded 10 from it at the bar builds, the sketch standing where it stood; the bar at the end, the part
/// holds the bored block and the box. A sketch on the top of the bored block - a face the hole makes, past the bar -
/// stands where it stood, shown and worked on; extruded at the bar it is fixed where it stands and builds - a sketch
/// does not depend on the history.
#[test]
fn a_sketch_past_the_bar_is_laid_and_an_extrusion_of_it_at_the_bar_moves_it_up_and_builds() {
    let Bored { mut bench, block, hole } = bored("timeline-sketch-past-bar");
    let up = bench.face_towards(hole, Vec3 { x: 0.0, y: 0.0, z: 1.0 });
    let on_top = bench.sketch_on(SketchSeat::Face(bench.face_ref(hole, up)));
    bench.square(on_top, 2.0);
    let beside = bench.sketch();
    bench.rect(beside, Rect { centre: Point2 { x: 40.0, y: 0.0 }, half: Vec2 { x: 5.0, y: 5.0 } });
    let was = bench.derived().sketch(on_top).map(|derived| derived.frame);
    bench.run(&timeline(TimelineOp::SetBar(BarAt::After(block))));
    bench.settle();
    let holder = |bench: &Bench, sketch| {
        bench.doc(|doc| node_holding(doc, AnyId::Sketch(sketch)).map(|node| node.id)).expect("the sketch's node")
    };
    // laid: its node built on its plane, not put aside with the bodies past the bar
    let laid = |bench: &Bench, sketch| {
        bench.state(holder(bench, sketch)) == Some(qymcad_rebuild::NodeOutcome::Built)
            && bench.derived().sketch(sketch).is_some()
    };
    assert!(laid(&bench, beside), "the sketch on XY past the bar is laid on its plane");
    let stood = bench.derived().sketch(on_top).map(|derived| derived.frame);
    assert_eq!(stood, was, "the sketch on the top of the hole stands where it stood before the bar was rolled back");
    // worked on where it stands: its origin moved 5 along its X moves it there at once
    let to = Point2 { x: 5.0, y: 0.0 };
    bench.run(&OpRequest::Sketch(SketchOp::SetOrigin(SketchOrigin {
        sketch: on_top,
        at: to,
        turn: qymcad_math::Angle::ZERO,
    })));
    bench.settle();
    let shifted = bench.derived().sketch(on_top).map(|derived| derived.frame);
    let moved = stood.zip(shifted).is_some_and(|(stood, now)| {
        now.origin.distance(stood.plane().project(qymcad_math::Point3::ORIGIN)) > 4.999 && now.x == stood.x
    });
    assert!(
        moved,
        "the origin of the sketch on the top of the hole moved while the bar stands: {stood:?} -> {shifted:?}"
    );
    assert!(laid(&bench, on_top), "the sketch on a face the hole makes stays where it stood while the hole is aside");
    // the sketch on the top lies on a face the hole past the bar makes: extruded at the bar it is fixed where it stands
    let topped = bench.prism(on_top, Extent::Length { value: Value::literal(3.0) }, Combine::NewBody);
    bench.settle();
    assert_eq!(bench.state(topped), Some(qymcad_rebuild::NodeOutcome::Built), "the top's extrusion at the bar builds");
    assert!(laid(&bench, on_top), "the sketch on the top, fixed where it stood, is laid");
    let boxed = bench.prism(beside, Extent::Length { value: Value::literal(10.0) }, Combine::NewBody);
    bench.settle();
    let now = order(&bench);
    let at = |node| now.iter().position(|n| *n == node);
    // the sketch stands where it stood, out of the history: the box at the bar reads it there
    assert!(at(boxed) < at(hole), "the box stands at the bar, above the hole: {now:?}");
    assert_eq!(bench.state(boxed), Some(qymcad_rebuild::NodeOutcome::Built), "the box of the sketch builds");
    bench.run(&timeline(TimelineOp::SetBar(BarAt::EndOfEvery)));
    bench.settle();
    let held = part_holds(&bench);
    // the bored block, the box beside it and the square 4 x 4 x 3 on the top
    assert!(Want { mm3: bored_volume() + 1000.0 + 48.0, within: WITHIN }.met_by(held.volume), "at the end: {held:?}");
    assert!(laid(&bench, on_top), "the bar at the end, the top's sketch is laid again");
}

/// A SKETCH ON A ROLLED BACK FACE IS FIXED AT EVERY PLACE OF THE BAR, AND ONE THAT FOLLOWS A BODY BELOW IS REFUSED
/// ALIKE BY THE CHECK AND THE RUN: the bored block and a sketch with a square on the top of the hole; the bar at the
/// start, the square extruded 3 at the bar - made and built, the sketch fixed on its own datum plane above it; a second
/// sketch on XY projecting the top of the hole as it follows it, the bar after the block - its extrusion at the bar is
/// refused by the check and the run with the same refusal: it would still read the hole below.
#[test]
fn a_sketch_on_a_rolled_back_face_is_fixed_at_any_bar_and_one_following_a_body_below_is_refused() {
    let Bored { mut bench, block, hole } = bored("timeline-fixed-any-bar");
    let up = bench.face_towards(hole, Vec3 { x: 0.0, y: 0.0, z: 1.0 });
    let on_top = bench.sketch_on(SketchSeat::Face(bench.face_ref(hole, up)));
    bench.square(on_top, 2.0);
    let follows = bench.sketch();
    let top = bench.face_ref(hole, up);
    bench.run(&OpRequest::Sketch(SketchOp::Project(ProjectInto {
        sketch: follows,
        source: ProjSource::FaceOutline(top),
        follow: ProjectionFollow::Associative,
        usage: EntityUse::Geometry,
    })));
    bench.settle();
    bench.run(&timeline(TimelineOp::SetBar(BarAt::StartOfEvery)));
    bench.settle();
    let topped = bench.prism(on_top, Extent::Length { value: Value::literal(3.0) }, Combine::NewBody);
    bench.settle();
    assert_eq!(bench.state(topped), Some(qymcad_rebuild::NodeOutcome::Built), "the top's extrusion with the bar first");
    let seat = bench.doc(|doc| doc.sketch(on_top).map(|s| s.plane.clone()));
    assert!(matches!(seat, Some(qymcad_doc::SketchPlane::Datum(_))), "the sketch fixed on a datum plane: {seat:?}");
    bench.run(&timeline(TimelineOp::SetBar(BarAt::After(block))));
    bench.settle();
    let profiles = bench.doc(|doc| doc.sketch(follows).map(|s| s.contours.ids().collect()).unwrap_or_default());
    let spec = FeatureKind::Prism(qymcad_doc::PrismFeature {
        faces: Vec::new(),
        profiles,
        extent: Extent::Length { value: Value::literal(3.0) },
        combine: Combine::NewBody,
    });
    let _refusal = bench.refused(&bench.create(spec));
}

/// A SKETCH ON A DATUM PLANE STANDING ON A ROLLED BACK FACE IS FIXED WHERE IT STANDS: the bored block, a datum plane 0
/// from the top of the hole, shifted 1 along it - a face the hole makes, read by its name - and a sketch with a square
/// on that plane; the bar after the block, the square extruded 3 at the bar - made and built, nothing refused, the
/// sketch fixed on a datum plane of its own standing where it stood. Reported behaviour: the insert asked only a face
/// seat whether the sketch reads from below, and a sketch on a datum plane on such a face was not fixed - its extrusion
/// read round and went unbuilt.
#[test]
fn a_sketch_on_a_datum_plane_on_a_rolled_back_face_is_fixed_where_it_stands() {
    let Bored { mut bench, block, hole } = bored("timeline-fixed-datum-on-face");
    let up = bench.face_towards(hole, Vec3 { x: 0.0, y: 0.0, z: 1.0 });
    let top = qymcad_doc::TopoRef::picks(vec![bench.pick(hole, up)]);
    let plane = plane_made(&bench.run(&datum(&bench, plane_from(OffsetBase::Face(top), 0.0)))).expect("the plane");
    let on_plane = bench.sketch_on(SketchSeat::Datum(plane));
    bench.square(on_plane, 2.0);
    let shift = qymcad_doc::DatumValue::Plane { datum: plane, field: qymcad_doc::DatumNumber::ShiftX };
    let shifted = bench.set(qymcad_doc::ValueKey::Datum(shift), qymcad_doc::ValueInput::Literal(1.0));
    assert!(matches!(shifted, qymcad_session::OpOutcome::Done { .. }), "the plane shifted");
    bench.settle();
    let frame_of = |bench: &Bench| bench.derived().sketch(on_plane).map(|derived| derived.frame);
    let stood = frame_of(&bench).expect("the sketch laid");
    bench.run(&timeline(TimelineOp::SetBar(BarAt::After(block))));
    bench.settle();
    let topped = bench.prism(on_plane, Extent::Length { value: Value::literal(3.0) }, Combine::NewBody);
    bench.settle();
    let seat = bench.doc(|doc| doc.sketch(on_plane).map(|s| s.plane.clone()));
    let refixed = matches!(seat, Some(qymcad_doc::SketchPlane::Datum(other)) if other != plane);
    assert_eq!(bench.state(topped), Some(qymcad_rebuild::NodeOutcome::Built), "the extrusion at the bar builds");
    assert!(refixed, "the sketch fixed on a datum plane of its own: {seat:?}");
    let stands = frame_of(&bench).expect("the sketch laid");
    let same = stood.origin.distance(stands.origin) < 1e-6 && (stood.x.get() - stands.x.get()).length() < 1e-9;
    assert!(same, "the sketch on a plane shifted by 1 moved: {stood:?} -> {stands:?}");
}

/// A sketch of the bored block an extrusion is made of, put in where the bar stands.
#[derive(Clone, Copy, Debug)]
enum Drawn {
    /// A square on XY beside the block.
    Beside,
    /// A square on the top of the hole, a face the hole makes.
    OnTheTop,
    /// A sketch on XY projecting the outline of the top of the hole as it follows it.
    Following,
}

/// What the extrusion makes of its sketch.
#[derive(Clone, Copy, Debug)]
enum Makes {
    /// A body of its own.
    NewBody,
    /// A cut of the body the hole leaves, which stands past the bar.
    CutOfTheHole,
}

/// Where the bar of the bored block stands when the extrusion is put in.
#[derive(Clone, Copy, Debug)]
enum BarStands {
    /// Before every node.
    AtStart,
    /// After the block, the hole past it.
    AfterBlock,
}

/// THE CHECK OF AN OPERATION PUT IN AT THE BAR ANSWERS WHAT ITS RUN ANSWERS, WHATEVER SKETCH IT READS FROM BELOW: for
/// each sketch of the bored block drawn after the hole (a square beside, a square on the top of the hole, a sketch
/// following the top of the hole), each place of the bar (before everything, after the block) and each thing it makes
/// (a body of its own, a cut of the body of the hole past the bar), its extrusion at the bar is checked and then run -
/// the check lets through what the run makes and refuses what the run refuses, with the same refusal. The check and the
/// run put the node in by one door, on a copy for the check.
#[test]
fn the_check_of_an_operation_at_the_bar_answers_what_its_run_answers_whatever_sketch_it_reads_from_below() {
    let mut faults = Vec::new();
    for drawn in [Drawn::Beside, Drawn::OnTheTop, Drawn::Following] {
        for bar in [BarStands::AtStart, BarStands::AfterBlock] {
            for makes in [Makes::NewBody, Makes::CutOfTheHole] {
                let Bored { mut bench, block, hole } = bored(&format!("timeline-check-{drawn:?}-{bar:?}-{makes:?}"));
                let up = bench.face_towards(hole, Vec3 { x: 0.0, y: 0.0, z: 1.0 });
                let sketch = match drawn {
                    Drawn::Beside => {
                        let beside = bench.sketch();
                        bench.rect(beside, Rect { centre: Point2 { x: 40.0, y: 0.0 }, half: Vec2 { x: 5.0, y: 5.0 } });
                        beside
                    }
                    Drawn::OnTheTop => {
                        let on_top = bench.sketch_on(SketchSeat::Face(bench.face_ref(hole, up)));
                        bench.square(on_top, 2.0);
                        on_top
                    }
                    Drawn::Following => {
                        let follows = bench.sketch();
                        let top = bench.face_ref(hole, up);
                        bench.run(&OpRequest::Sketch(SketchOp::Project(ProjectInto {
                            sketch: follows,
                            source: ProjSource::FaceOutline(top),
                            follow: ProjectionFollow::Associative,
                            usage: EntityUse::Geometry,
                        })));
                        follows
                    }
                };
                bench.settle();
                let at = match bar {
                    BarStands::AtStart => BarAt::StartOfEvery,
                    BarStands::AfterBlock => BarAt::After(block),
                };
                bench.run(&timeline(TimelineOp::SetBar(at)));
                bench.settle();
                let profiles =
                    bench.doc(|doc| doc.sketch(sketch).map(|s| s.contours.ids().collect()).unwrap_or_default());
                let request = bench.create(FeatureKind::Prism(qymcad_doc::PrismFeature {
                    faces: Vec::new(),
                    profiles,
                    extent: Extent::Length { value: Value::literal(3.0) },
                    combine: match makes {
                        Makes::NewBody => Combine::NewBody,
                        Makes::CutOfTheHole => Combine::Cut(Target::Piece(BodyRef { node: hole, slot: BodySlot::OWN })),
                    },
                }));
                let checked = qymcad_ops::OpDoor::check(&bench.session, &request);
                let ran = bench.session.run(&request);
                let agrees = match (&checked, &ran) {
                    (None, qymcad_session::OpOutcome::Done { .. }) => true,
                    (Some(said), qymcad_session::OpOutcome::Refused(refusal)) => said == refusal,
                    (
                        None | Some(_),
                        qymcad_session::OpOutcome::Done { .. }
                        | qymcad_session::OpOutcome::Refused(_)
                        | qymcad_session::OpOutcome::Unchanged
                        | qymcad_session::OpOutcome::Pending
                        | qymcad_session::OpOutcome::Busy,
                    ) => false,
                };
                if !agrees {
                    faults.push(format!("{drawn:?} {makes:?} with the bar {bar:?}: checked {checked:?}, ran {ran:?}"));
                }
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE BAR PUTS NO DATUM ASIDE: the bored block, a plane 30 above XY and a plane 5 above the top of the hole - a face
/// the hole makes - both made after the hole, the bar rolled back to the block: both planes stand built where they
/// stood, the one on the top of the hole kept where it last stood while the hole is aside; the bar at the end, both
/// stand as before. A datum is no step of the history. Reported behaviour: a datum past the bar was hidden and not
/// built.
#[test]
fn a_datum_past_the_bar_stands_built_where_it_stood_whatever_it_lies_on() {
    let Bored { mut bench, block, hole } = bored("timeline-datum-past-bar");
    let up = bench.face_towards(hole, Vec3 { x: 0.0, y: 0.0, z: 1.0 });
    let top = bench.face_ref(hole, up);
    let above_xy = plane_made(&bench.run(&datum(&bench, plane_from(OffsetBase::World(BasePlane::Xy), 30.0))));
    let above_top = plane_made(&bench.run(&datum(&bench, plane_from(OffsetBase::Face(top.face), 5.0))));
    bench.settle();
    let planes: Vec<AnyId> = [above_xy, above_top].into_iter().flatten().map(AnyId::Plane).collect();
    assert_eq!(planes.len(), 2, "GUARD both planes made");
    // where each plane stands, to the micrometre: a place found again may differ in its last bit
    let stand_at = |bench: &Bench| -> Vec<String> {
        planes.iter().map(|plane| format!("{:.6?}", bench.derived().datums().get(plane))).collect()
    };
    let built = |bench: &Bench| -> Vec<Option<qymcad_rebuild::NodeOutcome>> {
        planes
            .iter()
            .map(|plane| {
                bench.doc(|doc| node_holding(doc, *plane).map(|node| node.id)).and_then(|node| bench.state(node))
            })
            .collect()
    };
    let before = stand_at(&bench);
    let mut faults = Vec::new();
    for bar in [BarAt::After(block), BarAt::EndOfEvery] {
        bench.run(&timeline(TimelineOp::SetBar(bar)));
        bench.settle();
        let states = built(&bench);
        if states.iter().any(|state| *state != Some(qymcad_rebuild::NodeOutcome::Built)) {
            faults.push(format!("bar {bar:?}: the planes stand {states:?}, not built"));
        }
        let now = stand_at(&bench);
        if now != before {
            faults.push(format!("bar {bar:?}: the planes stand at {now:?}, not where they stood {before:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A SKETCH ON A DATUM PLANE IS NOT RESEATED BY AN EXTRUSION AT THE BAR: the bored block, a datum plane 30 above XY
/// made after the hole and a sketch on it with a square 10 x 10 beside the block, the bar rolled back to the block -
/// the square extruded 10 at the bar builds, the sketch still stands on that plane and no plane of its own is made:
/// the plane reads no operation and is built wherever the bar stands. Reported behaviour: such a sketch was put on a
/// new datum plane of its own, silently.
#[test]
fn a_sketch_on_a_datum_plane_is_not_reseated_by_an_extrusion_at_the_bar() {
    let Bored { mut bench, block, hole: _ } = bored("timeline-datum-not-reseated");
    let plane = plane_made(&bench.run(&datum(&bench, plane_from(OffsetBase::World(BasePlane::Xy), 30.0))))
        .expect("GUARD: the datum plane");
    let sketch = bench.sketch_on(SketchSeat::Datum(plane));
    bench.rect(sketch, Rect { centre: Point2 { x: 40.0, y: 0.0 }, half: Vec2 { x: 5.0, y: 5.0 } });
    bench.run(&timeline(TimelineOp::SetBar(BarAt::After(block))));
    bench.settle();
    let planes = bench.doc(|doc| doc.planes().len());
    let boxed = bench.prism(sketch, Extent::Length { value: Value::literal(10.0) }, Combine::NewBody);
    bench.settle();
    let seat = bench.doc(|doc| doc.sketch(sketch).map(|s| s.plane.clone()));
    let after = bench.doc(|doc| doc.planes().len());
    assert!(
        bench.state(boxed) == Some(qymcad_rebuild::NodeOutcome::Built)
            && seat == Some(qymcad_doc::SketchPlane::Datum(plane))
            && after == planes,
        "the box {:?}; the sketch stands on {seat:?}; planes {planes} -> {after}",
        bench.state(boxed)
    );
}
