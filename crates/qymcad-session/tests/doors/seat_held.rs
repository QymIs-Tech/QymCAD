//! THE AXES OF A SKETCH ON A FACE HOLD AS THE FACE TILTS: a sketch made on a face keeps the way its X ran when it was
//! made, laid on the face as it turns, across every tilt - the rule that chooses the axes of a new sketch reads the
//! normal against a threshold near the world's Z (2.56 deg), and a face turned across it must not turn the sketch a
//! quarter.
//!
//! Reported behaviour: a sketch on a face turned by 90 deg after an edit above it, and the projections, the profiles
//! and what was built of them went with it.

use qymcad_doc::{Combine, FeatureKind, Id, MoveBy, Node, Target, Value, XyzValues};
use qymcad_math::{Angle, Frame3, Placement, Plane, Point3, Rotation3, Unit3, Vec3};
use qymcad_ops::{FeatureOp, MoveBody, OpRequest, SketchSeat};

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
/// turned every way: a part placed turned in the assembly, entered, a block in it turned 2 deg about Y and a sketch made
/// on its top - the sketch's X, in the frame of the part, is the X a face of that normal is seen with from outside in
/// the part, whatever way the part stands in the world.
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
