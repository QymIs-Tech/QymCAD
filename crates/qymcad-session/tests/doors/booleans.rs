//! A boolean of two bodies of a part answers as the released program answered: a union stands green whatever it adds,
//! a cut that removes nothing and an intersection with nothing in common are refused, an intersection that keeps the
//! whole base stands green. A boolean refused leaves both its bodies standing as they were.
//!
//! The released answers, measured on its own crates (main f25f27d4, a block 40 x 30 x 10 and a second block, live
//! OCCT): union overlapping 18000, inside 12000, apart 12500 - all green; cut inside 11500 green, apart
//! `CutRemovedNothing`; intersection inside 500, around 12000 - green, apart `EmptyResult`.

use qymcad_doc::{
    BodyBooleanFeature, BodyOp, Combine, Extent, FeatureKind, Id, Node, PrismFeature, SketchRec, Target, Value,
};
use qymcad_math::Point2;
use qymcad_ops::{DrawShape, OpRequest, RectBy, Shape, SketchOp, Spot, Ties};
use qymcad_rebuild::BodyKey;
use qymcad_session::OpOutcome;

use crate::bench::Bench;

/// A block of the table: the corners of its rectangle on XY, and its height up from the table, in mm.
#[derive(Clone, Copy, Debug)]
struct Block {
    from: Point2,
    to: Point2,
    height: f64,
}

/// The base every case starts from: 40 x 30 x 10, 12 000 mm^3.
const BASE: Block = Block { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 40.0, y: 30.0 }, height: 10.0 };

/// A block 10 x 10 x 5 inside the base.
const INSIDE: Block = Block { from: Point2 { x: 5.0, y: 5.0 }, to: Point2 { x: 15.0, y: 15.0 }, height: 5.0 };

/// A block 10 x 10 x 5 apart from the base.
const APART: Block = Block { from: Point2 { x: 100.0, y: 0.0 }, to: Point2 { x: 110.0, y: 10.0 }, height: 5.0 };

/// The base moved 20 along X: half of it over the base.
const OVERLAPPING: Block = Block { from: Point2 { x: 20.0, y: 0.0 }, to: Point2 { x: 60.0, y: 30.0 }, height: 10.0 };

/// A block 10 x 30 x 10 on the face x = 40 of the base: it touches the base along that face and shares no volume.
const TOUCHING: Block = Block { from: Point2 { x: 40.0, y: 0.0 }, to: Point2 { x: 50.0, y: 30.0 }, height: 10.0 };

/// A block holding the whole base.
const AROUND: Block = Block { from: Point2 { x: -30.0, y: -30.0 }, to: Point2 { x: 70.0, y: 70.0 }, height: 100.0 };

/// What a boolean came to.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Answer {
    /// Built, holding this many mm^3.
    Built(f64),
    /// Refused: by the edit door, or red in the timeline.
    Refused,
}

/// One row of the table: the boolean, the tool, and what the released program answered.
struct Row {
    op: BodyOp,
    tool: Block,
    released: Answer,
}

const ROWS: [Row; 8] = [
    Row { op: BodyOp::Union, tool: OVERLAPPING, released: Answer::Built(18_000.0) },
    Row { op: BodyOp::Union, tool: INSIDE, released: Answer::Built(12_000.0) },
    Row { op: BodyOp::Union, tool: APART, released: Answer::Built(12_500.0) },
    Row { op: BodyOp::Cut, tool: INSIDE, released: Answer::Built(11_500.0) },
    Row { op: BodyOp::Cut, tool: APART, released: Answer::Refused },
    Row { op: BodyOp::Intersect, tool: INSIDE, released: Answer::Built(500.0) },
    Row { op: BodyOp::Intersect, tool: AROUND, released: Answer::Built(12_000.0) },
    Row { op: BodyOp::Intersect, tool: APART, released: Answer::Refused },
];

/// How far a measured volume may stand off the exact one: the blocks are flat-faced, their meshes exact to the
/// rounding of the sums, measured under 1e-6 mm^3.
const SLACK: f64 = 1e-3;

/// `block` drawn on a sketch of its own and extruded as a body of its own (`combine`) of the part worked in.
fn lay(bench: &mut Bench, block: Block, combine: Combine) -> Id<Node> {
    let sketch: Id<SketchRec> = bench.sketch();
    let shape = Shape::Rect(RectBy::Corners { first: Spot::At(block.from), opposite: block.to });
    let draw = DrawShape { sketch, shape, usage: qymcad_doc::EntityUse::Geometry, ties: Ties::None };
    let _drawn = bench.run(&OpRequest::Sketch(SketchOp::Draw(draw)));
    let profiles = bench.session.read().doc().sketch(sketch).map(|s| s.contours.ids().collect()).expect("the sketch");
    let prism = PrismFeature {
        faces: Vec::new(),
        profiles,
        extent: Extent::Length { value: Value::literal(block.height) },
        combine,
    };
    let node = bench.feature(FeatureKind::Prism(prism));
    bench.settle();
    node
}

/// A boolean of a base 40 x 30 x 10 and a `tool` asked in a session of its own: the bench after it, the nodes of the
/// two bodies, and the node of the boolean, none when the edit door refused it.
struct Tried {
    bench: Bench,
    base: Id<Node>,
    tool: Id<Node>,
    node: Option<Id<Node>>,
}

fn tried(op: BodyOp, tool: Block, label: &str) -> Tried {
    let mut bench = Bench::new(label);
    let base = lay(&mut bench, BASE, Combine::Add(Target::PartBody));
    let tool = lay(&mut bench, tool, Combine::NewBody);
    let spec = FeatureKind::BodyBoolean(BodyBooleanFeature {
        base: Bench::body_ref(base),
        tool: Bench::body_ref(tool),
        op,
        met: qymcad_doc::ToolMet::InPart,
    });
    let node = match bench.session.run(&bench.create(spec)) {
        OpOutcome::Done { made, .. } => Some(qymcad_doc::first_node(&made).expect("a node made")),
        OpOutcome::Refused(_) => None,
        other @ (OpOutcome::Unchanged | OpOutcome::Pending | OpOutcome::Busy) => {
            panic!("the boolean made no step: {other:?}")
        }
    };
    bench.settle();
    Tried { bench, base, tool, node }
}

/// The answer of `row` in a session of its own.
fn answer(row: &Row) -> Answer {
    let label = format!("booleans-{:?}-{:.0}-{:.0}", row.op, row.tool.from.x, row.tool.height);
    let Tried { bench, node: Some(node), .. } = tried(row.op, row.tool, &label) else { return Answer::Refused };
    let read = bench.session.read();
    if read.derived().report().failed.iter().any(|f| f.node == node) {
        return Answer::Refused;
    }
    read.derived().body(BodyKey::own(node)).map_or(Answer::Refused, |b| Answer::Built(b.built.mesh().volume()))
}

#[test]
fn a_boolean_of_two_bodies_answers_as_the_released_program() {
    let mut wrong = Vec::new();
    for row in &ROWS {
        let got = answer(row);
        let same = match (got, row.released) {
            (Answer::Built(volume), Answer::Built(released)) => (volume - released).abs() < SLACK,
            (Answer::Refused, Answer::Refused) => true,
            (Answer::Built(_), Answer::Refused) | (Answer::Refused, Answer::Built(_)) => false,
        };
        if !same {
            wrong.push(format!("{:?} with {:?}: {got:?}, released {:?}", row.op, row.tool, row.released));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// One boolean that has nothing to work on, and the volume of its tool.
struct Idle {
    op: BodyOp,
    tool: Block,
    mm3: f64,
}

/// A body a boolean takes in, and the volume it holds before.
struct Input {
    node: Id<Node>,
    mm3: f64,
}

/// A BOOLEAN REFUSED TAKES NOTHING: a cut of a block apart, an intersection with a block apart or with one touching
/// the base only along a face are refused, and both bodies stand after it unconsumed and whole - never a copy of the
/// base in place of the two, nothing taken for nothing. The touching intersection is held to the rule of the apart
/// one, a boolean that leaves no volume is refused; the released program was not measured on it.
#[test]
fn a_boolean_refused_leaves_both_its_bodies_standing_as_they_were() {
    let rows = [
        Idle { op: BodyOp::Cut, tool: APART, mm3: 500.0 },
        Idle { op: BodyOp::Intersect, tool: APART, mm3: 500.0 },
        Idle { op: BodyOp::Intersect, tool: TOUCHING, mm3: 3_000.0 },
    ];
    let mut wrong = Vec::new();
    for row in rows {
        let Tried { bench, base, tool, node } =
            tried(row.op, row.tool, &format!("booleans-idle-{:?}-{:.0}", row.op, row.tool.from.x));
        let read = bench.session.read();
        let name = format!("{:?} with {:?}", row.op, row.tool);
        if let Some(node) = node
            && !read.derived().report().failed.iter().any(|f| f.node == node)
        {
            wrong.push(format!("{name}: built, not refused"));
        }
        for Input { node: input, mm3 } in [Input { node: base, mm3: 12_000.0 }, Input { node: tool, mm3: row.mm3 }] {
            match read.derived().body(BodyKey::own(input)) {
                None => wrong.push(format!("{name}: the body of {input:?} is gone")),
                Some(body) if body.consumed_by.is_some() => {
                    wrong.push(format!("{name}: the body of {input:?} is taken by {:?}", body.consumed_by));
                }
                Some(body) if (body.built.mesh().volume() - mm3).abs() >= SLACK => {
                    wrong
                        .push(format!("{name}: the body of {input:?} holds {}, not {mm3}", body.built.mesh().volume()));
                }
                Some(_) => {}
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// AN ADDITION APART FROM THE BODY BUILDS A SOLID OF ITS OWN IN THE PART: the base 40 x 30 x 10 and a block 10 x 10 x
/// 5 laid on its own sketch 60 along X, added to the part's body: the node stands green and the part holds both, the
/// base and the block, 12000 + 500 mm^3, in two solids. Reported behaviour: an addition that did not touch the body
/// was refused, as a part held one body.
#[test]
fn an_addition_apart_from_the_body_builds_a_solid_of_its_own_in_the_part() {
    let mut bench = Bench::new("an-addition-apart");
    let _base = lay(&mut bench, BASE, Combine::Add(Target::PartBody));
    let apart = lay(&mut bench, APART, Combine::Add(Target::PartBody));
    let read = bench.session.read();
    let failed = read.derived().report().failed.iter().any(|f| f.node == apart);
    let made: Vec<f64> = read
        .derived()
        .bodies()
        .iter()
        .filter(|(key, body)| key.node == apart && body.consumed_by.is_none())
        .map(|(_, body)| body.built.mesh().volume())
        .collect();
    let total: f64 = made.iter().sum();
    assert!(
        !failed && (total - 12_500.0).abs() < SLACK,
        "failed {failed}, the bodies of the addition hold {made:?} mm^3, wanted 12500 in all"
    );
}
