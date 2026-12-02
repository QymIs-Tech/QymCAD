//! Constraints and dimensions of a sketch: added (after the check found them independent of what holds already, or a
//! dimension the others hold laid as a reference where asked; a coincidence of two points makes them one), switched
//! between driving and driven, their labels moved; and curves switched between geometry and construction.

use qymcad_doc::{
    AnyId, ConstraintKind, DimMode, Dimension, DimensionValue, Edit, Refusal, StoreEdit, ValueKey, evaluate, name_value,
};

use super::merge::{Meet, join_of, meeting_place, merge};
use super::work::Work;
use crate::remove::{deletion, remove_all};
use crate::{AddConstraint, AddDimension, Applied, Cascade, MoveDimLabel, SetDimMode, SetUse, Specs, TrialProbe};

/// Adds a constraint. A coincidence of two points makes them one point where they may be ([`super::merge`]): the
/// second comes to the first, every curve and tie of it with it.
pub(super) fn constrain(edit: &mut Edit<'_>, op: &AddConstraint, probe: &dyn TrialProbe) -> Result<Applied, Refusal> {
    let evaluation = evaluate(edit.view().doc(), &Specs);
    let mut work = Work::open(edit, op.sketch)?;
    super::prep::prepare(&mut work.sketch, &op.kind);
    let made_one = if let ConstraintKind::Coincident { first, second } = op.kind {
        join_of(&work.sketch, Meet { first, second })
    } else {
        None
    };
    let Some(made_one) = made_one else {
        let laid = work.constraint(op.kind.clone())?;
        let lifted = super::prep::implied(&work.sketch, &evaluation, laid, probe);
        for id in &lifted {
            let _gone = StoreEdit::over(&mut work.sketch.constraints).remove(*id);
        }
        let mut applied = work.close()?;
        applied.removed.extend(lifted.into_iter().map(AnyId::Constraint));
        return Ok(applied);
    };
    if let Some(at) = meeting_place(&work.sketch, made_one) {
        work.move_point(made_one.keep, at);
    }
    let dropped = merge(&mut work, made_one);
    let mut applied = work.close()?;
    let doomed = deletion(edit.view().as_view(), &dropped, Cascade::Alone);
    remove_all(edit, &doomed)?;
    applied.removed.push(AnyId::SketchPoint(made_one.gone));
    applied.removed.extend(doomed);
    Ok(applied)
}

/// Adds a dimension in the mode its check lays it in ([`super::check::laid_mode`]), and gives it its name when one is
/// asked.
pub(super) fn dimension(edit: &mut Edit<'_>, op: &AddDimension, mode: DimMode) -> Result<Applied, Refusal> {
    let mut work = Work::open(edit, op.sketch)?;
    let taken = super::rect::give_turn(&mut work.sketch, &op.kind);
    super::prep::polygon_gives_turn(&mut work.sketch, &op.kind);
    let held = Dimension { value: qymcad_doc::Value::typed(op.value.clone()), mode, label: op.label, kept: None };
    let id = work.constraint_with(op.kind.clone(), Some(held))?;
    let mut applied = work.close()?;
    applied.removed.extend(taken.into_iter().map(AnyId::Constraint));
    if let Some(name) = &op.name {
        let key = ValueKey::Dimension(DimensionValue { sketch: op.sketch, constraint: id });
        name_value(edit, key, name.clone())?;
    }
    Ok(applied)
}

/// Switches a dimension between driving and driven. A dimension that drives again takes back the formula it kept as a
/// reference ([`qymcad_doc::Dimension::kept`]), as the released one drove by its `expr` again.
pub(super) fn set_driven(edit: &mut Edit<'_>, op: SetDimMode) -> Result<Applied, Refusal> {
    let mut work = Work::open(edit, op.sketch)?;
    let mut constraints = StoreEdit::over(&mut work.sketch.constraints);
    let held = constraints.get_mut(op.constraint).and_then(|c| c.dimension.as_mut());
    let Some(dimension) = held else {
        return Err(Refusal::gone(AnyId::Constraint(op.constraint)));
    };
    if op.mode == DimMode::Driving
        && let Some(formula) = dimension.kept.take()
    {
        dimension.value = qymcad_doc::Value::formula(formula);
    }
    dimension.mode = op.mode;
    work.close()?;
    Ok(Applied::in_place())
}

/// Moves the label of a dimension.
pub(super) fn move_label(edit: &mut Edit<'_>, op: MoveDimLabel) -> Result<Applied, Refusal> {
    let mut work = Work::open(edit, op.sketch)?;
    let mut constraints = StoreEdit::over(&mut work.sketch.constraints);
    let held = constraints.get_mut(op.constraint).and_then(|c| c.dimension.as_mut());
    let Some(dimension) = held else {
        return Err(Refusal::gone(AnyId::Constraint(op.constraint)));
    };
    dimension.label = op.label;
    work.close()?;
    Ok(Applied::in_place())
}

/// Switches curves between geometry and construction.
pub(super) fn set_use(edit: &mut Edit<'_>, op: &SetUse) -> Result<Applied, Refusal> {
    let mut work = Work::open(edit, op.sketch)?;
    let mut entities = StoreEdit::over(&mut work.sketch.entities);
    for id in &op.entities {
        if let Some(entity) = entities.get_mut(*id) {
            entity.usage = op.usage;
        }
    }
    work.close()?;
    Ok(Applied::in_place())
}
