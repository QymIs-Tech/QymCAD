//! An upstream edit rebuilds what stands on it from today's geometry: a pocket on the top of a block goes up with the
//! top, and a sketch on a face of another part follows that face through an edit and a move of its part until the
//! reference is broken, when it stays exactly where it stood. A face of another part asked as the part's own is
//! refused, and a sketch whose reference is removed goes red; a reference to a part turned 30 deg and shifted broken,
//! the sketch keeps its frame, its origin and both its axes. A sketch beside the part extruded into it is held by a
//! reference of its own: broken, the body builds from a copy in its part where it stood; removed, the body is red.

use qymcad_doc::{Combine, CopiesMade, Extent, Target, Value};
use qymcad_math::{Box3, Length, Placement, Point2, Vec3};
use qymcad_ops::{AssemblyOp, MirrorPartSpec, OpRequest, PlaceComponent, SketchSeat};
use qymcad_rebuild::NodeOutcome;

use crate::bench::{Bench, Circle, Pocket, UP, rounding_of};

/// The block of every check: 20 x 20 x 10 mm.
const BLOCK: Vec3 = Vec3 { x: 20.0, y: 20.0, z: 10.0 };

#[test]
fn a_pocket_on_the_top_goes_up_and_down_with_the_top() {
    let mut bench = Bench::new("upstream-pocket");
    let block = bench.block(BLOCK);
    let pocket = bench.pocket(block, Pocket { half: 3.0, depth: Length::mm(3.0) });
    let part = bench.part();
    let mut failures = Vec::new();
    for height in [15.0, 8.0, 10.0] {
        bench.height(block, height);
        if bench.state(pocket) != Some(NodeOutcome::Built) {
            failures.push(format!("height {height}: the pocket stands {:?}", bench.state(pocket)));
            continue;
        }
        let want = 20.0 * 20.0 * height - 6.0 * 6.0 * 3.0;
        let got = bench.part_volume(part);
        if (got - want).abs() > 1e-6 * want {
            failures.push(format!("height {height}: {got:.3} mm^3, want {want:.3}"));
        }
        let floor = bench.edges_at(pocket, height - 3.0).len();
        if floor != 4 {
            failures.push(format!("height {height}: {floor} edges at the floor {} mm, 4 wanted", height - 3.0));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_sketch_on_a_face_of_another_part_follows_it_until_broken() {
    let mut bench = Bench::new("upstream-in-context");
    let source = bench.part();
    let block = bench.block(BLOCK);
    let consumer = bench.new_part(Placement::IDENTITY);
    bench.enter(consumer);
    let top = bench.face_towards(block, UP);
    let face = bench.face_ref(block, top);
    let sketch = bench.sketch_on(SketchSeat::ForeignFace(face));
    bench.circle(sketch, Circle { centre: Point2::ORIGIN, radius: 3.0 });
    let boss = bench.prism(sketch, Extent::Length { value: Value::literal(5.0) }, Combine::Add(Target::PartBody));
    let bottom = |bench: &Bench| match bench.part_body(consumer).map(|b| b.built.mesh().bounds()) {
        Some(Box3::Spanned(span)) => Some(span.min.z),
        Some(Box3::Empty) | None => None,
    };
    let mut failures = Vec::new();
    let mut expect = |bench: &Bench, what: &str, z: f64| match bottom(bench) {
        Some(at) if (at - z).abs() < 1e-6 => {}
        other => failures.push(format!("{what}: the boss stands from {other:?}, from {z} wanted")),
    };
    expect(&bench, "as drawn", 10.0);
    bench.enter(source);
    bench.height(block, 15.0);
    expect(&bench, "the block made 15 tall", 15.0);
    bench.in_root();
    let up = Placement::shift(Vec3 { x: 0.0, y: 0.0, z: 5.0 });
    let place = PlaceComponent { component: source, placement: up };
    let _moved = bench.run(&OpRequest::Assembly(AssemblyOp::Place(place)));
    expect(&bench, "the part of the block moved 5 up", 20.0);
    let reference = bench
        .session
        .read()
        .doc()
        .external_refs()
        .iter()
        .find(|r| r.consumer == consumer)
        .map(|r| r.id)
        .expect("the sketch holds a reference to the face");
    let _broken = bench.run(&OpRequest::Assembly(AssemblyOp::BreakExternalRef(reference)));
    expect(&bench, "the reference broken", 20.0);
    bench.enter(source);
    bench.height(block, 25.0);
    expect(&bench, "the block made 25 tall after the break", 20.0);
    if bench.state(boss) != Some(NodeOutcome::Built) {
        failures.push(format!("the boss stands {:?}", bench.state(boss)));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_fillet_on_a_top_edge_follows_it_by_name_through_edits_above() {
    let mut bench = Bench::new("upstream-fillet-name");
    let block = bench.block(BLOCK);
    let edge = bench.edges_at(block, BLOCK.z).first().copied().expect("an edge of the top");
    let fillet = bench.feature(rounding_of(block, vec![bench.pick(block, edge)]));
    let part = bench.part();
    let mut failures = Vec::new();
    for height in [15.0, 8.0, 10.0] {
        bench.height(block, height);
        let derived = bench.derived().node(fillet).cloned();
        match derived {
            Some(node) if node.outcome == NodeOutcome::Built && node.notes.is_empty() && node.resolved.is_empty() => {}
            other => failures.push(format!("height {height}: the fillet stands {other:?}")),
        }
        if bench.derived().report().found_by_place != 0 {
            failures.push(format!("height {height}: a reference was found by place"));
        }
        // the corner a fillet takes off: the square of the radius less the quarter circle, along the 20 mm edge
        let want = 20.0 * 20.0 * height - (1.0 - std::f64::consts::PI / 4.0) * 0.25 * 20.0;
        let got = bench.part_volume(part);
        // the round takes 0.054 mm^3 of a 20 mm edge; 0.02 mm^3 tells a fillet built from none
        if (got - want).abs() > 0.02 {
            failures.push(format!("height {height}: {got:.3} mm^3, want {want:.3}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// THE PART A SKETCH READ DELETED, THE SKETCH STANDS WHERE IT STOOD: a boss sketched on the top of the block of
/// another part, the part of the block deleted alone, stands on a datum where the top was, from 10 up, and built.
#[test]
fn the_part_a_sketch_read_deleted_leaves_the_sketch_standing_where_it_stood() {
    let mut bench = Bench::new("upstream-source-deleted");
    let source = bench.part();
    let block = bench.block(BLOCK);
    let consumer = bench.new_part(Placement::IDENTITY);
    bench.enter(consumer);
    let top = bench.face_towards(block, UP);
    let face = bench.face_ref(block, top);
    let sketch = bench.sketch_on(SketchSeat::ForeignFace(face));
    bench.circle(sketch, Circle { centre: Point2::ORIGIN, radius: 3.0 });
    let boss = bench.prism(sketch, Extent::Length { value: Value::literal(5.0) }, Combine::Add(Target::PartBody));
    bench.settle();
    bench.in_root();
    let gone = qymcad_ops::DeleteComponent { component: source, dependents: qymcad_ops::Cascade::Alone };
    let _deleted = bench.run(&OpRequest::Assembly(AssemblyOp::Delete(gone)));
    bench.settle();
    let bottom = match bench.part_body(consumer).map(|b| b.built.mesh().bounds()) {
        Some(Box3::Spanned(span)) => Some(span.min.z),
        Some(Box3::Empty) | None => None,
    };
    assert_eq!(bench.state(boss), Some(NodeOutcome::Built), "the boss is not built after its source went");
    assert!(bottom.is_some_and(|z| (z - 10.0).abs() < 1e-6), "the boss stands from {bottom:?}, not from 10");
}

/// A block in its own part and a second part with a sketch on the block's top, read through a reference: the
/// bench, the two parts, the sketch and the boss pushed from it.
struct InContext {
    bench: Bench,
    source: qymcad_doc::Id<qymcad_doc::ComponentRec>,
    consumer: qymcad_doc::Id<qymcad_doc::ComponentRec>,
    sketch: qymcad_doc::Id<qymcad_doc::SketchRec>,
    boss: qymcad_doc::Id<qymcad_doc::Node>,
}

fn in_context(name: &str) -> InContext {
    let mut bench = Bench::new(name);
    let source = bench.part();
    let block = bench.block(BLOCK);
    let consumer = bench.new_part(Placement::IDENTITY);
    bench.enter(consumer);
    let top = bench.face_towards(block, UP);
    let face = bench.face_ref(block, top);
    let own = qymcad_ops::NewSketch { seat: SketchSeat::Face(face.clone()), part: consumer, origin: Point2::ORIGIN };
    let refused = bench.refused(&OpRequest::Sketch(qymcad_ops::SketchOp::Create(own)));
    assert!(
        format!("{refused:?}").contains("sketch-seat-face-of-other-part"),
        "a face of another part asked as the part's own: {refused:?}"
    );
    let sketch = bench.sketch_on(SketchSeat::ForeignFace(face));
    bench.circle(sketch, Circle { centre: Point2::ORIGIN, radius: 3.0 });
    let boss = bench.prism(sketch, Extent::Length { value: Value::literal(5.0) }, Combine::Add(Target::PartBody));
    bench.settle();
    InContext { bench, source, consumer, sketch, boss }
}

/// The reference the consumer holds.
fn reference_of(
    bench: &Bench,
    consumer: qymcad_doc::Id<qymcad_doc::ComponentRec>,
) -> qymcad_doc::Id<qymcad_doc::ExternalRefRec> {
    bench
        .session
        .read()
        .doc()
        .external_refs()
        .iter()
        .find(|r| r.consumer == consumer)
        .map(|r| r.id)
        .expect("the reference")
}

/// A SKETCH ON A FACE OF ANOTHER PART WITH ITS REFERENCE REMOVED STANDS WHERE IT STOOD, MARKED: the boss on the
/// face read through a reference of the assembly; the reference removed, the sketch has no seat - it stands on the
/// plane it stood on, built with the note of its seat lost, and the boss of it builds. A sketch does not depend on the
/// history. Reported behaviour: a sketch whose plane was not found left everything built of it unbuilt.
#[test]
fn a_sketch_on_a_face_of_another_part_with_its_reference_removed_stands_where_it_stood_marked() {
    let InContext { mut bench, consumer, boss, sketch, .. } = in_context("upstream-reference-removed");
    assert_eq!(
        bench.state(boss),
        Some(NodeOutcome::Built),
        "GUARD: the boss on the face read through a reference is built"
    );
    let before = bench.session.read().derived().sketch(sketch).map(|s| s.frame);
    let reference = reference_of(&bench, consumer);
    let _removed = bench.run(&OpRequest::Assembly(AssemblyOp::RemoveExternalRef(reference)));
    bench.settle();
    let after = bench.session.read().derived().sketch(sketch).map(|s| s.frame);
    let node = qymcad_doc::node_holding(bench.session.read().doc(), qymcad_doc::AnyId::Sketch(sketch)).map(|n| n.id);
    let marked = node.is_some_and(|node| {
        bench.session.read().derived().node(node).is_some_and(|n| n.notes.contains(&qymcad_rebuild::NodeNote::SeatLost))
    });
    assert!(marked, "the reference removed, the sketch is not marked as standing where it stood");
    assert_eq!(after, before, "the reference removed, the sketch moved off where it stood");
    assert_eq!(
        bench.state(boss),
        Some(NodeOutcome::Built),
        "the reference removed, the boss of the sketch is not built"
    );
}

#[test]
fn a_reference_to_a_part_turned_and_shifted_broken_leaves_the_sketch_in_its_frame() {
    let InContext { mut bench, source, consumer, sketch, .. } = in_context("upstream-turned-broken");
    bench.in_root();
    let turned = Placement {
        rotation: qymcad_math::Rotation3::about(qymcad_math::Unit3::Z, qymcad_math::Angle::degrees(30.0)),
        shift: Vec3 { x: 12.0, y: -4.0, z: 3.0 },
    };
    let _placed =
        bench.run(&OpRequest::Assembly(AssemblyOp::Place(PlaceComponent { component: source, placement: turned })));
    bench.settle();
    let frame = |bench: &Bench| {
        bench.session.read().derived().sketch(sketch).map(|s| s.frame).expect("the frame of the sketch")
    };
    let live = frame(&bench);
    let reference = reference_of(&bench, consumer);
    let _broken = bench.run(&OpRequest::Assembly(AssemblyOp::BreakExternalRef(reference)));
    bench.settle();
    let frozen = frame(&bench);
    let apart = |a: qymcad_math::Unit3, b: qymcad_math::Unit3| (a.get() - b.get()).length();
    assert!(
        frozen.origin.distance(live.origin) < 1e-9 && apart(frozen.x, live.x) < 1e-9 && apart(frozen.y, live.y) < 1e-9,
        "breaking the reference moved or turned the sketch: {live:?} -> {frozen:?}"
    );
}

/// How far along Z a body is wanted to reach, mm.
#[derive(Clone, Copy, Debug)]
struct Along {
    from: f64,
    to: f64,
}

/// Where the body of `part` reaches along Z, from and to, as the scene would read it.
fn reach_z(bench: &Bench, part: qymcad_doc::Id<qymcad_doc::ComponentRec>) -> Option<qymcad_math::Span3> {
    match bench.part_body(part).map(|b| b.built.mesh().bounds()) {
        Some(Box3::Spanned(span)) => Some(span),
        Some(Box3::Empty) | None => None,
    }
}

/// A FACE OF ANOTHER PART TAKEN AS A PROFILE OR RUN UP TO FOLLOWS THAT PART, as a sketch on such a face does: the block
/// 20 x 20 x 10 of one part; in another part its top extruded 5 as a profile - 2000 mm^3 from z 10 to 15 - and a circle
/// of radius 3 on XY extruded up to that top - from z 0 to 10; the part of the block moved 5 up, the profile stands
/// from 15 to 20 and the column reaches 15. Reported behaviour: a face of another part could not be taken by an
/// extrusion, as a profile or as the face it runs up to.
#[test]
fn a_face_of_another_part_taken_as_a_profile_or_run_up_to_follows_it() {
    let mut bench = Bench::new("upstream-in-context-faces");
    let source = bench.part();
    let block = bench.block(BLOCK);
    let top = bench.face_ref(block, bench.face_towards(block, UP));
    let mut failures = Vec::new();
    let mut expect = |bench: &Bench, what: &str, part, z: Along| match reach_z(bench, part) {
        Some(span) if (span.min.z - z.from).abs() < 1e-6 && (span.max.z - z.to).abs() < 1e-6 => {}
        other => failures.push(format!("{what}: stands {other:?}, from {} to {} wanted", z.from, z.to)),
    };
    let profiled = bench.new_part(Placement::IDENTITY);
    bench.enter(profiled);
    let lid = bench.feature(qymcad_doc::FeatureKind::Prism(qymcad_doc::PrismFeature {
        profiles: Vec::new(),
        faces: vec![top.clone()],
        extent: Extent::Length { value: Value::literal(5.0) },
        combine: Combine::Add(Target::PartBody),
    }));
    bench.settle();
    expect(&bench, "the top as a profile", profiled, Along { from: 10.0, to: 15.0 });
    let column = bench.new_part(Placement::IDENTITY);
    bench.enter(column);
    let sketch = bench.sketch();
    bench.circle(sketch, Circle { centre: Point2::ORIGIN, radius: 3.0 });
    let to_top =
        Extent::ToFace { body: top.body, face: top.face.clone(), side: None, crossing: qymcad_doc::Crossing::First };
    let up_to = bench.prism(sketch, to_top, Combine::Add(Target::PartBody));
    bench.settle();
    expect(&bench, "the column up to the top", column, Along { from: 0.0, to: 10.0 });
    bench.in_root();
    let place = PlaceComponent { component: source, placement: Placement::shift(Vec3 { x: 0.0, y: 0.0, z: 5.0 }) };
    let _moved = bench.run(&OpRequest::Assembly(AssemblyOp::Place(place)));
    bench.settle();
    expect(&bench, "the profile after the block moved 5 up", profiled, Along { from: 15.0, to: 20.0 });
    expect(&bench, "the column after the block moved 5 up", column, Along { from: 0.0, to: 15.0 });
    if bench.state(lid) != Some(NodeOutcome::Built) {
        failures.push(format!("the profile stands {:?}", bench.state(lid)));
    }
    if bench.state(up_to) != Some(NodeOutcome::Built) {
        failures.push(format!("the column stands {:?}", bench.state(up_to)));
    }
    let refs = bench
        .session
        .read()
        .doc()
        .external_refs()
        .iter()
        .filter(|r| r.consumer == profiled || r.consumer == column)
        .count();
    if refs != 2 {
        failures.push(format!("{refs} references held by the two parts, 2 wanted"));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A FACE OF ANOTHER PART TAKEN AS A PROFILE TIES ITS PART, AND A BREAK STAYS: the top of a block of another part
/// extruded 5 in a part of its own - the part is tied to the block's part (a move by hand asks to unlink) by one
/// reference; the reference broken, a circle extruded after it in the same part makes no reference again, and the
/// extrusion of the top stands refused, asking for the face again. Reported behaviour: a reference broken by hand was
/// made again by the next write of the part.
#[test]
fn a_face_of_another_part_taken_as_a_profile_ties_its_part_and_a_break_stays() {
    let mut bench = Bench::new("upstream-in-context-break");
    let block = bench.block(BLOCK);
    let top = bench.face_ref(block, bench.face_towards(block, UP));
    let profiled = bench.new_part(Placement::IDENTITY);
    bench.enter(profiled);
    let lid = bench.feature(qymcad_doc::FeatureKind::Prism(qymcad_doc::PrismFeature {
        profiles: Vec::new(),
        faces: vec![top],
        extent: Extent::Length { value: Value::literal(5.0) },
        combine: Combine::Add(Target::PartBody),
    }));
    bench.settle();
    let ties = bench.doc(|doc| qymcad_ops::ties_of(doc, profiled));
    let [tie] = ties[..] else { panic!("the part of the extrusion is tied by {ties:?}, one reference wanted") };
    let _broken = bench.run(&OpRequest::Assembly(AssemblyOp::BreakExternalRef(tie)));
    let sketch = bench.sketch();
    bench.circle(sketch, Circle { centre: Point2 { x: 30.0, y: 0.0 }, radius: 3.0 });
    let _boss = bench.extrude(sketch, 3.0);
    bench.settle();
    let refs = bench.doc(|doc| doc.external_refs().iter().filter(|r| r.consumer == profiled).count());
    let stands = bench.state(lid);
    assert_eq!(refs, 0, "references of the part after the break and another extrusion");
    assert_ne!(stands, Some(NodeOutcome::Built), "the extrusion of the top after its reference was broken");
}

/// Where the body of `part` reaches along X, from and to, as the scene would read it.
fn reach_x(bench: &Bench, part: qymcad_doc::Id<qymcad_doc::ComponentRec>) -> Option<Along> {
    reach_z(bench, part).map(|span| Along { from: span.min.x, to: span.max.x })
}

/// A SKETCH BESIDE THE PART EXTRUDED INTO IT STANDS ON THE SKETCH WHEREVER EITHER PART IS MOVED: a square of 10 about
/// the origin drawn in one part; a second part placed 50 along X, and the square extruded 10 into it - its body stands
/// on the square, from -55 to -45 in the frame of the second part; the first part moved 10 along X, the body follows
/// to -45 .. -35; the second part moved back to the origin, it stands at 5 .. 15.
///
/// Reported behaviour: a body could not be extruded from a sketch lying beside the part.
#[test]
fn a_sketch_beside_the_part_extruded_into_it_stands_on_the_sketch_wherever_either_part_is_moved() {
    let mut bench = Bench::new("upstream-sketch-beside");
    let source = bench.part();
    let sketch = bench.sketch();
    bench.square(sketch, 5.0);
    let contours: Vec<_> = bench.sketch_held(sketch).contours.ids().collect();
    let shift = |x: f64| Placement::shift(Vec3 { x, y: 0.0, z: 0.0 });
    let target = bench.new_part(shift(50.0));
    bench.enter(target);
    let body = bench.feature(qymcad_doc::FeatureKind::Prism(qymcad_doc::PrismFeature {
        profiles: contours,
        faces: Vec::new(),
        extent: Extent::Length { value: Value::literal(10.0) },
        combine: Combine::NewBody,
    }));
    bench.settle();
    let mut failures = Vec::new();
    if bench.state(body) != Some(NodeOutcome::Built) {
        failures.push(format!("the extrusion of the sketch beside stands {:?}", bench.state(body)));
    }
    let mut expect = |bench: &Bench, what: &str, want: Along| match reach_x(bench, target) {
        Some(at) if (at.from - want.from).abs() < 1e-6 && (at.to - want.to).abs() < 1e-6 => {}
        other => failures.push(format!("{what}: stands {other:?}, {want:?} wanted")),
    };
    expect(&bench, "extruded", Along { from: -55.0, to: -45.0 });
    bench.in_root();
    let _moved = bench
        .run(&OpRequest::Assembly(AssemblyOp::Place(PlaceComponent { component: source, placement: shift(10.0) })));
    bench.settle();
    expect(&bench, "the part of the sketch moved 10 along X", Along { from: -45.0, to: -35.0 });
    let _moved =
        bench.run(&OpRequest::Assembly(AssemblyOp::Place(PlaceComponent { component: target, placement: shift(0.0) })));
    bench.settle();
    expect(&bench, "the part of the body moved to the origin", Along { from: 5.0, to: 15.0 });
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A square of 10 about the origin drawn in one part placed by `placement`, and a second part placed 50 along X with
/// the square extruded 10 into it: the bench, the two parts, the sketch and the extrusion.
struct Beside {
    bench: Bench,
    source: qymcad_doc::Id<qymcad_doc::ComponentRec>,
    target: qymcad_doc::Id<qymcad_doc::ComponentRec>,
    sketch: qymcad_doc::Id<qymcad_doc::SketchRec>,
    body: qymcad_doc::Id<qymcad_doc::Node>,
}

fn beside(name: &str, placement: Placement) -> Beside {
    let mut bench = Bench::new(name);
    let source = bench.part();
    let sketch = bench.sketch();
    bench.square(sketch, 5.0);
    let contours: Vec<_> = bench.sketch_held(sketch).contours.ids().collect();
    let target = bench.new_part(Placement::shift(Vec3 { x: 50.0, y: 0.0, z: 0.0 }));
    bench.in_root();
    let _moved = bench.run(&OpRequest::Assembly(AssemblyOp::Place(PlaceComponent { component: source, placement })));
    bench.enter(target);
    let body = bench.feature(qymcad_doc::FeatureKind::Prism(qymcad_doc::PrismFeature {
        profiles: contours,
        faces: Vec::new(),
        extent: Extent::Length { value: Value::literal(10.0) },
        combine: Combine::NewBody,
    }));
    bench.settle();
    Beside { bench, source, target, sketch, body }
}

/// The sources of the references `part` holds.
fn sources_of(bench: &Bench, part: qymcad_doc::Id<qymcad_doc::ComponentRec>) -> Vec<qymcad_doc::ExternalSource> {
    bench.doc(|doc| doc.external_refs().iter().filter(|r| r.consumer == part).map(|r| r.source.clone()).collect())
}

/// The places the part of the sketch is put at: shifted along X, turned 30 deg about Z and shifted, tilted 20 deg about
/// X and turned about Z - a sketch whose plane faces another way and whose X is turned.
fn placements() -> [Placement; 3] {
    let turned =
        |axis: qymcad_math::Unit3, deg: f64| qymcad_math::Rotation3::about(axis, qymcad_math::Angle::degrees(deg));
    [
        Placement::shift(Vec3 { x: 10.0, y: 0.0, z: 0.0 }),
        Placement { rotation: turned(qymcad_math::Unit3::Z, 30.0), shift: Vec3 { x: 12.0, y: -4.0, z: 3.0 } },
        Placement {
            rotation: turned(qymcad_math::Unit3::Z, -50.0).after(turned(qymcad_math::Unit3::X, 20.0)),
            shift: Vec3 { x: 5.0, y: 7.0, z: -2.0 },
        },
    ]
}

/// The box a body stood in, and the box it stands in now.
struct Boxes {
    /// Where it stood.
    stood: Option<qymcad_math::Span3>,
    /// Where it stands now.
    now: Option<qymcad_math::Span3>,
}

/// Whether the two boxes of `boxes` are one to a millionth of a millimetre.
fn same_box(boxes: &Boxes) -> bool {
    match boxes.stood {
        Some(a) => boxes.now.is_some_and(|b| a.min.distance(b.min) < 1e-6 && a.max.distance(b.max) < 1e-6),
        None => boxes.now.is_none(),
    }
}

/// A SKETCH BESIDE THE PART EXTRUDED INTO IT IS LISTED AS A REFERENCE, AND ITS BREAK LEAVES THE BODY WHERE IT STOOD,
/// wherever the part of the sketch stands (shifted, turned, tilted): the square of one part extruded into a part placed
/// 50 along X - the second part holds one reference, to the sketch; the reference broken, the part holds none, the
/// extrusion builds from a copy of the square in its own part, its box where it stood; the part of the sketch moved on
/// by 20 along Y, the body no longer follows.
#[test]
fn a_sketch_beside_the_part_extruded_into_it_is_listed_as_a_reference_and_its_break_leaves_the_body_where_it_stood() {
    let mut failures = Vec::new();
    for placement in placements() {
        let at = format!("{placement:?}");
        let Beside { mut bench, source, target, sketch, body } =
            beside(&format!("upstream-sketch-broken-{}", placement.shift.x), placement);
        let held = sources_of(&bench, target);
        if held != vec![qymcad_doc::ExternalSource::Sketch { sketch }] {
            failures
                .push(format!("{at}: the part of the extrusion holds {held:?}, one reference to the sketch wanted"));
        }
        let stood = reach_z(&bench, target);
        let reference = reference_of(&bench, target);
        let _broken = bench.run(&OpRequest::Assembly(AssemblyOp::BreakExternalRef(reference)));
        bench.settle();
        let broken = reach_z(&bench, target);
        let left = sources_of(&bench, target);
        let reads_beside = bench.doc(|doc| doc.node(body).map(|node| qymcad_doc::foreign_sketches(doc, node)));
        let state = bench.state(body);
        bench.in_root();
        let on = Placement { shift: placement.shift + Vec3 { x: 0.0, y: 20.0, z: 0.0 }, ..placement };
        let _moved =
            bench.run(&OpRequest::Assembly(AssemblyOp::Place(PlaceComponent { component: source, placement: on })));
        bench.settle();
        let moved = reach_z(&bench, target);
        if stood.is_none() || !same_box(&Boxes { stood, now: broken }) || !same_box(&Boxes { stood, now: moved }) {
            failures.push(format!(
                "{at}: the body stood {stood:?}, after the break {broken:?}, the sketch moved {moved:?}"
            ));
        }
        if !left.is_empty() || reads_beside != Some(Vec::new()) || state != Some(NodeOutcome::Built) {
            failures.push(format!("{at}: after the break the part holds {left:?}, reads {reads_beside:?}, {state:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A SKETCH BESIDE THE PART WITH ITS REFERENCE REMOVED TURNS THE EXTRUSION RED in words of a sketch, as a face read
/// does, AND STAYS SO: the reference removed, the extrusion of the square of another part is not built and says the
/// reference to the sketch was removed; a box extruded after it in the same part makes no reference again, and the
/// extrusion stays red.
#[test]
fn a_sketch_beside_the_part_with_its_reference_removed_turns_the_extrusion_red_and_stays_so() {
    let Beside { mut bench, target, body, .. } =
        beside("upstream-sketch-beside-removed", Placement::shift(Vec3 { x: 10.0, y: 0.0, z: 0.0 }));
    assert_eq!(bench.state(body), Some(NodeOutcome::Built), "GUARD: the extrusion of the sketch beside is built");
    let reference = reference_of(&bench, target);
    let _removed = bench.run(&OpRequest::Assembly(AssemblyOp::RemoveExternalRef(reference)));
    bench.settle();
    let removed = bench.state(body);
    let own = bench.sketch();
    bench.square(own, 2.0);
    let _boss = bench.extrude(own, 3.0);
    bench.settle();
    let after = bench.state(body);
    let refs = sources_of(&bench, target);
    let red = |state: &Option<NodeOutcome>| {
        matches!(state, Some(NodeOutcome::Failed { .. } | NodeOutcome::Unbuilt { .. }))
            // the refusal reaches the node said: its words are those of a foreign sketch no longer held
            && format!("{state:?}").contains("rebuild-foreign-sketch-unheld")
    };
    assert!(
        red(&removed) && red(&after) && refs.is_empty(),
        "the reference removed the extrusion stands {removed:?}; after a box of the part {after:?}, holding {refs:?}"
    );
}

/// How an extrusion of the column meets the ball of another part, and where it is wanted to reach along Z.
struct ToBall {
    extent: fn(&qymcad_doc::FaceRef) -> Extent,
    what: &'static str,
    reach: Along,
    moved: Along,
}

/// What a column of `part` reaches along Z against `z`, the words of a miss added to `failures`.
fn reaches(bench: &Bench, part: qymcad_doc::Id<qymcad_doc::ComponentRec>, z: Along, failures: &mut Vec<String>) {
    match reach_z(bench, part) {
        Some(span) if (span.min.z - z.from).abs() < 0.05 && (span.max.z - z.to).abs() < 0.05 => {}
        other => failures.push(format!("stands {other:?}, {z:?} wanted")),
    }
}

/// A CURVED FACE OF ANOTHER PART IS RUN UP TO OR FOLLOWED AS ITSELF: a ball of radius 10 about (0, 0, 20) in one part;
/// in another a circle of radius 3 on XY extruded up to the ball's round runs from z 0 to where the round stands over
/// the circle's rim, 20 - sqrt(100 - 9) = 10.461; along the round 2 deep it keeps the layer under the ball's bottom,
/// from 10 at the middle to 20 - sqrt(64 - 9) = 12.584 at the rim, and with its walls to the centre to 20 - 0.8
/// sqrt(91) = 12.369 there. The ball's part moved 5 up, both follow it. Reported behaviour: a curved face of another
/// part was refused as not flat; only its plane could be reached.
#[test]
fn a_curved_face_of_another_part_is_run_up_to_or_followed_as_itself() {
    let rows = [
        ToBall {
            extent: |round| Extent::ToFace {
                body: round.body,
                face: round.face.clone(),
                side: None,
                crossing: qymcad_doc::Crossing::First,
            },
            what: "up to the round",
            reach: Along { from: 0.0, to: 20.0 - 91.0_f64.sqrt() },
            moved: Along { from: 0.0, to: 25.0 - 91.0_f64.sqrt() },
        },
        ToBall {
            extent: |round| Extent::AlongFace {
                body: round.body,
                face: round.face.clone(),
                depth: Value::literal(2.0),
                walls: qymcad_doc::LayerWalls::Straight,
            },
            what: "along the round",
            reach: Along { from: 10.0, to: 20.0 - 55.0_f64.sqrt() },
            moved: Along { from: 15.0, to: 25.0 - 55.0_f64.sqrt() },
        },
        ToBall {
            extent: |round| Extent::AlongFace {
                body: round.body,
                face: round.face.clone(),
                depth: Value::literal(2.0),
                walls: qymcad_doc::LayerWalls::NormalToFace,
            },
            what: "along the round, the walls to its centre",
            reach: Along { from: 10.0, to: 20.0 - 0.8 * 91.0_f64.sqrt() },
            moved: Along { from: 15.0, to: 25.0 - 0.8 * 91.0_f64.sqrt() },
        },
    ];
    let mut failures = Vec::new();
    for row in rows {
        let mut bench = Bench::new("upstream-curved-face-of-another-part");
        let source = bench.part();
        let ball = bench.feature(qymcad_doc::FeatureKind::Primitive(qymcad_doc::PrimitiveFeature {
            shape: qymcad_doc::PrimitiveShape::Sphere { radius: Value::literal(10.0) },
            placement: Placement::shift(Vec3 { x: 0.0, y: 0.0, z: 20.0 }),
            combine: Combine::NewBody,
        }));
        bench.settle();
        let name = bench.body(ball).built.faces().first().map(|f| f.name).expect("the round of the ball");
        let round = bench.face_ref(ball, name);
        let column = bench.new_part(Placement::IDENTITY);
        bench.enter(column);
        let sketch = bench.sketch();
        bench.circle(sketch, Circle { centre: Point2::ORIGIN, radius: 3.0 });
        let node = bench.prism(sketch, (row.extent)(&round), Combine::Add(Target::PartBody));
        bench.settle();
        let mut missed = Vec::new();
        reaches(&bench, column, row.reach, &mut missed);
        if bench.state(node) != Some(NodeOutcome::Built) {
            missed.push(format!("stands {:?}", bench.state(node)));
        }
        bench.in_root();
        let place = PlaceComponent { component: source, placement: Placement::shift(Vec3 { x: 0.0, y: 0.0, z: 5.0 }) };
        let _moved = bench.run(&OpRequest::Assembly(AssemblyOp::Place(place)));
        bench.settle();
        reaches(&bench, column, row.moved, &mut missed);
        failures.extend(missed.into_iter().map(|miss| format!("{}: {miss}", row.what)));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A SKETCH STANDS ON A FACE OF A PART MADE AFTER A MIRROR OF ITS OWN PART: a block in the first part, the part
/// mirrored, a second part with a block of its own made after the mirror; in the first part a sketch laid on the top of
/// the second's block, a circle extruded from it 5 - the sketch is laid, the boss built on the top at 10. A sketch is
/// no step of the history: no order refuses it. Reported behaviour: in a part mirrored into another, a sketch on a face
/// of a part seen in context was refused as "the operation would stand before what it reads".
#[test]
fn a_sketch_on_a_face_of_a_part_made_after_a_mirror_of_its_own_part_is_laid_and_extruded() {
    let mut bench = Bench::new("sketch-after-mirror");
    let source = bench.part();
    let _block = bench.block(BLOCK);
    let root = bench.root();
    bench.in_root();
    let plane =
        qymcad_math::Plane { origin: qymcad_math::Point3 { x: 50.0, y: 0.0, z: 0.0 }, normal: qymcad_math::Unit3::X };
    let _mirrored = bench.run(&OpRequest::Assembly(AssemblyOp::MirrorPart(MirrorPartSpec {
        source,
        plane,
        into: root,
        made: CopiesMade::Clones,
    })));
    let other = bench.new_part(Placement::shift(Vec3 { x: 0.0, y: 40.0, z: 0.0 }));
    bench.enter(other);
    let neighbour = bench.block(BLOCK);
    bench.enter(source);
    let top = bench.face_towards(neighbour, UP);
    let face = bench.face_ref(neighbour, top);
    let sketch = bench.sketch_on(SketchSeat::ForeignFace(face));
    bench.circle(sketch, Circle { centre: Point2::ORIGIN, radius: 3.0 });
    let boss = bench.prism(sketch, Extent::Length { value: Value::literal(5.0) }, Combine::Add(Target::PartBody));
    let built = bench.state(boss);
    let span = bench.body(boss).built.mesh().bounds();
    assert!(
        built == Some(NodeOutcome::Built) && matches!(span, Box3::Spanned(s) if (s.max.z - 15.0).abs() < 1e-6),
        "the boss on the neighbour's top stands {built:?}, spanning {span:?}"
    );
}

/// A SKETCH AND ITS BOSS IN A MIRRORED PART ARE MIRRORED: a block in a part, the part mirrored; then in the part a
/// sketch on XY, a circle R3 in it extruded 5 onto the block - the mirror holds the grown part, block and boss, as a
/// sketch on a plane of the part stands above the mirror like any node of the part.
#[test]
fn a_sketch_and_its_boss_in_a_mirrored_part_are_mirrored() {
    let mut bench = Bench::new("sketch-in-mirrored-part");
    let source = bench.part();
    let _block = bench.block(BLOCK);
    let root = bench.root();
    bench.in_root();
    let plane =
        qymcad_math::Plane { origin: qymcad_math::Point3 { x: 50.0, y: 0.0, z: 0.0 }, normal: qymcad_math::Unit3::X };
    let made = bench.run(&OpRequest::Assembly(AssemblyOp::MirrorPart(MirrorPartSpec {
        source,
        plane,
        into: root,
        made: CopiesMade::Clones,
    })));
    let mirrored = made
        .iter()
        .find_map(|id| if let qymcad_doc::AnyId::Component(c) = id { Some(*c) } else { None })
        .expect("the mirrored part");
    bench.enter(source);
    let sketch = bench.sketch();
    bench.circle(sketch, Circle { centre: Point2 { x: 10.0, y: 10.0 }, radius: 3.0 });
    let _boss = bench.prism(sketch, Extent::Length { value: Value::literal(15.0) }, Combine::Add(Target::PartBody));
    let grown = bench.part_volume(source);
    let held = bench.part_volume(mirrored);
    assert!(
        grown > 4000.0 + 1.0 && (held - grown).abs() < 1e-6 * grown,
        "the part grown to {grown} by its boss, the mirror holds {held}"
    );
}
