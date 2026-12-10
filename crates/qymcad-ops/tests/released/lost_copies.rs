//! A PATTERN NEVER STANDS GREEN HAVING LOST ITS COPIES: on a hollow body of revolution - a section turned whole about
//! the Y axis of its sketch, its top taken off as a shell 1.2 thick - a ring of copies about the Z axis of the part
//! either holds more faces than its source or stands red; nothing between. Where the kernel gives an empty shape for a
//! union of copies, that shape is no copy of the body. On the section with a straight inner wall the ring builds, green
//! and multiplied, so the rule bans no pattern.

use qymcad_doc::{
    ArrayAxis, Axis2, CircularArrayFeature, Combine, FeatureKind, Id, Node, RevolveAxis, RevolveFeature, ShellFeature,
    ShellSide, Turn, Value, Way,
};
use qymcad_math::{Point2, Vec3};

use crate::bench::Bench;
use crate::kit::{Came, Leg, contours_of, face_facing, lines, made_node, make};

/// A ring of copies of a hollow body of revolution: where its section starts out along X, how many copies, over how
/// many degrees.
#[derive(Clone, Copy, Debug)]
struct Ring {
    inner: f64,
    count: f64,
    angle: f64,
}

/// The hollow body of revolution of `ring`: the section (inner, 0), (15, 0), (15, 16), (8, 16) turned whole about the
/// Y axis of its sketch, its top taken off by a shell 1.2 thick inwards; the shell's node.
fn hollow(bench: &mut Bench, ring: Ring) -> Id<Node> {
    let sketch = bench.sketch();
    let corners = [
        Point2 { x: ring.inner, y: 0.0 },
        Point2 { x: 15.0, y: 0.0 },
        Point2 { x: 15.0, y: 16.0 },
        Point2 { x: 8.0, y: 16.0 },
    ];
    let legs: Vec<Leg> =
        (0..corners.len()).map(|k| Leg { from: corners[k], to: corners[(k + 1) % corners.len()] }).collect();
    let _drawn = lines(bench, sketch, &legs);
    let turned = made_node(
        bench,
        FeatureKind::Revolve(RevolveFeature {
            profiles: contours_of(bench, sketch),
            axis: RevolveAxis::Sketch(Axis2::Y),
            turn: Turn { angle: Value::literal(360.0), way: Way::OneWay },
            combine: Combine::NewBody,
            faces: Vec::new(),
        }),
    );
    bench.settle();
    let top = face_facing(bench, Vec3 { x: 0.0, y: 1.0, z: 0.0 });
    let shell = made_node(
        bench,
        FeatureKind::Shell(ShellFeature {
            reach: qymcad_doc::EdgeReach::PickedOnly,
            source: Bench::body_ref(turned),
            open: top,
            thickness: Value::literal(1.2),
            side: ShellSide::Inward,
        }),
    );
    bench.settle();
    shell
}

/// What the ring of copies of the hollow body of `ring` came to, and how many faces its source holds.
struct Ringed {
    came: Came,
    source_faces: usize,
}

/// The hollow body of `ring` and its ring of copies about the Z axis of the part.
fn ringed(name: &str, ring: Ring) -> Ringed {
    let mut bench = Bench::new(name);
    let source = hollow(&mut bench, ring);
    let source_faces = bench.body(source).built.faces().len();
    let came = make(
        &mut bench,
        FeatureKind::CircularArray(CircularArrayFeature {
            keeps: qymcad_doc::ArrayKeeps::United,
            features: Vec::new(),
            source: Bench::body_ref(source),
            count: Value::literal(ring.count),
            angle: Value::literal(ring.angle),
            axis: ArrayAxis::Part(qymcad_doc::Axis3::Z),
        }),
    );
    Ringed { came, source_faces }
}

#[test]
fn a_ring_of_copies_either_multiplies_the_body_or_stands_red() {
    let rings = [
        Ring { inner: 8.0, count: 3.0, angle: 270.0 },
        Ring { inner: 9.5, count: 3.0, angle: 270.0 },
        Ring { inner: 9.5, count: 4.0, angle: 360.0 },
        Ring { inner: 9.5, count: 3.0, angle: 90.0 },
    ];
    let mut faults = Vec::new();
    for ring in rings {
        let name = format!("ported-lost-copies-{}-{}-{}", ring.inner, ring.count, ring.angle);
        let Ringed { came, source_faces } = ringed(&name, ring);
        if let Came::Built(held) = &came
            && held.faces <= source_faces
        {
            faults.push(format!("{ring:?}: green with {} faces, its source {source_faces}", held.faces));
        }
    }
    assert!(faults.is_empty(), "copies lost silently:\n{}", faults.join("\n"));
}

#[test]
fn a_ring_of_copies_of_a_straight_inner_wall_builds_multiplied() {
    let Ringed { came, source_faces } =
        ringed("ported-lost-copies-straight", Ring { inner: 8.0, count: 3.0, angle: 270.0 });
    assert!(
        matches!(&came, Came::Built(held) if held.faces > source_faces),
        "the ring on a straight inner wall: {came:?}, its source {source_faces} faces"
    );
}
