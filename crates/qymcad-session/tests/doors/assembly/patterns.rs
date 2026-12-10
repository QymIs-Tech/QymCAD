//! A pattern of components lays its copies where its rows put them, keeps the ids of the copies a smaller count
//! keeps, and goes as one, sparing its source.

use qymcad_doc::{
    ArrayDirection, CompPatternField, CompPatternLayout, CompPatternRec, CompPatternValue, CompRow, CompRows,
    CopiesMade, Value,
};
use qymcad_math::{Point3, Unit3, Vec3};
use qymcad_ops::{CompPatternSpec, PlaceComponent};

use super::*;

/// A row of a linear pattern along `direction`, of `count` instances (the source counted) 30 mm apart.
fn row_of(direction: Unit3, count: f64) -> CompRow {
    CompRow { direction, step: Value::literal(STEP), count: Value::literal(count), along: None }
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
pub(super) fn along_x(source: Id<ComponentRec>, count: f64) -> OpRequest {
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

/// A CIRCULAR PATTERN TURNS ABOUT A LINE OF A SKETCH where the sketch's part stands: a part shifted 7 along X holds a
/// sketch on its XY plane with a line from (5, 0) to (5, 10) - the world line x = 12, z = 0 along Y; a block 30 out
/// along X copied twice over the whole turn about that line lays its copy turned half a turn about it, at x = -6. The
/// part of the line placed at 10 along X carries the line to x = 15: the copy follows to x = 0. Reported behaviour: a
/// circular pattern of components could not turn about a line of a sketch.
#[test]
fn a_circular_pattern_turns_about_a_line_of_a_sketch_where_its_part_stands() {
    let mut bench = Bench::new("component-pattern-sketch-line");
    let holder = bench.new_part(Placement::shift(Vec3 { x: 7.0, y: 0.0, z: 0.0 }));
    bench.enter(holder);
    let sketch = bench.sketch();
    let by = qymcad_ops::LineBy {
        from: qymcad_ops::Spot::At(qymcad_math::Point2 { x: 5.0, y: 0.0 }),
        to: qymcad_ops::Spot::At(qymcad_math::Point2 { x: 5.0, y: 10.0 }),
    };
    let line = crate::bench::curves(&bench.draw(sketch, qymcad_ops::Shape::Line(by))).first().copied();
    let line = line.expect("GUARD: a line drawn");
    let source = bench.new_part(Placement::shift(Vec3 { x: 30.0, y: 0.0, z: 0.0 }));
    let _block = bench.block_in(source, Vec3 { x: 4.0, y: 4.0, z: 4.0 });
    bench.in_root();
    let layout = CompPatternLayout::Circular {
        axis: qymcad_doc::CompPatternAxis::Line(line),
        angle: Value::literal(360.0),
        count: Value::literal(2.0),
    };
    let spec = CompPatternSpec { pattern: None, source, layout, made: CopiesMade::Clones };
    let _made = bench.run(&OpRequest::Assembly(AssemblyOp::Pattern(spec)));
    bench.settle();
    let copy = pattern_of(&bench).copies.first().copied().expect("GUARD: one copy");
    let first = origin_of(&bench, copy);
    let moved = OpRequest::Assembly(AssemblyOp::Place(PlaceComponent {
        component: holder,
        placement: Placement::shift(Vec3 { x: 10.0, y: 0.0, z: 0.0 }),
    }));
    let _placed = bench.run(&moved);
    bench.settle();
    let then = origin_of(&bench, copy);
    let near = |at: Option<Point3>, x: f64| at.is_some_and(|at| at.distance(Point3 { x, y: 0.0, z: 0.0 }) < 1e-6);
    assert!(near(first, -6.0) && near(then, 0.0), "the copy at {first:?}, then at {then:?}");
}

/// Where the copy of a row along a line of a sketch stands: the step, and the turn of the part holding the line.
#[derive(Clone, Copy, Debug)]
struct AlongLine {
    step: f64,
    turned: f64,
}

/// A row along a line asked, and where its copy is to stand.
struct LineCase {
    asked: AlongLine,
    want: Point3,
}

/// The origin of the one copy of a block (in a part of its own at the origin) laid by a linear pattern of two whose
/// first row runs along a line of a sketch from (0, 0) to (10, 10) of a part turned `turned` degrees about Z, `step`
/// apart; the row's own direction, X, is not the line's.
fn copy_along_line(asked: AlongLine) -> Option<Point3> {
    let mut bench = Bench::new(&format!("component-pattern-row-line-{}-{}", asked.step, asked.turned));
    let turn = qymcad_math::AxisLine { origin: Point3::ORIGIN, direction: Unit3::Z };
    let holder = bench.new_part(Placement::about_line(turn, qymcad_math::Angle::degrees(asked.turned)));
    bench.enter(holder);
    let sketch = bench.sketch();
    let by = qymcad_ops::LineBy {
        from: qymcad_ops::Spot::At(qymcad_math::Point2 { x: 0.0, y: 0.0 }),
        to: qymcad_ops::Spot::At(qymcad_math::Point2 { x: 10.0, y: 10.0 }),
    };
    let line = crate::bench::curves(&bench.draw(sketch, qymcad_ops::Shape::Line(by))).first().copied()?;
    let source = bench.new_part(Placement::IDENTITY);
    let _block = bench.block_in(source, Vec3 { x: 4.0, y: 4.0, z: 4.0 });
    bench.in_root();
    let first = CompRow {
        direction: Unit3::X,
        step: Value::literal(asked.step),
        count: Value::literal(2.0),
        along: Some(qymcad_doc::CompPatternAxis::Line(line)),
    };
    let rows = CompRows { first, second: row_of(Unit3::Y, 1.0), third: row_of(Unit3::Z, 1.0) };
    let layout = CompPatternLayout::Linear(Box::new(rows));
    let spec = CompPatternSpec { pattern: None, source, layout, made: CopiesMade::Clones };
    let _made = bench.run(&OpRequest::Assembly(AssemblyOp::Pattern(spec)));
    bench.settle();
    let copy = pattern_of(&bench).copies.first().copied()?;
    origin_of(&bench, copy)
}

/// A ROW OF A LINEAR PATTERN RUNS ALONG A LINE PICKED FOR IT, the way the line runs where its part stands: a row of
/// two along a line of a sketch at 45 deg lays its copy 30 along the line, a step of -30 against it, and the part of
/// the line turned 90 deg about Z turns the row with it. Reported behaviour: a linear pattern of components ran along
/// X, Y or Z alone; an edge or a line could not be its direction.
#[test]
fn a_row_of_a_linear_pattern_runs_along_a_line_picked_for_it_where_its_part_stands() {
    let half = 30.0 * std::f64::consts::FRAC_1_SQRT_2;
    let mut faults = Vec::new();
    for LineCase { asked, want } in [
        LineCase { asked: AlongLine { step: 30.0, turned: 0.0 }, want: Point3 { x: half, y: half, z: 0.0 } },
        LineCase { asked: AlongLine { step: -30.0, turned: 0.0 }, want: Point3 { x: -half, y: -half, z: 0.0 } },
        LineCase { asked: AlongLine { step: 30.0, turned: 90.0 }, want: Point3 { x: -half, y: half, z: 0.0 } },
    ] {
        let at = copy_along_line(asked);
        if !at.is_some_and(|at| at.distance(want) < 1e-6) {
            faults.push(format!("{asked:?}: the copy at {at:?}, not at {want:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A PATTERN OF A SUB-ASSEMBLY MAKES CLONES OF IT: a sub-assembly holding a part with a block 10 x 10 x 5, copied 3
/// along X as clones, lays two copies, each an assembly holding one part that repeats the source part (an instance of
/// it) and leaves its 500 mm^3; the block made 8 high, every clone leaves 800 mm^3. Reported behaviour: the patterns of
/// a sub-assembly made parts of their own whatever was asked, and had no clones.
#[test]
fn a_pattern_of_a_sub_assembly_makes_clones_that_follow_its_parts() {
    let mut bench = Bench::new("component-pattern-sub-assembly-clones");
    let root = bench.root();
    let new = |parent| NewComponent { parent, placement: Placement::IDENTITY };
    let sub = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewAssembly(new(root))));
    let part = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(sub))));
    let block = bench.block_in(part, Vec3 { x: 10.0, y: 10.0, z: 5.0 });
    bench.in_root();
    let _made = bench.run(&along_x(sub, 3.0));
    bench.settle();
    let laid = pattern_of(&bench);
    // the part of each copy, when the copy is an assembly holding one part repeating the source part
    let clones: Vec<Option<Id<ComponentRec>>> = laid
        .copies
        .iter()
        .map(|copy| {
            bench.doc(|doc| {
                let assembly =
                    doc.components().get(*copy).is_some_and(|c| c.kind == qymcad_doc::ComponentKind::Assembly);
                let held: Vec<Id<ComponentRec>> = doc.components().children(*copy).map(|c| c.id).collect();
                let repeats = |clone: Id<ComponentRec>| {
                    matches!(
                        doc.timeline().instance_of(clone).map(|node| &node.kind),
                        Some(qymcad_doc::FeatureKind::Instance(instance)) if instance.source == part
                    )
                };
                match held[..] {
                    [clone] if assembly && repeats(clone) => Some(clone),
                    _ => None,
                }
            })
        })
        .collect();
    let mut failures = Vec::new();
    if clones.len() != 2 || clones.iter().any(Option::is_none) {
        failures
            .push(format!("the copies {:?} are not two assemblies of a clone of the part: {clones:?}", laid.copies));
    }
    let volumes = |bench: &Bench| -> Vec<f64> { clones.iter().flatten().map(|c| bench.part_volume(*c)).collect() };
    let before = volumes(&bench);
    if before.iter().any(|v| (v - 500.0).abs() > 1e-3) {
        failures.push(format!("the clones leave {before:?}, not 500 each"));
    }
    bench.height(block, 8.0);
    bench.settle();
    let after = volumes(&bench);
    if after.is_empty() || after.iter().any(|v| (v - 800.0).abs() > 1e-3) {
        failures.push(format!("the block made 8 high, the clones leave {after:?}, not 800 each"));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A PATTERN OF A SUB-ASSEMBLY CARRIES ITS JOINTS INTO ITS CLONES: a sub-assembly holding two parts, each a block,
/// joined rigidly at their origins, copied 3 along X as clones - every copy holds a joint of its own between its two
/// clones, so a copy moves as the source does: three joints in all, each between two parts of one assembly. Reported
/// behaviour: the joints and the patterns inside a sub-assembly were not carried into its clones.
#[test]
fn a_pattern_of_a_sub_assembly_carries_its_joints_into_its_clones() {
    let mut bench = Bench::new("component-pattern-sub-assembly-joints");
    let root = bench.root();
    let new = |parent| NewComponent { parent, placement: Placement::IDENTITY };
    let sub = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewAssembly(new(root))));
    let first = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(sub))));
    let _first_block = bench.block_in(first, Vec3 { x: 10.0, y: 10.0, z: 5.0 });
    let second = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(sub))));
    let _second_block = bench.block_in(second, Vec3 { x: 4.0, y: 4.0, z: 4.0 });
    // the joint of two parts of the sub-assembly is made inside it
    let inside = ContextPath::to_component(bench.session.read().head().view(), sub);
    assert_eq!(bench.session.navigate(ContextChange::To(inside)), Navigated::Moved, "GUARD: into the sub-assembly");
    let joint = NewJoint {
        kind: JointKind::Rigid,
        first: at_origin(first),
        second: at_origin(second),
        hold: JointHold::Align,
        scope: JointScope::Local,
        slide: qymcad_doc::Axis3::Z,
    };
    let _joint = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
    bench.settle();
    bench.in_root();
    let _made = bench.run(&along_x(sub, 3.0));
    bench.settle();
    let laid = pattern_of(&bench);
    let homes = joint_homes(&bench);
    let mut wanted: Vec<Option<Id<ComponentRec>>> =
        std::iter::once(sub).chain(laid.copies.iter().copied()).map(Some).collect();
    let mut got = homes.clone();
    wanted.sort();
    got.sort();
    assert_eq!(
        got, wanted,
        "the joints stand in {homes:?}, not one in the source and one in each copy {:?}",
        laid.copies
    );
}

/// The assembly each joint's two parts stand in, for every joint; `None` for a joint between parts of two assemblies.
fn joint_homes(bench: &Bench) -> Vec<Option<Id<ComponentRec>>> {
    bench.doc(|doc| {
        doc.joints()
            .iter()
            .map(|joint| {
                let owner = |c| doc.connector(c).and_then(|c| doc.components().get(c.owner)).and_then(|p| p.parent);
                let first = owner(joint.first);
                (first == owner(joint.second)).then_some(first).flatten()
            })
            .collect()
    })
}

/// What the source and each copy of a sub-assembly patterned hold: patterns and parts.
fn held_by_each(bench: &Bench, sub: Id<ComponentRec>) -> Vec<String> {
    bench.doc(|doc| {
        let copies = doc.comp_patterns().iter().find(|p| p.source == sub).map(|p| p.copies.clone()).unwrap_or_default();
        std::iter::once(sub)
            .chain(copies)
            .map(|assembly| {
                let patterns = doc.comp_patterns().iter().filter(|p| p.parent == assembly).count();
                let parts = doc.components().children(assembly).count();
                format!("{patterns} pattern, {parts} parts")
            })
            .collect()
    })
}

/// A PATTERN OF A SUB-ASSEMBLY CARRIES THE PATTERNS INSIDE IT INTO ITS CLONES: a sub-assembly holding a block and,
/// inside it, a pattern of 2 of the block 20 apart along Y - of clones, or of parts of their own; the sub-assembly
/// copied 3 along X as clones - every copy holds a pattern of its own over the clone of the block, so a copy holds the
/// block and its copy as the source does: one pattern in the source and one in each copy, each of 2 parts, the inner
/// copy laid by its pattern and not cloned beside it as well. Reported behaviour: the patterns inside a sub-assembly
/// were not carried into its clones.
#[test]
fn a_pattern_of_a_sub_assembly_carries_the_patterns_inside_it_into_its_clones() {
    let mut faults = Vec::new();
    for inner_made in [CopiesMade::Clones, CopiesMade::Parts] {
        let mut bench = Bench::new(&format!("component-pattern-sub-assembly-patterns-{inner_made:?}"));
        let root = bench.root();
        let new = |parent| NewComponent { parent, placement: Placement::IDENTITY };
        let sub = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewAssembly(new(root))));
        let part = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(sub))));
        let _block = bench.block_in(part, Vec3 { x: 10.0, y: 10.0, z: 5.0 });
        let inside = ContextPath::to_component(bench.session.read().head().view(), sub);
        assert_eq!(bench.session.navigate(ContextChange::To(inside)), Navigated::Moved, "GUARD: into the sub-assembly");
        let rows =
            CompRows { first: row_of(Unit3::Y, 2.0), second: row_of(Unit3::X, 1.0), third: row_of(Unit3::Z, 1.0) };
        let inner = CompPatternSpec {
            pattern: None,
            source: part,
            layout: CompPatternLayout::Linear(Box::new(rows)),
            made: inner_made,
        };
        let _inner = bench.run(&OpRequest::Assembly(AssemblyOp::Pattern(inner)));
        bench.settle();
        bench.in_root();
        let _made = bench.run(&along_x(sub, 3.0));
        bench.settle();
        let held = held_by_each(&bench, sub);
        if held != vec!["1 pattern, 2 parts".to_owned(); 3] {
            faults.push(format!("{inner_made:?}: the source and its copies hold {held:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// What is changed in a sub-assembly after it is patterned as clones.
#[derive(Clone, Copy, Debug)]
enum Changed {
    /// A rigid joint made between its two parts.
    JointAdded,
    /// The joint it held between its two parts deleted.
    JointRemoved,
    /// A third part with a block added to it.
    PartAdded,
    /// Its second part deleted.
    PartDeleted,
    /// A joint asked inside the first copy, between its two clones: refused - the insides of a copy are its source's.
    JointInsideACopy,
    /// A pattern of its first part, 2 along Y, made inside it.
    PatternAdded,
    /// Its second part moved 7 along Y.
    PartMoved,
    /// A part of the first copy joined to a part outside the copies, then a joint added between the source's parts:
    /// the joint to outside stays.
    OutsideJointStays,
}

/// Two parts to join rigidly at their origins, and the assembly the joint is made in.
#[derive(Clone, Copy)]
struct Joining {
    home: Id<ComponentRec>,
    first: Id<ComponentRec>,
    second: Id<ComponentRec>,
}

/// The rigid joint of the two parts of `at` at their origins, made in its assembly.
fn joined(bench: &mut Bench, at: Joining) {
    let Joining { home, first, second } = at;
    let inside = ContextPath::to_component(bench.session.read().head().view(), home);
    assert_eq!(bench.session.navigate(ContextChange::To(inside)), Navigated::Moved, "GUARD: into {home:?}");
    let joint = NewJoint {
        kind: JointKind::Rigid,
        first: at_origin(first),
        second: at_origin(second),
        hold: JointHold::Align,
        scope: JointScope::Local,
        slide: qymcad_doc::Axis3::Z,
    };
    let _joint = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
    bench.settle();
    bench.in_root();
}

/// What each assembly of `assemblies` holds: its parts with a body and its assemblies, the joints between them and the
/// patterns in it.
fn holds(bench: &Bench, assemblies: &[Id<ComponentRec>]) -> Vec<String> {
    let homes = joint_homes(bench);
    bench.doc(|doc| {
        assemblies
            .iter()
            .map(|assembly| {
                // a part with no body of its own is no part of a copy: it is not cloned
                let parts = doc
                    .components()
                    .children(*assembly)
                    .filter(|c| c.kind == qymcad_doc::ComponentKind::Assembly || doc.timeline().builds_body(c.id))
                    .count();
                let joints = homes.iter().filter(|home| **home == Some(*assembly)).count();
                let patterns = doc.comp_patterns().iter().filter(|p| p.parent == *assembly).count();
                // where each child stands in its assembly, by the order: a copy's children stand as the source's do
                let shifts: Vec<String> = doc
                    .components()
                    .children(*assembly)
                    .filter(|c| c.kind == qymcad_doc::ComponentKind::Assembly || doc.timeline().builds_body(c.id))
                    .map(|c| {
                        format!("{:.3},{:.3},{:.3}", c.placement.shift.x, c.placement.shift.y, c.placement.shift.z)
                    })
                    .collect();
                format!("{parts} parts, {joints} joints, {patterns} patterns, at {shifts:?}")
            })
            .collect()
    })
}

/// What is wrong with the copies of the pattern of `sub` against `sub` itself, said `when`; `None` while every copy
/// holds what the source holds, or no pattern of it stands.
fn unmatched(bench: &Bench, sub: Id<ComponentRec>, when: &str) -> Option<String> {
    let copies = bench.doc(|doc| doc.comp_patterns().iter().find(|p| p.source == sub).map(|p| p.copies.clone()));
    let copies = copies.unwrap_or_default();
    let source = holds(bench, &[sub]);
    let each = holds(bench, &copies);
    each.iter()
        .any(|held| Some(held) != source.first())
        .then(|| format!("{when}: the source holds {source:?}, the copies {each:?}"))
}

/// The sub-assembly patterned and what stands in it: the root, the source, its two parts and the copies.
struct Built {
    root: Id<ComponentRec>,
    sub: Id<ComponentRec>,
    first: Id<ComponentRec>,
    second: Id<ComponentRec>,
    copies: Vec<Id<ComponentRec>>,
}

/// The change `changed` made to the source of `at` after it was patterned; a fault of the row itself into `faults`.
fn changed_in_source(bench: &mut Bench, at: &Built, changed: Changed, faults: &mut Vec<String>) {
    let Built { root, sub, first, second, copies } = at;
    let root = *root;
    let sub = *sub;
    let first = *first;
    let second = *second;
    let new = |parent| NewComponent { parent, placement: Placement::IDENTITY };
    match changed {
        Changed::JointAdded => joined(bench, Joining { home: sub, first, second }),
        Changed::JointRemoved => {
            let joint = bench.doc(|doc| {
                doc.joints().iter().find(|j| doc.connector(j.first).is_some_and(|c| c.owner == first)).map(|j| j.id)
            });
            let joint = joint.expect("GUARD: the joint of the source");
            let _gone = bench.run(&OpRequest::Assembly(AssemblyOp::DeleteJoint(joint)));
            bench.settle();
        }
        Changed::PartAdded => {
            let third = made(bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(sub))));
            let _third_block = bench.block_in(third, Vec3 { x: 3.0, y: 3.0, z: 3.0 });
        }
        Changed::PartDeleted => {
            let delete = DeleteComponent { component: second, dependents: Cascade::Alone };
            let _gone = bench.run(&OpRequest::Assembly(AssemblyOp::Delete(delete)));
            bench.settle();
        }
        // made after the match, below
        Changed::PatternAdded => {}
        Changed::PartMoved => {
            let moved = PlaceComponent {
                component: second,
                placement: Placement { shift: Vec3 { x: 0.0, y: 7.0, z: 0.0 }, ..Placement::IDENTITY },
            };
            let _moved = bench.run(&OpRequest::Assembly(AssemblyOp::Place(moved)));
            bench.settle();
        }
        Changed::OutsideJointStays => {
            let outside = made(bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(root))));
            let _outside_block = bench.block_in(outside, Vec3 { x: 2.0, y: 2.0, z: 2.0 });
            let copy = *copies.first().expect("GUARD: a copy");
            let clone = bench.doc(|doc| doc.components().children(copy).map(|c| c.id).next());
            let clone = clone.expect("GUARD: a clone in the copy");
            joined(bench, Joining { home: root, first: clone, second: outside });
            let to_outside = joint_homes(bench).iter().filter(|home| home.is_none()).count();
            joined(bench, Joining { home: sub, first, second });
            let still = joint_homes(bench).iter().filter(|home| home.is_none()).count();
            if to_outside == 0 || still != to_outside {
                faults.push(format!("{changed:?}: the joints to outside the copy {to_outside} -> {still}"));
            }
        }
        Changed::JointInsideACopy => {
            let copy = *copies.first().expect("GUARD: a copy");
            let clones: Vec<Id<ComponentRec>> =
                bench.doc(|doc| doc.components().children(copy).map(|c| c.id).collect());
            let a = *clones.first().expect("GUARD: a first clone");
            let b = *clones.get(1).expect("GUARD: a second clone");
            // a joint between two parts of one copy is refused in words: the insides of a copy are its source's
            let inside = ContextPath::to_component(bench.session.read().head().view(), copy);
            assert_eq!(bench.session.navigate(ContextChange::To(inside)), Navigated::Moved, "GUARD: into the copy");
            let joint = NewJoint {
                kind: JointKind::Rigid,
                first: at_origin(a),
                second: at_origin(b),
                hold: JointHold::Align,
                scope: JointScope::Local,
                slide: qymcad_doc::Axis3::Z,
            };
            let answer = bench.session.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
            let words = qymcad_phrase::Phrase::new(qymcad_phrase::key!("joint-in-a-copy"));
            if !matches!(&answer, OpOutcome::Refused(refusal) if refusal.phrase() == words) {
                faults.push(format!("{changed:?}: the joint inside a copy answered {answer:?}, not refused in words"));
            }
            bench.settle();
            bench.in_root();
        }
    }
    if let Changed::PatternAdded = changed {
        let inside = ContextPath::to_component(bench.session.read().head().view(), sub);
        assert_eq!(bench.session.navigate(ContextChange::To(inside)), Navigated::Moved, "GUARD: into the source");
        let rows =
            CompRows { first: row_of(Unit3::Y, 2.0), second: row_of(Unit3::X, 1.0), third: row_of(Unit3::Z, 1.0) };
        let layout = CompPatternLayout::Linear(Box::new(rows));
        let inner = CompPatternSpec { pattern: None, source: first, layout, made: CopiesMade::Clones };
        let _inner = bench.run(&OpRequest::Assembly(AssemblyOp::Pattern(inner)));
        bench.settle();
        bench.in_root();
    }
}

/// THE COPIES OF A SUB-ASSEMBLY FOLLOW THEIR SOURCE, for every change made to the source after it was patterned: a
/// sub-assembly of two blocks (joined rigidly where a row says so) copied 3 along X as clones; then a joint added
/// between its parts, its joint deleted, a part added, a part deleted, or a joint made by hand inside a copy - every
/// copy holds what the source holds, parts, joints and patterns, no more and no less, and still does undone, redone,
/// saved and opened again; and a run elsewhere afterwards (a part added to the root) writes no joint of a copy again,
/// their ids kept. Reported behaviour: a joint or a pattern added to a sub-assembly after it was patterned never
/// reached the copies made.
#[test]
fn the_copies_of_a_sub_assembly_follow_their_source_for_every_change_made_after_them() {
    let mut faults = Vec::new();
    for changed in [
        Changed::JointAdded,
        Changed::JointRemoved,
        Changed::PartAdded,
        Changed::PartDeleted,
        Changed::JointInsideACopy,
        Changed::PatternAdded,
        Changed::PartMoved,
        Changed::OutsideJointStays,
    ] {
        let mut bench = Bench::new(&format!("clones-follow-{changed:?}"));
        let root = bench.root();
        let new = |parent| NewComponent { parent, placement: Placement::IDENTITY };
        let sub = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewAssembly(new(root))));
        let first = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(sub))));
        let _first_block = bench.block_in(first, Vec3 { x: 10.0, y: 10.0, z: 5.0 });
        let second = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(sub))));
        let _second_block = bench.block_in(second, Vec3 { x: 4.0, y: 4.0, z: 4.0 });
        if let Changed::JointRemoved | Changed::JointInsideACopy = changed {
            joined(&mut bench, Joining { home: sub, first, second });
        }
        let _made = bench.run(&along_x(sub, 3.0));
        bench.settle();
        let copies = pattern_of(&bench).copies;
        let at = Built { root, sub, first, second, copies: copies.clone() };
        changed_in_source(&mut bench, &at, changed, &mut faults);
        faults.extend(unmatched(&bench, sub, &format!("{changed:?}")));
        // undone and redone, and saved and opened again, the copies still hold what the source holds
        bench.undo_steps(1);
        faults.extend(unmatched(&bench, sub, &format!("{changed:?} undone")));
        bench.redo_steps(1);
        faults.extend(unmatched(&bench, sub, &format!("{changed:?} redone")));
        let opened = bench.reopened(&format!("clones-follow-{changed:?}.qcad"));
        faults.extend(unmatched(&opened, sub, &format!("{changed:?} saved and opened")));
        // a run elsewhere writes no joint of a copy again
        let joint_ids = |bench: &Bench| -> Vec<Id<JointRec>> { bench.doc(|doc| doc.joints().ids().collect()) };
        let before = joint_ids(&bench);
        let _elsewhere = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(root))));
        bench.settle();
        let after = joint_ids(&bench);
        if before != after {
            faults.push(format!("{changed:?}: a run elsewhere wrote the joints again: {before:?} -> {after:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// An edit of the insides of a copy of a sub-assembly, asked from the root.
#[derive(Clone, Copy, Debug)]
enum Inside {
    /// A part made in the copy.
    NewPart,
    /// A clone of the copy deleted.
    Delete,
    /// A clone of the copy moved.
    Place,
    /// A joint between the two clones of the copy.
    Joint,
    /// The joint the copy holds between its clones deleted.
    DeleteJoint,
}

/// A request asked inside a copy and the key of the words it is refused in.
struct AskedInside {
    request: OpRequest,
    words: &'static str,
}

/// THE INSIDES OF A COPY OF A SUB-ASSEMBLY ARE EDITED IN THE SOURCE, every edit asked of them refused in words: a
/// sub-assembly of two blocks joined rigidly, copied 3 along X as clones; a part made in a copy, a clone deleted or
/// moved, a joint made between two clones of one copy or its joint deleted - each refused with the words that send the
/// person to the source, and the document as it was. Reported behaviour: an edit inside a copy was taken and silently
/// undone by the next run.
#[test]
fn every_edit_of_the_insides_of_a_copy_of_a_sub_assembly_is_refused_in_words() {
    let mut faults = Vec::new();
    for inside in [Inside::NewPart, Inside::Delete, Inside::Place, Inside::Joint, Inside::DeleteJoint] {
        let mut bench = Bench::new(&format!("copy-insides-{inside:?}"));
        let root = bench.root();
        let new = |parent| NewComponent { parent, placement: Placement::IDENTITY };
        let sub = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewAssembly(new(root))));
        let first = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(sub))));
        let _first_block = bench.block_in(first, Vec3 { x: 10.0, y: 10.0, z: 5.0 });
        let second = made(&mut bench, &OpRequest::Assembly(AssemblyOp::NewPart(new(sub))));
        let _second_block = bench.block_in(second, Vec3 { x: 4.0, y: 4.0, z: 4.0 });
        joined(&mut bench, Joining { home: sub, first, second });
        let _made = bench.run(&along_x(sub, 3.0));
        bench.settle();
        let copy = *pattern_of(&bench).copies.first().expect("GUARD: a copy");
        let clones: Vec<Id<ComponentRec>> = bench.doc(|doc| doc.components().children(copy).map(|c| c.id).collect());
        let a = *clones.first().expect("GUARD: a first clone");
        let b = *clones.get(1).expect("GUARD: a second clone");
        let copy_joint = bench.doc(|doc| {
            doc.joints()
                .iter()
                .find(|j| doc.connector(j.first).is_some_and(|c| c.owner == a || c.owner == b))
                .map(|j| j.id)
        });
        let refused_inside = |request: OpRequest| AskedInside { request, words: "copy-insides-in-source" };
        let refused_joint = |request: OpRequest| AskedInside { request, words: "joint-in-a-copy" };
        let asked = match inside {
            Inside::NewPart => refused_inside(OpRequest::Assembly(AssemblyOp::NewPart(new(copy)))),
            Inside::Delete => {
                let delete = DeleteComponent { component: a, dependents: Cascade::Alone };
                refused_inside(OpRequest::Assembly(AssemblyOp::Delete(delete)))
            }
            Inside::Place => {
                let place = PlaceComponent { component: a, placement: Placement::IDENTITY };
                refused_inside(OpRequest::Assembly(AssemblyOp::Place(place)))
            }
            Inside::Joint => {
                let joint = NewJoint {
                    kind: JointKind::Rigid,
                    first: at_origin(a),
                    second: at_origin(b),
                    hold: JointHold::Align,
                    scope: JointScope::Local,
                    slide: qymcad_doc::Axis3::Z,
                };
                refused_joint(OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))))
            }
            Inside::DeleteJoint => {
                let joint = copy_joint.expect("GUARD: the joint of the copy");
                refused_joint(OpRequest::Assembly(AssemblyOp::DeleteJoint(joint)))
            }
        };
        let before = holds(&bench, &[copy]);
        let answer = bench.session.run(&asked.request);
        bench.settle();
        let wanted = qymcad_phrase::Phrase::new(qymcad_phrase::Key::new(asked.words));
        if !matches!(&answer, OpOutcome::Refused(refusal) if refusal.phrase() == wanted) {
            faults.push(format!("{inside:?}: answered {answer:?}, not refused with {}", asked.words));
        }
        if holds(&bench, &[copy]) != before {
            faults.push(format!("{inside:?}: the copy changed"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
