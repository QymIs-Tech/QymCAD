//! A pattern of components lays its copies where its rows put them, keeps the ids of the copies a smaller count
//! keeps, and goes as one, sparing its source.

use qymcad_doc::{
    ArrayDirection, CompPatternField, CompPatternLayout, CompPatternRec, CompPatternValue, CompRow, CompRows,
    CopiesMade, Value,
};
use qymcad_math::{Point3, Unit3, Vec3};
use qymcad_ops::CompPatternSpec;

use super::*;

/// A row of a linear pattern along `direction`, of `count` instances (the source counted) 30 mm apart.
fn row_of(direction: Unit3, count: f64) -> CompRow {
    CompRow { direction, step: Value::literal(STEP), count: Value::literal(count) }
}

/// The step between the copies along X, mm.
const STEP: f64 = 30.0;

/// The pattern the head holds, and its copies.
fn pattern_of(bench: &Bench) -> CompPatternRec {
    bench.session.read().doc().comp_patterns().iter().next().cloned().expect("a pattern")
}

/// The origin of `component` in the root, as the assembly solved it.
fn origin_of(bench: &Bench, component: Id<ComponentRec>) -> Option<Point3> {
    bench.session.read().derived().assembly().poses.get(&component).map(|pose| pose.point(Point3::ORIGIN))
}

/// A LINEAR PATTERN OF A PART: a block 10 x 10 x 5 copied 4 along X at 30 lays copies at 30, 60 and 90, each
/// holding the source's 500 mm^3; the count made 3 keeps the first two copies by id and drops the third; the pattern
/// deleted takes its copies and leaves the source where it stood.
#[test]
fn a_linear_pattern_of_a_part_lays_its_copies_and_goes_as_one() {
    let mut bench = Bench::new("component-pattern-linear");
    let source = bench.part();
    let _block = bench.block(Vec3 { x: 10.0, y: 10.0, z: 5.0 });
    bench.in_root();
    let rows = CompRows { first: row_of(Unit3::X, 4.0), second: row_of(Unit3::Y, 1.0), third: row_of(Unit3::Z, 1.0) };
    let spec = CompPatternSpec {
        pattern: None,
        source,
        layout: CompPatternLayout::Linear(Box::new(rows)),
        made: CopiesMade::Clones,
    };
    let _made = bench.run(&OpRequest::Assembly(AssemblyOp::Pattern(spec)));
    bench.settle();
    let laid = pattern_of(&bench);
    let mut failures = Vec::new();
    if laid.copies.len() != 3 {
        failures.push(format!("{} copies laid, not 3", laid.copies.len()));
    }
    for (step, copy) in (1u32..).zip(&laid.copies) {
        let want = Point3 { x: STEP * f64::from(step), y: 0.0, z: 0.0 };
        let at = origin_of(&bench, *copy);
        if !at.is_some_and(|at| at.distance(want) < 1e-6) {
            failures.push(format!("the copy {step} stands at {at:?}, not at {want:?}"));
        }
    }
    for copy in &laid.copies {
        let volume = bench.part_volume(*copy);
        if (volume - 500.0).abs() > 1e-6 {
            failures.push(format!("the copy {copy:?} holds {volume}, not 500"));
        }
    }
    let count = ValueKey::CompPattern(CompPatternValue {
        pattern: laid.id,
        field: CompPatternField::Count(ArrayDirection::First),
    });
    let outcome = bench.set(count, ValueInput::Literal(3.0));
    assert!(matches!(outcome, OpOutcome::Done { .. }), "the count made 3: {outcome:?}");
    bench.settle();
    let fewer = pattern_of(&bench).copies;
    if fewer != laid.copies[..2] {
        failures.push(format!("the count made 3 left the copies {fewer:?}, not the first two of {:?}", laid.copies));
    }
    if laid.copies.get(2).is_some_and(|third| bench.session.read().doc().components().get(*third).is_some()) {
        failures.push("the third copy stayed after the count made 3".to_owned());
    }
    let _gone = bench.run(&OpRequest::Assembly(AssemblyOp::DeletePattern(laid.id)));
    bench.settle();
    {
        let read = bench.session.read();
        let components = read.doc().components();
        if fewer.iter().any(|c| components.get(*c).is_some()) {
            failures.push("a copy stayed after its pattern went".to_owned());
        }
        if components.get(source).is_none() {
            failures.push("the source went with its pattern".to_owned());
        }
    }
    if !origin_of(&bench, source).is_some_and(|at| at.distance(Point3::ORIGIN) < 1e-6) {
        failures.push(format!("the source stands at {:?} after its pattern went", origin_of(&bench, source)));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// The request of a linear pattern of `source` of `count` along X, 30 apart.
fn along_x(source: Id<ComponentRec>, count: f64) -> OpRequest {
    let rows = CompRows { first: row_of(Unit3::X, count), second: row_of(Unit3::Y, 1.0), third: row_of(Unit3::Z, 1.0) };
    OpRequest::Assembly(AssemblyOp::Pattern(CompPatternSpec {
        pattern: None,
        source,
        layout: CompPatternLayout::Linear(Box::new(rows)),
        made: CopiesMade::Clones,
    }))
}

/// A request, what it is called in a fault, and the key of the words it is refused in.
struct Asked {
    name: &'static str,
    request: OpRequest,
    key: &'static str,
}

/// A PATTERN THAT LAYS NO COPY IS REFUSED: a pattern of one instance, the source alone, a pattern of a part with no
/// node and one of a part holding a sketch alone, no body, are refused, and the document holds no pattern after them.
#[test]
fn a_pattern_of_one_instance_or_of_a_part_with_no_body_is_refused() {
    let mut bench = Bench::new("component-pattern-refused");
    let source = bench.part();
    let _block = bench.block(Vec3 { x: 10.0, y: 10.0, z: 5.0 });
    let empty = bench.new_part(Placement::IDENTITY);
    let sketched = bench.new_part(Placement::IDENTITY);
    bench.enter(sketched);
    let sketch = bench.sketch();
    bench.square(sketch, 5.0);
    bench.in_root();
    let mut failures = Vec::new();
    let asked = [
        Asked { name: "one instance", request: along_x(source, 1.0), key: "msg-comp-array-one" },
        Asked { name: "a part with no body", request: along_x(empty, 3.0), key: "msg-array-no-body" },
        Asked { name: "a part of a sketch alone", request: along_x(sketched, 3.0), key: "msg-array-no-body" },
    ];
    for Asked { name, request, key } in asked {
        let said = format!("{:?}", bench.refused(&request).phrase());
        if !said.contains(key) {
            failures.push(format!("{name}: refused as {said}, not {key}"));
        }
    }
    if !bench.session.read().doc().comp_patterns().is_empty() {
        failures.push("a pattern stands after the refusals".to_owned());
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A CIRCULAR PATTERN FILLS ITS TURN: a block 30 out along X copied 6 times about the Z axis over 360 lays its five
/// copies every 60 deg on the circle of 30.
#[test]
fn a_circular_pattern_lays_its_copies_round_the_axis() {
    let mut bench = Bench::new("component-pattern-circular");
    let source = bench.new_part(Placement::shift(Vec3 { x: 30.0, y: 0.0, z: 0.0 }));
    let _block = bench.block_in(source, Vec3 { x: 4.0, y: 4.0, z: 4.0 });
    bench.in_root();
    let layout = CompPatternLayout::Circular {
        axis: qymcad_doc::CompPatternAxis::Fixed { origin: Point3::ORIGIN, direction: Unit3::Z },
        angle: Value::literal(360.0),
        count: Value::literal(6.0),
    };
    let spec = CompPatternSpec { pattern: None, source, layout, made: CopiesMade::Clones };
    let _made = bench.run(&OpRequest::Assembly(AssemblyOp::Pattern(spec)));
    bench.settle();
    let copies = pattern_of(&bench).copies;
    let mut failures = Vec::new();
    if copies.len() != 5 {
        failures.push(format!("{} copies, not 5", copies.len()));
    }
    for (step, copy) in (1u32..).zip(&copies) {
        let turn = (60.0 * f64::from(step)).to_radians();
        let want = Point3 { x: 30.0 * turn.cos(), y: 30.0 * turn.sin(), z: 0.0 };
        let at = origin_of(&bench, *copy);
        if !at.is_some_and(|at| at.distance(want) < 1e-6) {
            failures.push(format!("the copy {step} stands at {at:?}, not at {want:?}"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
