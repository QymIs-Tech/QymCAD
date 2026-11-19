//! Whether a dimension can be made a reference: the ruler of a dimension that argues makes it one only when the others
//! hold what it holds.

use qymcad_doc::{
    AnyId, ConstraintKind, ConstraintRec, DimLabel, DimMode, DistanceAxis, Id, LabelAlong, LabelStand, RefusalPlace,
    SketchRec, ValueInput, ValueKey,
};
use qymcad_math::Point2;
use qymcad_ops::{
    AddDimension, AsReference, ConstraintStanding, HeldSize, LineBy, NewParam, OpRequest, SetDimMode, SetValue, Shape,
    SketchOp, SketchStandings, Spot, ValueOp, as_reference, sketch_standings,
};
use qymcad_value::{Formula, Ident, Rename};

use crate::bench::{Bench, points};

/// A dimension laid by the request and its answer.
fn dimension(bench: &mut Bench, add: AddDimension) -> Id<ConstraintRec> {
    let made = bench.run(&OpRequest::Sketch(SketchOp::Dimension(add)));
    made.iter().find_map(|id| if let AnyId::Constraint(c) = id { Some(*c) } else { None }).expect("a dimension laid")
}

/// What the door answers for `constraint` of `sketch` as the session holds it.
fn judged(bench: &Bench, sketch: Id<SketchRec>, constraint: Id<ConstraintRec>) -> AsReference {
    let view = bench.session.read();
    let held = view.doc().sketch(sketch).expect("the sketch");
    as_reference(held, &view.state().evaluation, constraint)
}

/// A row of the table: the dimension judged and the answer wanted.
struct Row {
    name: &'static str,
    constraint: Id<ConstraintRec>,
    wanted: AsReference,
}

/// A line from (0, 0) to (16, 12), 20 long, given its length (20) and its rise as the parameter `p` (12): both hold
/// something, neither can be a reference. A second length laid on it is a reference the others hold.
#[test]
fn a_dimension_can_be_a_reference_only_when_the_others_hold_what_it_holds() {
    let mut bench = Bench::new("as-reference");
    let sketch = bench.sketch();
    let made = bench.draw(
        sketch,
        Shape::Line(LineBy { from: Spot::At(Point2 { x: 0.0, y: 0.0 }), to: Spot::At(Point2 { x: 16.0, y: 12.0 }) }),
    );
    let ends = points(&made);
    let (first, second) = (ends[0], ends[1]);
    bench.param("p", 12.0);
    let label = DimLabel { stand: LabelStand::Default, along: LabelAlong::Default };
    let size = |axis, value, mode| AddDimension {
        sketch,
        kind: ConstraintKind::Distance { first, second, axis },
        value,
        mode,
        label,
        name: None,
        if_held: HeldSize::Reference,
    };
    let length = dimension(&mut bench, size(DistanceAxis::Aligned, ValueInput::Literal(20.0), DimMode::Driving));
    let rise = dimension(
        &mut bench,
        size(DistanceAxis::Vertical, ValueInput::Formula(Formula::parse("p").expect("a formula")), DimMode::Driving),
    );
    let again = dimension(&mut bench, size(DistanceAxis::Aligned, ValueInput::Literal(20.0), DimMode::Driving));
    let mut faults = Vec::new();
    // a rise past what the length reaches: the check refuses it as the run does (the bench asserts the two agree)
    let param = bench.param_id("p");
    let past =
        OpRequest::Value(ValueOp::SetValue(SetValue { key: ValueKey::Param(param), input: ValueInput::Literal(25.0) }));
    let refused = bench.refused(&past);
    if !matches!(refused.at, RefusalPlace::Value(ValueKey::Dimension(_))) {
        faults.push(format!("the rise past the length is refused elsewhere than at its value: {refused:?}"));
    }
    let rows = [
        Row { name: "the length", constraint: length, wanted: AsReference::TakesFreedom },
        Row { name: "the rise", constraint: rise, wanted: AsReference::TakesFreedom },
        Row { name: "the length again, a reference", constraint: again, wanted: AsReference::Fits },
    ];
    for row in &rows {
        let found = judged(&bench, sketch, row.constraint);
        if found != row.wanted {
            faults.push(format!("{}: {found:?}, wanted {:?}", row.name, row.wanted));
        }
    }
    // a run of 10 where the length and the rise make it 16 argues with them: laid driving all the same, the sketch
    // shows the conflict, and each of the three can be a reference - the others hold what it holds
    let run = dimension(&mut bench, size(DistanceAxis::Horizontal, ValueInput::Literal(10.0), DimMode::Driving));
    let laid_as = bench.doc(|doc| {
        doc.sketch(sketch).and_then(|s| s.constraints.get(run)).and_then(|c| c.dimension.as_ref()).map(|d| d.mode)
    });
    if laid_as != Some(DimMode::Driving) {
        faults.push(format!("the run that argues is laid {laid_as:?}, wanted driving"));
    }
    let conflicts = {
        let view = bench.session.read();
        let held = view.doc().sketch(sketch).expect("the sketch");
        let trials = view.trials();
        match sketch_standings(held, &view.state().evaluation, &trials) {
            SketchStandings::Judged(standings) => {
                standings.iter().filter(|of| of.standing == ConstraintStanding::Conflict).count()
            }
            SketchStandings::Unjudged => 0,
        }
    };
    if conflicts == 0 {
        faults.push("the sketch with the run that argues shows no conflict".to_owned());
    }
    let arguing = [
        Row { name: "the run that argues", constraint: run, wanted: AsReference::Fits },
        Row { name: "the length among them", constraint: length, wanted: AsReference::Fits },
    ];
    for row in &arguing {
        let found = judged(&bench, sketch, row.constraint);
        if found != row.wanted {
            faults.push(format!("{}: {found:?}, wanted {:?}", row.name, row.wanted));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A DIMENSION MADE A REFERENCE KEEPS THE FORMULA IT DROVE BY and drives by it again, renamed with the names it reads:
/// a run given as `w` made a reference, `w` renamed `width`, the dimension made driving again drives by `width`. The
/// released dimension kept its `expr` beside the number it measured and drove by it again. Measured before: the first
/// solve as a reference wrote the number it measured over the formula, and driving again held that number.
#[test]
fn a_reference_keeps_the_formula_it_drove_by_and_drives_by_it_again() {
    let mut bench = Bench::new("reference-keeps-formula");
    let sketch = bench.sketch();
    let made = bench.draw(
        sketch,
        Shape::Line(LineBy { from: Spot::At(Point2 { x: 0.0, y: 0.0 }), to: Spot::At(Point2 { x: 30.0, y: 0.0 }) }),
    );
    let ends = points(&made);
    let (first, second) = (ends[0], ends[1]);
    let w = Ident::new("w").expect("a name");
    let _param =
        bench.run(&OpRequest::Value(ValueOp::AddParam(NewParam { name: w.clone(), value: ValueInput::Literal(30.0) })));
    let label = DimLabel { stand: LabelStand::Default, along: LabelAlong::Default };
    let run = dimension(
        &mut bench,
        AddDimension {
            sketch,
            kind: ConstraintKind::Distance { first, second, axis: DistanceAxis::Horizontal },
            value: ValueInput::Formula(Formula::parse("w").expect("a formula")),
            mode: DimMode::Driving,
            label,
            name: None,
            if_held: HeldSize::Reference,
        },
    );
    let switched = |to| OpRequest::Sketch(SketchOp::SetDriven(SetDimMode { sketch, constraint: run, mode: to }));
    let _reference = bench.run(&switched(DimMode::Driven));
    let width = Ident::new("width").expect("a name");
    let _renamed = bench.run(&OpRequest::Value(ValueOp::RenameName(Rename { from: w, to: width })));
    let _driving = bench.run(&switched(DimMode::Driving));
    let text = bench.doc(|doc| {
        doc.sketch(sketch).and_then(|s| s.constraints.get(run)).and_then(|c| c.dimension.as_ref()).map(|d| {
            match d.value.input() {
                ValueInput::Formula(formula) => formula.text().to_owned(),
                ValueInput::Literal(number) => format!("the number {number}"),
            }
        })
    });
    assert_eq!(text.as_deref(), Some("width"), "the dimension driving again drives by");
}
