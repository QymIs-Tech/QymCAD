//! THE AXES OF A SKETCH ON A FACE HOLD AS THE FACE TILTS: a sketch made on a face keeps the way its X ran when it was
//! made, laid on the face as it turns, across every tilt - the rule that chooses the axes of a new sketch reads the
//! normal against a threshold near the world's Z (2.56 deg), and a face turned across it must not turn the sketch a
//! quarter.
//!
//! Reported behaviour: a sketch on a face turned by 90 deg after an edit above it, and the projections, the profiles
//! and what was built of them went with it.

use qymcad_doc::{AnyId, Combine, FeatureKind, Id, ItemRef, MoveBy, Node, Target, Value, XyzValues, world_of};
use qymcad_math::{Angle, Frame3, Placement, Plane, Point2, Point3, Rotation3, Unit3, Vec3};
use qymcad_ops::{AssemblyOp, FeatureOp, MoveBody, OpRequest, PlaceComponent, SketchSeat};

use crate::bench::{Bench, Block};

/// Three numbers as values.
fn xyz(at: Vec3) -> XyzValues {
    XyzValues { x: Value::literal(at.x), y: Value::literal(at.y), z: Value::literal(at.z) }
}

/// The body of `node` turned about the world's Y by `deg` more.
fn turned(bench: &mut Bench, node: Id<Node>, deg: f64) {
    let step = MoveBy { shift: xyz(Vec3::ZERO), turn: xyz(Vec3 { x: 0.0, y: deg, z: 0.0 }) };
    let body = Bench::body_ref(node);
    bench.run(&OpRequest::Feature(FeatureOp::MoveBody(Box::new(MoveBody { body, part: bench.part(), step }))));
    bench.settle();
}

/// The node that moves the body.
fn move_node(bench: &Bench) -> Id<Node> {
    bench
        .doc(|view| view.timeline().in_order().find(|n| matches!(n.kind, FeatureKind::Move(_))).map(|n| n.id))
        .expect("the move")
}

/// The top of a block turned `deg` about Y: its normal.
fn top_at(deg: f64) -> Vec3 {
    let a = Angle::degrees(deg);
    Vec3 { x: a.sin(), y: 0.0, z: a.cos() }
}

/// THE X OF A SKETCH ON A TILTED TOP HOLDS ACROSS THE THRESHOLD, over tilts on both sides of it: the block 40 x 30 x 10
/// turned about Y by the first tilt, a sketch made on its top; the turn taken on to the second tilt - the sketch's X
/// turns with the face by no more than the face turned (and stays square to its normal), where the rule alone would
/// turn it a quarter (from along the world's X to along its Y) between 2 and 3 deg.
#[test]
fn the_x_of_a_sketch_on_a_tilted_face_holds_as_the_face_turns_across_the_threshold() {
    let tilts = [[2.0, 3.0], [3.0, 2.0], [1.0, 5.0], [-2.0, -3.0]];
    let mut faults = Vec::new();
    for [first, second] in tilts {
        let mut bench = Bench::new("seat-held-x");
        let size = Vec3 { x: 40.0, y: 30.0, z: 10.0 };
        let block = bench.box_primitive(Block { size, at: Vec3::ZERO, combine: Combine::Add(Target::PartBody) });
        turned(&mut bench, block, first);
        let moved = move_node(&bench);
        let top = bench.face_towards(moved, top_at(first));
        let sketch = bench.sketch_on(SketchSeat::Face(bench.face_ref(moved, top)));
        bench.settle();
        let x_of = |bench: &Bench| bench.derived().sketch(sketch).map(|derived| derived.frame.x);
        let made = x_of(&bench);
        turned(&mut bench, block, second - first);
        let after = x_of(&bench);
        let normal = top_at(second);
        let held = match (made, after) {
            (Some(was), Some(now)) => {
                let turn = was.get().dot(now.get()).clamp(-1.0, 1.0).acos().to_degrees();
                turn <= (second - first).abs() + 1e-6 && now.get().dot(normal).abs() < 1e-9
            }
            _ => false,
        };
        if !held {
            faults.push(format!("{first} -> {second} deg: the X made {made:?}, after {after:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// How a part stands in its assembly.
#[derive(Clone, Copy, Debug)]
struct PartTurn {
    /// The axis it is turned about.
    axis: Unit3,
    /// By how much, deg.
    deg: f64,
}

/// A SKETCH MADE ON A FACE OF A PART TURNED IN ITS ASSEMBLY TAKES THE X OF THE PART'S OWN FACE, for parts standing
/// turned every way: a part placed turned in the assembly, entered, a block in it turned 2 deg about Y and a sketch
/// made on its top - the sketch's X, in the frame of the part, is the X a face of that normal is seen with from outside
/// in the part, whatever way the part stands in the world.
#[test]
fn a_sketch_on_a_face_of_a_turned_part_takes_the_x_of_the_face_in_the_part() {
    let turns = [
        PartTurn { axis: Unit3::Z, deg: 0.0 },
        PartTurn { axis: Unit3::Z, deg: 90.0 },
        PartTurn { axis: Unit3::X, deg: 30.0 },
        PartTurn { axis: Unit3::Y, deg: -60.0 },
    ];
    let mut faults = Vec::new();
    for turn in turns {
        let mut bench = Bench::new("seat-held-turned-part");
        let placement =
            Placement { rotation: Rotation3::about(turn.axis, Angle::degrees(turn.deg)), ..Placement::IDENTITY };
        let part = bench.new_part(placement);
        bench.enter(part);
        let size = Vec3 { x: 40.0, y: 30.0, z: 10.0 };
        let block = bench.box_primitive(Block { size, at: Vec3::ZERO, combine: Combine::Add(Target::PartBody) });
        turned(&mut bench, block, 2.0);
        let moved = move_node(&bench);
        let top = bench.face_towards(moved, top_at(2.0));
        let sketch = bench.sketch_on(SketchSeat::Face(bench.face_ref(moved, top)));
        bench.settle();
        let made = bench.derived().sketch(sketch).map(|derived| derived.frame.x);
        let normal = top_at(2.0).unit().expect("a direction");
        let wanted = Frame3::from_normal(Plane { origin: Point3::ORIGIN, normal }, Angle::ZERO).x;
        if !made.is_some_and(|x| (x.get() - wanted.get()).length() < 1e-9) {
            faults.push(format!("{turn:?}: the X made {made:?}, wanted {wanted:?} in the part"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// How the two parts of a case stand in their assembly.
#[derive(Clone, Copy, Debug)]
struct Stands {
    /// The part holding the face.
    source: Rotation3,
    /// The part holding the sketch.
    consumer: Rotation3,
}

/// A SKETCH ON A FACE OF ANOTHER PART HOLDS ITS X AND TURNS WITH THAT PART, over parts standing turned and not: a part
/// holds a block turned 2 deg about Y; a second part takes a sketch on the block's top - its X, in its own part, is the
/// X the face carried there is seen with from outside, as the tool shows the new sketch; the block turned on to 3 deg
/// (across the threshold of the rule from outside where the parts stand unturned), the X swings by no more than 1 deg;
/// the first part turned 40 deg, the X turns with it as it stands; the sketch shifted and turned on the face and
/// the reference broken, its X and its origin stay as they stood.
#[test]
fn a_sketch_on_a_face_of_another_part_holds_its_x_and_turns_with_that_part() {
    let cases = [
        Stands { source: Rotation3::IDENTITY, consumer: Rotation3::IDENTITY },
        Stands {
            source: Rotation3::about(Unit3::X, Angle::degrees(30.0)),
            consumer: Rotation3::about(Unit3::Z, Angle::degrees(-50.0)),
        },
    ];
    let mut faults = Vec::new();
    for case in cases {
        faults.extend(foreign_case(case).into_iter().map(|fault| format!("{case:?}: {fault}")));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The faults of one case of [`a_sketch_on_a_face_of_another_part_holds_its_x_and_turns_with_that_part`].
fn foreign_case(stands: Stands) -> Vec<String> {
    let mut bench = Bench::new("seat-held-foreign");
    let tilt = stands.source;
    let source = bench.new_part(Placement { rotation: tilt, ..Placement::IDENTITY });
    let consumer = bench.new_part(Placement { rotation: stands.consumer, ..Placement::IDENTITY });
    bench.enter(source);
    let size = Vec3 { x: 40.0, y: 30.0, z: 10.0 };
    let block = bench.box_primitive(Block { size, at: Vec3::ZERO, combine: Combine::Add(Target::PartBody) });
    turned(&mut bench, block, 2.0);
    let moved = move_node(&bench);
    let top = bench.face_towards(moved, top_at(2.0));
    let face = bench.face_ref(moved, top);
    bench.in_root();
    bench.enter(consumer);
    let sketch = bench.sketch_on(SketchSeat::ForeignFace(face));
    bench.settle();
    let x_of = |bench: &Bench| bench.derived().sketch(sketch).map(|derived| derived.frame.x.get());
    let made = x_of(&bench);
    // the face's normal in the sketch's part: turned with the first part, brought back from the world into the second
    let carried = stands.consumer.inverse().after(tilt).apply_unit(top_at(2.0).unit().expect("a direction"));
    let shown = Frame3::from_normal(Plane { origin: Point3::ORIGIN, normal: carried }, Angle::ZERO).x.get();
    bench.in_root();
    bench.enter(source);
    turned(&mut bench, block, 1.0);
    let tilted = x_of(&bench);
    bench.in_root();
    let more =
        Placement { rotation: Rotation3::about(Unit3::Y, Angle::degrees(40.0)).after(tilt), ..Placement::IDENTITY };
    bench.run(&OpRequest::Assembly(AssemblyOp::Place(PlaceComponent { component: source, placement: more })));
    bench.settle();
    let placed = x_of(&bench);
    // where each part stands now, as the assembly placed it
    let stands_now =
        |bench: &Bench, part| bench.doc(|doc| world_of(&doc, ItemRef::Record(AnyId::Component(part))).ok());
    let turn = stands_now(&bench, source).zip(stands_now(&bench, consumer)).map(|(was, at)| {
        let before = Placement { rotation: tilt, ..Placement::IDENTITY };
        at.rotation.inverse().after(was.rotation).after(before.rotation.inverse()).after(stands.consumer)
    });
    let own = qymcad_ops::SketchOrigin { sketch, at: Point2 { x: 3.0, y: 4.0 }, turn: Angle::degrees(25.0) };
    let _moved = bench.run(&OpRequest::Sketch(qymcad_ops::SketchOp::SetOrigin(own)));
    bench.settle();
    let frame_of = |bench: &Bench| bench.derived().sketch(sketch).map(|derived| derived.frame);
    let stood = frame_of(&bench);
    let reference =
        bench.doc(|doc| doc.external_refs().iter().map(|r| r.id).next()).expect("the reference to the face");
    bench.run(&OpRequest::Assembly(AssemblyOp::BreakExternalRef(reference)));
    bench.settle();
    let broken = frame_of(&bench);
    let angle = |a: Vec3, b: Vec3| a.dot(b).clamp(-1.0, 1.0).acos().to_degrees();
    let mut faults = Vec::new();
    if !made.is_some_and(|x| (x - shown).length() < 1e-9) {
        faults.push(format!("made: {made:?}, the tool shows {shown:?}"));
    }
    if !made.zip(tilted).is_some_and(|(was, now)| angle(was, now) <= 1.0 + 1e-6) {
        faults.push(format!("the block turned on 1 deg: {made:?} -> {tilted:?}"));
    }
    let followed = tilted.zip(turn).map(|(x, turn)| turn.apply(x));
    if !followed.zip(placed).is_some_and(|(want, got)| (want - got).length() < 1e-6) {
        faults.push(format!("the part turned 40 deg: {placed:?}, wanted {followed:?}"));
    }
    let same = |was: Frame3, now: Frame3| {
        (was.x.get() - now.x.get()).length() < 1e-6 && was.origin.distance(now.origin) < 1e-6
    };
    if !stood.zip(broken).is_some_and(|(was, now)| same(was, now)) {
        faults.push(format!("the reference broken: {stood:?} -> {broken:?}"));
    }
    faults
}
