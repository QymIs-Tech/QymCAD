//! The answer of a solve written back into the sketch - its points, radii and the values its dimensions read - and the
//! refusal of a sketch the solve left off its constraints.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::{
    AnyId, ConstraintKind, ConstraintRec, CurveSide, DimensionValue, EntityKind, EntityRec, Id, Refusal, RefusalPlace,
    SketchItem, SketchItemValue, SketchPointRec, SketchRec, StoreEdit, Value, ValueInput, ValueKey,
};
use qymcad_math::{Length, Point2, tol};
use qymcad_phrase::{Phrase, key};
use qymcad_solver::sketch::{ConstraintKey, SketchProblem, SketchSolution, SolvedGeometry, residuals};

use super::super::rect::PointMove;
use super::super::translate::{Owner, RowKey, owner_of};
use crate::operation::said;

/// Writes solved points and circle radii into the sketch. The keys of the problem are the ids of the sketch's points,
/// read back by their numbers; a problem laid out by [`sketch_problem`] lists them in the order of the sketch, read
/// side by side without a map. The store of points is copied only when a point moves: on the case example a frame of a
/// drag wrote all 576 points of "Sketch 26" twice, each looked up and the store copied, for the few that moved - 27 %
/// of the frame.
pub(in crate::sketch) fn write_back(sketch: &mut SketchRec, problem: &SketchProblem, geometry: &SolvedGeometry) {
    // A SOLVED SKETCH SOLVED AGAIN STAYS AS IT WAS: a move below rounding is not written. Each solve of a solved
    // polygon shifted its points by about 2e-18 mm, and the document read every solve as an edit.
    let apart = |was: Point2, now: Point2| {
        !(same(Solved { now: now.x, was: was.x }) && same(Solved { now: now.y, was: was.y }))
    };
    let in_order = sketch.points.len() == problem.points.len()
        && sketch.points.iter().zip(&problem.points).all(|(p, var)| p.id.raw() == var.key.raw);
    let moves: Vec<PointMove> = if in_order {
        sketch
            .points
            .iter()
            .zip(&geometry.points)
            .filter(|(p, at)| apart(p.at, **at))
            .map(|(p, at)| PointMove { point: p.id, to: *at })
            .collect()
    } else {
        let ids: BTreeMap<u64, &SketchPointRec> = sketch.points.iter().map(|p| (p.id.raw(), p)).collect();
        problem
            .points
            .iter()
            .zip(&geometry.points)
            .filter_map(|(var, at)| {
                ids.get(&var.key.raw).filter(|p| apart(p.at, *at)).map(|p| PointMove { point: p.id, to: *at })
            })
            .collect()
    };
    if !moves.is_empty() {
        let mut points = StoreEdit::over(&mut sketch.points);
        for PointMove { point, to } in moves {
            if let Some(p) = points.get_mut(point) {
                p.at = to;
            }
        }
    }
    let radii: BTreeMap<u64, Length> =
        problem.radii.iter().zip(&geometry.radii).map(|(var, radius)| (var.centre.raw, *radius)).collect();
    let circles: Vec<Id<EntityRec>> = sketch
        .entities
        .iter()
        .filter(|e| match &e.kind {
            EntityKind::Circle { centre, radius } => {
                radii.get(&centre.raw()).is_some_and(|r| !same(Solved { now: r.mm, was: radius.mm }))
            }
            EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => false,
        })
        .map(|e| e.id)
        .collect();
    let mut entities = StoreEdit::over(&mut sketch.entities);
    for circle in circles {
        if let Some(entity) = entities.get_mut(circle)
            && let EntityKind::Circle { centre, radius } = &mut entity.kind
            && let Some(solved) = radii.get(&centre.raw())
        {
            *radius = *solved;
        }
    }
}

/// THE REFERENCE DIMENSIONS READ AGAIN: each reference (driven) dimension of the sketch takes the value its row reads
/// at the geometry the solve reached ([`SolvedGeometry::readings`], the solver's own measure of the row), so the
/// number it shows follows the geometry it measures, as the released solve measured every reference dimension after
/// each solve (`update_driven_dims`). A radius row reads a radius, written as the diameter where the dimension is one;
/// a distance from a line reads its side in its sign, and the dimension keeps the length. A value read within rounding
/// of the one standing is not written. Reported behaviour: a reference dimension kept the number it was laid with
/// while the geometry it measured moved.
pub(super) fn read_back(sketch: &mut SketchRec, problem: &SketchProblem, geometry: &SolvedGeometry) {
    let reference: BTreeSet<ConstraintKey> = problem
        .constraints
        .iter()
        .filter(|k| k.role == qymcad_solver::sketch::Role::Reference)
        .map(|k| k.key)
        .collect();
    if reference.is_empty() {
        return;
    }
    let by_key: BTreeMap<u64, &ConstraintRec> = sketch.constraints.iter().map(|c| (c.id.raw(), c)).collect();
    let read: Vec<ReadAgain> = geometry
        .readings
        .iter()
        .filter(|r| reference.contains(&r.key))
        .filter_map(|r| {
            let held = by_key.get(&r.key.raw)?;
            let shown = super::super::translate::dimension_value(&held.kind, r.value);
            let was = held.dimension.as_ref()?.value.input();
            let unchanged = matches!(was, ValueInput::Literal(v) if same(Solved { now: shown, was: *v }));
            // a distance from a line read on the other side is turned over, so it drives on the side it measured
            let kind = if let ConstraintKind::DistancePL { point, line, side } = held.kind {
                let below = matches!(r.value, qymcad_solver::sketch::ReadValue::Length(length) if length.mm < -tol::SAME_POINT.mm);
                let read = if below { CurveSide::Right } else { CurveSide::Left };
                (read != side).then_some(ConstraintKind::DistancePL { point, line, side: read })
            } else {
                None
            };
            (!unchanged || kind.is_some()).then_some(ReadAgain { constraint: held.id, value: shown, kind })
        })
        .collect();
    let mut constraints = StoreEdit::over(&mut sketch.constraints);
    for ReadAgain { constraint, value, kind } in read {
        if let (Some(kind), Some(held)) = (kind, constraints.get_mut(constraint)) {
            held.kind = kind;
        }
        if let Some(dimension) = constraints.get_mut(constraint).and_then(|c| c.dimension.as_mut()) {
            // the formula it was typed as is kept for when it drives again, never written over
            if let ValueInput::Formula(formula) = dimension.value.input()
                && dimension.kept.is_none()
            {
                dimension.kept = Some(formula.clone());
            }
            dimension.value = Value::literal(value);
        }
    }
}

/// A reference dimension, the value it reads now and, for a distance from a line read on the other side, the kind
/// turned over.
struct ReadAgain {
    constraint: Id<ConstraintRec>,
    value: f64,
    kind: Option<ConstraintKind>,
}

/// A number a solve gave and the number that stood there.
#[derive(Clone, Copy)]
struct Solved {
    now: f64,
    was: f64,
}

/// Whether a solved number is the number that stood there, below rounding: within a millionth of a millionth of it.
fn same(solved: Solved) -> bool {
    let Solved { now, was } = solved;
    (now - was).abs() <= UNMOVED * was.abs().max(1.0)
}

/// The share of a number a solve may move it by and leave it unwritten.
const UNMOVED: f64 = 1e-12;

/// The refusal of a solve that did not hold: placed at the value it could not reach where a typed value is the one
/// left off, else at the constraint, else at the sketch.
pub(super) fn unreached(sketch: &SketchRec, problem: &SketchProblem, solution: &SketchSolution) -> Refusal {
    let worst = residuals(problem, solution)
        .into_iter()
        .filter(|r| r.residual > tol::SKETCH_RESIDUAL.mm)
        .max_by(|a, b| a.residual.total_cmp(&b.residual));
    let at = match worst.map(|r| owner_of(r.key)) {
        Some(Owner::Constraint(raw)) => match sketch.constraints.iter().find(|c| c.id.raw() == raw) {
            Some(c) if c.dimension.is_some() => {
                RefusalPlace::Value(ValueKey::Dimension(DimensionValue { sketch: sketch.id, constraint: c.id }))
            }
            Some(c) => RefusalPlace::Record(AnyId::Constraint(c.id)),
            None => RefusalPlace::Record(AnyId::Sketch(sketch.id)),
        },
        Some(Owner::Row { row, raw }) => row_place(sketch, row, raw),
        None => RefusalPlace::Record(AnyId::Sketch(sketch.id)),
    };
    let phrase = match &at {
        RefusalPlace::Value(_) => Phrase::new(key!("sketch-value-not-reached")),
        RefusalPlace::Record(_) | RefusalPlace::Input(_) | RefusalPlace::Whole => {
            Phrase::new(key!("sketch-does-not-solve"))
        }
    };
    said(phrase, at)
}

/// Where a row a curve or an item holds itself by is placed.
fn row_place(sketch: &SketchRec, row: RowKey, raw: u64) -> RefusalPlace {
    let entity = sketch.entities.iter().find(|e| e.id.raw() == raw).map(|e| e.id);
    let figure = sketch.figures.iter().find(|f| f.id.raw() == raw).map(|f| f.id);
    let item = |item| RefusalPlace::Value(ValueKey::SketchItem(SketchItemValue { sketch: sketch.id, item }));
    match (row, entity, figure) {
        (RowKey::EllipseWidth, Some(e), _) => item(SketchItem::EllipseWidth(e)),
        (RowKey::EllipseHeight, Some(e), _) => item(SketchItem::EllipseHeight(e)),
        (RowKey::EllipseTurn, Some(e), _) => item(SketchItem::EllipseTurn(e)),
        (RowKey::PolygonTurn, _, Some(f)) => item(SketchItem::PolygonTurn(f)),
        (
            RowKey::ArcStart
            | RowKey::ArcEnd
            | RowKey::EllipseSquare
            | RowKey::SpanFrom
            | RowKey::SpanTo
            | RowKey::ProjectedRadius
            | RowKey::HeldRadius,
            Some(e),
            _,
        ) => RefusalPlace::Record(AnyId::Entity(e)),
        (RowKey::PatternImage | RowKey::PolygonStep, _, _) => match sketch.points.iter().find(|p| p.id.raw() == raw) {
            Some(point) => RefusalPlace::Record(AnyId::SketchPoint(point.id)),
            None => RefusalPlace::Record(AnyId::Sketch(sketch.id)),
        },
        (
            RowKey::ArcStart
            | RowKey::ArcEnd
            | RowKey::EllipseSquare
            | RowKey::SpanFrom
            | RowKey::SpanTo
            | RowKey::EllipseWidth
            | RowKey::EllipseHeight
            | RowKey::EllipseTurn
            | RowKey::PolygonTurn
            | RowKey::Candidate
            | RowKey::ProjectedRadius
            | RowKey::HeldRadius,
            None | Some(_),
            None | Some(_),
        ) => RefusalPlace::Record(AnyId::Sketch(sketch.id)),
    }
}
