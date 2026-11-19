//! The preview of a command that makes a node, and the check of the same request, are answered by one trial of the
//! kernel: the check tries the node at the place the request lays it, the preview shows the body of that node, and
//! both read the one answer.

use std::time::Instant;

use qymcad_doc::{
    BodyRef, FeatureKind, FilletFeature, HoleFeature, HolePlace, HoleShape, HoleShift, NameId, NodePlace, Picked,
    ShellFeature, ShellSide, TopoRef, Value,
};
use qymcad_ops::{FeatureOp, NewFeature, OpDoor, OpRequest, Preview};
use qymcad_rebuild::BodyKey;
use qymcad_session::DEBOUNCE;

use qymcad_math::Vec3;

use crate::bench::Bench;

/// How many ticks a preview is waited for at most.
const TICKS: u32 = 64;

/// A command that makes a node on the block.
#[derive(Clone, Copy, Debug)]
enum Command {
    Fillet,
    Shell,
    Hole,
}

const COMMANDS: [Command; 3] = [Command::Fillet, Command::Shell, Command::Hole];

/// The node `command` makes on the body `key`: on its first edge, or with its largest face.
fn spec(bench: &Bench, key: BodyKey, command: Command) -> FeatureKind {
    let read = bench.session.read();
    let derived = read.derived();
    let body = derived.body(key).expect("the block is built");
    let pick = |name: NameId| Picked { name, seen: derived.seen_place(key, name) };
    let source = BodyRef { node: key.node, slot: key.slot };
    let edge = body.lines.first().map(|l| l.name).expect("the block has edges");
    let face = body
        .built
        .faces()
        .iter()
        .max_by(|a, b| a.face.area().total_cmp(&b.face.area()))
        .map(|f| f.name)
        .expect("the block has faces");
    match command {
        Command::Fillet => FeatureKind::Fillet(FilletFeature {
            source,
            edges: TopoRef::picks(vec![pick(edge)]),
            radius: Value::literal(1.0),
            at_vertices: Vec::new(),
        }),
        Command::Shell => FeatureKind::Shell(ShellFeature {
            source,
            open: TopoRef::picks(vec![pick(face)]),
            thickness: Value::literal(1.0),
            side: ShellSide::Inward,
        }),
        Command::Hole => FeatureKind::Hole(HoleFeature {
            source,
            place: HolePlace::Face {
                face: TopoRef::one(pick(face)),
                shift: HoleShift { u: Value::literal(0.0), v: Value::literal(0.0) },
            },
            diameter: Value::literal(2.0),
            depth: Value::literal(3.0),
            shape: HoleShape::Simple,
        }),
    }
}

/// For every kind of command that makes a node: its preview shows a body after exactly one trial of the kernel, the
/// one its check reads as well.
#[test]
fn the_check_and_the_preview_of_a_new_node_read_one_trial() {
    let mut wrong = Vec::new();
    for command in COMMANDS {
        let mut bench = Bench::new(&format!("trial-{command:?}"));
        let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
        let part = bench.part();
        let request = OpRequest::Feature(FeatureOp::Create(Box::new(NewFeature {
            spec: spec(&bench, BodyKey::own(block), command),
            part,
            place: NodePlace::AtBar,
        })));
        let mut trials = 0;
        let mut later = Instant::now();
        let mut answer = bench.session.preview(&request);
        for _ in 0..TICKS {
            if !matches!(answer, Preview::Pending) {
                break;
            }
            later += DEBOUNCE + DEBOUNCE;
            trials += bench.session.tick(later).landed;
            answer = bench.session.preview(&request);
        }
        if !matches!(answer, Preview::Body(_)) {
            wrong.push(format!("{command:?}: the preview shows {answer:?}"));
        }
        if trials != 1 {
            wrong.push(format!("{command:?}: {trials} trials ran, one answers the check and the preview"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
