//! The changes of parameters, typed values and their names ([`ValueOp`]), each over one door of the document's values
//! ([`set_value`], [`add_param`], [`remove_param`], [`rename`], [`name_value`], [`unname`], [`clear_value`]).
//!
//! The check of each variant is the check door of the document beside the writing door it runs ([`check_value`],
//! [`check_add_param`], [`check_rename`], [`check_name`], [`check_unname`], [`check_clear`]), against the document as it stands, with
//! the specs its owners declare ([`Specs`]): the same checks the writing door runs first, answering the same typed
//! refusal, so the field before Enter and Apply cannot disagree, a circle a name would close included.

use qymcad_doc::{
    AnyId, CompPatternField, DimensionValue, DocView, Edit, JointValue, OpName, PatternField, Refusal, SketchItem,
    SketchItemValue, SlotRole, SpecSource, Value, ValueInput, ValueKey, ValueRefusal, add_param, check_add_param,
    check_clear, check_name, check_rename, check_unname, check_value, clear_value, name_value, remove_param, rename,
    set_value, unname,
};
use qymcad_math::tol;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_value::{Ident, LimitError};

use crate::operation::refused_first;
use crate::scratch::scratch_run;
use crate::{
    Applied, ApplyCtx, CheckCtx, Cost, GiveName, NewParam, OpEffect, OpIntent, Operation, SetValue, Specs, ValueOp,
    slot_takes,
};

impl Operation for ValueOp {
    fn name(&self, view: &DocView<'_>) -> OpName {
        let view = *view;
        let phrase = match self {
            ValueOp::AddParam(NewParam { name, .. }) => Phrase::new(key!("op-add-param")).with("name", text(name)),
            // the released table's words for a parameter deleted
            ValueOp::RemoveParam(_) => Phrase::new(key!("par-delete-step")),
            ValueOp::RenameName(names) => {
                Phrase::new(key!("op-rename-name")).with("from", text(&names.from)).with("to", text(&names.to))
            }
            ValueOp::SetValue(SetValue { key, .. }) => match owner_name(view, key) {
                Some(name) => Phrase::new(key!("op-set-named-value")).with("name", text(&name)),
                None => Phrase::new(key!("op-set-value")),
            },
            ValueOp::NameValue(GiveName { name, .. }) => Phrase::new(key!("op-name-value")).with("name", text(name)),
            ValueOp::UnnameValue(name) => Phrase::new(key!("op-unname-value")).with("name", text(name)),
            ValueOp::ClearValue(key) => match owner_name(view, key) {
                Some(name) => Phrase::new(key!("op-clear-named-value")).with("name", text(&name)),
                None => Phrase::new(key!("op-clear-value")),
            },
        };
        OpName::new(phrase)
    }

    fn effect(&self) -> OpEffect {
        match self {
            ValueOp::SetValue(SetValue { key, .. }) if lays_records(key) => OpEffect::Topology,
            ValueOp::SetValue(_)
            | ValueOp::AddParam(_)
            | ValueOp::RemoveParam(_)
            | ValueOp::RenameName(_)
            | ValueOp::NameValue(_)
            | ValueOp::UnnameValue(_)
            | ValueOp::ClearValue(_) => OpEffect::Values,
        }
    }

    fn cost(&self) -> Cost {
        match self {
            // A number changed, or a name removed that numbers read: what reads them is built again.
            ValueOp::SetValue(_) | ValueOp::RemoveParam(_) | ValueOp::UnnameValue(_) | ValueOp::ClearValue(_) => {
                Cost::Heavy
            }
            // A new parameter is read by nothing yet; a name moved or given changes no number.
            ValueOp::AddParam(_) | ValueOp::RenameName(_) | ValueOp::NameValue(_) => Cost::Light,
        }
    }

    fn intent(&self) -> OpIntent {
        match self {
            ValueOp::SetValue(SetValue { key, .. }) => OpIntent::SetsValue { key: key.clone() },
            ValueOp::AddParam(_)
            | ValueOp::RemoveParam(_)
            | ValueOp::RenameName(_)
            | ValueOp::NameValue(_)
            | ValueOp::UnnameValue(_)
            | ValueOp::ClearValue(_) => OpIntent::Structure,
        }
    }

    fn refusal(&self, ctx: &CheckCtx<'_>) -> Option<Refusal> {
        let view = &ctx.view;
        match self {
            ValueOp::AddParam(NewParam { name, value }) => check_add_param(view, name, value, &Specs).err(),
            ValueOp::RemoveParam(id) => {
                view.param(*id).is_none().then(|| ValueRefusal::NoSuchValue.at(ValueKey::Param(*id)))
            }
            ValueOp::RenameName(names) => check_rename(view, names).err(),
            ValueOp::SetValue(SetValue { key, input }) => {
                let key = &led(*view, key);
                value_checked(*view, key, input, &Specs).and_then(|_number| reached(self, ctx)).err()
            }
            ValueOp::NameValue(GiveName { key, name }) => check_name(view, &led(*view, key), name).err(),
            ValueOp::UnnameValue(name) => check_unname(view, name).err(),
            ValueOp::ClearValue(key) => check_clear(view, &led(*view, key)).err(),
        }
    }

    fn apply(&self, edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal> {
        refused_first(self, edit, ctx)?;
        apply_value(self, edit, ctx)
    }
}

/// Writes a change of values or names through the document's value doors. Called by [`crate::run`] after the check.
///
/// # Errors
///
/// The refusal of the door: a circle a name would close, a value its spec refuses.
pub(crate) fn apply_value(op: &ValueOp, edit: &mut Edit<'_>, _ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal> {
    match op {
        ValueOp::AddParam(NewParam { name, value }) => {
            let id = add_param(edit, name.clone(), value.clone(), &Specs)?;
            Ok(Applied::made(AnyId::Param(id)))
        }
        ValueOp::RemoveParam(id) => {
            remove_param(edit, *id)?;
            Ok(Applied { made: Vec::new(), removed: vec![AnyId::Param(*id)] })
        }
        ValueOp::RenameName(names) => {
            rename(edit, names)?;
            Ok(Applied::in_place())
        }
        ValueOp::SetValue(SetValue { key, input }) => {
            let key = led(edit.view().as_view(), key);
            set_value(edit, key, input, &Specs)?;
            Ok(Applied::in_place())
        }
        ValueOp::NameValue(GiveName { key, name }) => {
            let key = led(edit.view().as_view(), key);
            name_value(edit, key, name.clone())?;
            Ok(Applied::in_place())
        }
        ValueOp::UnnameValue(name) => {
            unname(edit, name)?;
            Ok(Applied::in_place())
        }
        ValueOp::ClearValue(key) => {
            clear_value(edit, &led(edit.view().as_view(), key))?;
            Ok(Applied::in_place())
        }
    }
}

/// The value a value typed, named or cleared is: its own, but for a size a pattern carried onto a copy, which is the
/// size of the source it was carried from ([`crate::sketch::led_size`]) - a copy laid again takes new ids, and a name
/// given to its size would go with them.
fn led(view: DocView<'_>, key: &ValueKey) -> ValueKey {
    let ValueKey::Dimension(DimensionValue { sketch, constraint }) = key else { return key.clone() };
    view.sketch(*sketch).and_then(|s| crate::sketch::led_size(s, *constraint)).map_or_else(
        || key.clone(),
        |source| ValueKey::Dimension(DimensionValue { sketch: *sketch, constraint: source }),
    )
}

/// THE SKETCHES THAT READ A VALUE SET STILL HOLD WITH IT: the change written on a scratch copy and every sketch whose
/// values it moves solved there ([`crate::sketch::values_reached`]), so the check refuses the value its run's settle
/// refuses (`sketch-value-not-reached`) and the field before Enter and Apply cannot disagree.
fn reached(op: &ValueOp, ctx: &CheckCtx<'_>) -> Result<(), Refusal> {
    let ValueOp::SetValue(SetValue { key, input }) = op else { return Ok(()) };
    let key = &led(ctx.view, key);
    let names = ctx.facts.names();
    let ran = scratch_run(ctx, op.name(&ctx.view), &mut |edit| {
        let _set = set_value(edit, key.clone(), input, &Specs)?;
        // a count lays the copies the commit's audit counts: laid here as the settle of the run lays them. Left to a
        // settle the scratch does not run, the audit found 3 copies of a pattern its count of 2 asked and refused it
        if !lays_records(key) {
            return Ok(());
        }
        crate::settle::lay_counts(edit, names)
    })?;
    crate::sketch::values_reached(&ran, ctx.probe)
}

/// A PLAIN NUMBER TYPED FOR THE DRIVE OF A JOINT SLOT stands within the slot's limits: the number the input gives,
/// against the numbers the limits give, refused with the range before it is written. A formula is
/// never refused for its result: the solve holds the joint at the limit it passes, and a limit narrowed under a drive
/// leaves the joint at the new limit.
fn drive_within_limits(view: DocView<'_>, key: &ValueKey, input: &ValueInput, number: f64) -> Result<(), Refusal> {
    let ValueKey::Joint(value) = key else { return Ok(()) };
    if value.role != SlotRole::Drive || !input.is_plain_number() {
        return Ok(());
    }
    let Some(joint) = view.joint(value.joint) else { return Ok(()) };
    let limits = &joint.slots.get(value.slot).limits;
    let limit = |role: SlotRole, given: Option<&Value>| {
        let key = ValueKey::Joint(JointValue { role, ..*value });
        given.and_then(|given| check_value(&view, &key, given.input(), &Specs).ok())
    };
    let min = limit(SlotRole::LimitMin, limits.min.as_ref());
    let max = limit(SlotRole::LimitMax, limits.max.as_ref());
    let below = min.filter(|min| number < min - tol::VALUE);
    let above = max.filter(|max| number > max + tol::VALUE);
    if below.is_none() && above.is_none() {
        return Ok(());
    }
    // past a slot with both limits its range is said; past the one limit a slot has, that limit as the judge of a value
    // says it, the range open at its other end
    let refusal = if let (Some(min), Some(max)) = (min, max) {
        ValueRefusal::DriveOutsideLimits { min, max }
    } else {
        let open = qymcad_value::Range::new(min.unwrap_or(f64::NEG_INFINITY)..=max.unwrap_or(f64::INFINITY));
        match (open, below) {
            (Some(open), Some(_)) => ValueRefusal::Limit(LimitError::Below(open)),
            (Some(open), None) => ValueRefusal::Limit(LimitError::Above(open)),
            // a limit that is no number is refused as such, never taken as no limit
            (None, _) => ValueRefusal::Limit(LimitError::NotFinite),
        }
    };
    Err(refusal.at(key.clone()))
}

/// The name of the value under `key`, if it has one.
fn owner_name(view: DocView<'_>, key: &ValueKey) -> Option<Ident> {
    match key {
        ValueKey::Param(id) => view.param(*id).map(|p| p.name.clone()),
        ValueKey::Dimension(_)
        | ValueKey::Feature(_)
        | ValueKey::Datum(_)
        | ValueKey::Joint(_)
        | ValueKey::Connector(_)
        | ValueKey::Relation(_)
        | ValueKey::SketchItem(_)
        | ValueKey::CompPattern(_) => view.names().name_of(key).cloned(),
    }
}

/// Whether a new number under `key` lays or removes records when the settle runs: the counts of sketch patterns,
/// polygons and patterns of components. The selection may hold a copy that goes.
fn lays_records(key: &ValueKey) -> bool {
    match key {
        ValueKey::SketchItem(SketchItemValue { item, .. }) => match item {
            SketchItem::Pattern(number) => match number.field {
                PatternField::Count | PatternField::SecondCount => true,
                PatternField::Spacing
                | PatternField::Angle
                | PatternField::SecondSpacing
                | PatternField::SecondAngle
                | PatternField::TotalAngle => false,
            },
            SketchItem::PolygonSides(_) => true,
            SketchItem::TextHeight(_)
            | SketchItem::PolygonTurn(_)
            | SketchItem::EllipseWidth(_)
            | SketchItem::EllipseHeight(_)
            | SketchItem::EllipseTurn(_) => false,
        },
        ValueKey::CompPattern(value) => match value.field {
            CompPatternField::Count(_) => true,
            CompPatternField::Step(_) | CompPatternField::Angle => false,
        },
        ValueKey::Param(_)
        | ValueKey::Dimension(_)
        | ValueKey::Feature(_)
        | ValueKey::Datum(_)
        | ValueKey::Joint(_)
        | ValueKey::Connector(_)
        | ValueKey::Relation(_) => false,
    }
}

/// A name as a phrase argument: the person's own text.
fn text(name: &Ident) -> Arg {
    Arg::Text(name.as_str().to_owned())
}

/// THE CHECKS OF A VALUE WRITTEN, and the number it stands for: the slot of a joint takes a value of its role
/// ([`slot_takes`]), the input reads within the spec of its field (`specs`), and a plain number typed for a drive
/// stands within the slot's limits. The value op, a value a batch sets on a record it made, the judge of a field of
/// the window and the check a plugin asks all read it, so none of them takes what another refuses.
///
/// # Errors
///
/// The refusal of the first check the value does not pass.
pub fn value_checked(
    view: DocView<'_>,
    key: &ValueKey,
    input: &ValueInput,
    specs: &dyn SpecSource,
) -> Result<f64, Refusal> {
    taken_by_slot(view, key)?;
    let number = check_value(&view, key, input, specs)?;
    drive_within_limits(view, key, input, number)?;
    Ok(number)
}

/// A drive or a limit of a joint slot its kind takes none of - the turn of a slider, a limit of a rigid joint - is no
/// value of the joint, and is refused as one that is not there: stored, it would act nowhere and be said nowhere.
fn taken_by_slot(view: DocView<'_>, key: &ValueKey) -> Result<(), Refusal> {
    let ValueKey::Joint(JointValue { joint, slot, role }) = key else { return Ok(()) };
    let Some(kind) = view.joint(*joint).map(|record| record.kind) else { return Ok(()) };
    if slot_takes(kind, *slot, *role) { Ok(()) } else { Err(ValueRefusal::NoSuchValue.at(key.clone())) }
}
