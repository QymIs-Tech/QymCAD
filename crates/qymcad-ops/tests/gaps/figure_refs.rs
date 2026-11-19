//! THE SIZES OF A FIGURE SET WITH THE ONES ASKED AS REFERENCES: a rectangle sets both its sizes and a slot the sizes
//! given, each kept as its dimension - a reference for every size `SetFigure::references` names, driving for the rest -
//! and set again with no reference asked, every dimension of it drives. The released box of a shape laid a size whose
//! "ref." was on as a reference dimension (`shape_lay` with `ask_laid`).

use qymcad_doc::{DimMode, FigureShape, Id, SketchRec, ValueInput};
use qymcad_math::Point2;
use qymcad_ops::{FigureSize, OpRequest, RectBy, SetFigure, Shape, SketchOp, SketchSize, SlotBy, Spot};

use crate::bench::Bench;

/// A figure drawn and its sizes set twice.
struct Case {
    /// What it is.
    name: &'static str,
    /// The shape drawn.
    shape: Shape,
    /// Its sizes set.
    size: FigureSize,
    /// The sizes asked as references the first time.
    references: Vec<SketchSize>,
    /// The references and the driving dimensions the first setting leaves.
    first: Modes,
    /// What the second, with no reference asked, leaves.
    second: Modes,
}

/// How many dimensions of the sketch stand as references and how many drive.
#[derive(Debug, PartialEq, Eq)]
struct Modes {
    /// References.
    references: usize,
    /// Driving.
    driving: usize,
}

/// The modes of the dimensions of `sketch`.
fn modes(bench: &Bench, sketch: Id<SketchRec>) -> Modes {
    bench.doc(|doc| {
        let all: Vec<DimMode> = doc
            .sketch(sketch)
            .map(|s| s.constraints.iter().filter_map(|c| c.dimension().map(|d| d.mode)).collect())
            .unwrap_or_default();
        Modes {
            references: all.iter().filter(|m| **m == DimMode::Driven).count(),
            driving: all.iter().filter(|m| **m == DimMode::Driving).count(),
        }
    })
}

/// Every figure whose sizes are set by [`SetFigure`] with dimensions of their own.
fn every_case() -> Vec<Case> {
    let at = |x, y| Point2 { x, y };
    vec![
        Case {
            name: "rectangle, its width a reference",
            shape: Shape::Rect(RectBy::Corners { first: Spot::At(at(0.0, 0.0)), opposite: at(40.0, 30.0) }),
            size: FigureSize::Rect { width: ValueInput::Literal(40.0), height: ValueInput::Literal(30.0) },
            references: vec![SketchSize::RectWidth],
            first: Modes { references: 1, driving: 1 },
            second: Modes { references: 0, driving: 2 },
        },
        Case {
            name: "slot, its length a reference",
            shape: Shape::Slot(SlotBy {
                first: Spot::At(at(0.0, 0.0)),
                second: at(40.0, 0.0),
                width: ValueInput::Literal(10.0),
            }),
            size: FigureSize::Slot { length: Some(ValueInput::Literal(40.0)), width: None },
            references: vec![SketchSize::SlotLength],
            first: Modes { references: 1, driving: 0 },
            second: Modes { references: 0, driving: 1 },
        },
    ]
}

#[test]
fn a_figure_sized_lays_the_sizes_asked_as_references_and_drives_the_rest() {
    let mut faults = Vec::new();
    for case in every_case() {
        let mut bench = Bench::new(&format!("figure-refs-{}", case.name.len()));
        let sketch = bench.sketch();
        let _made = bench.draw(sketch, case.shape);
        let figure = bench.doc(|doc| {
            doc.sketch(sketch)?
                .figures
                .iter()
                .find(|f| matches!(f.shape, FigureShape::Rectangle(_) | FigureShape::Slot))
                .map(|f| f.id)
        });
        let Some(figure) = figure else {
            faults.push(format!("{}: no figure", case.name));
            continue;
        };
        let before = modes(&bench, sketch);
        let set = |references| {
            OpRequest::Sketch(SketchOp::SetFigure(SetFigure { sketch, figure, size: case.size.clone(), references }))
        };
        let _first = bench.run(&set(case.references.clone()));
        let first = modes(&bench, sketch);
        let _second = bench.run(&set(Vec::new()));
        let second = modes(&bench, sketch);
        let grown = |now: &Modes| Modes {
            references: now.references.saturating_sub(before.references),
            driving: now.driving.saturating_sub(before.driving),
        };
        if grown(&first) != case.first || grown(&second) != case.second {
            faults.push(format!(
                "{}: before {before:?}; with the references {:?}, after {second:?} with none; wanted {:?} and {:?}",
                case.name, first, case.first, case.second
            ));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
