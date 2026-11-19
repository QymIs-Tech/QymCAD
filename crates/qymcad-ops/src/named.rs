//! A request with names given to its values ([`NamedRequest`]): the names, then the request's own check and write,
//! inside the one edit. The one job owned here, besides that: [`value_key_of`], the key of a number of a record by
//! its field, which the names of a request made and a tool reopened on a record both read.
//!
//! A formula in one field may read a name typed in another field of the same request (`b = a + 1`, `a` typed at the
//! field of `a`), so the request's check cannot read the document as it stands: `a` names nothing there. When the
//! request is refused against it, the check runs again on a scratch history made from a copy of the document, with
//! the names given first. A name of a value that exists is given to it there. A name of a value the request makes
//! cannot be given before the value exists, and the record cannot stand in the scratch while the request is checked
//! (a dimension checked beside itself is a duplicate, a parameter beside itself a taken name): a first scratch writes
//! the request and gives the names, which refuses a circle at the field the name was typed at and works out what each
//! named value comes to; a second one holds each such name as a parameter of that number while the request is
//! checked. The scratch is made only for a request refused without its names, so a field that reads nothing of its
//! own request costs no copy. A value of a record that holds none yet (the drive of a freedom set for the first time)
//! is named as a value the request makes is, after the write; in the first scratch it stands at zero and is named before
//! the write, so a formula that reads the very value it sets meets the circle it closes.

use qymcad_doc::{
    AnyId, CompPatternValue, ConnectorValue, DatumRec, DimensionValue, DocView, Edit, FeatureValue, JointValue,
    NameHolder, OpName, PatternNumber, Refusal, RefusalPlace, SketchItem, SketchItemKind, SketchItemValue, ValueInput,
    ValueKey, ValueRefusal, add_param, check_free_name, check_name, evaluate, name_value, set_value, stored_value,
    unname,
};
use qymcad_value::{Formula, Ident};

use crate::operation::refused_first;
use crate::run::{run, write};
use crate::scratch::on_scratch;
use crate::{
    Applied, ApplyCtx, CheckCtx, Cost, NameTaken, NamedRequest, NamedValue, OpEffect, OpIntent, OpRequest, Operation,
    Specs, ValueField, ValueName,
};

/// A request with names is the request: its step, its effect, its cost and its intent are the request's; its check
/// is the names', then the request's with the names given (see the module documentation).
impl Operation for NamedRequest {
    fn name(&self, view: &DocView<'_>) -> OpName {
        self.request.name(view)
    }

    fn effect(&self) -> OpEffect {
        self.request.effect()
    }

    fn cost(&self) -> Cost {
        self.request.cost()
    }

    fn intent(&self) -> OpIntent {
        self.request.intent()
    }

    fn refusal(&self, ctx: &CheckCtx<'_>) -> Option<Refusal> {
        // a name taken away may go to another value of the same step: the names are judged against the document the
        // taking leaves, the whole request written on a scratch copy
        if !self.taken.is_empty() {
            return with_names_taken(self, ctx);
        }
        if let Some(refusal) = names_refusal(&self.names, ctx.view) {
            return Some(refusal);
        }
        let refused = self.request.refusal(ctx)?;
        if self.names.is_empty() {
            return Some(refused);
        }
        with_names_given(self, ctx)
    }

    fn apply(&self, edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal> {
        refused_first(self, edit, ctx)?;
        apply_named(self, edit, ctx)
    }
}

/// The first name of `names` that may not be given against `view`: a name given twice in the request, a name another
/// value holds, a name that would close a circle of a value that exists. Placed at the input it was typed at.
fn names_refusal(names: &[ValueName], view: DocView<'_>) -> Option<Refusal> {
    for (index, given) in names.iter().enumerate() {
        if names[..index].iter().any(|earlier| earlier.name == given.name) {
            return Some(taken(given, &given.name));
        }
        // a value of a record that holds none yet (the drive of a freedom set for the first time) is named once the
        // request has written it, as a value the request makes is
        let checked = match &given.value {
            NamedValue::Stored(key) if stored_value(&view, key).is_some() => check_name(&view, key, &given.name),
            NamedValue::Stored(_) | NamedValue::Made(_) | NamedValue::Laid(_) => check_free_name(&view, &given.name),
        };
        if let Err(refusal) = checked {
            return Some(at_input(refusal, given));
        }
    }
    None
}

/// Writes a request with names: the names of the values that exist, the request's write, then the names of the values
/// it made, inside the same edit; the order the check gives them in. The check has run already ([`crate::run`]).
///
/// # Errors
///
/// The refusal of the request's write, or of a name: a value made that holds no field of that name, or a name the
/// document refuses once the values exist ([`name_value`]). The history drops the draft then.
pub(crate) fn apply_named(named: &NamedRequest, edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal> {
    take_names(&named.taken, edit)?;
    let unstored = unstored(&named.names, edit.view().as_view());
    give_stored(&named.names, edit, &unstored)?;
    let applied = write(&named.request, edit, ctx)?;
    give_made(&named.names, edit, &Laid { applied: &applied, unstored: &unstored })?;
    Ok(applied)
}

/// Takes every name of `taken` away from the value it names.
///
/// # Errors
///
/// The first name the document refuses to take away ([`unname`]: a parameter keeps its name), placed at the input it
/// stood at.
fn take_names(taken: &[NameTaken], edit: &mut Edit<'_>) -> Result<(), Refusal> {
    for name in taken {
        unname(edit, &name.name)
            .map_err(|refusal| Refusal { cause: refusal.cause, at: RefusalPlace::Input(name.at.clone()) })?;
    }
    Ok(())
}

/// The check of a request that takes names away, on a scratch copy: the names taken first, then the request with the
/// names it gives run as any request runs ([`crate::run::run`]: its own check, the check of its names, its write),
/// against the document the taking left. `None` when it may run.
fn with_names_taken(named: &NamedRequest, ctx: &CheckCtx<'_>) -> Option<Refusal> {
    let apply = ApplyCtx { context: ctx.context, facts: ctx.facts, probe: ctx.probe };
    let given = OpRequest::Named(NamedRequest { taken: Vec::new(), ..named.clone() });
    on_scratch(ctx, named.name(&ctx.view), &mut |edit| {
        take_names(&named.taken, edit)?;
        run(&given, edit, &apply).map(|_| ())
    })
}

/// The keys among `names` of the values of records that hold none yet: written by the request, named after it.
fn unstored(names: &[ValueName], view: DocView<'_>) -> Vec<ValueKey> {
    names
        .iter()
        .filter_map(|given| match &given.value {
            NamedValue::Stored(key) if stored_value(&view, key).is_none() => Some(key.clone()),
            NamedValue::Stored(_) | NamedValue::Made(_) | NamedValue::Laid(_) => None,
        })
        .collect()
}

/// Gives every name of a value that exists, those of `unstored` aside.
///
/// # Errors
///
/// The first name the document refuses ([`name_value`]), placed at the input it was typed at.
fn give_stored(names: &[ValueName], edit: &mut Edit<'_>, unstored: &[ValueKey]) -> Result<(), Refusal> {
    for given in names {
        if let NamedValue::Stored(key) = &given.value
            && !unstored.contains(key)
        {
            name_value(edit, key.clone(), given.name.clone()).map_err(|refusal| at_input(refusal, given))?;
        }
    }
    Ok(())
}

/// Gives every name of `unstored` to its value standing at zero, on a scratch before the request is written: a
/// formula of the request that reads the name of the very value it sets then meets the circle it closes ("The formula
/// comes back to itself"), not a name that names nothing yet.
///
/// # Errors
///
/// The first value or name the document refuses, placed at the input the name was typed at.
fn stand_unstored(names: &[ValueName], edit: &mut Edit<'_>, unstored: &[ValueKey]) -> Result<(), Refusal> {
    for given in names {
        if let NamedValue::Stored(key) = &given.value
            && unstored.contains(key)
        {
            set_value(edit, key.clone(), &ValueInput::Literal(0.0), &Specs)
                .map_err(|refusal| at_input(refusal, given))?;
            name_value(edit, key.clone(), given.name.clone()).map_err(|refusal| at_input(refusal, given))?;
        }
    }
    Ok(())
}

/// What a request's write laid: the records it made, and the keys of records that held no value before it.
struct Laid<'a> {
    applied: &'a Applied,
    unstored: &'a [ValueKey],
}

/// Gives every name of a value the request made, found among the records it made at its place among those holding
/// such a number, or at the key of a record that held no value before the write, and answers the key each went to, in
/// the order of `names`.
///
/// # Errors
///
/// No record made holds such a number at that place, or the first name the document refuses ([`name_value`]), placed
/// at the input it was typed at.
fn give_made<'n>(names: &'n [ValueName], edit: &mut Edit<'_>, laid: &Laid<'_>) -> Result<Vec<MadeKey<'n>>, Refusal> {
    let Laid { applied, unstored } = *laid;
    let mut keys = Vec::new();
    for given in names {
        let laid = match &given.value {
            NamedValue::Stored(key) if unstored.contains(key) => vec![key.clone()],
            NamedValue::Stored(_) => continue,
            NamedValue::Made(made) => laid_keys(made.field, applied, edit.view().as_view()),
            NamedValue::Laid(field) => laid_keys(*field, applied, edit.view().as_view()),
        };
        let takes: Vec<ValueKey> = match &given.value {
            NamedValue::Made(made) => laid.get(made.among.index).cloned().into_iter().collect(),
            NamedValue::Stored(_) | NamedValue::Laid(_) => laid,
        };
        let Some((first, rest)) = takes.split_first() else {
            return Err(at_input(ValueRefusal::NoSuchValue.whole(), given));
        };
        name_value(edit, first.clone(), given.name.clone()).map_err(|refusal| at_input(refusal, given))?;
        read_name(edit, rest, given)?;
        keys.push(MadeKey { given, key: first.clone() });
    }
    Ok(keys)
}

/// The keys of the numbers `field` of the records `applied` made, each once, in the order they were made.
fn laid_keys(field: ValueField, applied: &Applied, view: DocView<'_>) -> Vec<ValueKey> {
    let mut keys: Vec<ValueKey> = Vec::new();
    for key in applied.made.iter().flat_map(|record| value_keys_of(field, *record, view)) {
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    keys
}

/// The keys of every number `field` of `record`: the one [`value_key_of`] finds, or each a size of a sketch laid on
/// it (both legs of a bevel of equal legs).
fn value_keys_of(field: ValueField, record: AnyId, view: DocView<'_>) -> Vec<ValueKey> {
    if let ValueField::SketchSize(size) = field {
        return crate::sketch::size_keys(size, record, view);
    }
    value_key_of(field, record, &view).into_iter().collect()
}

/// Every number of `rest` set to read the name of `given`: the numbers one value laid past the first, which took the
/// name.
///
/// # Errors
///
/// The refusal of the document to set a number to the name, placed at the input the name was typed at.
fn read_name(edit: &mut Edit<'_>, rest: &[ValueKey], given: &ValueName) -> Result<(), Refusal> {
    let Ok(formula) = Formula::parse(given.name.as_str()) else {
        return Err(at_input(ValueRefusal::NoSuchValue.whole(), given));
    };
    let input = ValueInput::Formula(formula);
    for key in rest {
        set_value(edit, key.clone(), &input, &Specs).map_err(|refusal| at_input(refusal, given))?;
    }
    Ok(())
}

/// A name of a value the request made, with the key it went to.
struct MadeKey<'n> {
    given: &'n ValueName,
    key: ValueKey,
}

/// A name of a value the request makes, standing in the second scratch as a parameter of the number it comes to.
struct Standing {
    given: ValueName,
    number: f64,
}

/// The check of the request with its names given first, on scratch histories made from a copy of the document (see
/// the module documentation). `None` when it may run.
fn with_names_given(named: &NamedRequest, ctx: &CheckCtx<'_>) -> Option<Refusal> {
    let apply = ApplyCtx { context: ctx.context, facts: ctx.facts, probe: ctx.probe };
    let mut standing = Vec::new();
    let unstored = unstored(&named.names, ctx.view);
    let made_any = named.names.iter().any(|given| matches!(given.value, NamedValue::Made(_) | NamedValue::Laid(_)));
    if made_any || !unstored.is_empty() {
        let worked = on_scratch(ctx, named.name(&ctx.view), &mut |edit| {
            give_stored(&named.names, edit, &unstored)?;
            stand_unstored(&named.names, edit, &unstored)?;
            let applied = write(&named.request, edit, &apply)?;
            let made = give_made(&named.names, edit, &Laid { applied: &applied, unstored: &unstored })?;
            let evaluation = evaluate(edit.view().as_view().doc(), &Specs);
            for MadeKey { given, key } in made {
                let number = evaluation.number(&key).map_err(|fault| at_input(fault.refusal().whole(), given))?;
                standing.push(Standing { given: given.clone(), number });
            }
            Ok(())
        });
        if worked.is_some() {
            return worked;
        }
    }
    on_scratch(ctx, named.name(&ctx.view), &mut |edit| {
        give_stored(&named.names, edit, &unstored)?;
        for stand in &standing {
            let value = ValueInput::Literal(stand.number);
            add_param(edit, stand.given.name.clone(), value, &Specs)
                .map_err(|refusal| at_input(refusal, &stand.given))?;
        }
        match named.request.refusal(&apply.check_on(edit.view().as_view())) {
            Some(refusal) => Err(refusal),
            None => Ok(()),
        }
    })
}

/// A refusal of a name moved to the input it was typed at.
fn at_input(refusal: Refusal, given: &ValueName) -> Refusal {
    Refusal { cause: refusal.cause, at: RefusalPlace::Input(given.at.clone()) }
}

/// The refusal of a name the request gives twice.
fn taken(given: &ValueName, name: &Ident) -> Refusal {
    ValueRefusal::NameTaken { name: name.clone(), holder: NameHolder::Request }
        .placed(RefusalPlace::Input(given.at.clone()))
}

/// The key of the number `field` of `record`, when the record holds such a number: a number of a node, of the datum
/// a node or a datum record stands for, of a dimension, of a sketch item of that kind, the dimension a size of a
/// sketch request was kept as on the record it made (a figure, a rounding, a bevel, an offset, a circle), of a joint,
/// a connector, a relation, a pattern of components, or a parameter. The one rule from a record and a field to a key, read by the
/// names of a request (the record it made) and by a tool reopened on a record (the record it edits).
#[must_use]
pub fn value_key_of(field: ValueField, record: AnyId, view: &DocView<'_>) -> Option<ValueKey> {
    match (field, record) {
        (ValueField::Feature(field), AnyId::Node(node)) => Some(ValueKey::Feature(FeatureValue { node, field })),
        (ValueField::Datum(number), AnyId::Node(node)) => {
            DatumRec::held_by(&view.node(node)?.kind).map(|datum| datum.key(number))
        }
        (ValueField::Datum(number), AnyId::Plane(_) | AnyId::Point(_) | AnyId::Axis(_)) => {
            DatumRec::of(record).map(|datum| datum.key(number))
        }
        (ValueField::Dimension, AnyId::Constraint(constraint)) => {
            let sketch = view.sketch_of(record)?;
            Some(ValueKey::Dimension(DimensionValue { sketch, constraint }))
        }
        (ValueField::SketchItem(kind), _) => {
            let item = sketch_item(kind, record)?;
            let sketch = view.sketch_of(record)?;
            Some(ValueKey::SketchItem(SketchItemValue { sketch, item }))
        }
        (ValueField::SketchSize(size), _) => crate::sketch::size_key(size, record, *view),
        (ValueField::Joint(number), AnyId::Joint(joint)) => {
            Some(ValueKey::Joint(JointValue { joint, slot: number.slot, role: number.role }))
        }
        (ValueField::Connector(field), AnyId::Connector(connector)) => {
            Some(ValueKey::Connector(ConnectorValue { connector, field }))
        }
        (ValueField::Relation, AnyId::Relation(relation)) => Some(ValueKey::Relation(relation)),
        (ValueField::CompPattern(field), AnyId::CompPattern(pattern)) => {
            Some(ValueKey::CompPattern(CompPatternValue { pattern, field }))
        }
        (ValueField::Param, AnyId::Param(param)) => Some(ValueKey::Param(param)),
        _ => None,
    }
}

/// The number of a sketch item of `kind` on the record `item`, when the record is of that kind.
fn sketch_item(kind: SketchItemKind, item: AnyId) -> Option<SketchItem> {
    match (kind, item) {
        (SketchItemKind::Pattern(field), AnyId::Pattern(pattern)) => {
            Some(SketchItem::Pattern(PatternNumber { pattern, field }))
        }
        (SketchItemKind::TextHeight, AnyId::Text(text)) => Some(SketchItem::TextHeight(text)),
        (SketchItemKind::PolygonSides, AnyId::Figure(figure)) => Some(SketchItem::PolygonSides(figure)),
        (SketchItemKind::PolygonTurn, AnyId::Figure(figure)) => Some(SketchItem::PolygonTurn(figure)),
        (SketchItemKind::EllipseWidth, AnyId::Entity(entity)) => Some(SketchItem::EllipseWidth(entity)),
        (SketchItemKind::EllipseHeight, AnyId::Entity(entity)) => Some(SketchItem::EllipseHeight(entity)),
        (SketchItemKind::EllipseTurn, AnyId::Entity(entity)) => Some(SketchItem::EllipseTurn(entity)),
        _ => None,
    }
}
