//! An operation that changed nothing says so: no green node with nothing behind it. A cut beside the body, a cut
//! away from the face it stands on, a draft of 0 deg and a pattern of one copy are refused in words, by the check of
//! the request or by the rebuild, and the body stays as it was; a real cut still cuts.

use qymcad_doc::{
    ArrayRow, BasePlane, Combine, DraftFeature, Extent, FeatureKind, LinearArrayFeature, Node, Pull, RowStep, Target,
    TopoRef, Value, XyzValues,
};
use qymcad_math::{Point2, Vec2, Vec3};
use qymcad_ops::{FeatureOp, NewFeature, OpRequest, SketchSeat};
use qymcad_rebuild::NodeOutcome;
use qymcad_session::OpOutcome;

use crate::bench::{Bench, DOWN, FRONT, Rect};

/// The block every row works on: 20 x 20 x 10 mm.
const BLOCK: Vec3 = Vec3 { x: 20.0, y: 20.0, z: 10.0 };

/// What a row lays on the block.
#[derive(Clone, Copy, Debug)]
enum Idle {
    /// A square on XY at (60, 60), beside the block, cut 20 mm up.
    CutBeside,
    /// A square on the bottom of the block (z = 0) cut 5 mm down, away from it.
    CutAway,
    /// The front of the block drafted by 0 deg about its bottom.
    DraftOfZero,
    /// A linear array of one copy.
    PatternOfOne,
    /// A square on the bottom cut 5 mm up into the block: the control, it cuts.
    RealCut,
}

/// How the operation was answered.
#[derive(Debug, PartialEq)]
enum Answer {
    /// The check of the request refused it: no node was made.
    RefusedAtRequest,
    /// The node was made and the rebuild refused it in words.
    RefusedByRebuild,
    /// The node was made and built, saying something beside it.
    BuiltWithNote,
    /// The node was made and built, saying nothing.
    BuiltSilent,
}

/// Whether an operation must be refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Must {
    /// Refused or warned in words, the body as it was.
    SaySo,
    /// Built green, saying nothing, the body changed.
    Build,
}

/// A row: what is laid and what it must come to.
struct Row {
    idle: Idle,
    must: Must,
}

/// The request of `idle` on the block `block` of `bench`; a sketch it needs is made on the way.
fn request(bench: &mut Bench, block: qymcad_doc::Id<Node>, idle: Idle) -> OpRequest {
    let lit = Value::literal;
    let square = |bench: &mut Bench, centre: Point2| -> Vec<qymcad_doc::Id<qymcad_doc::ContourRec>> {
        let sketch = bench.sketch_on(SketchSeat::World(BasePlane::Xy));
        bench.rect(sketch, Rect { centre, half: Vec2 { x: 5.0, y: 5.0 } });
        bench.session.read().doc().sketch(sketch).map(|s| s.contours.ids().collect()).expect("the sketch")
    };
    // a cut of `depth` along the normal of the sketch, against it when negative
    let cut = |profiles, depth: f64| {
        FeatureKind::Prism(qymcad_doc::PrismFeature {
            faces: Vec::new(),
            profiles,
            extent: Extent::Length { value: lit(depth) },
            combine: Combine::Cut(Target::PartBody),
        })
    };
    let spec = match idle {
        Idle::CutBeside => cut(square(bench, Point2 { x: 60.0, y: 60.0 }), 20.0),
        Idle::CutAway => cut(square(bench, Point2::ORIGIN), -5.0),
        Idle::RealCut => cut(square(bench, Point2::ORIGIN), 5.0),
        Idle::DraftOfZero => {
            let front = bench.face_towards(block, FRONT);
            let bottom = bench.face_towards(block, DOWN);
            FeatureKind::Draft(DraftFeature {
                source: Bench::body_ref(block),
                faces: TopoRef::picks(vec![bench.pick(block, front)]),
                neutral: TopoRef::one(bench.pick(block, bottom)),
                angle: lit(0.0),
                pull: Pull::AlongNormal,
            })
        }
        Idle::PatternOfOne => {
            let row = |count: f64| ArrayRow {
                count: lit(count),
                step: RowStep::Vector(XyzValues { x: lit(30.0), y: lit(0.0), z: lit(0.0) }),
            };
            FeatureKind::LinearArray(LinearArrayFeature {
                keeps: qymcad_doc::ArrayKeeps::United,
                features: Vec::new(),
                source: Bench::body_ref(block),
                first: row(1.0),
                second: row(1.0),
                third: row(1.0),
            })
        }
    };
    OpRequest::Feature(FeatureOp::Create(Box::new(NewFeature {
        spec,
        part: bench.part(),
        place: qymcad_doc::NodePlace::AtBar,
    })))
}

/// How the rebuild answered the node `request` made, or the check that refused it.
fn answer(bench: &mut Bench, request: &OpRequest) -> Answer {
    let made = match bench.outcome(request) {
        OpOutcome::Refused(_) => return Answer::RefusedAtRequest,
        OpOutcome::Done { made, .. } => made,
        other @ (OpOutcome::Unchanged | OpOutcome::Pending | OpOutcome::Busy) => panic!("{request:?}: {other:?}"),
    };
    let node = made
        .iter()
        .find_map(|id| if let qymcad_doc::AnyId::Node(n) = id { Some(*n) } else { None })
        .expect("a node made");
    let derived = bench.derived().node(node).cloned().expect("the node is derived");
    match derived.outcome {
        NodeOutcome::Failed { .. } => Answer::RefusedByRebuild,
        NodeOutcome::Built if !derived.notes.is_empty() => Answer::BuiltWithNote,
        NodeOutcome::Built => Answer::BuiltSilent,
        other @ (NodeOutcome::Unbuilt { .. } | NodeOutcome::Suppressed | NodeOutcome::PastBar) => {
            panic!("{request:?}: the node stands {other:?}")
        }
    }
}

#[test]
fn an_operation_that_changed_nothing_says_so_and_leaves_the_body() {
    let rows = [
        Row { idle: Idle::CutBeside, must: Must::SaySo },
        Row { idle: Idle::CutAway, must: Must::SaySo },
        Row { idle: Idle::DraftOfZero, must: Must::SaySo },
        Row { idle: Idle::PatternOfOne, must: Must::SaySo },
        Row { idle: Idle::RealCut, must: Must::Build },
    ];
    let mut failures = Vec::new();
    for row in rows {
        let mut bench = Bench::new(&format!("idle-{:?}", row.idle));
        let block = bench.block(BLOCK);
        let part = bench.part();
        let before = bench.part_volume(part);
        let request = request(&mut bench, block, row.idle);
        let answer = answer(&mut bench, &request);
        let after = bench.part_volume(part);
        let got = match answer {
            Answer::RefusedAtRequest | Answer::RefusedByRebuild | Answer::BuiltWithNote => Must::SaySo,
            Answer::BuiltSilent => Must::Build,
        };
        if got != row.must {
            failures.push(format!("{:?}: answered {answer:?}", row.idle));
        }
        let changed = (after - before).abs() > 1e-6 * before;
        let kept = match row.must {
            Must::SaySo => !changed,
            Must::Build => changed,
        };
        if !kept {
            failures.push(format!("{:?}: the volume went {before:.3} -> {after:.3} mm^3", row.idle));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
